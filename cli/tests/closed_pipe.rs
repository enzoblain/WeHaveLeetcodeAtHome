//! Every command that writes to standard output survives a reader that has gone away
//! (`whlah stats | head -0`): it keeps its normal exit code and never panics.

use std::fs;
use std::io::pipe;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const EXAMPLE: &str = "0001-two-sum";

/// A home with a one-problem catalogue and a few recorded runs.
fn home(tag: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("whlah-pipe-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/examples");
    let target = home.join("data/problems").join(EXAMPLE);
    fs::create_dir_all(&target).unwrap();
    for file in ["problem.json", "tests.json"] {
        fs::copy(examples.join(EXAMPLE).join(file), target.join(file)).unwrap();
    }
    fs::write(target.join("README.md"), "# Two Sum\n").unwrap();
    fs::write(
        home.join("data/index.json"),
        format!(
            r#"{{"formatVersion":1,"problems":[{{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"folder":"{EXAMPLE}"}}]}}"#
        ),
    )
    .unwrap();
    let runs = home.join("history/1");
    fs::create_dir_all(&runs).unwrap();
    fs::write(
        runs.join("runs.jsonl"),
        "{\"at\":1797768000,\"verdict\":\"accepted\",\"limitMs\":1000,\"limitMb\":256,\"maxMs\":2.0}\n",
    )
    .unwrap();
    fs::write(home.join(".whlah-home"), "whlah home\n").unwrap();
    home
}

/// Runs `whlah args` in `cwd` with a standard output nobody reads; returns (exit code, stderr).
fn run_into_closed_pipe(home: &Path, cwd: &Path, args: &[&str]) -> (Option<i32>, String) {
    let (reader, writer) = pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_whlah"))
        .args(args)
        .env("WHLAH_HOME", home)
        // Images belong to the machine, not to the home: `clean` must not reach real ones.
        .env("DOCKER_HOST", "unix:///nonexistent/whlah-test.sock")
        .current_dir(cwd)
        .stdout(Stdio::from(writer))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn expect_quiet_success(tag: &str, args: &[&str]) {
    let home = home(tag);
    let cwd = home.join("work");
    fs::create_dir_all(&cwd).unwrap();
    let (code, stderr) = run_into_closed_pipe(&home, &cwd, args);
    let _ = fs::remove_dir_all(&home);
    assert_eq!(code, Some(0), "{args:?}: {stderr}");
    assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
}

#[test]
fn stats_and_history_into_a_closed_pipe() {
    expect_quiet_success("stats", &["stats"]);
    expect_quiet_success("stats-json", &["stats", "--json"]);
    expect_quiet_success("history", &["history", "1"]);
    expect_quiet_success("history-json", &["history", "1", "--json"]);
}

#[test]
fn open_save_and_close_into_a_closed_pipe() {
    // `open` writes the answer file and prints; `save` and `close` need that file.
    let home = home("answer");
    let cwd = home.join("work");
    fs::create_dir_all(&cwd).unwrap();
    for args in [["open", "1"], ["save", "1"], ["close", "1"]] {
        let (code, stderr) = run_into_closed_pipe(&home, &cwd, &args);
        assert_eq!(code, Some(0), "{args:?}: {stderr}");
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn list_show_and_completions_into_a_closed_pipe() {
    expect_quiet_success("list", &["list"]);
    expect_quiet_success("show", &["show", "1"]);
    expect_quiet_success("show-json", &["show", "1", "--json"]);
    expect_quiet_success("completions", &["completions", "bash"]);
}

#[test]
fn clean_and_reset_into_a_closed_pipe() {
    expect_quiet_success("clean", &["clean"]);
    expect_quiet_success("reset", &["reset", "-y"]);
}
