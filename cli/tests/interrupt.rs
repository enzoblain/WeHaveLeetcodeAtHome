//! A signal during `whlah test` stops the answer, removes its container and ends the CLI
//! with `128 + signal`, without recording the attempt.

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const EXAMPLE: &str = "0001-two-sum";

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// A home with the Two Sum catalogue and a folder holding an endless Python answer.
fn setup(tag: &str) -> (PathBuf, PathBuf) {
    let home = std::env::temp_dir().join(format!("whlah-int-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let target = home.join("data/problems").join(EXAMPLE);
    fs::create_dir_all(&target).unwrap();
    for file in ["problem.json", "tests.json"] {
        fs::copy(
            root.join("schema/examples").join(EXAMPLE).join(file),
            target.join(file),
        )
        .unwrap();
    }
    fs::write(
        home.join("data/index.json"),
        format!(
            r#"{{"formatVersion":1,"problems":[{{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"folder":"{EXAMPLE}"}}]}}"#
        ),
    )
    .unwrap();
    fs::write(home.join(".whlah-home"), "whlah home\n").unwrap();
    let work = home.join("work");
    fs::create_dir_all(&work).unwrap();
    fs::copy(
        root.join("adapters/python/variants/slow.py"),
        work.join("0001-two-sum.py"),
    )
    .unwrap();
    (home, work)
}

fn start(home: &Path, work: &Path, local: bool) -> Child {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_whlah"));
    cmd.args(["test", "1", "--py"]);
    if local {
        cmd.arg("--local");
    }
    cmd.env("WHLAH_HOME", home)
        .current_dir(work)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn output_of(command: &str, args: &[&str]) -> String {
    let out = Command::new(command).args(args).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Waits up to `seconds` for `check` to hold.
fn wait_for(seconds: u64, check: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    check()
}

fn interrupt(mut child: Child, sig: i32) -> Option<i32> {
    // SAFETY: plain system call on a child of this test.
    unsafe { kill(child.id() as i32, sig) };
    let status = child.wait().unwrap();
    status.code().or_else(|| status.signal().map(|s| 128 + s))
}

fn assert_not_recorded(home: &Path) {
    assert!(
        !home.join("history").exists(),
        "the interrupted attempt was recorded"
    );
}

#[test]
fn sigint_stops_a_local_run_and_leaves_no_process() {
    let (home, work) = setup("local-int");
    let mark = home.display().to_string();
    let pgrep = || {
        output_of("pgrep", &["-f", &format!("{mark}.*tests.json")])
            .split_whitespace()
            .count()
    };
    // Whatever is left of this test's run, compile included.
    let leftover = || {
        output_of("pgrep", &["-f", &mark])
            .split_whitespace()
            .count()
    };
    let child = start(&home, &work, true);
    // Only the run command has the tests file as an argument; the compile has `--compile`.
    assert!(wait_for(20, || pgrep() > 0), "the answer never started");
    assert_eq!(interrupt(child, 2), Some(130));
    assert!(wait_for(5, || leftover() == 0), "a process was left behind");
    assert_not_recorded(&home);
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn sigterm_ends_a_local_run_with_143() {
    let (home, work) = setup("local-term");
    let mark = home.display().to_string();
    let count = |pattern: &str| {
        output_of("pgrep", &["-f", pattern])
            .split_whitespace()
            .count()
    };
    let child = start(&home, &work, true);
    assert!(
        wait_for(20, || count(&format!("{mark}.*tests.json")) > 0),
        "the answer never started"
    );
    assert_eq!(interrupt(child, 15), Some(143));
    assert!(
        wait_for(5, || count(&mark) == 0),
        "a process was left behind"
    );
    assert_not_recorded(&home);
    let _ = fs::remove_dir_all(&home);
}

#[test]
#[ignore = "needs Docker running"]
fn sigint_removes_the_container_of_a_docker_run() {
    let (home, work) = setup("docker-int");
    let child = start(&home, &work, false);
    let filter = format!("name=whlah-{}-", child.id());
    let containers = || output_of("docker", &["ps", "-aq", "--filter", &filter]);
    // The compile container has `--compile` in its command, the run one the tests file.
    let running = || {
        containers()
            .split_whitespace()
            .any(|id| output_of("docker", &["top", id]).contains("tests.json"))
    };
    assert!(wait_for(180, running), "the answer never started");
    assert_eq!(interrupt(child, 2), Some(130));
    assert!(
        wait_for(15, || containers().trim().is_empty()),
        "a container was left behind"
    );
    assert_not_recorded(&home);
    let _ = fs::remove_dir_all(&home);
}

#[test]
#[ignore = "needs Docker running"]
fn a_signal_during_the_compile_or_the_start_of_a_docker_run_leaves_no_container() {
    // Different delays land before, during and after the creation of the container.
    for (i, delay) in [30u64, 100, 200, 400].into_iter().enumerate() {
        let (home, work) = setup(&format!("docker-early-{i}"));
        let child = start(&home, &work, false);
        let filter = format!("name=whlah-{}-", child.id());
        thread::sleep(Duration::from_millis(delay));
        let code = interrupt(child, 15);
        assert!(matches!(code, Some(143) | Some(2)), "{code:?}");
        thread::sleep(Duration::from_secs(3));
        let left = output_of("docker", &["ps", "-aq", "--filter", &filter]);
        assert!(left.trim().is_empty(), "delay {delay} ms left {left}");
        assert_not_recorded(&home);
        let _ = fs::remove_dir_all(&home);
    }
}
