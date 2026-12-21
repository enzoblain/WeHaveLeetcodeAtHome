//! The local backend of `whlah test --local`: the same build folder and tests as Docker,
//! with the compiler and the program run directly on this machine.
//!
//! Nothing isolates the answer here, and the limits are approximate: the time limit is
//! checked on the wall clock and the memory limit by sampling the resident size of the
//! process, so a program can overshoot briefly before it is stopped. The peak resident
//! size the kernel recorded for the program is checked once it exits, so a short burst
//! the samples missed still gets Memory Limit Exceeded.

use std::io::{BufRead, BufReader};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::language::{self, Language};
use crate::problem::Limits;
use crate::runner::{
    build_language, compile_timeout_message, read_stderr, spawn_piped, wait_bounded, Backend,
    Compiled, End, Run,
};

/// Extra time given to a test beyond its limit, for the scheduler and the harness output.
const GRACE: Duration = Duration::from_millis(500);

/// Extra time for the first line only: the program has to start and load the tests.
const START_GRACE: Duration = Duration::from_secs(2);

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
        let child =
            spawn_piped(&mut cmd).map_err(|e| format!("cannot run `{}`: {e}", command[0]))?;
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

    fn run(&self, build: &Path, limits: Limits) -> Result<Run, String> {
        let adapter = build_language(build)?.adapter()?;
        let command = (adapter.run)(&build.join("out"), &build.join("tests.json"));
        let mut child = Command::new(&command[0])
            .args(&command[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run the program: {e}"))?;
        let pid = child.id();
        let stderr = child.stderr.take().ok_or("no stderr from the program")?;
        let stderr_reader = thread::spawn(move || read_stderr(stderr));
        let stdout = child.stdout.take().ok_or("no stdout from the program")?;
        let (sender, receiver) = mpsc::channel();
        let stdout_reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });

        let per_test = Duration::from_millis(limits.time_ms) + GRACE;
        let mut lines = Vec::new();
        let mut since = Instant::now();
        let mut stopped = None;
        loop {
            match receiver.recv_timeout(SAMPLE) {
                Ok(line) => {
                    lines.push(line);
                    since = Instant::now();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let wait = if lines.is_empty() {
                        per_test + START_GRACE
                    } else {
                        per_test
                    };
                    if since.elapsed() > wait {
                        stopped = Some(End::TimedOut);
                    } else if resident_mb(pid).is_some_and(|mb| mb > limits.memory_mb) {
                        stopped = Some(End::OutOfMemory);
                    }
                    if stopped.is_some() {
                        let _ = child.kill();
                        break;
                    }
                }
            }
        }
        // `wait4` reaps the child, so `Child::wait` must not be called after it.
        let (status, peak_mb) = wait_with_peak(pid)?;
        if stopped.is_none() && peak_mb > limits.memory_mb {
            stopped = Some(End::OutOfMemory);
        }
        let _ = stdout_reader.join();
        let stderr = stderr_reader.join().unwrap_or_default();
        let end = match stopped {
            Some(end) => end,
            None if status.success() => End::Finished,
            None => End::Crashed {
                code: status.code(),
                stderr,
            },
        };
        Ok(Run { lines, end })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_missing_process_has_no_resident_memory() {
        assert_eq!(resident_mb(u32::MAX - 1), None);
    }
}
