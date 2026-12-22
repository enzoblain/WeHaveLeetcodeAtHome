//! Ctrl-C and termination: on SIGINT, SIGTERM or SIGHUP the CLI stops what it started for
//! an answer, so no program and no container outlives it, and exits with `128 + signal`
//! before anything is recorded.
//!
//! What a run starts is registered while it lives: the process group of a `--local` compile
//! or run, the name of the container of a Docker compile or run. A terminal sends Ctrl-C to
//! the foreground group only, which holds the Docker client but neither the answer's own
//! group nor the container, so they have to be stopped here.

use std::ffi::c_void;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn pipe(fds: *mut i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
}

const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
const SIGKILL: i32 = 9;

/// Something a run started and that must not outlive the CLI.
#[derive(Clone, PartialEq, Debug)]
enum Target {
    /// A process group, by its id.
    Group(i32),
    /// A Docker container, by its name.
    Container(String),
}

/// What is running now, and whether the CLI is already on its way out.
struct State {
    targets: Vec<Target>,
    stopping: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    targets: Vec::new(),
    stopping: false,
});

/// Write end of the pipe the signal handler talks through.
static PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stops one target; a group that is gone or a container that does not exist is no error.
fn stop(target: &Target) {
    match target {
        // SAFETY: plain system call; a negative pid signals the whole group.
        Target::Group(group) => unsafe {
            kill(-group, SIGKILL);
        },
        Target::Container(name) => {
            let _ = Command::new("docker")
                .args(["rm", "-f", name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Keeps a target registered; dropping it unregisters it.
pub struct Guard(Target);

impl Drop for Guard {
    fn drop(&mut self) {
        let mut state = state();
        if let Some(at) = state.targets.iter().position(|t| *t == self.0) {
            state.targets.remove(at);
        }
    }
}

fn register(target: Target) -> Guard {
    let mut state = state();
    if state.stopping {
        // The exit has begun and may already have gone through the list.
        stop(&target);
    }
    state.targets.push(target.clone());
    Guard(target)
}

/// Registers the process group `group` of a `--local` compile or run.
pub fn watch_group(group: i32) -> Guard {
    register(Target::Group(group))
}

/// Registers a Docker container by name, before it is started so no signal can slip in
/// between.
pub fn watch_container(name: &str) -> Guard {
    register(Target::Container(name.to_string()))
}

/// Returns while no signal is being handled; otherwise never returns, for the exit is under
/// way. Called once a run ends, before its verdict is recorded or printed: the signal thread
/// sets the flag before it kills anything, so an ending its kill caused always lands here.
pub fn checkpoint() {
    while state().stopping {
        thread::park();
    }
}

extern "C" fn on_signal(sig: i32) {
    let byte = sig as u8;
    // SAFETY: `write` is async-signal-safe and the byte lives on this stack frame.
    unsafe {
        write(
            PIPE_WRITE.load(Ordering::Relaxed),
            (&raw const byte).cast(),
            1,
        )
    };
}

/// Starts handling SIGINT, SIGTERM and SIGHUP. A handler can do almost nothing safely, so it
/// only writes the signal number to a pipe, and a thread does the stopping and the exit.
pub fn install() {
    let mut fds = [0i32; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe` writes.
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    PIPE_WRITE.store(fds[1], Ordering::Relaxed);
    let reader = fds[0];
    thread::spawn(move || {
        let mut byte = 0u8;
        loop {
            // SAFETY: `byte` is valid for one byte of writes.
            let n = unsafe { read(reader, (&raw mut byte).cast(), 1) };
            if n == 1 {
                break;
            }
            if n == 0 {
                return;
            }
        }
        let targets = {
            let mut state = state();
            state.stopping = true;
            state.targets.clone()
        };
        for target in &targets {
            stop(target);
        }
        std::process::exit(128 + i32::from(byte));
    });
    for sig in [SIGINT, SIGTERM, SIGHUP] {
        // SAFETY: `on_signal` only calls async-signal-safe functions.
        unsafe { signal(sig, on_signal) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guard_unregisters_its_target_when_dropped() {
        let group = watch_group(999_999_001);
        let container = watch_container("whlah-test-guard");
        assert!(state().targets.contains(&Target::Group(999_999_001)));
        drop(group);
        drop(container);
        let state = state();
        assert!(!state.targets.contains(&Target::Group(999_999_001)));
        assert!(!state
            .targets
            .contains(&Target::Container("whlah-test-guard".into())));
    }
}
