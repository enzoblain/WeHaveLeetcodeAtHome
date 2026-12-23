//! The Docker backend of `whlah test`: compiling and running the harness in containers.
//!
//! Both containers run with no network, all capabilities dropped and a read-only root
//! file system. The compiler gets the sources read-only and one writable output folder;
//! the tests get the program and `tests.json` read-only, with memory, CPU and process
//! limits, so a hungry or looping answer only ever harms its own container.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::interrupt;
use crate::language::{self, Adapter, Language};
use crate::problem::Limits;
use crate::runner::{
    build_language, compile_timeout_message, enforced_memory_mb, forward_lines, launch_message,
    loading_message, read_stderr, spawn_piped, wait_bounded, Backend, Clock, Compiled, Decided,
    End, Overdue, Run,
};

/// The Dockerfile of the default language's image.
#[cfg(test)]
const DOCKERFILE: &str = include_str!("../../adapters/odin/Dockerfile");

/// Memory the compiler may use, in the compile container.
const COMPILE_MEMORY: &str = "2g";

/// Size of the compile container's `/tmp`, which is memory: without a size it takes half of it.
const COMPILE_TMPFS: &str = "/tmp:exec,size=512m";

/// Largest file (512 MiB, in bytes) the compiler may write: a runaway output stops there
/// instead of filling the disk of the machine through the output folder.
const COMPILE_FILE_LIMIT: &str = "fsize=536870912";

/// Extra time given to a test beyond its limit before the container is killed, for the
/// scheduler and for the harness to print the line.
const GRACE: Duration = Duration::from_millis(1000);

/// How long Docker may take to start the container, before the program and its tests: it
/// is not counted in the time of a test, and running out of it is an error, not a verdict.
const LAUNCH: Duration = Duration::from_secs(60);

#[cfg(test)]
thread_local! {
    /// The run containers this thread created, for tests to check none is left.
    pub(crate) static CONTAINERS: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Compiles and runs answers in Docker containers made from the image of their language.
pub struct Docker;

/// Tag of the image of the default language.
#[cfg(test)]
fn image_tag() -> String {
    let odin = language::default();
    image_tag_of(
        odin,
        odin.adapter().expect("the default language is written"),
    )
}

/// Tag of the image of a language: it changes with the Dockerfile, so an edited one is rebuilt.
pub(crate) fn image_tag_of(language: &Language, adapter: &Adapter) -> String {
    // FNV-1a: small, stable across runs and platforms, and enough to tell two files apart.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in adapter.dockerfile.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("whlah-{}:{hash:012x}", language.id)
}

/// True when `reference` (`repository:tag`) names an image whlah built: a repository
/// `whlah-<language id>` and a tag of 12 to 16 lowercase hexadecimal digits, the shape of
/// [`image_tag_of`]. Any other image, whatever its name, is not ours.
pub fn is_whlah_image(reference: &str) -> bool {
    let Some((repository, tag)) = reference.split_once(':') else {
        return false;
    };
    let ours = repository
        .strip_prefix("whlah-")
        .is_some_and(|id| language::by_id(id).is_some());
    ours && (12..=16).contains(&tag.len())
        && tag.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The references of the images whlah built that Docker holds.
pub fn whlah_images() -> Result<Vec<String>, String> {
    let out = docker(&["image", "ls", "--format", "{{.Repository}}:{{.Tag}}"])
        .output()
        .map_err(|e| format!("cannot run `docker`: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cannot list the Docker images:\n{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut images: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| is_whlah_image(l.trim()))
        .map(|l| l.trim().to_string())
        .collect();
    images.sort();
    images.dedup();
    Ok(images)
}

/// Removes the given images, which must be whlah's own; returns how many went. One that
/// cannot go (a container uses it) does not keep the others.
pub fn remove_images(images: &[String]) -> Result<usize, String> {
    let mut removed = 0;
    let mut failures = Vec::new();
    for image in images.iter().filter(|i| is_whlah_image(i)) {
        let out = docker(&["image", "rm", image])
            .output()
            .map_err(|e| format!("cannot run `docker`: {e}"))?;
        if out.status.success() {
            removed += 1;
        } else {
            failures.push(format!(
                "cannot remove the Docker image {image}:\n{}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    if failures.is_empty() {
        Ok(removed)
    } else {
        Err(failures.join("\n"))
    }
}

/// The language a build folder was assembled for, its adapter and its image tag.
fn image_of(build: &Path) -> Result<(&'static Adapter, String), String> {
    let language = build_language(build)?;
    let adapter = language.adapter()?;
    Ok((adapter, image_tag_of(language, adapter)))
}

fn docker(args: &[&str]) -> Command {
    let mut cmd = Command::new("docker");
    cmd.args(args);
    cmd
}

/// The numeric user and group of the current user, so files the compiler writes stay
/// removable by `whlah clean`.
fn user_ids() -> Result<String, String> {
    let id = |flag: &str| -> Result<String, String> {
        let out = Command::new("id")
            .arg(flag)
            .output()
            .map_err(|e| format!("cannot run `id`: {e}"))?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    Ok(format!("{}:{}", id("-u")?, id("-g")?))
}

/// Errors unless the Docker daemon answers.
fn check_daemon() -> Result<(), String> {
    let out = docker(&["version", "--format", "{{.Server.Version}}"])
        .output()
        .map_err(|e| format!("cannot run `docker` ({e}): is Docker installed?"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Docker is not running: start it and try again\n{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Builds the image when it does not exist yet.
fn ensure_image(tag: &str, dockerfile: &'static str) -> Result<(), String> {
    let present = docker(&["image", "inspect", tag])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run `docker`: {e}"))?
        .success();
    if present {
        return Ok(());
    }
    crate::output::warn(&format!(
        "whlah: building the Docker image {tag} (first run only)..."
    ));
    let mut child = docker(&["build", "--quiet", "-t", tag, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run `docker build`: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("no stdin for `docker build`")?;
    // Written from a thread: a build that fails early must not block on a full pipe.
    let writer = thread::spawn(move || {
        use std::io::Write;
        let _ = stdin.write_all(dockerfile.as_bytes());
    });
    let out = child
        .wait_with_output()
        .map_err(|e| format!("`docker build` failed: {e}"))?;
    let _ = writer.join();
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "cannot build the Docker image:\n{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// A `--mount` value for a bind mount. Unlike `-v`, it takes a host path with a colon; the
/// source is quoted as CSV so a comma or a quote in the path stays part of it.
fn mount(host: &Path, container: &str, read_only: bool) -> String {
    let source = host.display().to_string();
    let source = if source.contains([',', '"']) {
        format!("\"source={}\"", source.replace('"', "\"\""))
    } else {
        format!("source={source}")
    };
    let suffix = if read_only { ",readonly" } else { "" };
    format!("type=bind,{source},target={container}{suffix}")
}

/// The `docker run` flag and value that bind `host` to `container`. `-v` is the default:
/// Docker Desktop checks a `--mount` source through a cache that can still miss a folder
/// deleted and created again (the build folder after a `--local` run), and then refuses it;
/// `-v` does not. `--mount` is kept for a host path with a colon, which `-v` cannot take.
fn bind(host: &Path, container: &str, read_only: bool) -> (&'static str, String) {
    // A relative source is a named volume for `-v` and an error for `--mount`: make it a path.
    let absolute = std::path::absolute(host).unwrap_or_else(|_| host.to_path_buf());
    let host = absolute.as_path();
    let source = host.display().to_string();
    if source.contains(':') {
        return ("--mount", mount(host, container, read_only));
    }
    let suffix = if read_only { ":ro" } else { "" };
    ("-v", format!("{source}:{container}{suffix}"))
}

/// `docker run` arguments followed by a command.
fn with_command(mut args: Vec<String>, command: Vec<String>) -> Vec<String> {
    args.extend(command);
    args
}

/// The `docker run` arguments of the compile container, up to the image: no network, memory
/// and process limits, a read-only root and a bounded scratch disk. `mounts` are the
/// read-only sources and the writable output.
fn compile_args(name: &str, user: &str, mounts: [(&str, &str); 2], tag: &str) -> Vec<String> {
    let [(src_flag, src), (out_flag, out)] = mounts;
    [
        "run",
        "--rm",
        "--name",
        name,
        "--network",
        "none",
        "--memory",
        COMPILE_MEMORY,
        // Same value as --memory: no swap, so the limit is real.
        "--memory-swap",
        COMPILE_MEMORY,
        "--cpus",
        "2",
        "--pids-limit",
        "512",
        // No file the compiler writes, in the output folder or elsewhere, outgrows this.
        "--ulimit",
        COMPILE_FILE_LIMIT,
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--read-only",
        "--tmpfs",
        COMPILE_TMPFS,
        "--env",
        "HOME=/tmp",
        "--user",
        user,
        src_flag,
        src,
        out_flag,
        out,
        "-w",
        "/work",
        tag,
    ]
    .map(String::from)
    .to_vec()
}

impl Backend for Docker {
    fn prepare(&self) -> Result<(), String> {
        self.prepare_for(language::default())
    }

    fn prepare_for(&self, language: &Language) -> Result<(), String> {
        let adapter = language.adapter()?;
        check_daemon()?;
        ensure_image(&image_tag_of(language, adapter), adapter.dockerfile)
    }

    fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String> {
        let (adapter, tag) = image_of(build)?;
        let command = (adapter.compile)(Path::new("/work/src"), Path::new("/work/out"), true);
        let (src_flag, src) = bind(&build.join("src"), "/work/src", true);
        let (out_flag, out) = bind(&build.join("out"), "/work/out", false);
        let name = container_name();
        let args = compile_args(
            &name,
            &user_ids()?,
            [(src_flag, src.as_str()), (out_flag, out.as_str())],
            &tag,
        );
        let mut cmd = Command::new("docker");
        cmd.args(with_command(args, command));
        let _watch = interrupt::watch_container(&name);
        let (child, _client) =
            spawn_piped(&mut cmd, false).map_err(|e| format!("cannot run `docker`: {e}"))?;
        let Some(result) = wait_bounded(child, timeout, |_| {
            // Killing the client alone would leave the container compiling.
            let _ = docker(&["kill", &name])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        })?
        else {
            return Ok(Compiled::Failed(compile_timeout_message(timeout)));
        };
        if result.status.success() {
            return Ok(Compiled::Ok);
        }
        let text = result.text;
        // 125 to 127 are Docker's own failures, not the compiler's.
        match result.status.code() {
            Some(125..=127) => Err(format!("docker failed to start the compiler:\n{text}")),
            _ => Ok(Compiled::Failed(text.replace("/work/src/", ""))),
        }
    }

    fn run(&self, build: &Path, limits: Limits, decided: Decided) -> Result<Run, String> {
        let (adapter, tag) = image_of(build)?;
        let name = container_name();
        #[cfg(test)]
        CONTAINERS.with(|names| names.borrow_mut().push(name.clone()));
        let marker = format!("whlah-oom:{name}");
        let ran_marker = format!("whlah-ran:{name}");
        let start_marker = format!("whlah-started:{name}");
        let command = watched(
            &[&marker, &ran_marker, &start_marker],
            (adapter.run)(Path::new("/work/out"), Path::new("/work/tests.json")),
        );
        let memory = format!("{}m", enforced_memory_mb(limits));
        let (out_flag, out) = bind(&build.join("out"), "/work/out", true);
        let (tests_flag, tests) = bind(&build.join("tests.json"), "/work/tests.json", true);
        let args = [
            "run",
            "--name",
            &name,
            "--network",
            "none",
            "--memory",
            &memory,
            // Same value as --memory: no swap, so the limit is real.
            "--memory-swap",
            &memory,
            "--cpus",
            "1",
            // No memory image of a crash: writing it can outlast the time of the test.
            "--ulimit",
            "core=1",
            "--pids-limit",
            "64",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--read-only",
            "--tmpfs",
            "/tmp",
            "--user",
            &user_ids()?,
            out_flag,
            &out,
            tests_flag,
            &tests,
            "-w",
            "/work",
            &tag,
        ]
        .map(String::from);
        let _watch = interrupt::watch_container(&name);
        let mut cmd = Command::new("docker");
        cmd.args(with_command(args.to_vec(), command));
        let (mut child, _client) =
            spawn_piped(&mut cmd, false).map_err(|e| format!("cannot run `docker`: {e}"))?;

        let stderr = child.stderr.take().ok_or("no stderr from docker")?;
        let stderr_reader = thread::spawn(move || read_stderr(stderr));
        let stdout = child.stdout.take().ok_or("no stdout from docker")?;
        let (sender, receiver) = mpsc::channel();
        let stdout_reader = thread::spawn(move || forward_lines(stdout, sender));

        let mut clock = Clock::new(limits, GRACE).launching(LAUNCH);
        let mut started = false;
        let mut lines = Vec::new();
        let mut stopped = None;
        // Why the answer could not be judged: a failure of ours, with its message.
        let mut failed = None;
        loop {
            // One more millisecond, so the deadline is past when the wait ends.
            match receiver.recv_timeout(clock.left() + Duration::from_millis(1)) {
                // Printed by the wrapper once the container runs, before the program.
                Ok(line) if !started && line == start_marker => {
                    started = true;
                    clock.launched();
                }
                Ok(line) if !clock.is_result(&line) => {}
                Ok(line) => {
                    let settles = decided(lines.len(), &line);
                    lines.push(line);
                    if settles {
                        stopped = Some(End::Stopped);
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => match clock.overdue() {
                    None => {}
                    Some(Overdue::Test) => {
                        stopped = Some(End::TimedOut);
                        break;
                    }
                    Some(Overdue::Launch(launch)) => {
                        failed = Some(launch_message(launch));
                        break;
                    }
                    Some(Overdue::Loading(loading)) => {
                        failed = Some(loading_message(loading));
                        break;
                    }
                },
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        if stopped.is_some() || failed.is_some() {
            let _ = docker(&["kill", &name])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|e| format!("`docker run` failed: {e}"))?;
        let _ = stdout_reader.join();
        let stderr = stderr_reader.join().unwrap_or_default();

        // The container is kept (no `--rm`) so Docker can say whether it was OOM-killed.
        let (stderr, marked) = take_marker(&stderr, &marker);
        let (stderr, ran) = take_marker(&stderr, &ran_marker);
        let oom_killed = marked || (status.code() == Some(137) && was_oom_killed(&name));
        let _ = docker(&["rm", "-f", &name])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        if let Some(message) = failed {
            return Err(message);
        }
        let end = if let Some(end) = stopped {
            end
        } else {
            match status.code() {
                Some(0) => End::Finished,
                // Docker's own failures (no image, no command) never reach the wrapper, which
                // marks every other end with these statuses: the answer chose them.
                Some(125..=127) if !ran => {
                    return Err(format!("docker failed to start the tests:\n{stderr}"))
                }
                code => killed_end(code, oom_killed, &stderr),
            }
        };
        Ok(Run { lines, end })
    }
}

/// Runs `command` under a shell that reports an OOM kill itself. Docker's `State.OOMKilled`
/// is set when the daemon handles the OOM event, which can come after the exit (cgroup v2) or
/// never, so it is no reliable signal. The cgroup's own `oom_kill` counter, read from inside
/// the container right after the program died of SIGKILL, is: a kill from outside leaves it
/// at zero. The wrapper keeps the program's exit status and, on an OOM kill, writes `marker`
/// (a per-run token, so no exit status or output of the answer can imitate it) on its own
/// line at the very end of stderr, where the cap on what is kept cannot cut it.
///
/// Exit statuses 125 to 127 are also Docker's for a container it could not start, so the
/// wrapper writes `ran_marker` the same way when the program itself ended with one of them,
/// and stops with 127 and no marker when the program is not there to run (a broken image).
///
/// Right before the program, it prints `start_marker` on its own line of stdout: the
/// container is running, so what follows is the start of the program, no longer Docker's.
fn watched([marker, ran_marker, start_marker]: &[&str; 3], command: Vec<String>) -> Vec<String> {
    const SCRIPT: &str = r#"m=$1; r=$2; s=$3; shift 3
command -v "$1" >/dev/null 2>&1 || { echo "cannot find $1" >&2; exit 127; }
printf '%s\n' "$s"
"$@"; c=$?
if [ "$c" -eq 137 ] && cat /sys/fs/cgroup/memory.events /sys/fs/cgroup/memory/memory.oom_control 2>/dev/null | grep -Eq '^oom_kill [1-9]'; then printf '\n%s\n' "$m" >&2; fi
if [ "$c" -ge 125 ] && [ "$c" -le 127 ]; then printf '\n%s\n' "$r" >&2; fi
exit "$c""#;
    let mut wrapped: Vec<String> = ["sh", "-c", SCRIPT, "sh", marker, ran_marker, start_marker]
        .map(String::from)
        .to_vec();
    wrapped.extend(command);
    wrapped
}

/// Takes the OOM `marker` line of [`watched`] out of `stderr`; says whether it was there.
fn take_marker(stderr: &str, marker: &str) -> (String, bool) {
    let Some(at) = stderr.rfind(marker) else {
        return (stderr.to_string(), false);
    };
    let start = stderr[..at]
        .strip_suffix('\n')
        .map_or(at, |head| head.len());
    let end = (at + marker.len() + 1).min(stderr.len());
    (format!("{}{}", &stderr[..start], &stderr[end..]), true)
}

/// Takes the last line out of `stderr` when it is only what the shell of [`watched`] says of a
/// program killed by the signal of `code`: the runner names that signal better, and in the
/// same words as with `--local`.
fn without_shell_words(code: Option<i32>, stderr: &str) -> String {
    let words = match code {
        Some(132) => "Illegal instruction",
        Some(133) => "Trace/breakpoint trap",
        Some(134) => "Aborted",
        Some(135) => "Bus error",
        Some(136) => "Floating point exception",
        Some(139) => "Segmentation fault",
        _ => return stderr.to_string(),
    };
    let text = stderr.trim_end();
    let text = text.strip_suffix(" (core dumped)").unwrap_or(text);
    match text.strip_suffix(words) {
        Some(head) if head.is_empty() || head.ends_with('\n') => head.to_string(),
        _ => stderr.to_string(),
    }
}

/// Whether Docker recorded that the kernel killed the stopped container for its memory: a
/// second opinion for when the wrapper itself was the process killed.
fn was_oom_killed(name: &str) -> bool {
    docker(&["inspect", "--format", "{{.State.OOMKilled}}", name])
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
}

/// How a program that exited with a non-zero `code` ended: exit 137 is a Memory Limit only
/// when the container was OOM-killed, since anything else can send SIGKILL too.
fn killed_end(code: Option<i32>, oom_killed: bool, stderr: &str) -> End {
    if code == Some(137) && oom_killed {
        End::OutOfMemory
    } else {
        End::Crashed {
            code,
            stderr: without_shell_words(code, stderr),
        }
    }
}

/// A container name that no other run shares.
fn container_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("whlah-{}-{nanos}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whlah_tags_are_whlah_images() {
        assert!(is_whlah_image(&image_tag()));
        assert!(is_whlah_image("whlah-python:0123456789ab"));
        for other in [
            "whlah-python:latest",
            "whlah-python:0123456789AB",
            "whlah-python:0123456789a",
            "whlah-python:0123456789abcdef0",
            "whlah-ruby:0123456789ab",
            "whlah-:0123456789ab",
            "python:0123456789ab",
            "me/whlah-python:0123456789ab",
            "whlah-python",
            "<none>:<none>",
        ] {
            assert!(!is_whlah_image(other), "{other} taken for ours");
        }
    }

    #[test]
    fn the_image_tag_follows_the_dockerfile() {
        let tag = image_tag();
        assert!(tag.starts_with("whlah-odin:"));
        assert_eq!(tag, image_tag());
    }

    #[test]
    fn the_dockerfile_pins_odin_and_checks_it() {
        assert!(DOCKERFILE.contains("ODIN_VERSION"));
        assert!(DOCKERFILE.contains("sha256sum --check"));
    }

    #[test]
    fn the_compile_step_has_a_disk_limit() {
        let args = compile_args(
            "n",
            "1:1",
            [("-v", "/s:/work/src:ro"), ("-v", "/o:/work/out")],
            "img",
        );
        let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[at("--ulimit") + 1], "fsize=536870912");
        assert!(args[at("--tmpfs") + 1].contains("size=512m"));
        assert_eq!(args.last().unwrap(), "img");
    }

    #[test]
    fn a_relative_host_path_is_bound_as_an_absolute_one() {
        let (flag, value) = bind(Path::new("relative/home"), "/x", false);
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(flag, "-v");
        assert_eq!(value, format!("{}/relative/home:/x", cwd.display()));
    }

    #[test]
    fn binds_use_v_unless_the_path_has_a_colon() {
        assert_eq!(
            bind(Path::new("/a/b"), "/x", true),
            ("-v", "/a/b:/x:ro".to_string())
        );
        assert_eq!(
            bind(Path::new("/a,b"), "/x", false),
            ("-v", "/a,b:/x".to_string())
        );
        assert_eq!(
            bind(Path::new("/a:b"), "/x", true),
            (
                "--mount",
                "type=bind,source=/a:b,target=/x,readonly".to_string()
            )
        );
    }

    #[test]
    fn mounts_are_read_only_on_request() {
        let p = Path::new("/a/b");
        assert_eq!(
            mount(p, "/x", true),
            "type=bind,source=/a/b,target=/x,readonly"
        );
        assert_eq!(mount(p, "/x", false), "type=bind,source=/a/b,target=/x");
    }

    #[test]
    fn a_path_with_a_colon_or_a_comma_stays_one_source() {
        assert_eq!(
            mount(Path::new("/a:b/c"), "/x", false),
            "type=bind,source=/a:b/c,target=/x"
        );
        assert_eq!(
            mount(Path::new("/a,\"b/c"), "/x", true),
            "type=bind,\"source=/a,\"\"b/c\",target=/x,readonly"
        );
    }

    #[test]
    fn only_an_oom_kill_is_a_memory_limit() {
        assert_eq!(killed_end(Some(137), true, ""), End::OutOfMemory);
        assert_eq!(
            killed_end(Some(137), false, "x"),
            End::Crashed {
                code: Some(137),
                stderr: "x".into()
            }
        );
    }

    #[test]
    fn the_oom_marker_is_taken_out_of_stderr() {
        assert_eq!(take_marker("a\nM\n", "M"), ("a".to_string(), true));
        assert_eq!(take_marker("M\n", "M"), (String::new(), true));
        assert_eq!(take_marker("a\nb", "M"), ("a\nb".to_string(), false));
    }

    /// Runs the wrapper of [`watched`] on this machine: its status and stderr.
    fn wrapped(command: &[&str]) -> (Option<i32>, String) {
        let (status, _, stderr) = wrapped_output(command);
        (status, stderr)
    }

    /// Runs the wrapper of [`watched`] on this machine: its status, stdout and stderr.
    fn wrapped_output(command: &[&str]) -> (Option<i32>, String, String) {
        let command = command.iter().map(|part| part.to_string()).collect();
        let args = watched(&["oom-marker", "ran-marker", "start-marker"], command);
        let out = Command::new(&args[0]).args(&args[1..]).output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn the_start_of_the_program_is_marked_before_its_output() {
        let (status, stdout, _) = wrapped_output(&["echo", "result"]);
        assert_eq!(
            (status, stdout.as_str()),
            (Some(0), "start-marker\nresult\n")
        );
        let (status, stdout, _) = wrapped_output(&["no-such-program-of-whlah"]);
        assert_eq!((status, stdout.as_str()), (Some(127), ""));
    }

    #[test]
    fn an_answer_choosing_a_status_of_docker_is_told_apart_from_docker() {
        for code in ["125", "126", "127"] {
            let (status, stderr) = wrapped(&["sh", "-c", &format!("exit {code}")]);
            assert_eq!(status, code.parse().ok());
            assert!(stderr.contains("ran-marker"), "{code}: {stderr}");
        }
        let (status, stderr) = wrapped(&["sh", "-c", "exit 3"]);
        assert_eq!((status, stderr.as_str()), (Some(3), ""));
    }

    #[test]
    fn a_killed_program_keeps_its_own_words_but_not_the_shells() {
        let kept = |code, text| without_shell_words(Some(code), text);
        assert_eq!(kept(139, "Segmentation fault\n"), "");
        assert_eq!(
            kept(139, "mine\nSegmentation fault (core dumped)\n"),
            "mine\n"
        );
        assert_eq!(kept(136, "Floating point exception\n"), "");
        assert_eq!(kept(1, "Segmentation fault\n"), "Segmentation fault\n");
        assert_eq!(kept(134, "my Aborted\n"), "my Aborted\n");
    }

    #[test]
    fn a_program_missing_from_the_image_is_a_failure_of_ours_not_an_answer() {
        let (status, stderr) = wrapped(&["whlah-no-such-program"]);
        assert_eq!(status, Some(127));
        assert!(
            stderr.contains("cannot find whlah-no-such-program"),
            "{stderr}"
        );
        assert!(!stderr.contains("ran-marker"));
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn a_container_killed_from_outside_is_not_oom_killed() {
        let name = container_name();
        let started = docker(&["run", "-d", "--name", &name, "busybox", "sleep", "60"])
            .output()
            .unwrap();
        assert!(started.status.success(), "cannot start the container");
        let _ = docker(&["kill", &name]).output();
        let _ = docker(&["wait", &name]).output();
        let oom = was_oom_killed(&name);
        let _ = docker(&["rm", "-f", &name]).output();
        assert!(!oom);
    }
}
