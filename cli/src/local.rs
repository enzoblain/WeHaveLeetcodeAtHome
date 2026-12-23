//! The local backend of `whlah test --local`: the same build folder and tests as Docker,
//! with the compiler and the program run directly on this machine.
//!
//! The answer runs in its own process group with a CPU limit, a process limit (macOS) and an
//! address space limit (Linux), and the group is killed when the program ends. Nothing else isolates
//! it, and the limits are approximate: the time limit is
//! checked on the wall clock and the memory limit by sampling the resident size of the
//! process, so a program can overshoot briefly before it is stopped. The peak resident
//! size the kernel recorded for the program is checked once it exits, so a short burst
//! the samples missed still gets Memory Limit Exceeded.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::interrupt;
use crate::language::{self, Language};
use crate::problem::Limits;
use crate::runner::{
    build_language, compile_timeout_message, enforced_memory_mb, exit_code, forward_lines,
    loading_message, read_stderr, spawn_piped, wait_bounded, Backend, Clock, Compiled, Decided,
    End, Overdue, Run,
};

/// Extra time given to a test beyond its limit, for the scheduler and the harness output.
const GRACE: Duration = Duration::from_millis(500);

/// How often the resident memory of the program is sampled.
const SAMPLE: Duration = Duration::from_millis(5);

/// Compiles and runs answers with the toolchain of their language found on the PATH.
pub struct Local;

/// Resident memory of a process in megabytes, or `None` once it is gone.
fn resident_mb(pid: u32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let kb: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(kb / 1024)
}

/// Layout of `struct rusage` on 64-bit Linux and macOS: two `timeval`s, then `ru_maxrss`
/// and the other counters, all word sized.
#[repr(C)]
#[derive(Default)]
struct Rusage {
    times: [i64; 4],
    maxrss: i64,
    rest: [i64; 13],
}

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut Rusage) -> i32;
}

#[repr(C)]
struct Rlimit {
    cur: u64,
    max: u64,
}

extern "C" {
    fn setrlimit(resource: i32, limit: *const Rlimit) -> i32;
}

const RLIMIT_CPU: i32 = 0;
/// Size of the memory image kept when the program crashes.
const RLIMIT_CORE: i32 = 4;
#[cfg(target_os = "macos")]
const RLIMIT_NPROC: i32 = 7;
/// Address space; macOS does not enforce it, so the sampled resident size is all there.
#[cfg(not(target_os = "macos"))]
const RLIMIT_AS: i32 = 9;

/// CPU seconds added to the budget of a run for start-up and slow tests.
const CPU_SLACK_SECONDS: u64 = 30;

/// CPU seconds a whole run may use: a backstop well above what the per-test time limit
/// allows over all tests, so it only stops a program the wall-clock check missed and
/// never fails a correct answer. An unreadable test file gets only the slack.
fn cpu_budget(tests: &Path, time_ms: u64) -> u64 {
    let count = std::fs::read_to_string(tests)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value["tests"].as_array().map(Vec::len))
        .unwrap_or(0) as u64;
    (count * time_ms).div_ceil(1000) * 2 + CPU_SLACK_SECONDS
}

/// Processes the user may have, counting every one of theirs: high enough for a normal
/// session, low enough to stop a fork bomb from filling the machine. Only set on macOS:
/// on Linux the limit counts every thread of the user too, so any value would fail
/// correct answers on a busy desktop; the group kill and the wall clock stop a fork bomb.
#[cfg(target_os = "macos")]
const MAX_PROCESSES: u64 = 2048;

/// Sets the CPU, process and memory limits of the program. Failures are ignored: a limit
/// the system refuses leaves the other checks (wall clock, sampling) in charge.
fn apply_limits(memory_mb: u64, cpu_seconds: u64) {
    let set = |resource: i32, value: u64| {
        let limit = Rlimit {
            cur: value,
            max: value,
        };
        // SAFETY: `limit` is a valid `struct rlimit` for the two word-sized fields.
        unsafe { setrlimit(resource, &limit) };
    };
    set(RLIMIT_CPU, cpu_seconds);
    // Writing the image can outlast the time of the test, and turn the crash into a Time
    // Limit. Linux still hands it to a handler (`apport`) when the size is 0, not when it is 1.
    set(RLIMIT_CORE, 1);
    #[cfg(target_os = "macos")]
    set(RLIMIT_NPROC, MAX_PROCESSES);
    // Only a backstop, far above the limit: the sampled resident size must report the
    // Memory Limit first, not a failed allocation inside the program.
    #[cfg(not(target_os = "macos"))]
    set(RLIMIT_AS, (memory_mb * 32).max(32768) * 1024 * 1024);
    #[cfg(target_os = "macos")]
    let _ = memory_mb;
}

/// The signal that cannot be caught.
const SIGKILL: i32 = 9;

/// Unit of `ru_maxrss` in bytes: bytes on macOS, kilobytes elsewhere.
const MAXRSS_UNIT: u64 = if cfg!(target_os = "macos") { 1 } else { 1024 };

/// Waits for the child like `Child::wait` and also returns its peak resident memory in
/// megabytes, which the kernel tracks from the start of the process.
fn wait_with_peak(pid: u32) -> Result<(ExitStatus, u64), String> {
    let mut status = 0;
    let mut usage = Rusage::default();
    loop {
        // SAFETY: `status` and `usage` are valid for writes and `usage` matches the C layout.
        let r = unsafe { wait4(pid as i32, &mut status, 0, &mut usage) };
        if r == pid as i32 {
            break;
        }
        if r < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return Err(format!(
                "the program failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    let bytes = usage.maxrss.max(0) as u64 * MAXRSS_UNIT;
    Ok((ExitStatus::from_raw(status), bytes / (1024 * 1024)))
}

impl Backend for Local {
    fn prepare(&self) -> Result<(), String> {
        self.prepare_for(language::default())
    }

    fn prepare_for(&self, language: &Language) -> Result<(), String> {
        let adapter = language.adapter()?;
        let found = Command::new(adapter.check[0])
            .args(&adapter.check[1..])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if found {
            Ok(())
        } else {
            Err(format!(
                "cannot run `{}`: install {} or drop --local",
                adapter.check[0], adapter.toolchain
            ))
        }
    }

    fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String> {
        let adapter = build_language(build)?.adapter()?;
        let src = build.join("src");
        let command = (adapter.compile)(&src, &build.join("out"), false);
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..])
            // Its own process group, so the timeout also stops what the compiler started
            // (the linker, for one).
            .process_group(0);
        let (child, _watch) =
            spawn_piped(&mut cmd, true).map_err(|e| format!("cannot run `{}`: {e}", command[0]))?;
        let group = child.id() as i32;
        let Some(out) = wait_bounded(child, timeout, |_| {
            // SAFETY: plain system call; a negative pid signals the whole group.
            unsafe { kill(-group, SIGKILL) };
        })?
        else {
            return Ok(Compiled::Failed(compile_timeout_message(timeout)));
        };
        if out.status.success() {
            return Ok(Compiled::Ok);
        }
        // Same shape as the Docker messages: paths relative to the sources.
        // A compiler may print the real path of a symlinked folder (`/private/var` for
        // `/var` on macOS), which must go too or the file names stay glued to a prefix.
        let mut text = out.text;
        let real = src.canonicalize().ok();
        for prefix in real.iter().chain([&src]) {
            text = text.replace(&format!("{}/", prefix.display()), "");
        }
        Ok(Compiled::Failed(text))
    }

    fn run(&self, build: &Path, limits: Limits, decided: Decided) -> Result<Run, String> {
        let adapter = build_language(build)?.adapter()?;
        let tests = build.join("tests.json");
        let command = (adapter.run)(&build.join("out"), &tests);
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..]);
        supervise(cmd, limits, cpu_budget(&tests, limits.time_ms), decided)
    }
}

/// Runs `cmd` in its own process group under resource limits and judges its output.
/// The whole group is killed as soon as the program exits or is stopped, so a child it
/// left holding the output pipe can neither delay the verdict nor outlive it. It is also
/// killed as soon as `decided` says a result settles the verdict.
fn supervise(
    mut cmd: Command,
    limits: Limits,
    cpu_seconds: u64,
    decided: Decided,
) -> Result<Run, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let killed_above = enforced_memory_mb(limits);
    // SAFETY: the closure only calls `setrlimit`, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            apply_limits(killed_above, cpu_seconds);
            Ok(())
        });
    }
    let (mut child, _watch) =
        interrupt::spawn(&mut cmd, true).map_err(|e| format!("cannot run the program: {e}"))?;
    let pid = child.id();
    let group = pid as i32;
    let stderr = child.stderr.take().ok_or("no stderr from the program")?;
    let stderr_reader = thread::spawn(move || read_stderr(stderr));
    let stdout = child.stdout.take().ok_or("no stdout from the program")?;
    let (sender, receiver) = mpsc::channel();
    let stdout_reader = thread::spawn(move || forward_lines(stdout, sender));
    // Reaps the program and kills what it left behind, which closes the pipes.
    let waiter = thread::spawn(move || {
        let result = wait_with_peak(pid);
        // SAFETY: plain system call; a negative pid signals the whole group.
        unsafe { kill(-group, SIGKILL) };
        result
    });

    // Spawning is immediate here: the program is loading from now.
    let mut clock = Clock::new(limits, GRACE);
    let mut lines = Vec::new();
    let mut stopped = None;
    // Why the answer could not be judged: a failure of ours, with its message.
    let mut failed = None;
    loop {
        match receiver.recv_timeout(SAMPLE) {
            Ok(line) if !clock.is_result(&line) => {}
            Ok(line) => {
                let settles = decided(lines.len(), &line);
                lines.push(line);
                if settles {
                    stopped = Some(End::Stopped);
                    // SAFETY: plain system call; a negative pid signals the whole group.
                    unsafe { kill(-group, SIGKILL) };
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                match clock.overdue() {
                    Some(Overdue::Test) => stopped = Some(End::TimedOut),
                    Some(Overdue::Launch(time) | Overdue::Loading(time)) => {
                        failed = Some(loading_message(time));
                    }
                    None if resident_mb(pid).is_some_and(|mb| mb > killed_above) => {
                        stopped = Some(End::OutOfMemory);
                    }
                    None => {}
                }
                if stopped.is_some() || failed.is_some() {
                    // SAFETY: plain system call; a negative pid signals the whole group.
                    unsafe { kill(-group, SIGKILL) };
                    break;
                }
            }
        }
    }
    let (status, peak_mb) = waiter
        .join()
        .map_err(|_| "the program supervisor failed".to_string())??;
    // The group is dead, so both pipes are closed and the readers end.
    let _ = stdout_reader.join();
    if let Some(message) = failed {
        return Err(message);
    }
    // Lines printed after the one that settled the verdict are not judged.
    if stopped != Some(End::Stopped) {
        lines.extend(receiver.try_iter().filter(|line| clock.is_result(line)));
    }
    if stopped.is_none() && peak_mb > killed_above {
        stopped = Some(End::OutOfMemory);
    }
    let stderr = stderr_reader.join().unwrap_or_default();
    let end = match stopped {
        Some(end) => end,
        None if status.success() => End::Finished,
        None => End::Crashed {
            code: exit_code(status),
            stderr,
        },
    };
    Ok(Run { lines, end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn the_resident_memory_of_this_process_is_readable() {
        assert!(resident_mb(std::process::id()).is_some_and(|mb| mb > 0));
    }

    #[test]
    fn the_peak_of_a_child_is_measured_after_it_exits() {
        let child = Command::new("sh").args(["-c", "exit 3"]).spawn().unwrap();
        let (status, peak) = wait_with_peak(child.id()).unwrap();
        // Already reaped by `wait4`; forgetting the handle avoids a second wait.
        std::mem::forget(child);
        assert_eq!(status.code(), Some(3));
        assert!(peak > 0);
    }

    fn limits() -> Limits {
        Limits {
            time_ms: 500,
            memory_mb: 256,
        }
    }

    fn alive(pid: i32) -> bool {
        // SAFETY: signal 0 only checks that the process exists.
        unsafe { kill(pid, 0) == 0 }
    }

    /// Runs `script` with `sh`, which leaves a sleeping child holding stdout open and
    /// records its pid; returns the run, how long it took and that pid.
    fn run_with_leftover(name: &str, script: &str) -> (Run, Duration, i32) {
        let dir = std::env::temp_dir().join(format!("whlah-local-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("pid");
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]).env("PIDFILE", &pidfile);
        let start = Instant::now();
        let run = supervise(cmd, limits(), 120, &|i, _| i == 1).unwrap();
        let took = start.elapsed();
        let pid = std::fs::read_to_string(&pidfile)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        (run, took, pid)
    }

    fn settled(pid: i32) -> bool {
        // A killed process stays visible until its parent reaps it.
        (0..50).any(|_| {
            thread::sleep(Duration::from_millis(100));
            !alive(pid)
        })
    }

    #[test]
    fn a_child_holding_stdout_does_not_delay_the_verdict() {
        let (run, took, pid) =
            run_with_leftover("finished", "sleep 30 & echo $! > \"$PIDFILE\"; echo done");
        assert!(matches!(run.end, End::Finished));
        assert_eq!(run.lines, ["done"]);
        assert!(took < Duration::from_secs(2), "took {took:?}");
        assert!(settled(pid), "the leftover child is still running");
    }

    #[test]
    fn a_hung_answer_with_a_child_times_out_and_leaves_nothing() {
        let (run, took, pid) = run_with_leftover(
            "hung",
            "sleep 30 & echo $! > \"$PIDFILE\"; echo whlah-loaded; sleep 30",
        );
        assert!(matches!(run.end, End::TimedOut));
        assert!(took < Duration::from_secs(5), "took {took:?}");
        assert!(settled(pid), "the leftover child is still running");
    }

    #[test]
    fn a_slow_start_is_not_the_time_of_a_test() {
        // The limit and its grace are 1 s in all.
        let (run, _, _) = run_with_leftover(
            "slow-start",
            "sleep 30 & echo $! > \"$PIDFILE\"; sleep 3; echo whlah-loaded; echo done",
        );
        assert_eq!(run.end, End::Finished);
        assert_eq!(run.lines, ["done"]);
    }

    #[test]
    fn a_settling_result_stops_the_program_and_what_it_started() {
        let (run, took, pid) = run_with_leftover(
            "settled",
            "sleep 30 & echo $! > \"$PIDFILE\"; echo one; echo two; sleep 30; echo three",
        );
        assert_eq!(run.end, End::Stopped);
        assert_eq!(run.lines, ["one", "two"]);
        assert!(took < Duration::from_secs(2), "took {took:?}");
        assert!(settled(pid), "the leftover child is still running");
    }

    #[test]
    fn the_cpu_budget_grows_with_the_number_of_tests() {
        let dir = std::env::temp_dir().join(format!("whlah-cpu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tests.json");
        std::fs::write(&path, format!("{{\"tests\": [{}]}}", ["{}"; 63].join(","))).unwrap();
        // 63 tests of 5418 ms: the budget must exceed their total, 341 s.
        assert!(cpu_budget(&path, 5418) > 341);
        assert_eq!(
            cpu_budget(&dir.join("missing.json"), 1000),
            CPU_SLACK_SECONDS
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `supervise` makes of a shell script that ends in some way.
    fn supervised(script: &str) -> Run {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]);
        let limits = Limits {
            time_ms: 2000,
            memory_mb: 512,
        };
        supervise(cmd, limits, 30, &|_, _| false).unwrap()
    }

    #[test]
    fn a_signal_is_named_as_docker_names_it() {
        // 128 plus the signal, the status a container gives: SIGABRT, SIGSEGV, SIGFPE.
        for (signal, code) in [("ABRT", 134), ("SEGV", 139), ("FPE", 136)] {
            let End::Crashed { code: got, .. } = supervised(&format!("kill -{signal} $$")).end
            else {
                panic!("{signal} did not crash");
            };
            assert_eq!(got, Some(code), "{signal}");
        }
    }

    #[test]
    fn an_answer_choosing_a_reserved_status_is_a_crash_with_that_status() {
        for code in [111, 125, 126, 127] {
            let End::Crashed { code: got, .. } = supervised(&format!("exit {code}")).end else {
                panic!("exit {code} did not crash");
            };
            assert_eq!(got, Some(code));
        }
    }

    #[test]
    fn text_that_is_not_utf8_does_not_cut_the_results() {
        let run = supervised(r"printf 'a\377\n{}\n'");
        assert_eq!(run.lines.len(), 2, "{run:?}");
        assert!(run.lines[0].contains('\u{FFFD}'));
    }

    #[test]
    fn a_missing_process_has_no_resident_memory() {
        assert_eq!(resident_mb(u32::MAX - 1), None);
    }
}
