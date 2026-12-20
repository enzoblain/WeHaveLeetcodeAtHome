//! The local backend of `whlah test --local`: the same build folder and tests as Docker,
//! with the compiler and the program run directly on this machine.
//!
//! Nothing isolates the answer here, and the limits are approximate: the time limit is
//! checked on the wall clock and the memory limit by sampling the resident size of the
//! process, so a program can overshoot briefly before it is stopped.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::problem::Limits;
use crate::runner::{Backend, Compiled, End, Run};

/// Extra time given to a test beyond its limit, for the scheduler and the harness output.
const GRACE: Duration = Duration::from_millis(500);

/// Extra time for the first line only: the program has to start and load the tests.
const START_GRACE: Duration = Duration::from_secs(2);

/// How often the resident memory of the program is sampled.
const SAMPLE: Duration = Duration::from_millis(5);

/// Longest stderr kept, in bytes.
const STDERR_CAP: u64 = 64 * 1024;

/// Compiles and runs answers with the `odin` compiler found on the PATH.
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

impl Backend for Local {
    fn prepare(&self) -> Result<(), String> {
        let found = Command::new("odin")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if found {
            Ok(())
        } else {
            Err("cannot run `odin`: install the Odin compiler or drop --local".into())
        }
    }

    fn compile(&self, build: &Path) -> Result<Compiled, String> {
        let src = build.join("src");
        let out = Command::new("odin")
            .arg("build")
            .arg(&src)
            .arg(format!("-out:{}", build.join("out/harness").display()))
            .output()
            .map_err(|e| format!("cannot run `odin`: {e}"))?;
        if out.status.success() {
            return Ok(Compiled::Ok);
        }
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // Same shape as the Docker messages: paths relative to the sources.
        Ok(Compiled::Failed(
            text.replace(&format!("{}/", src.display()), ""),
        ))
    }

    fn run(&self, build: &Path, limits: Limits) -> Result<Run, String> {
        let mut child = Command::new(build.join("out/harness"))
            .arg(build.join("tests.json"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run the program: {e}"))?;
        let pid = child.id();
        let stderr = child.stderr.take().ok_or("no stderr from the program")?;
        let stderr_reader = thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.take(STDERR_CAP).read_to_string(&mut text);
            text
        });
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
        let status = child
            .wait()
            .map_err(|e| format!("the program failed: {e}"))?;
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
    fn a_missing_process_has_no_resident_memory() {
        assert_eq!(resident_mb(u32::MAX - 1), None);
    }
}
