//! The Docker backend of `whlah test`: compiling and running the harness in containers.
//!
//! Both containers run with no network, all capabilities dropped and a read-only root
//! file system. The compiler gets the sources read-only and one writable output folder;
//! the tests get the program and `tests.json` read-only, with memory, CPU and process
//! limits, so a hungry or looping answer only ever harms its own container.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::problem::Limits;
use crate::runner::{
    compile_timeout_message, read_stderr, spawn_piped, wait_bounded, Backend, Compiled, End, Run,
};

/// The Dockerfile of the image, built without a build context.
const DOCKERFILE: &str = include_str!("../../adapters/odin/Dockerfile");

/// Memory the Odin compiler may use, in the compile container.
const COMPILE_MEMORY: &str = "2g";

/// Extra time given to a test beyond its limit before the container is killed, for the
/// scheduler and for the harness to print the line.
const GRACE: Duration = Duration::from_millis(1000);

/// Extra time for the first line only: the container has to start and load the program.
const START_GRACE: Duration = Duration::from_secs(15);

/// Compiles and runs answers in Docker containers made from the project's Odin image.
pub struct Docker;

/// Tag of the image: it changes with the Dockerfile, so an edited one is rebuilt.
fn image_tag() -> String {
    // FNV-1a: small, stable across runs and platforms, and enough to tell two files apart.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in DOCKERFILE.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("whlah-odin:{hash:012x}")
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
fn ensure_image(tag: &str) -> Result<(), String> {
    let present = docker(&["image", "inspect", tag])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run `docker`: {e}"))?
        .success();
    if present {
        return Ok(());
    }
    eprintln!("whlah: building the Docker image {tag} (first run only)...");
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
        let _ = stdin.write_all(DOCKERFILE.as_bytes());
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

fn mount(host: &Path, container: &str, read_only: bool) -> String {
    let suffix = if read_only { ":ro" } else { "" };
    format!("{}:{container}{suffix}", host.display())
}

/// The Odin target of the container, which has the architecture of the host. Odin's own
/// detection picks x86-64 in the arm64 image and fails at link time, so it is given explicitly.
fn container_target() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "-target:linux_arm64"
    } else {
        "-target:linux_amd64"
    }
}

impl Backend for Docker {
    fn prepare(&self) -> Result<(), String> {
        check_daemon()?;
        ensure_image(&image_tag())
    }

    fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String> {
        let src = mount(&build.join("src"), "/work/src", true);
        let out = mount(&build.join("out"), "/work/out", false);
        let name = container_name();
        let mut cmd = docker(&[
            "run",
            "--rm",
            "--name",
            &name,
            "--network",
            "none",
            "--memory",
            COMPILE_MEMORY,
            "--cpus",
            "2",
            "--pids-limit",
            "512",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--read-only",
            "--tmpfs",
            "/tmp:exec",
            "--env",
            "HOME=/tmp",
            "--user",
            &user_ids()?,
            "-v",
            &src,
            "-v",
            &out,
            "-w",
            "/work",
            &image_tag(),
            "odin",
            "build",
            "/work/src",
            "-out:/work/out/harness",
            container_target(),
        ]);
        let child = spawn_piped(&mut cmd).map_err(|e| format!("cannot run `docker`: {e}"))?;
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

    fn run(&self, build: &Path, limits: Limits) -> Result<Run, String> {
        let name = container_name();
        let memory = format!("{}m", limits.memory_mb);
        let out = mount(&build.join("out"), "/work/out", true);
        let tests = mount(&build.join("tests.json"), "/work/tests.json", true);
        let mut child = docker(&[
            "run",
            "--rm",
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
            "-v",
            &out,
            "-v",
            &tests,
            "-w",
            "/work",
            &image_tag(),
            "/work/out/harness",
            "/work/tests.json",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run `docker`: {e}"))?;

        let stderr = child.stderr.take().ok_or("no stderr from docker")?;
        let stderr_reader = thread::spawn(move || read_stderr(stderr));
        let stdout = child.stdout.take().ok_or("no stdout from docker")?;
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
        let mut timed_out = false;
        loop {
            let wait = if lines.is_empty() {
                per_test + START_GRACE
            } else {
                per_test
            };
            match receiver.recv_timeout(wait) {
                Ok(line) => lines.push(line),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    timed_out = true;
                    let _ = docker(&["kill", &name])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    let _ = child.kill();
                    break;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let status = child
            .wait()
            .map_err(|e| format!("`docker run` failed: {e}"))?;
        let _ = stdout_reader.join();
        let stderr = stderr_reader.join().unwrap_or_default();

        let end = if timed_out {
            End::TimedOut
        } else {
            match status.code() {
                Some(0) => End::Finished,
                // Killed with SIGKILL while we did not ask for it: the memory limit.
                Some(137) => End::OutOfMemory,
                Some(125..=127) => {
                    return Err(format!("docker failed to start the tests:\n{stderr}"))
                }
                code => End::Crashed { code, stderr },
            }
        };
        Ok(Run { lines, end })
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
    fn mounts_are_read_only_on_request() {
        let p = Path::new("/a/b");
        assert_eq!(mount(p, "/x", true), "/a/b:/x:ro");
        assert_eq!(mount(p, "/x", false), "/a/b:/x");
    }
}
