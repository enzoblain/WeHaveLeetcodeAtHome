//! With `--local`, the time the program takes to start is never the answer's.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

const FOLDER: &str = "0509-fibonacci-number";

/// A correct 509 answer is Accepted although `python3` takes 5 s to start running it, far
/// more than the time limit of a test.
#[test]
fn a_python3_that_starts_slowly_is_not_a_time_limit() {
    let base = std::env::temp_dir().join(format!("whlah-slow-start-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (home, work, bin) = (base.join("home"), base.join("work"), base.join("bin"));
    let problem_dir = home.join("data/problems").join(FOLDER);
    for dir in [&problem_dir, &work, &bin] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(home.join(".whlah-home"), "whlah home\n").unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/examples/0001-two-sum");
    let mut problem: Value =
        serde_json::from_str(&fs::read_to_string(example.join("problem.json")).unwrap()).unwrap();
    problem["id"] = json!(509);
    problem["slug"] = json!("fibonacci-number");
    problem["title"] = json!("Fibonacci Number");
    problem["signature"] = json!({
        "kind": "function",
        "name": "fib",
        "params": [{ "name": "n", "type": "int" }],
        "returns": "int"
    });
    problem["comparison"] = json!({ "mode": "exact" });
    fs::write(problem_dir.join("problem.json"), problem.to_string()).unwrap();
    let tests = json!({"formatVersion": 1, "tests": [
        {"input": {"n": 2}, "output": 1, "official": true},
        {"input": {"n": 10}, "output": 55},
    ]});
    fs::write(problem_dir.join("tests.json"), tests.to_string()).unwrap();
    let index = json!({"formatVersion": 1, "problems": [{
        "id": 509, "slug": "fibonacci-number", "title": "Fibonacci Number", "difficulty": "easy",
        "tags": [], "categories": [], "folder": FOLDER,
    }]});
    fs::write(home.join("data/index.json"), index.to_string()).unwrap();
    fs::write(
        work.join(format!("{FOLDER}.py")),
        "class Solution:\n    def fib(self, n: int) -> int:\n        a, b = 0, 1\n        \
         for _ in range(n):\n            a, b = b, a + b\n        return a\n",
    )
    .unwrap();

    // Only the run has the tests file as an argument: the check and the compile stay fast.
    let real = Command::new("sh")
        .args(["-c", "command -v python3"])
        .output()
        .unwrap();
    let real = String::from_utf8(real.stdout).unwrap();
    let wrapper = bin.join("python3");
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\ncase \"$*\" in *tests.json*) sleep 5 ;; esac\nexec '{}' \"$@\"\n",
            real.trim()
        ),
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();

    let path = std::env::var("PATH").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_whlah"))
        .args(["test", "509", "--py", "--local"])
        .env("WHLAH_HOME", &home)
        .env("PATH", format!("{}:{path}", bin.display()))
        .current_dir(&work)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with("Accepted: 2/2"),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_dir_all(&base);
}
