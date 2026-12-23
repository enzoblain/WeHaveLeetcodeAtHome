//! `whlah test <n>`: assembling the build folder, running the answer and judging it.
//!
//! The build folder `<home>/build/<n>-<pid>-<count>/` is made anew for every run and never touches the
//! user's folder, which keeps only the answer file:
//!
//! ```text
//! src/<answer>.odin  copy of the answer       src/runtime.odin, src/main.odin  harness
//! out/harness        compiled program         tests.json                       the tests
//! language           id of the language the folder was assembled for (`odin`)
//! ```
//!
//! The file names above are Odin's; each [`Language`] gives its own harness files and
//! compile and run commands.
//!
//! How the program is compiled and run is a [`Backend`] (Docker, or the local compiler with `--local`).

use std::fs;
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::checkers;
use crate::compare;
use crate::docker::Docker;
use crate::home;
use crate::index;
use crate::interrupt;
use crate::language::{self, Language};
use crate::local::Local;
use crate::output;
use crate::problem::{self, Comparison, Limits, Problem};
use crate::saves;

/// Limits of a problem whose `problem.json` has none (data built before limits existed).
const DEFAULT_LIMITS: Limits = Limits {
    time_ms: 1000,
    memory_mb: 256,
};

/// How long the compiler may run before it is killed and the answer gets Compile Error.
const COMPILE_TIMEOUT: Duration = Duration::from_secs(60);

/// Longest value shown in a verdict, in characters.
const SHOWN: usize = 300;

/// Longest value kept whole in the JSON of a verdict, in characters.
const JSON_SHOWN: usize = 2000;

/// Compressed large tests of a problem folder, in the `tests.json` format.
const LARGE_FILE: &str = "large.json.gz";

/// Longest stderr kept from the program, in bytes: enough for a crash message, bounded
/// for an answer that prints without end.
const STDERR_CAP: usize = 64 * 1024;

/// Result of compiling the answer.
#[derive(Debug, PartialEq)]
pub enum Compiled {
    Ok,
    /// The compiler's messages.
    Failed(String),
}

/// How the program ended.
#[derive(Debug, PartialEq)]
pub enum End {
    /// Exited with status 0.
    Finished,
    /// Killed because a test took longer than its limit.
    TimedOut,
    /// Killed for using more memory than its limit.
    OutOfMemory,
    /// Crashed or exited with an error; `code` is `None` when killed by a signal.
    Crashed { code: Option<i32>, stderr: String },
    /// Killed by us after a result that already decides the verdict (a wrong or slow test).
    Stopped,
}

/// What the program printed (one JSON line per finished test) and how it ended.
#[derive(Debug, PartialEq)]
pub struct Run {
    pub lines: Vec<String>,
    pub end: End,
}

/// Compiles and runs the assembled build folder under the limits.
pub trait Backend {
    /// Checks that the backend can work for the default language (Docker running, image built).
    fn prepare(&self) -> Result<(), String>;
    /// Checks that the backend can work for `language`.
    fn prepare_for(&self, language: &Language) -> Result<(), String> {
        let _ = language;
        self.prepare()
    }
    /// Builds `<build>/src` into `<build>/out/harness`; a compiler still running after
    /// `timeout` is killed with everything it started, and that is a [`Compiled::Failed`].
    fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String>;
    /// Runs `<build>/out/harness <build>/tests.json`, stopping it when a test exceeds
    /// `limits` or as soon as `decided` says a result settles the verdict (it gets the
    /// index and the text of each result line). Errors only when the backend itself fails.
    fn run(&self, build: &Path, limits: Limits, decided: Decided) -> Result<Run, String>;
}

/// Says whether the result line of a test (its index, its text) already decides the verdict,
/// so the program can be stopped without running the tests after it.
pub type Decided<'a> = &'a dyn Fn(usize, &str) -> bool;

/// The line a harness prints when the inputs of a test are ready, right before it calls the
/// answer: the time of the test counts from there. It goes where the results go, which what
/// an answer prints never reaches.
pub const LOADED_MARKER: &str = "whlah-loaded";

/// Longest wait for that line: the start of the program (an interpreter, a runtime) and the
/// reading of one test. It is generous, since none of it is the answer's time.
const LOADING: Duration = Duration::from_secs(60);

/// Memory given to the program beyond the problem's limit, for what is not the answer's: the
/// language's runtime, the test being read and its inputs. The largest tests of the catalogue
/// take up to 138 MB of it (Haskell) with an answer that does nothing. A test is judged on the
/// memory the harness measured for the answer alone; this only moves the point where it is
/// killed.
const HARNESS_MEMORY_MB: u64 = 160;

/// The memory, in megabytes, above which a program running under `limits` is killed.
pub fn enforced_memory_mb(limits: Limits) -> u64 {
    limits.memory_mb + HARNESS_MEMORY_MB
}

/// Why a [`Clock`] says the program must be stopped.
#[derive(Debug, PartialEq)]
pub enum Overdue {
    /// The machine did not start the program in time: a failure of ours, never a Time Limit.
    Launch(Duration),
    /// The program did not get a test ready in time: not a Time Limit either.
    Loading(Duration),
    /// A test took longer than its limit and the grace after it.
    Test,
}

/// What the program is doing, for its [`Clock`].
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// The machine starts it, for at most this long.
    Launch(Duration),
    /// It starts, or reads the next test.
    Loading,
    /// The answer runs.
    Test,
}

/// The deadlines of a running program. The time of a test counts from the line that says its
/// inputs are ready ([`LOADED_MARKER`]) to its result; what comes before, the start of the
/// program or the reading of a test, has a bound of its own ([`LOADING`]). A backend that
/// launches the program itself (a container) counts that launch apart. So a slow machine or a
/// big test is never a Time Limit, and an endless answer is still stopped soon after its limit.
pub struct Clock {
    per_test: Duration,
    phase: Phase,
    since: Instant,
}

impl Clock {
    /// A clock for a program already started, giving each test `limits` plus `grace`.
    pub fn new(limits: Limits, grace: Duration) -> Self {
        Clock {
            per_test: Duration::from_millis(limits.time_ms) + grace,
            phase: Phase::Loading,
            since: Instant::now(),
        }
    }

    /// The same clock waiting up to `launch` for the program to start.
    pub fn launching(mut self, launch: Duration) -> Self {
        self.enter(Phase::Launch(launch));
        self
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = Instant::now();
    }

    /// The program has started: it is loading from now.
    pub fn launched(&mut self) {
        self.enter(Phase::Loading);
    }

    /// The program printed `line`. Returns false for the marker of a loaded test, which starts
    /// its time, and true for a result, after which the next test is loading. A marker while a
    /// test runs is no marker: it would give the test its time again.
    pub fn is_result(&mut self, line: &str) -> bool {
        let loaded = self.phase == Phase::Loading && line == LOADED_MARKER;
        self.enter(if loaded { Phase::Test } else { Phase::Loading });
        !loaded
    }

    fn allowed(&self) -> Duration {
        match self.phase {
            Phase::Launch(launch) => launch,
            Phase::Loading => LOADING,
            Phase::Test => self.per_test,
        }
    }

    /// The time left before the current deadline.
    pub fn left(&self) -> Duration {
        self.allowed().saturating_sub(self.since.elapsed())
    }

    /// Whether the current deadline is past, and which one.
    pub fn overdue(&self) -> Option<Overdue> {
        if self.since.elapsed() <= self.allowed() {
            return None;
        }
        Some(match self.phase {
            Phase::Launch(launch) => Overdue::Launch(launch),
            Phase::Loading => Overdue::Loading(LOADING),
            Phase::Test => Overdue::Test,
        })
    }
}

/// The message of a program that did not get a test ready within `loading`.
pub fn loading_message(loading: Duration) -> String {
    format!(
        "the program did not reach its next test within {} s: the machine is too busy, or code \
         of the answer outside the function called by the tests does not end",
        loading.as_secs()
    )
}

/// The message of a program the machine did not start within `launch`.
pub fn launch_message(launch: Duration) -> String {
    format!(
        "the program did not start within {} s: the machine is too busy, try again",
        launch.as_secs()
    )
}

/// The judgement of one run. Test numbers start at 1.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Accepted {
        tests: usize,
        max_ms: f64,
        /// Peak memory over the tests, when the backend can tell (the container can).
        peak_mb: Option<f64>,
    },
    WrongAnswer {
        test: usize,
        tests: usize,
        input: Value,
        expected: Value,
        got: Value,
    },
    TimeLimit {
        test: usize,
        tests: usize,
        limit_ms: u64,
    },
    MemoryLimit {
        test: usize,
        tests: usize,
        limit_mb: u64,
    },
    RuntimeError {
        test: usize,
        tests: usize,
        message: String,
    },
    CompileError {
        message: String,
    },
    /// The problem accepts any valid answer and its checker is not built in yet, so the
    /// answer was saved but not run.
    NotJudged {
        checker: String,
    },
}

/// File of a build folder naming the language it was assembled for.
const LANGUAGE_FILE: &str = "language";

/// The language a build folder was assembled for by [`assemble`].
pub fn build_language(build: &Path) -> Result<&'static Language, String> {
    let path = build.join(LANGUAGE_FILE);
    let id =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    language::by_id(id.trim())
        .ok_or_else(|| format!("unknown language `{}` in {}", id.trim(), path.display()))
}

/// The tests file as the harnesses read it: a JSON document with each test on a line of its
/// own, so that a program holds one test at a time, whatever the size of all of them. Only
/// the inputs are there: a harness never needs the expected outputs.
pub fn tests_file(tests: &Value) -> Result<String, String> {
    let cases = tests["tests"]
        .as_array()
        .ok_or("tests.json has no `tests`")?;
    let lines: Vec<String> = cases
        .iter()
        .map(|case| match case.get("input") {
            Some(input) => format!("{{\"input\":{input}}}"),
            // Malformed: left as it is for the harness to refuse.
            None => case.to_string(),
        })
        .collect();
    Ok(format!("{{\"tests\":[\n{}\n]}}\n", lines.join(",\n")))
}

/// Writes the harness, the tests and `bytes`, the answer as it was read from `answer`, into
/// a fresh `build` folder, for the language of the answer's extension.
pub fn assemble(
    build: &Path,
    problem: &Problem,
    answer: &Path,
    bytes: &[u8],
    tests: &Value,
) -> Result<(), String> {
    let src = build.join("src");
    let fail = |what: &str, e: std::io::Error| format!("cannot {what}: {e}");
    if build.exists() {
        fs::remove_dir_all(build).map_err(|e| fail("clear the build folder", e))?;
    }
    fs::create_dir_all(&src).map_err(|e| fail("create the build folder", e))?;
    fs::create_dir_all(build.join("out")).map_err(|e| fail("create the build folder", e))?;
    let name = answer.file_name().ok_or("the answer has no file name")?;
    let language = language::of_file(answer).ok_or_else(|| {
        format!(
            "{} is not the answer file of a known language",
            answer.display()
        )
    })?;
    let adapter = language.adapter()?;
    fs::write(src.join(name), bytes).map_err(|e| fail("copy the answer", e))?;
    for (file, text) in
        (adapter.harness)(problem).map_err(|e| format!("problem {}: {e}", problem.id))?
    {
        let target = src.join(file);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(|e| fail("write the harness", e))?;
        }
        fs::write(target, text).map_err(|e| fail("write the harness", e))?;
    }
    fs::write(build.join(LANGUAGE_FILE), language.id)
        .map_err(|e| fail("write the build folder", e))?;
    fs::write(build.join("tests.json"), tests_file(tests)?)
        .map_err(|e| fail("write the tests", e))?;
    Ok(())
}

/// Judges a run against the tests: the first failing test decides the verdict.
///
/// Errors when the program's output cannot be read or a comparison cannot be made.
pub fn judge(
    problem: &Problem,
    tests: &Value,
    run: &Run,
    limits: Limits,
) -> Result<Verdict, String> {
    let cases = tests["tests"]
        .as_array()
        .ok_or("tests.json has no `tests`")?;
    let total = cases.len();
    let mut max_ns = 0u64;
    let mut max_kb = 0u64;
    for (i, line) in run.lines.iter().enumerate() {
        match judge_line(problem, cases, i, line, limits)? {
            Err(verdict) => return Ok(verdict),
            Ok((ns, kb)) => {
                max_ns = max_ns.max(ns);
                max_kb = max_kb.max(kb);
            }
        }
    }
    let done = run.lines.len();
    // A program stopped after its last result (memory peak, silent exit) still fails a test
    // that exists: the number never exceeds the count.
    let failing = (done + 1).min(total.max(1));
    let stopped = |message: String| Verdict::RuntimeError {
        test: failing,
        tests: total,
        message,
    };
    Ok(match &run.end {
        End::Finished if done == total => Verdict::Accepted {
            tests: total,
            max_ms: max_ns as f64 / 1e6,
            peak_mb: (max_kb > 0).then(|| max_kb as f64 / 1024.0),
        },
        // An answer that calls `exit(0)` ends the program quietly before the last test.
        End::Finished => stopped(crash_message(Some(0), "")),
        End::TimedOut => Verdict::TimeLimit {
            test: failing,
            tests: total,
            limit_ms: limits.time_ms,
        },
        End::OutOfMemory => Verdict::MemoryLimit {
            test: failing,
            tests: total,
            limit_mb: limits.memory_mb,
        },
        // The harness ends a malformed tests file or an unknown operation with status 111
        // and a last line of its own, which is ours to fix; the same status without that
        // line is the answer exiting by itself.
        End::Crashed {
            code: Some(HARNESS_FAILURE),
            stderr,
        } if stderr.trim_end().ends_with(HARNESS_MARKER) => {
            let reason = stderr.trim_end().trim_end_matches(HARNESS_MARKER);
            return Err(format!("the harness failed: {}", reason.trim()));
        }
        End::Crashed { code, stderr } => stopped(crash_message(*code, stderr)),
        // Stopping follows a line that failed, which returned above.
        End::Stopped => return Err("the program was stopped before a failing test".into()),
    })
}

/// Whether a line failed to parse because of its content's size (an integer of more than 308
/// digits, a list nested too deep) and not because the harness wrote a broken line.
fn unrepresentable(error: &serde_json::Error) -> bool {
    let message = error.to_string();
    message.contains("number out of range") || message.contains("recursion limit exceeded")
}

/// Judges the result `line` of test `i`, its output first, then its time and the memory the
/// harness measured for the answer: its time and peak (ns, kb) when it passes, or the
/// verdict it decides when it fails.
fn judge_line(
    problem: &Problem,
    cases: &[Value],
    i: usize,
    line: &str,
    limits: Limits,
) -> Result<Result<(u64, u64), Verdict>, String> {
    let total = cases.len();
    let case = cases
        .get(i)
        .ok_or("the harness printed more results than there are tests")?;
    let parsed: Value = match serde_json::from_str(line) {
        Ok(parsed) => parsed,
        // The answer returned what JSON in this reader cannot hold: its fault, not the harness's.
        Err(e) if unrepresentable(&e) => {
            return Ok(Err(Verdict::WrongAnswer {
                test: i + 1,
                tests: total,
                input: case["input"].clone(),
                expected: case["output"].clone(),
                got: json!(format!("a value too large to read ({e})")),
            }));
        }
        Err(e) => return Err(format!("unreadable output of the harness ({e}): {line}")),
    };
    let got = parsed.get("output").cloned().unwrap_or(Value::Null);
    if !compare::matches(problem, &case["input"], &case["output"], &got)? {
        return Ok(Err(Verdict::WrongAnswer {
            test: i + 1,
            tests: total,
            input: case["input"].clone(),
            expected: case["output"].clone(),
            got,
        }));
    }
    let ns = parsed.get("ns").and_then(Value::as_u64).unwrap_or(0);
    if ns > limits.time_ms.saturating_mul(1_000_000) {
        return Ok(Err(Verdict::TimeLimit {
            test: i + 1,
            tests: total,
            limit_ms: limits.time_ms,
        }));
    }
    let kb = parsed.get("kb").and_then(Value::as_u64).unwrap_or(0);
    if kb > limits.memory_mb.saturating_mul(1024) {
        return Ok(Err(Verdict::MemoryLimit {
            test: i + 1,
            tests: total,
            limit_mb: limits.memory_mb,
        }));
    }
    Ok(Ok((ns, kb)))
}

/// Exit status of the harness for what is wrong on our side (a malformed tests file, an
/// unknown operation), together with [`HARNESS_MARKER`]: the status alone is not enough,
/// since an answer may call `exit(111)` too.
pub const HARNESS_FAILURE: i32 = 111;

/// The last stderr line of a harness that stops on its own failure.
pub const HARNESS_MARKER: &str = "whlah-harness-failure";

/// Drops the folder from the Odin source locations of a message (`/build/run/x.odin(5:3)`
/// becomes `x.odin(5:3)`): the folder is whlah's, not the user's.
fn without_build_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let mut rest = line;
        while let Some(at) = rest.find(".odin(") {
            let head = &rest[..at];
            // A space may take several bytes (a no-break space): skip its whole width.
            let start = head
                .char_indices()
                .rfind(|(_, c)| c.is_whitespace())
                .map_or(0, |(i, c)| i + c.len_utf8());
            let name = head[start..].rsplit('/').next().unwrap_or("");
            out.push_str(&rest[..start]);
            out.push_str(name);
            out.push_str(".odin(");
            rest = &rest[at + ".odin(".len()..];
        }
        out.push_str(rest);
    }
    out
}

/// A readable reason for a stop: the program's last words, or the signal, or the status
/// of an answer that exited by itself.
fn crash_message(code: Option<i32>, stderr: &str) -> String {
    let text = without_build_paths(stderr.trim());
    let text = text.as_str();
    let signal = match code {
        Some(132) => Some("illegal instruction"),
        Some(133) => Some("trap (a failed assertion or out-of-bounds access)"),
        Some(134) => Some("abort"),
        Some(135) => Some("bus error (invalid memory access)"),
        Some(136) => Some("arithmetic error (division by zero)"),
        Some(139) => Some("segmentation fault (invalid memory access or stack overflow)"),
        _ => None,
    };
    match (text.is_empty(), signal, code) {
        // A panic or an uncaught exception exits with 1 and says why; another status with
        // a message is an answer that printed then exited, so its status is named too.
        (false, None, Some(c)) if c != 1 => {
            format!("{text}\n(the program exited by itself with status {c})")
        }
        (false, _, _) => text.to_string(),
        (true, Some(s), _) => s.to_string(),
        (true, None, Some(c)) => format!("the program exited by itself with status {c}"),
        (true, None, None) => "the program was killed by a signal".to_string(),
    }
}

/// Reads the program's stderr to the end and keeps its last [`STDERR_CAP`] bytes.
///
/// The harness sends the answer's own printing there too, so the reader must keep
/// draining it (a full pipe would block the program) and keep the end, where a crash
/// message is.
pub fn read_stderr(mut stderr: impl Read) -> String {
    let mut kept: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stderr.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                kept.extend_from_slice(&chunk[..n]);
                if kept.len() > 2 * STDERR_CAP {
                    kept.drain(..kept.len() - STDERR_CAP);
                }
            }
        }
    }
    let start = kept.len().saturating_sub(STDERR_CAP);
    String::from_utf8_lossy(&kept[start..]).into_owned()
}

/// Sends each line of `stdout` to `sender`, ending when the stream ends or nobody listens.
///
/// Read as bytes: a line that is not valid UTF-8 (an answer's text) keeps its place, with
/// U+FFFD for the bad bytes, instead of ending the reading and hiding the results after it.
pub fn forward_lines(stdout: impl Read, sender: mpsc::Sender<String>) {
    let mut reader = std::io::BufReader::new(stdout);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if line.last() == Some(&b'\n') {
                    line.pop();
                }
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if sender
                    .send(String::from_utf8_lossy(&line).into_owned())
                    .is_err()
                {
                    break;
                }
            }
        }
    }
}

/// The status of an ended program as Docker reports it: its exit code, or 128 plus the
/// signal that killed it, so `--local` names a crash the same way.
pub fn exit_code(status: ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.code().or_else(|| {
        status.signal().map(|signal| {
            // SIGBUS is 10 on macOS and 7 on Linux, the number the names below use.
            let signal = if cfg!(target_os = "macos") && signal == 10 {
                7
            } else {
                signal
            };
            128 + signal
        })
    })
}

/// What a command printed, and its status.
pub struct Output {
    pub status: ExitStatus,
    pub text: String,
}

/// The message of a compile step that was killed for running too long.
pub fn compile_timeout_message(timeout: Duration) -> String {
    format!(
        "the compiler did not finish within {} seconds and was stopped (time limit exceeded)\n",
        timeout.as_secs()
    )
}

/// Runs a spawned command to its end, or until `timeout`; then `stop` is called (it must
/// kill everything the command started) and `None` is returned once the command is reaped.
pub fn wait_bounded(
    mut child: Child,
    timeout: Duration,
    stop: impl FnOnce(&mut Child),
) -> Result<Option<Output>, String> {
    let mut readers = Vec::new();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        readers.push(thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = { pipe }.read_to_end(&mut bytes);
            bytes
        }));
    }
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait().map_err(|e| format!("cannot wait: {e}"))? {
            Some(status) => break Some(status),
            None if Instant::now() >= deadline => break None,
            None => thread::sleep(Duration::from_millis(20)),
        }
    };
    if status.is_none() {
        stop(&mut child);
        let _ = child.kill();
        let _ = child.wait();
    }
    let mut text = String::new();
    for reader in readers {
        text.push_str(&String::from_utf8_lossy(&reader.join().unwrap_or_default()));
    }
    Ok(status.map(|status| Output { status, text }))
}

/// Starts a command with its output piped, for [`wait_bounded`], and has it stopped if the
/// CLI is interrupted while the guard lives (see [`interrupt::spawn`] for `own_group`).
pub fn spawn_piped(
    cmd: &mut Command,
    own_group: bool,
) -> Result<(Child, interrupt::Guard), std::io::Error> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    interrupt::spawn(cmd, own_group)
}

/// Compiles and runs an assembled build folder and returns the verdict.
pub fn execute(
    backend: &dyn Backend,
    build: &Path,
    problem: &Problem,
    tests: &Value,
    limits: Limits,
) -> Result<Verdict, String> {
    let result = compile_and_run(backend, build, problem, tests, limits);
    // A stop kills the answer, which wakes this thread with a verdict (or an error)
    // nobody asked for: it must be neither recorded nor printed.
    interrupt::checkpoint();
    result
}

fn compile_and_run(
    backend: &dyn Backend,
    build: &Path,
    problem: &Problem,
    tests: &Value,
    limits: Limits,
) -> Result<Verdict, String> {
    match backend.compile(build, COMPILE_TIMEOUT)? {
        Compiled::Ok => {}
        Compiled::Failed(message) => return Ok(Verdict::CompileError { message }),
    }
    let cases = tests["tests"]
        .as_array()
        .ok_or("tests.json has no `tests`")?;
    // A line that fails, or that cannot be read, settles the run: the tests after it would
    // only make the answer wait for a verdict already known.
    let decided =
        |i: usize, line: &str| !matches!(judge_line(problem, cases, i, line, limits), Ok(Ok(_)));
    let run = backend.run(build, limits, &decided)?;
    judge(problem, tests, &run, limits)
}

/// Items of a long list shown on each side of the first difference.
const AROUND: usize = 3;

/// Items shown at the start of a long list when no difference points elsewhere.
const FIRST_ITEMS: usize = 8;

/// Characters of a long string shown before and after the first difference.
const AROUND_CHARS: usize = 40;

/// Where `expected` and `got` first differ, when both are lists or both are strings: the
/// index of the first differing item or character (or the end of the shorter one).
pub fn first_difference(expected: &Value, got: &Value) -> Option<usize> {
    let first = |n: usize, same: &dyn Fn(usize) -> bool| (0..n).find(|&i| !same(i));
    match (expected, got) {
        (Value::Array(a), Value::Array(b)) => first(a.len().min(b.len()), &|i| a[i] == b[i])
            .or((a.len() != b.len()).then(|| a.len().min(b.len()))),
        (Value::String(a), Value::String(b)) => {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            first(a.len().min(b.len()), &|i| a[i] == b[i])
                .or((a.len() != b.len()).then(|| a.len().min(b.len())))
        }
        _ => None,
    }
}

/// `value` as JSON when it is at most `budget` characters, otherwise a readable extract:
/// the items (or characters) around `focus`, or the first ones, with what was left out
/// counted (`… 12 items`, `(90000 items)`), each parameter of an input shortened on its own.
pub fn extract(value: &Value, focus: Option<usize>, budget: usize) -> String {
    let text = value.to_string();
    let length = text.chars().count();
    if length <= budget {
        return text;
    }
    match value {
        Value::Array(items) => {
            let (from, to) = match focus {
                Some(i) => (i.saturating_sub(AROUND), (i + AROUND + 1).min(items.len())),
                None => (0, FIRST_ITEMS.min(items.len())),
            };
            let mut parts = Vec::new();
            if from > 0 {
                parts.push(format!("… {from} items"));
            }
            let inner = (budget / 4).max(40);
            parts.extend(items[from..to].iter().map(|v| extract(v, None, inner)));
            if to < items.len() {
                parts.push(format!("… {} items", items.len() - to));
            }
            format!("[{}] ({} items)", parts.join(", "), items.len())
        }
        Value::Object(fields) => {
            let each = (budget / fields.len().max(1)).max(80);
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{}: {}", Value::from(k.as_str()), extract(v, None, each)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        Value::String(s) => {
            let chars: Vec<char> = s.chars().collect();
            let (from, to) = match focus {
                Some(i) => (
                    i.saturating_sub(AROUND_CHARS),
                    (i + AROUND_CHARS).min(chars.len()),
                ),
                None => (0, budget.saturating_sub(20).min(chars.len())),
            };
            let cut: String = chars[from..to].iter().collect();
            let before = if from > 0 { "…" } else { "" };
            let after = if to < chars.len() { "…" } else { "" };
            format!(
                "{before}{}{after} ({} characters)",
                Value::from(cut),
                chars.len()
            )
        }
        _ => {
            let cut: String = text.chars().take(budget).collect();
            format!("{cut}… ({length} characters)")
        }
    }
}

/// The three values of a wrong answer as the verdict shows them, and the index of the first
/// difference when a value was too long to be shown whole.
fn wrong_answer_extracts(
    input: &Value,
    expected: &Value,
    got: &Value,
    budget: usize,
) -> (String, String, String, Option<usize>) {
    let long = |v: &Value| v.to_string().chars().count() > budget;
    let focus = first_difference(expected, got).filter(|_| long(expected) || long(got));
    (
        extract(input, None, budget),
        extract(expected, focus, budget),
        extract(got, focus, budget),
        focus,
    )
}

/// The text printed for a verdict.
pub fn render(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Accepted {
            tests,
            max_ms,
            peak_mb,
        } => {
            let memory = peak_mb.map_or(String::new(), |mb| format!(", peak {mb:.1} MB"));
            format!("Accepted: {tests}/{tests} tests passed (slowest {max_ms:.2} ms{memory})")
        }
        Verdict::WrongAnswer {
            test,
            tests,
            input,
            expected,
            got,
        } => {
            let (input, expected, got, focus) = wrong_answer_extracts(input, expected, got, SHOWN);
            let at = focus.map_or(String::new(), |i| {
                format!("\n  first difference at index {i}")
            });
            format!(
                "Wrong Answer on test {test}/{tests}\n  input:    {input}\n  expected: {expected}\n  got:      {got}{at}"
            )
        }
        Verdict::TimeLimit {
            test,
            tests,
            limit_ms,
        } => format!("Time Limit Exceeded on test {test}/{tests} (limit {limit_ms} ms)"),
        Verdict::MemoryLimit {
            test,
            tests,
            limit_mb,
        } => format!("Memory Limit Exceeded on test {test}/{tests} (limit {limit_mb} MB)"),
        Verdict::RuntimeError {
            test,
            tests,
            message,
        } => format!("Runtime Error on test {test}/{tests}\n{}", indent(message)),
        Verdict::CompileError { message } => format!("Compile Error\n{}", indent(message)),
        Verdict::NotJudged { checker } => format!(
            "Not judged: this problem accepts any valid answer and its checker `{checker}` \
             is not built in yet.\nYour code was saved and recorded in the history."
        ),
    }
}

fn indent(text: &str) -> String {
    text.trim_end()
        .lines()
        .map(|l| format!("  {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The tests of a problem folder in the order they run: the official examples, then the
/// other tests of `tests.json` from the smallest input, then those of `large.json.gz` (when
/// the folder has one) from the smallest, so a wrong idea fails on a small test that is
/// easy to read. With `examples`, only the official examples.
pub fn load_tests(folder: &Path, examples: bool) -> Result<Value, String> {
    let read = |path: &Path, text: Result<String, String>| -> Result<Value, String> {
        serde_json::from_str(&text?).map_err(|e| format!("invalid {}: {e}", path.display()))
    };
    let path = folder.join("tests.json");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()));
    let mut tests = read(&path, text)?;
    let mut cases = tests["tests"]
        .as_array_mut()
        .map(std::mem::take)
        .ok_or("tests.json has no `tests`")?;
    let large_path = folder.join(LARGE_FILE);
    let mut large = Vec::new();
    if !examples && large_path.is_file() {
        let mut text = String::new();
        fs::File::open(&large_path)
            .map(flate2::read::GzDecoder::new)
            .and_then(|mut gz| gz.read_to_string(&mut text))
            .map_err(|e| format!("cannot read {}: {e}", large_path.display()))?;
        let mut document = read(&large_path, Ok(text))?;
        large = document["tests"]
            .as_array_mut()
            .map(std::mem::take)
            .ok_or_else(|| format!("{} has no `tests`", large_path.display()))?;
    }
    let official = |c: &Value| c["official"].as_bool().unwrap_or(false);
    if examples {
        cases.retain(official);
    }
    let by_size = |cases: &mut Vec<Value>, first: &dyn Fn(&Value) -> bool| {
        let mut keyed: Vec<(bool, usize, Value)> = cases
            .drain(..)
            .map(|c| (!first(&c), c["input"].to_string().len(), c))
            .collect();
        keyed.sort_by_key(|(later, size, _)| (*later, *size));
        cases.extend(keyed.into_iter().map(|(_, _, c)| c));
    };
    by_size(&mut cases, &official);
    by_size(&mut large, &|_| false);
    cases.extend(large);
    tests["tests"] = Value::Array(cases);
    Ok(tests)
}

/// Tests the answer of problem `n` found in `dir`, using `home` for data and build files;
/// the language is that of the answer in `dir`.
#[cfg(test)]
pub fn test_in(backend: &dyn Backend, home: &Path, dir: &Path, n: u32) -> Result<Verdict, String> {
    test_with(backend, home, dir, n, None)
}

/// Tests the answer of problem `n` found in `dir` in the `chosen` language, or, without
/// one, in the language of the answer found there (Odin when there is none).
///
/// Errors when the language is not written yet, or when no language was chosen and `dir`
/// holds answers in several languages.
#[cfg(test)]
pub fn test_with(
    backend: &dyn Backend,
    home: &Path,
    dir: &Path,
    n: u32,
    chosen: Option<&'static Language>,
) -> Result<Verdict, String> {
    test_answer(backend, home, dir, n, chosen, false).map(|t| t.verdict)
}

/// A finished test: the verdict and what it was run on.
pub struct Tested {
    pub verdict: Verdict,
    pub language: &'static Language,
    /// Name of the answer file, in the folder tested.
    pub file: String,
    /// Why the run could not be recorded; the verdict still stands.
    pub warning: Option<String>,
}

/// [`test_with`], also telling the language and the answer file.
///
/// With `examples`, only the official examples of the statement run, and nothing is saved
/// or recorded: a run on a few tests must not count as solving the problem.
pub fn test_answer(
    backend: &dyn Backend,
    home: &Path,
    dir: &Path,
    n: u32,
    chosen: Option<&'static Language>,
    examples: bool,
) -> Result<Tested, String> {
    let data = home.join("data");
    let index = index::load(&data)?;
    let entry = index
        .problems
        .iter()
        .find(|e| e.id == n)
        .ok_or_else(|| format!("no problem {n} in the catalogue"))?;
    let folder = data.join("problems").join(&entry.folder);
    let problem = problem::load(&folder)?;
    let language = language::resolve(chosen, dir, &entry.folder, n, language::default)?;
    language.adapter()?;
    let file = language.file_name(&entry.folder);
    let answer: PathBuf = dir.join(&file);
    if !answer.is_file() {
        return Err(format!(
            "no {file} in this folder: run `whlah open {n} {}` first",
            language.flag()
        ));
    }
    saves::refuse_saved_file(home, language, &file, &answer)?;
    // Read once: these bytes are judged and are what the saves keep, whatever happens to
    // the file during the run.
    let bytes = fs::read(&answer).map_err(|e| format!("cannot read {}: {e}", answer.display()))?;
    let tests = load_tests(&folder, examples)?;
    if examples && tests["tests"].as_array().is_none_or(Vec::is_empty) {
        return Err(format!("problem {n} has no official example"));
    }
    let limits = language.limits(problem.limits.unwrap_or(DEFAULT_LIMITS));
    // No checker yet: nothing to compile or run, but the work is still kept.
    let missing = match &problem.comparison {
        Comparison::Checker { checker } if !checkers::is_built_in(checker) => Some(checker),
        _ => None,
    };
    let verdict = if let Some(checker) = missing {
        Verdict::NotJudged {
            checker: checker.clone(),
        }
    } else {
        backend.prepare_for(language)?;
        let folder_guard = BuildFolder::new(home, n);
        let build = &folder_guard.0;
        // The harness reads the tests in the order they are judged, large ones included.
        assemble(build, &problem, &answer, &bytes, &tests)?;
        execute(backend, build, &problem, &tests, limits)?
    };
    let warning = if examples {
        None
    } else {
        saves::record(
            home,
            n,
            language,
            &file,
            (&answer, &bytes),
            &verdict,
            limits,
        )
        .err()
    };
    Ok(Tested {
        verdict,
        language,
        file,
        warning,
    })
}

/// Age after which a build folder is a leftover of an earlier run: no run lasts that long.
const STALE_BUILD: Duration = Duration::from_secs(3600);

/// Counts the folders made by this process, so two runs of one process never share one.
static BUILD_COUNTER: AtomicU32 = AtomicU32::new(0);

/// A build folder of its own for one run of problem `n` (`build/<n>-<pid>-<count>`), so
/// simultaneous runs never write in the same folder. It goes with the run: it holds the
/// program and every test, large ones included. An interrupted run leaves its own, which a
/// later one removes.
struct BuildFolder(PathBuf);

impl BuildFolder {
    fn new(home: &Path, n: u32) -> Self {
        let root = home.join("build");
        remove_stale_builds(&root);
        let count = BUILD_COUNTER.fetch_add(1, Ordering::Relaxed);
        Self(root.join(format!("{n}-{}-{count}", std::process::id())))
    }
}

impl Drop for BuildFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes the build folders under `root` not touched for [`STALE_BUILD`]; errors are
/// ignored because another run may be removing the same folder.
fn remove_stale_builds(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > STALE_BUILD);
        if old && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// `render` with the verdict name on the first line in color (when colors are on).
fn colored(verdict: &Verdict) -> String {
    let text = render(verdict);
    let (name, paint): (&str, fn(&str) -> String) = match verdict {
        Verdict::Accepted { .. } => ("Accepted", crate::style::good),
        Verdict::NotJudged { .. } => ("Not judged", crate::style::warn),
        Verdict::WrongAnswer { .. } => ("Wrong Answer", crate::style::bad),
        Verdict::TimeLimit { .. } => ("Time Limit Exceeded", crate::style::bad),
        Verdict::MemoryLimit { .. } => ("Memory Limit Exceeded", crate::style::bad),
        Verdict::RuntimeError { .. } => ("Runtime Error", crate::style::bad),
        Verdict::CompileError { .. } => ("Compile Error", crate::style::bad),
    };
    match text.strip_prefix(name) {
        Some(rest) => format!("{}{rest}", paint(name)),
        None => text,
    }
}

/// Where the compiler complains in the answer file: 1-based line, and column when it says one.
#[derive(Debug, PartialEq)]
pub struct Location {
    pub line: usize,
    pub column: Option<usize>,
}

/// The digits at the start of `text`, and the rest.
fn number(text: &str) -> Option<(usize, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}

/// Reads a position written right after the answer's file name, in the formats of the six
/// compilers: `file:12:5`, `file:12`, `file(12:5)`, `file", line 12, characters 5-9` (OCaml)
/// and `file", line 12` (Python).
fn position_after(rest: &str) -> Option<Location> {
    if let Some(r) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('(')) {
        let (line, r) = number(r)?;
        let column = r
            .strip_prefix(':')
            .and_then(number)
            .map(|(column, _)| column);
        return Some(Location { line, column });
    }
    let r = rest.strip_prefix("\", line ")?;
    let (line, r) = number(r)?;
    let column = r
        .strip_prefix(", characters ")
        .and_then(number)
        .map(|(column, _)| column + 1);
    Some(Location { line, column })
}

/// The first place the compiler's `message` points at in the answer file `file`.
///
/// The harness files have other names, so a line of the message that names another file is
/// never taken for the answer's.
pub fn compile_location(message: &str, file: &str) -> Option<Location> {
    message.match_indices(file).find_map(|(at, _)| {
        let before = message[..at].chars().next_back();
        // `src/<file>` and `/work/<file>` are fine, `x<file>` is another file.
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') {
            return None;
        }
        position_after(&message[at + file.len()..])
    })
}

/// The name of a verdict in JSON, as `runs.jsonl` writes it.
fn verdict_name(verdict: &Verdict) -> &'static str {
    saves::verdict_name(verdict)
}

/// The JSON of `whlah test --json`.
///
/// `verdict` is the name `runs.jsonl` uses (`accepted`, `wrong-answer`, ...). Fields that do
/// not apply to the verdict are absent: `test` (the failing test, from 1) and `tests`, `input`,
/// `expected` and `got` (wrong answer, values as JSON), `maxMs` and `peakMb` (accepted),
/// `limitMs` and `limitMb`, `message` (runtime error, compile error), and `location`
/// (compile error, `file`, `line` and `column` in the answer when the message says so).
pub fn verdict_json(
    n: u32,
    language: &Language,
    file: &str,
    examples: bool,
    verdict: &Verdict,
) -> Value {
    let mut out = json!({
        "problem": n,
        "language": language.id,
        "file": file,
        "examples": examples,
        "verdict": verdict_name(verdict),
        "text": render(verdict),
    });
    let mut set = |key: &str, value: Value| out[key] = value;
    match verdict {
        Verdict::Accepted {
            tests,
            max_ms,
            peak_mb,
        } => {
            set("tests", json!(tests));
            set("maxMs", json!(max_ms));
            set("peakMb", json!(peak_mb));
        }
        Verdict::WrongAnswer {
            test,
            tests,
            input,
            expected,
            got,
        } => {
            set("test", json!(test));
            set("tests", json!(tests));
            // A long value is replaced by its extract (a string), so the JSON of a large
            // test stays readable; `shortened` says so.
            let long = |v: &Value| v.to_string().chars().count() > JSON_SHOWN;
            if [input, expected, got].into_iter().any(long) {
                let (i, e, g, focus) = wrong_answer_extracts(input, expected, got, JSON_SHOWN);
                let keep = |v: &Value, text: String| if long(v) { json!(text) } else { v.clone() };
                set("input", keep(input, i));
                set("expected", keep(expected, e));
                set("got", keep(got, g));
                set("shortened", json!(true));
                set("firstDifference", json!(focus));
            } else {
                set("input", input.clone());
                set("expected", expected.clone());
                set("got", got.clone());
            }
        }
        Verdict::TimeLimit {
            test,
            tests,
            limit_ms,
        } => {
            set("test", json!(test));
            set("tests", json!(tests));
            set("limitMs", json!(limit_ms));
        }
        Verdict::MemoryLimit {
            test,
            tests,
            limit_mb,
        } => {
            set("test", json!(test));
            set("tests", json!(tests));
            set("limitMb", json!(limit_mb));
        }
        Verdict::RuntimeError {
            test,
            tests,
            message,
        } => {
            set("test", json!(test));
            set("tests", json!(tests));
            set("message", json!(message));
        }
        Verdict::CompileError { message } => {
            set("message", json!(message));
            let location = compile_location(message, file)
                .map(|l| json!({ "file": file, "line": l.line, "column": l.column }));
            set("location", location.unwrap_or(Value::Null));
        }
        Verdict::NotJudged { checker } => set("checker", json!(checker)),
    }
    out
}

/// `whlah test <n>`: tests the answer in the current folder and prints the verdict.
///
/// Uses the local toolchain of the language instead of Docker when `local` is set. With
/// `examples`, only the official examples run and nothing is recorded; with `json`, the
/// verdict is printed as one JSON object (see [`verdict_json`]). Returns the exit status:
/// 0 when accepted, 1 for another verdict, 3 when the verdict could not be recorded (a
/// warning goes to stderr after the verdict).
pub fn run(
    n: u32,
    local: bool,
    chosen: Option<&'static Language>,
    examples: bool,
    json: bool,
) -> Result<u8, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no current folder: {e}"))?;
    let backend: &dyn Backend = if local { &Local } else { &Docker };
    let tested = test_answer(backend, &home::home()?, &cwd, n, chosen, examples)?;
    report(&mut std::io::stdout().lock(), n, &tested, examples, json)?;
    Ok(exit_status(&tested))
}

/// Exit status of a finished test; prints the warning of a failed recording.
fn exit_status(tested: &Tested) -> u8 {
    if let Some(warning) = &tested.warning {
        crate::output::warn(&crate::style::error_line(&format!(
            "the verdict was not recorded: {warning}"
        )));
        3
    } else if matches!(tested.verdict, Verdict::Accepted { .. }) {
        0
    } else {
        1
    }
}

/// Writes the verdict, as text or as JSON.
fn report(
    out: &mut impl std::io::Write,
    n: u32,
    tested: &Tested,
    examples: bool,
    json: bool,
) -> Result<(), String> {
    let text = if json {
        let value = verdict_json(n, tested.language, &tested.file, examples, &tested.verdict);
        format!("{value}\n")
    } else {
        format!("{}\n", colored(&tested.verdict))
    };
    output::write_text(out, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::tests::ClosedPipe;
    use serde_json::json;

    #[test]
    fn a_verdict_written_into_a_closed_pipe_is_not_an_error() {
        let tested = Tested {
            verdict: Verdict::Accepted {
                tests: 1,
                max_ms: 1.0,
                peak_mb: None,
            },
            language: &language::LANGUAGES[0],
            file: "0001-two-sum.odin".into(),
            warning: None,
        };
        for json in [false, true] {
            assert!(report(&mut ClosedPipe, 1, &tested, false, json).is_ok());
        }
    }

    fn two_sum() -> Problem {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/examples/0001-two-sum");
        problem::load(&dir).unwrap()
    }

    fn tests() -> Value {
        json!({"tests": [
            {"input": {"nums": [3, 3], "target": 6}, "output": [0, 1]},
            {"input": {"nums": [3, 2, 4], "target": 6}, "output": [1, 2]},
        ]})
    }

    fn run_of(lines: &[&str], end: End) -> Run {
        Run {
            lines: lines.iter().map(|l| l.to_string()).collect(),
            end,
        }
    }

    const LIMITS: Limits = Limits {
        time_ms: 1000,
        memory_mb: 256,
    };

    fn verdict(lines: &[&str], end: End) -> Verdict {
        judge(&two_sum(), &tests(), &run_of(lines, end), LIMITS).unwrap()
    }

    #[test]
    fn an_output_too_big_for_json_is_a_wrong_answer() {
        let huge = format!(r#"{{"output":{},"ns":1,"kb":1}}"#, "9".repeat(400));
        let deep = format!(
            r#"{{"output":{}0{},"ns":1,"kb":1}}"#,
            "[".repeat(500),
            "]".repeat(500)
        );
        for line in [huge, deep] {
            let verdict = judge(
                &two_sum(),
                &tests(),
                &run_of(&[&line], End::Finished),
                LIMITS,
            );
            assert!(
                matches!(verdict, Ok(Verdict::WrongAnswer { test: 1, .. })),
                "{verdict:?}"
            );
        }
    }

    #[test]
    fn a_built_in_checker_judges_the_output_from_the_input() {
        let mut problem = two_sum();
        problem.comparison = Comparison::Checker {
            checker: "find-indices-with-index-and-value-difference-i".into(),
        };
        let tests = json!({"tests": [{
            "input": {"nums": [5, 1, 4, 1], "indexDifference": 2, "valueDifference": 4},
            "output": [0, 3],
        }]});
        let judged = |line: &str| judge(&problem, &tests, &run_of(&[line], End::Finished), LIMITS);
        assert!(matches!(
            judged(r#"{"test":0,"output":[3,0],"ns":1}"#),
            Ok(Verdict::Accepted { .. })
        ));
        assert!(matches!(
            judged(r#"{"test":0,"output":[0,1],"ns":1}"#),
            Ok(Verdict::WrongAnswer { .. })
        ));
    }

    const OK0: &str = r#"{"test":0,"output":[1,0],"ns":2000000}"#;
    const OK1: &str = r#"{"test":1,"output":[1,2],"ns":500000}"#;

    #[test]
    fn all_tests_passing_is_accepted() {
        // Two Sum compares indices in any order, so [1,0] matches [0,1].
        assert_eq!(
            verdict(&[OK0, OK1], End::Finished),
            Verdict::Accepted {
                tests: 2,
                max_ms: 2.0,
                peak_mb: None
            }
        );
    }

    #[test]
    fn a_wrong_output_names_input_expected_and_got() {
        let bad = r#"{"test":1,"output":[0,1],"ns":1}"#;
        let v = verdict(&[OK0, bad], End::Finished);
        assert_eq!(
            v,
            Verdict::WrongAnswer {
                test: 2,
                tests: 2,
                input: json!({"nums": [3, 2, 4], "target": 6}),
                expected: json!([1, 2]),
                got: json!([0, 1]),
            }
        );
        let text = render(&v);
        assert!(text.contains("Wrong Answer on test 2/2"));
        assert!(text.contains(r#"input:    {"nums":[3,2,4],"target":6}"#));
        assert!(text.contains("expected: [1,2]"));
        assert!(text.contains("got:      [0,1]"));
    }

    #[test]
    fn a_slow_line_is_a_time_limit() {
        let slow = r#"{"test":0,"output":[0,1],"ns":1500000000}"#;
        assert_eq!(
            verdict(&[slow, OK1], End::Finished),
            Verdict::TimeLimit {
                test: 1,
                tests: 2,
                limit_ms: 1000
            }
        );
    }

    #[test]
    fn a_line_above_the_memory_limit_is_a_memory_limit() {
        let line = |kb: u64| format!(r#"{{"test":0,"output":[0,1],"ns":1,"kb":{kb}}}"#);
        assert_eq!(
            verdict(&[&line(256 * 1024 + 1), OK1], End::Finished),
            Verdict::MemoryLimit {
                test: 1,
                tests: 2,
                limit_mb: 256
            }
        );
        assert!(matches!(
            verdict(&[&line(256 * 1024), OK1], End::Finished),
            Verdict::Accepted { .. }
        ));
    }

    #[test]
    fn the_tests_file_is_json_with_one_input_per_line() {
        let text = tests_file(&tests()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            [
                r#"{"tests":["#,
                r#"{"input":{"nums":[3,3],"target":6}},"#,
                r#"{"input":{"nums":[3,2,4],"target":6}}"#,
                "]}"
            ]
        );
        assert!(serde_json::from_str::<Value>(&text).is_ok());
        assert!(tests_file(&json!({})).is_err());
    }

    #[test]
    fn a_wrong_answer_comes_before_a_slow_one() {
        let both = r#"{"test":0,"output":[5,5],"ns":1500000000}"#;
        assert!(matches!(
            verdict(&[both], End::Finished),
            Verdict::WrongAnswer { test: 1, .. }
        ));
    }

    #[test]
    fn a_program_that_never_answers_is_a_time_limit_on_the_next_test() {
        assert_eq!(
            verdict(&[OK0], End::TimedOut),
            Verdict::TimeLimit {
                test: 2,
                tests: 2,
                limit_ms: 1000
            }
        );
    }

    #[test]
    fn a_run_stopped_after_a_failing_line_keeps_that_verdict() {
        let v = verdict(&[r#"{"output":[0,0],"ns":1}"#], End::Stopped);
        assert!(matches!(v, Verdict::WrongAnswer { test: 1, .. }), "{v:?}");
        let passing = run_of(&[], End::Stopped);
        assert!(judge(&two_sum(), &tests(), &passing, DEFAULT_LIMITS).is_err());
    }

    #[test]
    fn a_killed_program_is_a_memory_limit() {
        assert_eq!(
            verdict(&[], End::OutOfMemory),
            Verdict::MemoryLimit {
                test: 1,
                tests: 2,
                limit_mb: 256
            }
        );
    }

    #[test]
    fn a_memory_limit_after_the_last_result_stays_within_the_count() {
        assert_eq!(
            verdict(&[OK0, OK1], End::OutOfMemory),
            Verdict::MemoryLimit {
                test: 2,
                tests: 2,
                limit_mb: 256
            }
        );
    }

    #[test]
    fn an_odin_run_time_error_does_not_show_the_build_folder() {
        let stderr = "/Users/me/.whlah/build/20261222-1/0001-two-sum.odin(6:14) Index 7 is out of range 0..<2\n";
        assert_eq!(
            crash_message(Some(133), stderr),
            "0001-two-sum.odin(6:14) Index 7 is out of range 0..<2"
        );
        assert_eq!(
            crash_message(Some(1), "see /tmp/a.txt then main.odin(1:1) x\n"),
            "see /tmp/a.txt then main.odin(1:1) x"
        );
    }

    #[test]
    fn a_crash_is_a_runtime_error_with_its_message() {
        let crash = End::Crashed {
            code: Some(133),
            stderr: "index out of range\n".into(),
        };
        assert_eq!(
            verdict(&[OK0], crash),
            Verdict::RuntimeError {
                test: 2,
                tests: 2,
                message: "index out of range".into()
            }
        );
        let silent = End::Crashed {
            code: Some(139),
            stderr: String::new(),
        };
        let Verdict::RuntimeError { message, .. } = verdict(&[], silent) else {
            panic!("not a runtime error");
        };
        assert!(message.contains("segmentation fault"));
    }

    #[test]
    fn a_harness_failure_is_an_error_not_a_verdict() {
        let broken = End::Crashed {
            code: Some(HARNESS_FAILURE),
            stderr: format!("invalid JSON\n{HARNESS_MARKER}\n"),
        };
        let error = judge(&two_sum(), &tests(), &run_of(&[], broken), LIMITS).unwrap_err();
        assert_eq!(error, "the harness failed: invalid JSON");
    }

    #[test]
    fn an_answer_exiting_with_the_harness_status_is_a_runtime_error() {
        for code in [HARNESS_FAILURE, 125, 126, 127] {
            let end = End::Crashed {
                code: Some(code),
                stderr: String::new(),
            };
            let Verdict::RuntimeError { message, .. } = verdict(&[OK0], end) else {
                panic!("not a runtime error for status {code}");
            };
            assert!(message.contains(&format!("status {code}")), "{message}");
        }
    }

    #[test]
    fn an_answer_that_exits_by_itself_is_a_runtime_error_with_its_status() {
        for code in [0, 2, 3] {
            let end = if code == 0 {
                End::Finished
            } else {
                End::Crashed {
                    code: Some(code),
                    stderr: String::new(),
                }
            };
            let Verdict::RuntimeError { test, message, .. } = verdict(&[OK0], end) else {
                panic!("not a runtime error for status {code}");
            };
            assert_eq!(test, 2);
            assert!(message.contains(&format!("exited by itself with status {code}")));
        }
    }

    #[test]
    fn stopping_early_without_a_crash_is_a_runtime_error() {
        assert!(matches!(
            verdict(&[OK0], End::Finished),
            Verdict::RuntimeError { test: 2, .. }
        ));
    }

    #[test]
    fn stderr_keeps_its_end_and_reads_to_the_end() {
        let mut text = vec![b'x'; 3 * STDERR_CAP];
        text.extend_from_slice(b"panic: index out of range");
        let kept = read_stderr(&text[..]);
        assert_eq!(kept.len(), STDERR_CAP);
        assert!(kept.ends_with("panic: index out of range"));
        assert_eq!(read_stderr(&b"short"[..]), "short");
    }

    #[test]
    fn small_tests_run_first_then_the_large_ones() {
        use std::io::Write;
        let folder = std::env::temp_dir().join(format!("whlah-order-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let case = |n: usize, official: bool| json!({"input": {"nums": vec![1; n]}, "output": n, "official": official});
        let small =
            json!({"tests": [case(5, false), case(2, false), case(9, true), case(1, false)]});
        fs::write(folder.join("tests.json"), small.to_string()).unwrap();
        let sizes = |tests: &Value| -> Vec<u64> {
            tests["tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["output"].as_u64().unwrap())
                .collect()
        };
        assert_eq!(sizes(&load_tests(&folder, false).unwrap()), [9, 1, 2, 5]);
        let large = json!({"tests": [case(900, false), case(700, false)]});
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(large.to_string().as_bytes()).unwrap();
        fs::write(folder.join(LARGE_FILE), gz.finish().unwrap()).unwrap();
        assert_eq!(
            sizes(&load_tests(&folder, false).unwrap()),
            [9, 1, 2, 5, 700, 900]
        );
        assert_eq!(sizes(&load_tests(&folder, true).unwrap()), [9]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_wrong_answer_on_a_large_input_shows_where_it_differs() {
        let expected: Vec<i64> = (0..90_000).collect();
        let mut got = expected.clone();
        got[45_000] = -1;
        let verdict = Verdict::WrongAnswer {
            test: 7,
            tests: 7,
            input: json!({"nums": expected, "k": 3}),
            expected: json!(expected),
            got: json!(got),
        };
        let text = render(&verdict);
        assert!(text.lines().all(|l| l.chars().count() < 400), "{text}");
        assert!(text.contains("44999, 45000, 45001"), "{text}");
        assert!(text.contains("44999, -1, 45001"), "{text}");
        assert!(
            text.contains("(90000 items)") && text.contains("\"k\": 3"),
            "{text}"
        );
        assert!(text.contains("first difference at index 45000"), "{text}");
        let python = language::by_id("python").unwrap();
        let out = verdict_json(239, python, "a.py", false, &verdict);
        assert!(out.to_string().len() < 5 * JSON_SHOWN, "{out}");
        assert_eq!(out["shortened"], json!(true));
        assert_eq!(out["firstDifference"], json!(45_000));
        assert!(out["got"].as_str().unwrap().contains("-1"));
    }

    #[test]
    fn short_wrong_answers_keep_their_values() {
        let verdict = Verdict::WrongAnswer {
            test: 1,
            tests: 1,
            input: json!({"nums": [1, 2]}),
            expected: json!([1, 2]),
            got: json!([2, 1]),
        };
        let python = language::by_id("python").unwrap();
        let out = verdict_json(1, python, "a.py", false, &verdict);
        assert_eq!(out["got"], json!([2, 1]));
        assert!(out.get("shortened").is_none());
        assert!(!render(&verdict).contains("first difference"));
        assert_eq!(first_difference(&json!("abc"), &json!("abd")), Some(2));
        assert_eq!(first_difference(&json!([1, 2]), &json!([1, 2, 3])), Some(2));
        assert_eq!(first_difference(&json!(1), &json!(2)), None);
    }

    #[test]
    fn each_language_gets_its_time_margin() {
        let limits = Limits {
            time_ms: 1000,
            memory_mb: 256,
        };
        let python = language::by_id("python").unwrap().limits(limits);
        assert_eq!(python.time_ms, 1500);
        assert_eq!(python.memory_mb, 256);
        assert_eq!(language::by_id("cpp").unwrap().limits(limits).time_ms, 1000);
    }

    #[test]
    fn long_values_are_cut() {
        let long = json!(vec![1234567; 100]);
        let text = extract(&long, None, SHOWN);
        assert!(text.chars().count() < long.to_string().chars().count());
        assert!(text.contains("(100 items)"));
        let string = json!("ab".repeat(500));
        assert!(extract(&string, None, SHOWN).contains("(1000 characters)"));
    }

    #[test]
    fn assembling_copies_the_answer_and_leaves_the_source_alone() {
        let root = std::env::temp_dir().join(format!("whlah-runner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let user = root.join("user");
        fs::create_dir_all(&user).unwrap();
        let answer = user.join("0001-two-sum.odin");
        fs::write(&answer, "package solution\n").unwrap();
        let examples =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema/examples/0001-two-sum");
        let build = root.join("build/1");
        fs::create_dir_all(&build).unwrap();
        fs::write(build.join("stale"), "x").unwrap();
        assemble(
            &build,
            &two_sum(),
            &answer,
            b"package solution\n",
            &load_tests(&examples, false).unwrap(),
        )
        .unwrap();
        assert!(!build.join("stale").exists());
        for f in ["runtime.odin", "main.odin", "0001-two-sum.odin"] {
            assert!(build.join("src").join(f).is_file(), "{f}");
        }
        assert!(build.join("tests.json").is_file() && build.join("out").is_dir());
        let names: Vec<_> = fs::read_dir(&user).unwrap().collect();
        assert_eq!(names.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }
}

/// End-to-end tests: the Two Sum variants of `adapters/odin/variants/` (the accepted
/// one is the reference solution) through the whole pipeline.
#[cfg(test)]
mod variants {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// A home folder holding the Two Sum example as its only problem, and a user folder
    /// holding the given variant as `0001-two-sum.<its extension>`.
    fn setup(tag: &str, variant: &Path) -> (PathBuf, PathBuf) {
        setup_with(tag, variant, |_, _| ())
    }

    /// Like [`setup`], with `change` applied to the problem and the tests before they are saved.
    fn setup_with(
        tag: &str,
        variant: &Path,
        change: impl FnOnce(&mut Value, &mut Value),
    ) -> (PathBuf, PathBuf) {
        // The two end-to-end tests run in parallel in one process: a counter keeps their
        // folders apart.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "whlah-variant-{}-{unique}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        let problem_dir = home.join("data/problems/0001-two-sum");
        fs::create_dir_all(&problem_dir).unwrap();
        fs::create_dir_all(&user).unwrap();
        let example = root().join("schema/examples/0001-two-sum");
        // Copied byte for byte unless `change` edits it: some tests rewrite the text.
        for f in ["problem.json", "tests.json"] {
            fs::copy(example.join(f), problem_dir.join(f)).unwrap();
        }
        let mut edited = [("problem.json", Value::Null), ("tests.json", Value::Null)];
        for (f, value) in &mut edited {
            *value = serde_json::from_str(&fs::read_to_string(example.join(f)).unwrap()).unwrap();
        }
        let [(_, problem), (_, tests)] = &mut edited;
        let before = (problem.clone(), tests.clone());
        change(problem, tests);
        if (problem.clone(), tests.clone()) != before {
            for (f, value) in &edited {
                fs::write(problem_dir.join(f), serde_json::to_string(value).unwrap()).unwrap();
            }
        }
        fs::write(
            home.join("data/index.json"),
            r#"{"formatVersion":1,"problems":[{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"folder":"0001-two-sum"}]}"#,
        )
        .unwrap();
        fs::copy(variant, user.join(answer_name(variant))).unwrap();
        (home, user)
    }

    /// The Two Sum answer file name in the language of `variant`.
    fn answer_name(variant: &Path) -> String {
        let extension = variant.extension().unwrap().to_str().unwrap();
        format!("0001-two-sum.{extension}")
    }

    /// A Two Sum variant of the adapter in `adapters/<dir>` whose files end in `.<ext>`;
    /// the accepted one is its reference.
    fn adapter_variant(dir: &str, ext: &str, name: &str) -> PathBuf {
        match name {
            "accepted" => root().join(format!("adapters/{dir}/reference/0001-two-sum.{ext}")),
            other => root().join(format!("adapters/{dir}/variants/{other}.{ext}")),
        }
    }

    fn variant(name: &str) -> PathBuf {
        match name {
            "accepted" => root().join("adapters/odin/reference/0001-two-sum.odin"),
            other => root().join(format!("adapters/odin/variants/{other}.odin")),
        }
    }

    /// A backend that must never be used: a problem without a checker is not compiled.
    struct Unused;
    impl Backend for Unused {
        fn prepare(&self) -> Result<(), String> {
            panic!("prepare called")
        }
        fn compile(&self, _: &Path, _: Duration) -> Result<Compiled, String> {
            panic!("compile called")
        }
        fn run(&self, _: &Path, _: Limits, _: Decided) -> Result<Run, String> {
            panic!("run called")
        }
    }

    #[test]
    fn a_checker_problem_is_saved_and_recorded_but_not_judged() {
        let (home, user) = setup("checker", &variant("accepted"));
        let file = home.join("data/problems/0001-two-sum/problem.json");
        let text = fs::read_to_string(&file).unwrap().replace(
            r#"{ "mode": "unordered", "levels": 1 }"#,
            r#"{ "mode": "checker", "checker": "any-order" }"#,
        );
        fs::write(&file, text).unwrap();
        let verdict = test_in(&Unused, &home, &user, 1).unwrap();
        assert_eq!(
            verdict,
            Verdict::NotJudged {
                checker: "any-order".into()
            }
        );
        assert!(render(&verdict).starts_with("Not judged"));
        assert!(home.join("solutions/odin/0001-two-sum.odin").is_file());
        let log = fs::read_to_string(home.join("history/1/runs.jsonl")).unwrap();
        assert!(log.contains("\"not-judged\""));
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    /// Asserts the verdict of a variant and that the user folder still holds only the answer.
    fn check(backend: &dyn Backend, name: &str, expected: impl FnOnce(Verdict)) {
        check_file(backend, name, &variant(name), expected)
    }

    fn check_file(backend: &dyn Backend, name: &str, file: &Path, expected: impl FnOnce(Verdict)) {
        check_changed(backend, name, file, |_, _| (), expected)
    }

    fn check_changed(
        backend: &dyn Backend,
        name: &str,
        file: &Path,
        change: impl FnOnce(&mut Value, &mut Value),
        expected: impl FnOnce(Verdict),
    ) {
        let (home, user) = setup_with(name, file, change);
        let verdict = test_in(backend, &home, &user, 1).unwrap();
        let held: Vec<_> = fs::read_dir(&user)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(
            held,
            [answer_name(file).as_str()],
            "{name} left files behind"
        );
        // Built in the home, and removed with the run.
        assert_eq!(
            fs::read_dir(home.join("build")).unwrap().count(),
            0,
            "{name} left its build folder"
        );
        assert!(
            home.join("history/1/runs.jsonl").is_file(),
            "{name} was not recorded"
        );
        println!("{name}: {}", render(&verdict));
        expected(verdict);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    /// An answer that ends the program by itself: a Runtime Error naming its status.
    fn exits_with_3(v: Verdict) {
        assert!(
            matches!(&v, Verdict::RuntimeError { test: 1, message, .. }
                if message.contains("exited by itself with status 3")),
            "{v:?}"
        )
    }

    /// Turns the Two Sum example into 509 Fibonacci Number, with values asked again in
    /// later tests.
    fn fibonacci(problem: &mut Value, tests: &mut Value) {
        problem["signature"] = serde_json::json!({
            "kind": "function",
            "name": "fib",
            "params": [{ "name": "n", "type": "int" }],
            "returns": "int"
        });
        problem["comparison"] = serde_json::json!({ "mode": "exact" });
        let fib = |n: usize| (0..n).fold((0u64, 1u64), |(a, b), _| (b, a + b)).0;
        // Every n up to 90 in a scattered order, so 91 tests each keep a box, then ten again.
        tests["tests"] = (0..91)
            .map(|i| i * 37 % 91)
            .chain([2, 10, 5, 30, 10, 0, 1, 20, 90, 25])
            .map(|n| serde_json::json!({ "input": { "n": n }, "output": fib(n) }))
            .collect();
    }

    /// A design answer may return its own list or nodes and change them later: each result is
    /// what it was when its operation returned, as on LeetCode.
    fn results_are_read_at_once(backend: &dyn Backend, dir: &str, ext: &str) {
        let keeper = |problem: &mut Value, tests: &mut Value| {
            problem["signature"] = serde_json::json!({
                "kind": "design",
                "className": "Keeper",
                "constructor": { "params": [] },
                "methods": [
                    { "name": "values", "params": [], "returns": "list<int>" },
                    { "name": "tree", "params": [], "returns": "TreeNode" },
                    { "name": "change", "params": [{ "name": "value", "type": "int" }], "returns": "void" }
                ]
            });
            problem["comparison"] = serde_json::json!({ "mode": "exact" });
            tests["kind"] = "design".into();
            tests["tests"] = serde_json::json!([{
                "input": {
                    "operations": ["Keeper", "values", "tree", "change", "values", "tree"],
                    "arguments": [[], [], [], [5], [], []]
                },
                "output": [null, [1, 1], [1], null, [5, 5], [5]]
            }]);
        };
        check_changed(
            backend,
            &format!("{ext}-keeping"),
            &adapter_variant(dir, ext, "keeping"),
            keeper,
            |v| assert!(matches!(v, Verdict::Accepted { tests: 1, .. }), "{v:?}"),
        );
    }

    macro_rules! results_tests {
        ($($dir:literal, $ext:literal: $docker:ident, $local:ident;)*) => {$(
            #[test]
            #[ignore = "needs Docker running"]
            fn $docker() {
                results_are_read_at_once(&Docker, $dir, $ext);
            }

            #[test]
            #[ignore = "needs the compiler or interpreter of the language"]
            fn $local() {
                results_are_read_at_once(&Local, $dir, $ext);
            }
        )*};
    }

    // Not Haskell: its values never change.
    results_tests! {
        "odin", "odin": odin_results_are_read_at_once_in_docker, odin_results_are_read_at_once_without_a_container;
        "python", "py": python_results_are_read_at_once_in_docker, python_results_are_read_at_once_without_a_container;
        "rust", "rs": rust_results_are_read_at_once_in_docker, rust_results_are_read_at_once_without_a_container;
        "cpp", "cpp": cpp_results_are_read_at_once_in_docker, cpp_results_are_read_at_once_without_a_container;
        "ocaml", "ml": ocaml_results_are_read_at_once_in_docker, ocaml_results_are_read_at_once_without_a_container;
    }

    fn all_variants(backend: &dyn Backend, with_memory: bool) {
        check(backend, "accepted", |v| {
            assert!(matches!(v, Verdict::Accepted { tests: 4, .. }), "{v:?}")
        });
        // Printing to stdout, even a line shaped like a result, changes nothing.
        check(backend, "printing", |v| {
            assert!(matches!(v, Verdict::Accepted { tests: 4, .. }), "{v:?}")
        });
        // 8 MB leaked per call: each test has its own memory, so the tests do not add up.
        check(backend, "allocating", |v| {
            let Verdict::Accepted {
                tests: 4, peak_mb, ..
            } = v
            else {
                panic!("{v:?}")
            };
            // Only the container measures the peak (see `kb` in the Odin README).
            if let Some(mb) = peak_mb {
                assert!((8.0..20.0).contains(&mb), "peak {mb} MB is not per test");
            }
        });
        // 1 GB made and deleted per call, 1 MB alive: freed memory is reused within a test.
        check(backend, "churning", |v| {
            let Verdict::Accepted {
                tests: 4, peak_mb, ..
            } = v
            else {
                panic!("{v:?}")
            };
            if let Some(mb) = peak_mb {
                assert!(mb < 20.0, "peak {mb} MB: freed memory is not reused");
            }
        });
        // 64 tests leaking 8 MB each, 512 MB in all, twice the limit: still one test's worth.
        check_changed(
            backend,
            "allocating",
            &variant("allocating"),
            |_, tests| {
                let first = tests["tests"][0].clone();
                tests["tests"] = Value::Array(vec![first; 64]);
            },
            |v| {
                let Verdict::Accepted {
                    tests: 64, peak_mb, ..
                } = v
                else {
                    panic!("{v:?}")
                };
                if let Some(mb) = peak_mb {
                    assert!((8.0..20.0).contains(&mb), "peak {mb} MB is not per test");
                }
            },
        );
        // 509 with a global table and a global map of boxes: what one test leaves in globals
        // is still there in the next, and the 91 tests that keep memory do not add up.
        check_changed(backend, "global", &variant("global"), fibonacci, |v| {
            let Verdict::Accepted {
                tests: 101,
                peak_mb,
                ..
            } = v
            else {
                panic!("{v:?}")
            };
            if let Some(mb) = peak_mb {
                assert!(mb < 20.0, "peak {mb} MB: the kept tests add up");
            }
        });
        // A thread still reading memory of its test after the call does not crash.
        check(backend, "threaded", |v| {
            assert!(matches!(v, Verdict::Accepted { tests: 4, .. }), "{v:?}")
        });
        check(backend, "wrong", |v| {
            let Verdict::WrongAnswer {
                expected,
                got,
                input,
                ..
            } = v
            else {
                panic!("{v:?}")
            };
            assert_eq!(got, serde_json::json!([0, 1]));
            assert_ne!(expected, got);
            assert!(input.get("nums").is_some());
        });
        check(backend, "slow", |v| {
            assert!(matches!(v, Verdict::TimeLimit { test: 1, .. }), "{v:?}")
        });
        if with_memory {
            check(backend, "hungry", |v| {
                assert!(matches!(v, Verdict::MemoryLimit { test: 1, .. }), "{v:?}")
            });
        }
        check(backend, "crashing", |v| {
            assert!(matches!(v, Verdict::RuntimeError { test: 1, .. }), "{v:?}")
        });
        check(backend, "exiting", exits_with_3);
        check(backend, "broken", |v| {
            assert!(matches!(v, Verdict::CompileError { .. }), "{v:?}")
        });
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn docker_gives_the_six_verdicts() {
        all_variants(&Docker, true);
    }

    /// An answer that exits by itself with 247 (once the wrapper's own code) is a Runtime Error.
    #[test]
    #[ignore = "needs Docker running"]
    fn docker_answer_exiting_with_247_is_a_runtime_error() {
        let dir = std::env::temp_dir().join(format!("whlah-exit247-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("exit247.py");
        fs::write(
            &file,
            "import os\nfrom typing import List\n\n\nclass Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        os._exit(247)\n",
        )
        .unwrap();
        check_file(&Docker, "py-exit247", &file, |v| {
            assert!(
                matches!(&v, Verdict::RuntimeError { test: 1, message, .. }
                    if message.contains("247")),
                "{v:?}"
            )
        });
        let _ = fs::remove_dir_all(&dir);
    }

    /// The memory limit must not depend on when the daemon records the OOM kill.
    #[test]
    #[ignore = "needs Docker running"]
    fn odin_docker_memory_limit_is_stable() {
        for _ in 0..20 {
            check(&Docker, "hungry", |v| {
                assert!(matches!(v, Verdict::MemoryLimit { test: 1, .. }), "{v:?}")
            });
        }
    }

    /// The reference solutions of `adapters/odin/reference/` (21 problems) are accepted within
    /// the calibrated limits of the data built by `whlah fetch`.
    fn references_pass(backend: &dyn Backend) {
        let real = home::home().unwrap().join("data");
        // Both reference tests run in parallel in one process: a counter keeps their folders apart.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("whlah-reference-{}-{unique}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let mut references: Vec<_> = fs::read_dir(root().join("adapters/odin/reference"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        references.sort();
        let index = index::load(&real).unwrap();
        let mut tested = 0;
        for reference in references {
            let name = reference.file_name().unwrap().to_owned();
            let n: u32 = name.to_str().unwrap()[..4].parse().unwrap();
            // A reference of a problem left out of the catalogue has nothing to be judged on.
            let Some(entry) = index.problems.iter().find(|e| e.id == n) else {
                continue;
            };
            let limits = problem::load(&real.join("problems").join(&entry.folder))
                .unwrap()
                .limits
                .unwrap_or_else(|| panic!("problem {n} has no limits: rebuild the data"));
            for stale in fs::read_dir(&user).unwrap() {
                fs::remove_file(stale.unwrap().path()).unwrap();
            }
            fs::copy(&reference, user.join(&name)).unwrap();
            let verdict = test_in(backend, &home, &user, n).unwrap();
            println!("{n}: {} within {limits:?}", render(&verdict));
            assert!(
                matches!(verdict, Verdict::Accepted { .. }),
                "{n}: {verdict:?}"
            );
            tested += 1;
        }
        assert!(
            tested >= 20,
            "only {tested} reference solutions were tested"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// `whlah open 146` gives a starter file for the LRU Cache of the data built by
    /// `whlah fetch`; the reference cache is then Accepted on its design tests and a cache that
    /// evicts first in, first out gets Wrong Answer.
    fn lru_cache_is_judged(backend: &dyn Backend, tag: &str) {
        let real = home::home().unwrap().join("data");
        let base = std::env::temp_dir().join(format!("whlah-lru-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        crate::open::open_in(&home, &user, 146).unwrap();
        let answer = user.join("0146-lru-cache.odin");
        let starter = fs::read_to_string(&answer).unwrap();
        assert!(starter.contains("lru_cache_create :: proc(capacity: int) -> ^LRUCache {"));
        let tests: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(real.join("problems/0146-lru-cache/tests.json")).unwrap(),
        )
        .unwrap();
        let count = tests["tests"].as_array().unwrap().len();
        assert!(count > 10, "only {count} tests");
        fs::copy(
            root().join("adapters/odin/reference/0146-lru-cache.odin"),
            &answer,
        )
        .unwrap();
        let verdict = test_in(backend, &home, &user, 146).unwrap();
        println!("reference: {}", render(&verdict));
        assert!(
            matches!(verdict, Verdict::Accepted { tests, .. } if tests == count),
            "{verdict:?}"
        );
        fs::copy(variant("lru-fifo"), &answer).unwrap();
        let verdict = test_in(backend, &home, &user, 146).unwrap();
        println!("first in, first out: {}", render(&verdict));
        let Verdict::WrongAnswer { input, .. } = verdict else {
            panic!("{verdict:?}")
        };
        assert!(input.get("operations").is_some());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn lru_cache_from_the_catalogue_in_docker() {
        lru_cache_is_judged(&Docker, "docker");
    }

    #[test]
    #[ignore = "needs the odin compiler and the data built by `whlah fetch`"]
    fn lru_cache_from_the_catalogue_without_a_container() {
        lru_cache_is_judged(&Local, "local");
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn reference_solutions_pass_within_the_limits_in_docker() {
        references_pass(&Docker);
    }

    #[test]
    #[ignore = "needs the odin compiler and the data built by `whlah fetch`"]
    fn reference_solutions_pass_within_the_time_limit_without_a_container() {
        references_pass(&Local);
    }

    /// A compile step that never ends is stopped at the time limit with a Compile Error
    /// that says so, and nothing keeps running afterwards. `tag` names the test's folder, so
    /// that the local and the Docker test, which run at the same time, never see each other's
    /// processes.
    fn endless_compile_is_stopped(
        backend: &dyn Backend,
        tag: &str,
        still_running: impl Fn() -> bool,
    ) {
        backend.prepare().unwrap();
        let (home, user) = setup(tag, &variant("endless"));
        let build = home.join("build/1");
        fs::create_dir_all(&build).unwrap();
        let answer = user.join("0001-two-sum.odin");
        let tests = load_tests(&home.join("data/problems/0001-two-sum"), false).unwrap();
        let problem = problem::load(&home.join("data/problems/0001-two-sum")).unwrap();
        assemble(
            &build,
            &problem,
            &answer,
            &fs::read(&answer).unwrap(),
            &tests,
        )
        .unwrap();
        let started = Instant::now();
        let compiled = backend.compile(&build, Duration::from_secs(5)).unwrap();
        let Compiled::Failed(message) = compiled else {
            panic!("{compiled:?}")
        };
        assert!(message.contains("time limit"), "{message}");
        assert!(started.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(500));
        assert!(!still_running(), "a process was left behind");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn an_endless_compile_is_stopped_without_a_container() {
        let leftover = || {
            Command::new("pgrep")
                .args(["-f", "whlah-variant-.*-endless-local/"])
                .status()
                .unwrap()
                .success()
        };
        endless_compile_is_stopped(&Local, "endless-local", leftover);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn an_endless_compile_is_stopped_in_docker() {
        // Other tests run containers at the same time: only this test's folder counts.
        let leftover = || {
            let ids = Command::new("docker").args(["ps", "-q"]).output().unwrap();
            String::from_utf8_lossy(&ids.stdout)
                .split_whitespace()
                .any(|id| {
                    let binds = Command::new("docker")
                        .args(["inspect", "--format", "{{json .HostConfig.Binds}}", id])
                        .output()
                        .unwrap();
                    String::from_utf8_lossy(&binds.stdout).contains("-endless-docker/")
                })
        };
        endless_compile_is_stopped(&Docker, "endless-docker", leftover);
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn the_pipeline_gives_the_verdicts_without_a_container() {
        all_variants(&Local, true);
    }

    /// A backend that times the runs of another one.
    struct Timed<'a>(&'a dyn Backend, std::cell::Cell<Duration>);
    impl Backend for Timed<'_> {
        fn prepare(&self) -> Result<(), String> {
            self.0.prepare()
        }
        fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String> {
            self.0.compile(build, timeout)
        }
        fn run(&self, build: &Path, limits: Limits, decided: Decided) -> Result<Run, String> {
            let start = Instant::now();
            let run = self.0.run(build, limits, decided);
            self.1.set(start.elapsed());
            run
        }
    }

    /// Right on its first test, wrong on the second, then 1.2 s on each of the others: run
    /// to the end, the 30 tests would take more than 30 s.
    const WRONG_THEN_ASLEEP: &str = r#"package solution

import "core:time"

@(private)
calls := 0

two_sum :: proc(nums: []int, target: int) -> []int {
	calls += 1
	if calls > 2 {
		time.sleep(1200 * time.Millisecond)
	}
	answer := make([]int, 2)
	if calls == 2 {
		return answer
	}
	seen := make(map[int]int)
	defer delete(seen)
	for n, i in nums {
		if j, ok := seen[target - n]; ok {
			answer[0], answer[1] = j, i
			return answer
		}
		seen[n] = i
	}
	return answer
}
"#;

    /// A failing test stops the program at once, and an endless one soon after its limit.
    fn stops_early(backend: &dyn Backend, tag: &str) {
        let timed = Timed(backend, Default::default());
        let dir = std::env::temp_dir().join(format!("whlah-early-{}-{tag}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("wrong-then-asleep.odin");
        fs::write(&file, WRONG_THEN_ASLEEP).unwrap();
        check_changed(
            &timed,
            &format!("early-{tag}"),
            &file,
            |_, tests| {
                let first = tests["tests"][0].clone();
                tests["tests"] = Value::Array(vec![first; 30]);
            },
            |v| assert!(matches!(v, Verdict::WrongAnswer { test: 2, .. }), "{v:?}"),
        );
        let took = timed.1.get();
        assert!(
            took < Duration::from_secs(6),
            "the wrong answer took {took:?}"
        );
        let _ = fs::remove_dir_all(&dir);

        check(&timed, "slow", |v| {
            assert!(matches!(v, Verdict::TimeLimit { test: 1, .. }), "{v:?}")
        });
        let took = timed.1.get();
        assert!(
            took < Duration::from_secs(6),
            "the endless answer took {took:?}"
        );
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn a_failure_stops_the_program_early_without_a_container() {
        stops_early(&Local, "local");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn a_failure_stops_the_container_early_and_leaves_none() {
        // Built once beforehand: the time of a test does not include making the image.
        Docker.prepare().unwrap();
        crate::docker::CONTAINERS.with(|names| names.borrow_mut().clear());
        stops_early(&Docker, "docker");
        let names = crate::docker::CONTAINERS.with(|names| names.take());
        assert_eq!(names.len(), 2, "{names:?}");
        for name in names {
            let out = Command::new("docker")
                .args(["ps", "-aq", "--filter", &format!("name=^/{name}$")])
                .output()
                .unwrap();
            assert!(out.stdout.is_empty(), "container {name} is left");
        }
    }

    fn limits_of(time_ms: u64) -> Limits {
        Limits {
            time_ms,
            memory_mb: 256,
        }
    }

    #[test]
    fn a_slow_launch_is_never_a_time_limit() {
        let mut clock =
            Clock::new(limits_of(10), Duration::ZERO).launching(Duration::from_millis(300));
        thread::sleep(Duration::from_millis(100));
        // Longer than the test and its start grace would allow, but the launch is not over.
        assert_eq!(clock.overdue(), None);
        thread::sleep(Duration::from_millis(250));
        assert_eq!(
            clock.overdue(),
            Some(Overdue::Launch(Duration::from_millis(300)))
        );
        clock.launched();
        assert_eq!(clock.overdue(), None);
        assert!(launch_message(Duration::from_secs(60)).contains("60 s"));
    }

    #[test]
    fn build_paths_are_dropped_after_a_space_of_several_bytes() {
        assert_eq!(
            without_build_paths("see\u{a0}/build/run/foo.odin(3) and /b/x.odin(5:3)"),
            "see\u{a0}foo.odin(3) and x.odin(5:3)"
        );
    }

    #[test]
    fn a_test_counts_from_the_line_saying_it_is_loaded() {
        let mut clock = Clock::new(limits_of(10), Duration::ZERO);
        for _ in 0..2 {
            // The start of the program, then the reading of the next test, are not a test.
            thread::sleep(Duration::from_millis(20));
            assert_eq!(clock.overdue(), None);
            assert!(!clock.is_result(LOADED_MARKER));
            assert!(clock.left() <= Duration::from_millis(10));
            thread::sleep(Duration::from_millis(20));
            assert_eq!(clock.overdue(), Some(Overdue::Test));
            assert_eq!(clock.left(), Duration::ZERO);
            assert!(clock.is_result("{}"));
        }
    }

    #[test]
    fn a_second_marker_does_not_give_a_test_its_time_again() {
        let mut clock = Clock::new(limits_of(10), Duration::ZERO);
        assert!(!clock.is_result(LOADED_MARKER));
        // Judged as a result, which it is not: the run stops there.
        assert!(clock.is_result(LOADED_MARKER));
    }

    #[test]
    fn a_program_that_never_loads_is_not_a_time_limit() {
        let mut clock = Clock::new(limits_of(10), Duration::ZERO);
        clock.since = Instant::now().checked_sub(LOADING * 2).unwrap();
        assert_eq!(clock.overdue(), Some(Overdue::Loading(LOADING)));
        assert!(loading_message(LOADING).contains("60 s"));
    }

    /// The reference Two Sum and the five wrong variants of an adapter give the six
    /// verdicts; a debug print, even shaped like a result, changes nothing. `crash` and
    /// `compile` are words the Runtime Error and Compile Error messages must hold.
    fn adapter_variants(backend: &dyn Backend, dir: &str, ext: &str, crash: &str, compile: &str) {
        let judge = |name: &str, expected: &dyn Fn(&Verdict) -> bool| {
            check_file(
                backend,
                &format!("{ext}-{name}"),
                &adapter_variant(dir, ext, name),
                |v| assert!(expected(&v), "{name}: {v:?}"),
            )
        };
        judge("accepted", &|v| {
            matches!(
                v,
                Verdict::Accepted {
                    tests: 4,
                    peak_mb: Some(_),
                    ..
                }
            )
        });
        judge("printing", &|v| {
            matches!(v, Verdict::Accepted { tests: 4, .. })
        });
        judge("wrong", &|v| matches!(v, Verdict::WrongAnswer { .. }));
        judge("slow", &|v| matches!(v, Verdict::TimeLimit { test: 1, .. }));
        judge("hungry", &|v| {
            matches!(v, Verdict::MemoryLimit { test: 1, .. })
        });
        judge(
            "crashing",
            &|v| matches!(v, Verdict::RuntimeError { test: 1, message, .. } if message.contains(crash)),
        );
        judge("exiting", &|v| {
            matches!(v, Verdict::RuntimeError { test: 1, message, .. }
                if message.contains("exited by itself with status 3"))
        });
        judge(
            "broken",
            &|v| matches!(v, Verdict::CompileError { message } if message.contains(compile)),
        );
    }

    /// The hungry variant of an adapter gives Memory Limit 20 times in a row in Docker.
    fn adapter_memory_limit_is_stable(dir: &str, ext: &str) {
        for _ in 0..20 {
            check_file(
                &Docker,
                &format!("{ext}-hungry"),
                &adapter_variant(dir, ext, "hungry"),
                |v| assert!(matches!(v, Verdict::MemoryLimit { test: 1, .. }), "{v:?}"),
            );
        }
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn python_docker_memory_limit_is_stable() {
        adapter_memory_limit_is_stable("python", "py");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn rust_docker_memory_limit_is_stable() {
        adapter_memory_limit_is_stable("rust", "rs");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn cpp_docker_memory_limit_is_stable() {
        adapter_memory_limit_is_stable("cpp", "cpp");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn haskell_docker_memory_limit_is_stable() {
        adapter_memory_limit_is_stable("haskell", "hs");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn ocaml_docker_memory_limit_is_stable() {
        adapter_memory_limit_is_stable("ocaml", "ml");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn python_gives_the_six_verdicts_in_docker() {
        adapter_variants(&Docker, "python", "py", "IndexError", "SyntaxError");
    }

    #[test]
    #[ignore = "needs python3"]
    fn python_gives_the_six_verdicts_without_a_container() {
        adapter_variants(&Local, "python", "py", "IndexError", "SyntaxError");
    }

    /// Answers that use what LeetCode gives Python without an import (`SortedList`,
    /// `deque`, `defaultdict`, `inf`, `gcd`, `TreeNode`), return a dict view or a generator
    /// for a list, or define a name LeetCode also imports, are Accepted.
    fn python_environment_like_leetcode(backend: &dyn Backend) {
        for name in ["batteries", "math-names", "view", "generator", "shadowing"] {
            check_file(
                backend,
                &format!("py-{name}"),
                &adapter_variant("python", "py", name),
                |v| {
                    assert!(
                        matches!(v, Verdict::Accepted { tests: 4, .. }),
                        "{name}: {v:?}"
                    )
                },
            );
        }
    }

    /// The work a returned generator does while it is read counts in the time of the call:
    /// this one sleeps 0.3 s there, so the slowest test must show at least that.
    fn python_lazy_result_is_timed(backend: &dyn Backend) {
        check_file(
            backend,
            "py-lazy",
            &adapter_variant("python", "py", "lazy"),
            |v| {
                assert!(
                    matches!(&v, Verdict::Accepted { max_ms, .. } if *max_ms >= 300.0),
                    "{v:?}"
                )
            },
        );
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn python_lazy_result_is_timed_in_docker() {
        python_lazy_result_is_timed(&Docker);
    }

    #[test]
    #[ignore = "needs python3"]
    fn python_lazy_result_is_timed_without_a_container() {
        python_lazy_result_is_timed(&Local);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn python_environment_like_leetcode_in_docker() {
        python_environment_like_leetcode(&Docker);
    }

    #[test]
    #[ignore = "needs python3"]
    fn python_environment_like_leetcode_without_a_container() {
        python_environment_like_leetcode(&Local);
    }

    /// Whether `python3` is older than 3.10, which `match` and `pairwise` need.
    fn python3_is_old() -> bool {
        let out = Command::new("python3")
            .args(["-c", "import sys; print(sys.version_info < (3, 10))"])
            .output()
            .expect("cannot run python3");
        String::from_utf8_lossy(&out.stdout).trim() == "True"
    }

    /// With a `python3` older than 3.10, an answer that needs `match` or `pairwise` is told
    /// why, with the version found. Nothing to check with a newer one: the checks of
    /// `python_old_version_is_named` stand in for it.
    #[test]
    #[ignore = "needs python3"]
    fn python_old_interpreter_is_named_without_a_container() {
        if !python3_is_old() {
            println!("python3 is 3.10 or newer: nothing to report");
            return;
        }
        let found = Command::new("python3")
            .args([
                "-c",
                "import sys; print('.'.join(map(str, sys.version_info[:3])))",
            ])
            .output()
            .unwrap();
        let found = String::from_utf8_lossy(&found.stdout).trim().to_string();
        check_file(
            &Local,
            "py-match",
            &adapter_variant("python", "py", "match"),
            |v| {
                assert!(
                    matches!(&v, Verdict::CompileError { message }
                    if message.contains("needs Python 3.10") && message.contains(&found)),
                    "{v:?}"
                );
            },
        );
        check_file(
            &Local,
            "py-pairwise",
            &adapter_variant("python", "py", "pairwise"),
            |v| {
                assert!(
                    matches!(&v, Verdict::RuntimeError { message, .. }
                    if message.contains("needs Python 3.10") && message.contains(&found)),
                    "{v:?}"
                );
            },
        );
    }

    /// The message of an old interpreter, whatever `python3` is here: the harness is run
    /// with `sys.version_info` set to 3.9.6 on the errors a 3.9 gives for those answers.
    #[test]
    #[ignore = "needs python3"]
    fn python_old_version_is_named() {
        let base = std::env::temp_dir().join(format!("whlah-py-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("runtime.py"), crate::python::RUNTIME).unwrap();
        let script = r#"
import sys
sys.version_info = (3, 9, 6, "final", 0)
namespace = {"__file__": sys.argv[1] + "/runtime.py", "__name__": "runtime"}
exec(compile(open(sys.argv[1] + "/runtime.py").read(), "runtime.py", "exec"), namespace)
hint = namespace["whlah_version_hint"]
match_file = sys.argv[2]
print(hint(SyntaxError("invalid syntax"), match_file), end="")
print(hint(NameError("name 'pairwise' is not defined"), match_file), end="")
print(hint(AttributeError("module 'itertools' has no attribute 'batched'"), match_file), end="")
print("--")
print(hint(NameError("name 'nothing' is not defined"), match_file), end="")
print(hint(SyntaxError("invalid syntax"), sys.argv[3]), end="")
"#;
        let out = Command::new("python3")
            .args(["-I", "-c", script])
            .arg(&base)
            .arg(adapter_variant("python", "py", "match"))
            .arg(adapter_variant("python", "py", "wrong"))
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let _ = fs::remove_dir_all(&base);
        let (said, silent) = text.split_once("--\n").unwrap_or_else(|| {
            panic!("{text}{}", String::from_utf8_lossy(&out.stderr));
        });
        assert!(
            said.contains(
                "needs Python 3.10 or newer (a `match` statement), but python3 here is 3.9.6"
            ),
            "{said}"
        );
        assert!(
            said.contains("needs Python 3.10 or newer (`pairwise`)"),
            "{said}"
        );
        assert!(
            said.contains("needs Python 3.12 or newer (`batched`)"),
            "{said}"
        );
        assert_eq!(silent, "", "a plain mistake gets no version hint");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn rust_gives_the_six_verdicts_in_docker() {
        adapter_variants(
            &Docker,
            "rust",
            "rs",
            "index out of bounds",
            "mismatched types",
        );
    }

    #[test]
    #[ignore = "needs rustc"]
    fn rust_gives_the_six_verdicts_without_a_container() {
        adapter_variants(
            &Local,
            "rust",
            "rs",
            "index out of bounds",
            "mismatched types",
        );
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn cpp_gives_the_six_verdicts_in_docker() {
        adapter_variants(&Docker, "cpp", "cpp", "out_of_range", "conversion");
    }

    #[test]
    #[ignore = "needs c++"]
    fn cpp_gives_the_six_verdicts_without_a_container() {
        adapter_variants(&Local, "cpp", "cpp", "out_of_range", "conversion");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn ocaml_gives_the_six_verdicts_in_docker() {
        adapter_variants(&Docker, "ocaml", "ml", "index out of bounds", "has type");
    }

    #[test]
    #[ignore = "needs ocamlopt"]
    fn ocaml_gives_the_six_verdicts_without_a_container() {
        adapter_variants(&Local, "ocaml", "ml", "index out of bounds", "has type");
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn haskell_gives_the_six_verdicts_in_docker() {
        adapter_variants(
            &Docker,
            "haskell",
            "hs",
            "index too large",
            "Couldn't match",
        );
    }

    #[test]
    #[ignore = "needs ghc"]
    fn haskell_gives_the_six_verdicts_without_a_container() {
        adapter_variants(&Local, "haskell", "hs", "index too large", "Couldn't match");
    }

    /// `whlah open` writes the starters of problems 1 and 146 of the built data in the
    /// adapter's language (each holding its `wanted` text), and the adapter's references
    /// (Two Sum, lists, trees, in place, LRU Cache, integers above 2^53) are Accepted
    /// within the calibrated limits; the first-in, first-out cache gets Wrong Answer.
    fn adapter_references_pass(
        backend: &dyn Backend,
        id: &str,
        dir: &str,
        ext: &str,
        wanted: [&str; 2],
        tag: &str,
    ) {
        let real = home::home().unwrap().join("data");
        let base =
            std::env::temp_dir().join(format!("whlah-{ext}ref-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let language = language::by_id(id);
        for (n, file, wanted) in [
            (1, format!("0001-two-sum.{ext}"), wanted[0]),
            (146, format!("0146-lru-cache.{ext}"), wanted[1]),
        ] {
            crate::open::open_with(&home, &user, n, language).unwrap();
            let starter = fs::read_to_string(user.join(&file)).unwrap();
            assert!(starter.contains(wanted), "{starter}");
            fs::remove_file(user.join(&file)).unwrap();
        }
        let mut references: Vec<_> = fs::read_dir(root().join(format!("adapters/{dir}/reference")))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        references.sort();
        let judge_file = |file: &Path, n: u32| {
            for stale in fs::read_dir(&user).unwrap() {
                fs::remove_file(stale.unwrap().path()).unwrap();
            }
            fs::copy(file, user.join(file.file_name().unwrap())).unwrap();
            let verdict = test_in(backend, &home, &user, n).unwrap();
            println!("{n}: {}", render(&verdict));
            verdict
        };
        for reference in &references {
            let n: u32 = reference.file_name().unwrap().to_str().unwrap()[..4]
                .parse()
                .unwrap();
            let verdict = judge_file(reference, n);
            assert!(
                matches!(verdict, Verdict::Accepted { .. }),
                "{n}: {verdict:?}"
            );
        }
        assert_eq!(references.len(), 6);
        let fifo = base.join(format!("0146-lru-cache.{ext}"));
        fs::copy(adapter_variant(dir, ext, "lru-fifo"), &fifo).unwrap();
        let verdict = judge_file(&fifo, 146);
        assert!(
            matches!(verdict, Verdict::WrongAnswer { .. }),
            "{verdict:?}"
        );
        let _ = fs::remove_dir_all(&base);
    }

    const PY_STARTERS: [&str; 2] = [
        "def twoSum(self, nums: List[int], target: int) -> List[int]:",
        "class LRUCache:",
    ];

    const RS_STARTERS: [&str; 2] = [
        "pub fn two_sum(nums: Vec<i64>, target: i64) -> Vec<i64> {",
        "struct LRUCache {",
    ];

    const CPP_STARTERS: [&str; 2] = [
        "vector<long long> twoSum(vector<long long>& nums, long long target) {",
        "class LRUCache {",
    ];

    const ML_STARTERS: [&str; 2] = [
        "let two_sum (nums : int array) (target : int) : int array =",
        "type lru_cache = {",
    ];

    /// On the large tests, the fast Python answers of `adapters/python/large/` are accepted
    /// and the slow ones (O(n^3) for 3, 53 and 84, O(n^2) for 121 and 128, O(nk) for 239) get
    /// Time Limit Exceeded within the calibrated limits.
    fn python_large_inputs_judged(backend: &dyn Backend, tag: &str) {
        let real = home::home().unwrap().join("data");
        let base = std::env::temp_dir().join(format!("whlah-large-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let index = index::load(&real).unwrap();
        let python = language::by_id("python").unwrap();
        for n in [3, 53, 84, 121, 128, 239] {
            let entry = index.problems.iter().find(|e| e.id == n).unwrap();
            let folder = real.join("problems").join(&entry.folder);
            assert!(folder.join(LARGE_FILE).is_file(), "{n} has no large tests");
            for (speed, fast) in [("fast", true), ("slow", false)] {
                let _ = fs::remove_dir_all(&user);
                fs::create_dir_all(&user).unwrap();
                let answer = root().join(format!("adapters/python/large/{n:04}-{speed}.py"));
                fs::copy(&answer, user.join(python.file_name(&entry.folder))).unwrap();
                let verdict = test_in(backend, &home, &user, n).unwrap();
                println!("{n} {speed}: {}", render(&verdict));
                if fast {
                    assert!(
                        matches!(verdict, Verdict::Accepted { .. }),
                        "{n}: {verdict:?}"
                    );
                } else {
                    assert!(
                        matches!(verdict, Verdict::TimeLimit { .. }),
                        "{n}: {verdict:?}"
                    );
                }
            }
        }
        let _ = fs::remove_dir_all(&base);
    }

    /// On the large tests, the quadratic C++ answers of `adapters/cpp/large/` (O(nk) for 239)
    /// get Time Limit Exceeded: the limits leave room for a slow language, not for a slow idea.
    fn cpp_quadratic_large_inputs_judged(backend: &dyn Backend, tag: &str, problems: &[u32]) {
        let real = home::home().unwrap().join("data");
        let base =
            std::env::temp_dir().join(format!("whlah-quadratic-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let index = index::load(&real).unwrap();
        let cpp = language::by_id("cpp").unwrap();
        for &n in problems {
            let entry = index.problems.iter().find(|e| e.id == n).unwrap();
            let folder = real.join("problems").join(&entry.folder);
            assert!(folder.join(LARGE_FILE).is_file(), "{n} has no large tests");
            let _ = fs::remove_dir_all(&user);
            fs::create_dir_all(&user).unwrap();
            let answer = root().join(format!("adapters/cpp/large/{n:04}-quadratic.cpp"));
            fs::copy(&answer, user.join(cpp.file_name(&entry.folder))).unwrap();
            let verdict = test_in(backend, &home, &user, n).unwrap();
            println!("{n} quadratic: {}", render(&verdict));
            assert!(
                matches!(verdict, Verdict::TimeLimit { .. }),
                "{n}: {verdict:?}"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn cpp_references_from_the_catalogue_quadratic_on_large_inputs_in_docker() {
        cpp_quadratic_large_inputs_judged(&Docker, "docker", &[53, 84, 121, 239]);
    }

    #[test]
    #[ignore = "needs c++ and the data built by `whlah fetch`"]
    fn cpp_references_from_the_catalogue_quadratic_on_large_inputs_without_a_container() {
        // Not 121 and 239: clang vectorizes their loops and a fast machine ends them in 0.3 to
        // 0.7 s, under the limit of 1 s. `--local` limits are approximate.
        cpp_quadratic_large_inputs_judged(&Local, "local", &[53, 84]);
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_on_large_inputs_in_docker() {
        python_large_inputs_judged(&Docker, "docker");
    }

    #[test]
    #[ignore = "needs python3 and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_on_large_inputs_without_a_container() {
        python_large_inputs_judged(&Local, "local");
    }

    /// The doocs Python solution of problem `n`, from the doocs pages `whlah fetch` keeps,
    /// with the imports LeetCode gives it.
    fn doocs_python(n: u32) -> String {
        let page = home::home().unwrap().join(format!("cache/doocs/{n}.md"));
        let page = fs::read_to_string(&page).unwrap_or_else(|e| panic!("{}: {e}", page.display()));
        let start = page.find("```python\n").expect("no Python solution") + "```python\n".len();
        let end = start + page[start..].find("```").unwrap();
        format!(
            "from collections import Counter\nfrom itertools import accumulate\n\
             from typing import List\n\n{}",
            &page[start..end]
        )
    }

    /// On 3317, 1655 and 2528, whose doocs solutions allocate a lot, the harness times the
    /// worst test within 1.5 times of the same calls made by `adapters/python/timing/plain.py`
    /// in the same place (`plain` runs it with the given arguments and returns its output).
    fn python_timed_like_a_plain_call(
        backend: &dyn Backend,
        tag: &str,
        plain: &dyn Fn(&Path, &Path, &[&str]) -> String,
    ) {
        let real = home::home().unwrap().join("data");
        let base = std::env::temp_dir().join(format!("whlah-timing-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let index = index::load(&real).unwrap();
        let python = language::by_id("python").unwrap();
        for (n, method) in [
            (3317, "numberOfWays"),
            (1655, "canDistribute"),
            (2528, "maxPower"),
        ] {
            let entry = index.problems.iter().find(|e| e.id == n).unwrap();
            let folder = real.join("problems").join(&entry.folder);
            let file = python.file_name(&entry.folder);
            fs::write(user.join(&file), doocs_python(n)).unwrap();
            let verdict = test_in(backend, &home, &user, n).unwrap();
            let Verdict::Accepted { max_ms, .. } = verdict else {
                panic!("{n}: {verdict:?}")
            };
            let mut files = vec!["tests.json"];
            if folder.join(LARGE_FILE).is_file() {
                files.push(LARGE_FILE);
            }
            let mut args = vec![file.as_str(), method];
            args.extend(files);
            let ns: u64 = plain(&user.join(&file), &folder, &args)
                .trim()
                .parse()
                .unwrap();
            let plain_ms = ns as f64 / 1e6;
            println!("{n}: {max_ms:.1} ms in the harness, {plain_ms:.1} ms without it");
            assert!(
                max_ms <= plain_ms * 1.5,
                "{n}: {max_ms:.1} ms in the harness, {plain_ms:.1} ms without it"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_timed_like_a_plain_call_in_docker() {
        let python = language::by_id("python").unwrap();
        let image = crate::docker::image_tag_of(python, python.adapter().unwrap());
        python_timed_like_a_plain_call(&Docker, "docker", &|answer, folder, args| {
            let timing = root().join("adapters/python/timing");
            let mounts = [
                (answer.parent().unwrap(), "/work/user"),
                (folder, "/work/problem"),
                (timing.as_path(), "/work/timing"),
            ];
            let mut cmd = Command::new("docker");
            // The same CPU share as a judged run.
            cmd.args(["run", "--rm", "--network", "none", "--cpus", "1"]);
            for (host, inside) in mounts {
                cmd.args(["-v", &format!("{}:{inside}:ro", host.display())]);
            }
            cmd.args(["-w", "/work/problem", &image, "python3", "-I", "-B"]);
            cmd.arg("/work/timing/plain.py");
            cmd.arg(format!("/work/user/{}", args[0]));
            cmd.args(&args[1..]);
            let out = cmd.output().unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap()
        });
    }

    #[test]
    #[ignore = "needs python3 and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_timed_like_a_plain_call_without_a_container() {
        python_timed_like_a_plain_call(&Local, "local", &|answer, folder, args| {
            let out = Command::new("python3")
                .args(["-I", "-B"])
                .arg(root().join("adapters/python/timing/plain.py"))
                .arg(answer)
                .args(&args[1..])
                .current_dir(folder)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap()
        });
    }

    /// How many problems `largest_tests_load` runs, those with the largest tests first.
    const LARGEST: usize = 8;

    /// A backend that runs the program of another one over every test, whatever its results,
    /// and keeps that run; only its first result is judged.
    struct Whole<'a>(&'a dyn Backend, std::cell::RefCell<Option<Run>>);
    impl Backend for Whole<'_> {
        fn prepare(&self) -> Result<(), String> {
            self.0.prepare()
        }
        fn prepare_for(&self, language: &Language) -> Result<(), String> {
            self.0.prepare_for(language)
        }
        fn compile(&self, build: &Path, timeout: Duration) -> Result<Compiled, String> {
            self.0.compile(build, timeout)
        }
        fn run(&self, build: &Path, limits: Limits, _: Decided) -> Result<Run, String> {
            let run = self.0.run(build, limits, &|_, _| false)?;
            let lines = run.lines.iter().take(1).cloned().collect();
            *self.1.borrow_mut() = Some(run);
            Ok(Run {
                lines,
                end: End::Finished,
            })
        }
    }

    /// The starter of `problem` made to return an empty value at once, so that every test is
    /// read and none takes the answer any time or memory.
    fn empty_answer(language: &Language, problem: &Problem) -> String {
        let starter = (language.adapter().unwrap().starter)(problem).unwrap();
        let problem::Signature::Function { returns, .. } = &problem.signature else {
            return starter;
        };
        let [haskell, ocaml] = match returns.as_str() {
            "int" => ["0", "0"],
            "float" => ["0", "0."],
            "bool" => ["False", "false"],
            "string" => ["\"\"", "\"\""],
            "TreeNode" => ["Nil", "Leaf"],
            "ListNode" => ["[]", "Nil"],
            _ => ["[]", "[||]"],
        };
        match language.id {
            "cpp" if returns != "void" => starter.replace("        \n", "        return {};\n"),
            "rust" => starter.replace("todo!()", "Default::default()"),
            "haskell" => starter.replace("error \"not implemented\"", haskell),
            "ocaml" => starter.replace("failwith \"not implemented\"", ocaml),
            _ => starter,
        }
    }

    /// The problems with the largest tests get past loading: an answer that returns at once
    /// gives a result for every test, within the time and the memory of the problem.
    fn largest_tests_load(backend: &dyn Backend, id: &str) {
        let real = home::home().unwrap().join("data");
        let base = std::env::temp_dir().join(format!(
            "whlah-largest-{}-{id}-{}",
            std::process::id(),
            BUILD_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let language = language::by_id(id).unwrap();
        // The end of a gzip file holds the size of what it unpacks to.
        let size = |entry: &index::Entry| {
            let folder = real.join("problems").join(&entry.folder);
            let large = fs::read(folder.join(LARGE_FILE)).unwrap_or_default();
            large
                .last_chunk::<4>()
                .map_or(0, |end| u32::from_le_bytes(*end))
        };
        let mut problems = index::load(&real).unwrap().problems;
        problems.sort_by_cached_key(|entry| std::cmp::Reverse(size(entry)));
        let mut stopped = Vec::new();
        for entry in &problems[..LARGEST] {
            let folder = real.join("problems").join(&entry.folder);
            let problem = problem::load(&folder).unwrap();
            let _ = fs::remove_dir_all(&user);
            fs::create_dir_all(&user).unwrap();
            fs::write(
                user.join(language.file_name(&entry.folder)),
                empty_answer(language, &problem),
            )
            .unwrap();
            let whole = Whole(backend, Default::default());
            let verdict = test_with(&whole, &home, &user, entry.id, Some(language)).unwrap();
            let Some(run) = whole.1.take() else {
                panic!("{}: {}", entry.id, render(&verdict))
            };
            let tests = load_tests(&folder, false).unwrap()["tests"]
                .as_array()
                .unwrap()
                .len();
            println!(
                "{id} {}: {} of {tests} tests, {:?}",
                entry.id,
                run.lines.len(),
                run.end
            );
            if run.end != End::Finished || run.lines.len() != tests {
                stopped.push(entry.id);
            }
        }
        let _ = fs::remove_dir_all(&base);
        assert!(stopped.is_empty(), "{id}: stopped on {stopped:?}");
    }

    macro_rules! largest_tests {
        ($($id:literal, $docker:ident, $local:ident);* $(;)?) => {$(
            #[test]
            #[ignore = "needs Docker running and the data built by `whlah fetch`"]
            fn $docker() {
                largest_tests_load(&Docker, $id);
            }

            #[test]
            #[ignore = "needs the toolchain of the language and the data built by `whlah fetch`"]
            fn $local() {
                largest_tests_load(&Local, $id);
            }
        )*};
    }

    largest_tests! {
        "odin", odin_largest_of_the_sampled_catalogue_load_in_docker,
            odin_largest_of_the_sampled_catalogue_load_without_a_container;
        "python", python_largest_of_the_sampled_catalogue_load_in_docker,
            python_largest_of_the_sampled_catalogue_load_without_a_container;
        "rust", rust_largest_of_the_sampled_catalogue_load_in_docker,
            rust_largest_of_the_sampled_catalogue_load_without_a_container;
        "cpp", cpp_largest_of_the_sampled_catalogue_load_in_docker,
            cpp_largest_of_the_sampled_catalogue_load_without_a_container;
        "haskell", haskell_largest_of_the_sampled_catalogue_load_in_docker,
            haskell_largest_of_the_sampled_catalogue_load_without_a_container;
        "ocaml", ocaml_largest_of_the_sampled_catalogue_load_in_docker,
            ocaml_largest_of_the_sampled_catalogue_load_without_a_container;
    }

    /// Size of the sample of `doocs_sample_judged` and the most of it that may be refused (1 %).
    const SAMPLE_SIZE: usize = 400;
    const SAMPLE_REFUSED_AT_MOST: usize = 4;

    /// The problems of the sample that the judge refuses, with the reason; the test fails when
    /// another one is refused, so that a new refusal is looked at and written down here.
    const SAMPLE_REFUSALS: [(u32, &str); 1] = [(
        432,
        "several answers are valid: `getMinKey` may return any key of the lowest count, but \
         design problems are compared exactly and the dataset expects one of them",
    )];

    /// A fixed random sample of `SAMPLE_SIZE` problems among those `whlah fetch` keeps a doocs
    /// Python solution for (some pages, of premium or recent problems, have an empty Python
    /// block): a shuffle seeded with a constant, so every run judges the same ones.
    fn doocs_sample(ids: &[u32]) -> Vec<u32> {
        let cache = home::home().unwrap().join("cache/doocs");
        let mut ids: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|n| {
                fs::read_to_string(cache.join(format!("{n}.md"))).is_ok_and(|page| {
                    page.split_once("```python\n")
                        .and_then(|(_, rest)| rest.split_once("```"))
                        .is_some_and(|(code, _)| !code.trim().is_empty())
                })
            })
            .collect();
        ids.sort_unstable();
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        for i in (1..ids.len()).rev() {
            // xorshift64*: deterministic and the same on every platform.
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let j = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) % (i as u64 + 1)) as usize;
            ids.swap(i, j);
        }
        ids.truncate(SAMPLE_SIZE);
        ids.sort_unstable();
        ids
    }

    /// The first doocs Python solution of each problem of the sample goes through the whole
    /// judge, large tests and calibrated limits included: a correct answer that is not the
    /// fastest must be accepted. Problems whose checker is not built in yet are not judged, and
    /// count as neither accepted nor refused.
    fn doocs_sample_judged(backend: &dyn Backend, tag: &str) {
        let real = home::home().unwrap().join("data");
        let base = std::env::temp_dir().join(format!("whlah-sample-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (home, user) = (base.join("home"), base.join("user"));
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink(&real, home.join("data")).unwrap();
        let index = index::load(&real).unwrap();
        let python = language::by_id("python").unwrap();
        let ids: Vec<u32> = index.problems.iter().map(|e| e.id).collect();
        let sample = doocs_sample(&ids);
        assert_eq!(sample.len(), SAMPLE_SIZE);
        let mut refused = Vec::new();
        for &n in &sample {
            let entry = index.problems.iter().find(|e| e.id == n).unwrap();
            let _ = fs::remove_dir_all(&user);
            fs::create_dir_all(&user).unwrap();
            fs::write(user.join(python.file_name(&entry.folder)), doocs_python(n)).unwrap();
            let verdict = test_in(backend, &home, &user, n).unwrap();
            println!("{n}: {}", render(&verdict));
            if !matches!(
                verdict,
                Verdict::Accepted { .. } | Verdict::NotJudged { .. }
            ) {
                refused.push((n, verdict));
            }
        }
        let _ = fs::remove_dir_all(&base);
        for (n, verdict) in &refused {
            println!("refused {n}: {verdict:?}");
        }
        let unexplained: Vec<u32> = refused
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| !SAMPLE_REFUSALS.iter().any(|(known, _)| known == n))
            .collect();
        assert!(
            refused.len() <= SAMPLE_REFUSED_AT_MOST && unexplained.is_empty(),
            "{} of {SAMPLE_SIZE} refused, not in SAMPLE_REFUSALS: {unexplained:?}",
            refused.len()
        );
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_doocs_sample_in_docker() {
        doocs_sample_judged(&Docker, "docker");
    }
    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_in_docker() {
        adapter_references_pass(&Docker, "python", "python", "py", PY_STARTERS, "docker");
    }

    #[test]
    #[ignore = "needs python3 and the data built by `whlah fetch`"]
    fn python_references_from_the_catalogue_without_a_container() {
        adapter_references_pass(&Local, "python", "python", "py", PY_STARTERS, "local");
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn rust_references_from_the_catalogue_in_docker() {
        adapter_references_pass(&Docker, "rust", "rust", "rs", RS_STARTERS, "docker");
    }

    #[test]
    #[ignore = "needs rustc and the data built by `whlah fetch`"]
    fn rust_references_from_the_catalogue_without_a_container() {
        adapter_references_pass(&Local, "rust", "rust", "rs", RS_STARTERS, "local");
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn cpp_references_from_the_catalogue_in_docker() {
        adapter_references_pass(&Docker, "cpp", "cpp", "cpp", CPP_STARTERS, "docker");
    }

    #[test]
    #[ignore = "needs c++ and the data built by `whlah fetch`"]
    fn cpp_references_from_the_catalogue_without_a_container() {
        adapter_references_pass(&Local, "cpp", "cpp", "cpp", CPP_STARTERS, "local");
    }

    const HS_STARTERS: [&str; 2] = [
        "twoSum :: [Int] -> Int -> [Int]",
        "newLRUCache :: Int -> IO LRUCache",
    ];

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn haskell_references_from_the_catalogue_in_docker() {
        adapter_references_pass(&Docker, "haskell", "haskell", "hs", HS_STARTERS, "docker");
    }

    #[test]
    #[ignore = "needs ghc and the data built by `whlah fetch`"]
    fn haskell_references_from_the_catalogue_without_a_container() {
        adapter_references_pass(&Local, "haskell", "haskell", "hs", HS_STARTERS, "local");
    }

    #[test]
    #[ignore = "needs Docker running and the data built by `whlah fetch`"]
    fn ocaml_references_from_the_catalogue_in_docker() {
        adapter_references_pass(&Docker, "ocaml", "ocaml", "ml", ML_STARTERS, "docker");
    }

    #[test]
    #[ignore = "needs ocamlopt and the data built by `whlah fetch`"]
    fn ocaml_references_from_the_catalogue_without_a_container() {
        adapter_references_pass(&Local, "ocaml", "ocaml", "ml", ML_STARTERS, "local");
    }

    // --- JSON output and `--examples` ---

    #[test]
    fn the_compile_location_is_read_in_the_format_of_each_compiler() {
        let at = |line, column| Some(Location { line, column });
        let f = "0001-two-sum.x";
        let cases = [
            // rustc
            (" --> 0001-two-sum.x:3:25\n  |", at(3, Some(25))),
            // g++ and GHC, after a harness line that is not the answer's
            (
                "In file included from main.cpp:4:\n0001-two-sum.x:4:9: error: no",
                at(4, Some(9)),
            ),
            // Odin
            (
                "0001-two-sum.x(5:10) Syntax Error: Expected",
                at(5, Some(10)),
            ),
            // OCaml, characters are counted from 0
            (
                "File \"0001-two-sum.x\", line 2, characters 4-8:\nError",
                at(2, Some(5)),
            ),
            // Python
            (
                "  File \"/work/src/0001-two-sum.x\", line 5\n    def",
                at(5, None),
            ),
            // the container paths
            ("/work/src/0001-two-sum.x:7:1: error", at(7, Some(1))),
        ];
        for (message, expected) in cases {
            assert_eq!(compile_location(message, f), expected, "{message}");
        }
        // The harness is not the answer, and another file ending like it is not either.
        assert_eq!(compile_location("main.cpp:13:72: error", f), None);
        assert_eq!(compile_location("x0001-two-sum.x:3:1: error", f), None);
        assert_eq!(compile_location("0001-two-sum.x is broken", f), None);
    }

    #[test]
    fn every_verdict_has_its_json_fields() {
        let python = language::by_id("python").unwrap();
        let json = |v: Verdict| verdict_json(1, python, "0001-two-sum.py", false, &v);
        let accepted = json(Verdict::Accepted {
            tests: 4,
            max_ms: 1.5,
            peak_mb: Some(8.0),
        });
        assert_eq!(accepted["verdict"], "accepted");
        assert_eq!(accepted["problem"], 1);
        assert_eq!(accepted["language"], "python");
        assert_eq!(accepted["file"], "0001-two-sum.py");
        assert_eq!(accepted["examples"], false);
        assert_eq!(
            (accepted["tests"].as_u64(), accepted["maxMs"].as_f64()),
            (Some(4), Some(1.5))
        );
        assert_eq!(accepted["peakMb"].as_f64(), Some(8.0));
        let wrong = json(Verdict::WrongAnswer {
            test: 2,
            tests: 4,
            input: serde_json::json!({"nums": [1], "target": 2}),
            expected: serde_json::json!([0, 1]),
            got: serde_json::json!([1, 0]),
        });
        assert_eq!(wrong["verdict"], "wrong-answer");
        assert_eq!(
            (wrong["test"].as_u64(), wrong["tests"].as_u64()),
            (Some(2), Some(4))
        );
        assert_eq!(wrong["input"]["target"], 2);
        assert_eq!(wrong["expected"], serde_json::json!([0, 1]));
        assert_eq!(wrong["got"], serde_json::json!([1, 0]));
        let slow = json(Verdict::TimeLimit {
            test: 1,
            tests: 4,
            limit_ms: 1000,
        });
        assert_eq!(
            (slow["verdict"].as_str(), slow["limitMs"].as_u64()),
            (Some("time-limit"), Some(1000))
        );
        let hungry = json(Verdict::MemoryLimit {
            test: 1,
            tests: 4,
            limit_mb: 256,
        });
        assert_eq!(
            (hungry["verdict"].as_str(), hungry["limitMb"].as_u64()),
            (Some("memory-limit"), Some(256))
        );
        let crash = json(Verdict::RuntimeError {
            test: 3,
            tests: 4,
            message: "IndexError".into(),
        });
        assert_eq!(
            (crash["verdict"].as_str(), crash["message"].as_str()),
            (Some("runtime-error"), Some("IndexError"))
        );
        assert_eq!(crash["test"], 3);
        let skipped = json(Verdict::NotJudged {
            checker: "any-order".into(),
        });
        assert_eq!(
            (skipped["verdict"].as_str(), skipped["checker"].as_str()),
            (Some("not-judged"), Some("any-order"))
        );
        for v in [&accepted, &wrong, &slow, &hungry, &crash, &skipped] {
            assert!(v["text"].is_string());
        }
        let broken = json(Verdict::CompileError {
            message: "  File \"0001-two-sum.py\", line 5\nSyntaxError".into(),
        });
        assert_eq!(broken["verdict"], "compile-error");
        assert_eq!(
            broken["location"],
            serde_json::json!({"file": "0001-two-sum.py", "line": 5, "column": null})
        );
        let unplaced = json(Verdict::CompileError {
            message: "linker failed".into(),
        });
        assert!(unplaced["location"].is_null());
    }

    /// A backend that answers every test it is given with its expected output.
    struct Echo;
    impl Backend for Echo {
        fn prepare(&self) -> Result<(), String> {
            Ok(())
        }
        fn compile(&self, _: &Path, _: Duration) -> Result<Compiled, String> {
            Ok(Compiled::Ok)
        }
        fn run(&self, build: &Path, _: Limits, _: Decided) -> Result<Run, String> {
            let read = |path: PathBuf| -> Vec<Value> {
                let tests: Value =
                    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
                tests["tests"].as_array().unwrap().clone()
            };
            // The harness gets the inputs alone: the outputs are in the data.
            let home = build.parent().unwrap().parent().unwrap();
            let known = read(home.join("data/problems/0001-two-sum/tests.json"));
            let lines = read(build.join("tests.json"))
                .iter()
                .map(|t| {
                    let case = known.iter().find(|k| k["input"] == t["input"]).unwrap();
                    serde_json::json!({"output": case["output"], "ns": 1000, "kb": 2048})
                        .to_string()
                })
                .collect();
            Ok(Run {
                lines,
                end: End::Finished,
            })
        }
    }

    #[test]
    fn examples_run_only_the_official_tests_and_record_nothing() {
        let (home, user) = setup("examples", &adapter_variant("python", "py", "accepted"));
        let tested = test_answer(&Echo, &home, &user, 1, None, true).unwrap();
        assert!(
            matches!(tested.verdict, Verdict::Accepted { tests: 3, .. }),
            "{:?}",
            tested.verdict
        );
        assert_eq!(tested.file, "0001-two-sum.py");
        assert!(
            !home.join("history").exists(),
            "an examples run was recorded"
        );
        let all = test_answer(&Echo, &home, &user, 1, None, false).unwrap();
        assert!(matches!(all.verdict, Verdict::Accepted { tests: 4, .. }));
        assert!(home.join("history/1/runs.jsonl").is_file());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    /// A backend that runs `during` once the answer is built, to touch the user's file.
    struct Meanwhile<F: Fn()>(F);
    impl<F: Fn()> Backend for Meanwhile<F> {
        fn prepare(&self) -> Result<(), String> {
            Ok(())
        }
        fn compile(&self, _: &Path, _: Duration) -> Result<Compiled, String> {
            (self.0)();
            Ok(Compiled::Ok)
        }
        fn run(&self, build: &Path, limits: Limits, decided: Decided) -> Result<Run, String> {
            Echo.run(build, limits, decided)
        }
    }

    #[test]
    fn the_judged_bytes_are_kept_when_the_file_is_edited_then_deleted_during_the_run() {
        let (home, user) = setup("edited", &adapter_variant("python", "py", "accepted"));
        let path = user.join("0001-two-sum.py");
        let judged = fs::read(&path).unwrap();
        let backend = Meanwhile(|| {
            fs::write(&path, "edited\n").unwrap();
            fs::remove_file(&path).unwrap();
        });
        let tested = test_answer(&backend, &home, &user, 1, None, false).unwrap();
        assert_eq!(tested.warning, None);
        assert_eq!(
            fs::read(home.join("solutions/python/0001-two-sum.py")).unwrap(),
            judged
        );
        let copies: Vec<_> = fs::read_dir(home.join("history/1"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "py"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert_eq!(fs::read(copies[0].path()).unwrap(), judged);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn a_history_that_cannot_be_written_still_gives_the_verdict_and_a_warning() {
        let (home, user) = setup(
            "history-blocked",
            &adapter_variant("python", "py", "accepted"),
        );
        // A file where the history folder should be.
        fs::write(home.join("history"), "in the way").unwrap();
        let tested = test_answer(&Echo, &home, &user, 1, None, false).unwrap();
        assert!(matches!(tested.verdict, Verdict::Accepted { .. }));
        assert!(tested.warning.is_some_and(|w| w.contains("history")));
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_answer_is_saved_twice_without_copying_its_mode() {
        use std::os::unix::fs::PermissionsExt;
        let (home, user) = setup("mode-444", &adapter_variant("python", "py", "accepted"));
        let path = user.join("0001-two-sum.py");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
        let saved = home.join("solutions/python/0001-two-sum.py");
        for _ in 0..2 {
            let tested = test_answer(&Echo, &home, &user, 1, None, false).unwrap();
            assert_eq!(tested.warning, None);
        }
        let mode = fs::metadata(&saved).unwrap().permissions().mode();
        assert_eq!(mode & 0o200, 0o200, "the save is read-only: {mode:o}");
        assert_eq!(fs::read(&saved).unwrap(), fs::read(&path).unwrap());
        // An old read-only save is replaced too.
        fs::set_permissions(&saved, fs::Permissions::from_mode(0o444)).unwrap();
        let tested = test_answer(&Echo, &home, &user, 1, None, false).unwrap();
        assert_eq!(tested.warning, None);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn examples_of_a_problem_without_any_are_refused() {
        let (home, user) = setup("no-examples", &adapter_variant("python", "py", "accepted"));
        let tests = home.join("data/problems/0001-two-sum/tests.json");
        let mut value: Value = serde_json::from_str(&fs::read_to_string(&tests).unwrap()).unwrap();
        for t in value["tests"].as_array_mut().unwrap() {
            t.as_object_mut().unwrap().remove("official");
        }
        fs::write(&tests, value.to_string()).unwrap();
        let err = test_answer(&Echo, &home, &user, 1, None, true)
            .err()
            .unwrap();
        assert!(err.contains("no official example"), "{err}");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    #[ignore = "needs python3"]
    fn python_examples_of_two_sum_report_three_tests() {
        let (home, user) = setup("py-examples", &adapter_variant("python", "py", "accepted"));
        let tested = test_answer(&Local, &home, &user, 1, None, true).unwrap();
        let json = verdict_json(1, tested.language, &tested.file, true, &tested.verdict);
        assert_eq!(
            (json["verdict"].as_str(), json["tests"].as_u64()),
            (Some("accepted"), Some(3))
        );
        assert_eq!(json["examples"], true);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    /// The compile error of the `broken` variant points at `line` of the answer file, not at
    /// a line of the harness.
    fn broken_points_at(backend: &dyn Backend, dir: &str, ext: &str, line: usize) {
        let broken = adapter_variant(dir, ext, "broken");
        let (home, user) = setup(&format!("{ext}-location"), &broken);
        let tested = test_answer(backend, &home, &user, 1, None, false).unwrap();
        let json = verdict_json(1, tested.language, &tested.file, false, &tested.verdict);
        assert_eq!(json["verdict"], "compile-error", "{json}");
        assert_eq!(
            json["location"]["file"],
            format!("0001-two-sum.{ext}"),
            "{json}"
        );
        assert_eq!(json["location"]["line"], line, "{json}");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    #[ignore = "needs python3"]
    fn python_compile_error_line_without_a_container() {
        broken_points_at(&Local, "python", "py", 5);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn python_compile_error_line_in_docker() {
        broken_points_at(&Docker, "python", "py", 5);
    }

    #[test]
    #[ignore = "needs rustc"]
    fn rust_compile_error_line_without_a_container() {
        broken_points_at(&Local, "rust", "rs", 3);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn rust_compile_error_line_in_docker() {
        broken_points_at(&Docker, "rust", "rs", 3);
    }

    #[test]
    #[ignore = "needs c++"]
    fn cpp_compile_error_line_without_a_container() {
        broken_points_at(&Local, "cpp", "cpp", 4);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn cpp_compile_error_line_in_docker() {
        broken_points_at(&Docker, "cpp", "cpp", 4);
    }

    #[test]
    #[ignore = "needs ghc"]
    fn haskell_compile_error_line_without_a_container() {
        broken_points_at(&Local, "haskell", "hs", 4);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn haskell_compile_error_line_in_docker() {
        broken_points_at(&Docker, "haskell", "hs", 4);
    }

    #[test]
    #[ignore = "needs ocamlopt"]
    fn ocaml_compile_error_line_without_a_container() {
        broken_points_at(&Local, "ocaml", "ml", 2);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn ocaml_compile_error_line_in_docker() {
        broken_points_at(&Docker, "ocaml", "ml", 2);
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn odin_compile_error_line_without_a_container() {
        broken_points_at(&Local, "odin", "odin", 5);
    }

    #[test]
    #[ignore = "needs Docker running"]
    fn odin_compile_error_line_in_docker() {
        broken_points_at(&Docker, "odin", "odin", 5);
    }

    /// One language of the adapters, with the Two Sum answers the ending tests need written
    /// in it. `value` is a body returning the expression, for a problem that returns a float
    /// or a string instead of a list.
    struct Lang {
        ext: &'static str,
        /// Source of an answer that ends the program with status `code`.
        exits: fn(i32) -> String,
        /// Source of an answer returning the float `expr` (`nan`, `inf` or `-inf`).
        float: fn(&str) -> String,
        /// Source of an answer returning text with a byte or character that is not valid UTF-8.
        text: fn() -> String,
        /// Source of an answer that fills 300 MB: over the limit of 256 MB, but not enough for
        /// the program to be killed, so only the harness's own measure tells.
        hoards: &'static str,
    }

    const PYTHON: Lang = Lang {
        ext: "py",
        exits: |code| {
            format!("import os\n\n\nclass Solution:\n    def twoSum(self, nums, target):\n        os._exit({code})\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "float('nan')",
                "inf" => "float('inf')",
                _ => "-float('inf')",
            };
            format!("class Solution:\n    def twoSum(self, nums, target) -> float:\n        return {value}\n")
        },
        text: || {
            "class Solution:\n    def twoSum(self, nums, target) -> str:\n        return 'a\\ud800'\n".into()
        },
        hoards: "class Solution:\n    def twoSum(self, nums, target):\n        hoard = b'x' * (300 << 20)\n        return [len(hoard) & 0, 1]\n",
    };

    const RUST: Lang = Lang {
        ext: "rs",
        exits: |code| {
            format!("impl Solution {{\n    pub fn two_sum(_nums: Vec<i64>, _target: i64) -> Vec<i64> {{\n        std::process::exit({code})\n    }}\n}}\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "f64::NAN",
                "inf" => "f64::INFINITY",
                _ => "f64::NEG_INFINITY",
            };
            format!("impl Solution {{\n    pub fn two_sum(_nums: Vec<i64>, _target: i64) -> f64 {{\n        {value}\n    }}\n}}\n")
        },
        text: || {
            "impl Solution {\n    pub fn two_sum(_nums: Vec<i64>, _target: i64) -> String {\n        unsafe { String::from_utf8_unchecked(vec![0x61, 0xff]) }\n    }\n}\n".into()
        },
        hoards: "impl Solution {\n    pub fn two_sum(_nums: Vec<i64>, _target: i64) -> Vec<i64> {\n        let hoard = std::hint::black_box(vec![1u8; 300 << 20]);\n        vec![hoard[0] as i64 - 1, 1]\n    }\n}\n",
    };

    const CPP: Lang = Lang {
        ext: "cpp",
        exits: |code| {
            format!("#include <cstdlib>\n\nclass Solution {{\npublic:\n    vector<long long> twoSum(vector<long long>& nums, long long target) {{\n        _Exit({code});\n    }}\n}};\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "std::nan(\"\")",
                "inf" => "std::numeric_limits<double>::infinity()",
                _ => "-std::numeric_limits<double>::infinity()",
            };
            format!("#include <cmath>\n#include <limits>\n\nclass Solution {{\npublic:\n    double twoSum(vector<long long>& nums, long long target) {{\n        return {value};\n    }}\n}};\n")
        },
        text: || {
            "class Solution {\npublic:\n    string twoSum(vector<long long>& nums, long long target) {\n        return std::string(\"a\") + char(0xff);\n    }\n};\n".into()
        },
        hoards: "class Solution {\npublic:\n    vector<long long> twoSum(vector<long long>& nums, long long target) {\n        vector<char> hoard(size_t(300) << 20, 1);\n        volatile char first = hoard[0];\n        return {first - 1, 1};\n    }\n};\n",
    };

    const HASKELL: Lang = Lang {
        ext: "hs",
        exits: |code| {
            format!("module Solution where\n\nimport System.Exit (ExitCode (ExitFailure), exitWith)\nimport System.IO.Unsafe (unsafePerformIO)\n\ntwoSum :: [Int] -> Int -> [Int]\ntwoSum _ _ = unsafePerformIO (exitWith (ExitFailure {code}))\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "0 / 0",
                "inf" => "1 / 0",
                _ => "-1 / 0",
            };
            format!(
                "module Solution where\n\ntwoSum :: [Int] -> Int -> Double\ntwoSum _ _ = {value}\n"
            )
        },
        text: || {
            "module Solution where\n\ntwoSum :: [Int] -> Int -> String\ntwoSum _ _ = \"a\\55296\"\n"
                .into()
        },
        hoards: "module Solution where\n\nimport Data.Array.ST (newArray, runSTUArray)\nimport Data.Array.Unboxed ((!))\n\ntwoSum :: [Int] -> Int -> [Int]\ntwoSum _ target = [hoard ! 5 - target, 1]\n  where\n    hoard = runSTUArray (newArray (0, 300 * 2 ^ 17) target)\n",
    };

    const OCAML: Lang = Lang {
        ext: "ml",
        exits: |code| {
            format!("let two_sum (_nums : int array) (_target : int) : int array = Stdlib.exit {code}\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "Float.nan",
                "inf" => "Float.infinity",
                _ => "Float.neg_infinity",
            };
            format!("let two_sum (_nums : int array) (_target : int) : float = {value}\n")
        },
        text: || "let two_sum (_nums : int array) (_target : int) : string = \"a\\xff\"\n".into(),
        hoards: "let two_sum (_nums : int array) (_target : int) : int array =\n  let hoard = Array.make (300 lsl 17) 1 in\n  [| hoard.(5) - 1; 1 |]\n",
    };

    const ODIN: Lang = Lang {
        ext: "odin",
        exits: |code| {
            format!("package solution\n\nimport \"core:os\"\n\ntwo_sum :: proc(nums: []int, target: int) -> []int {{\n\tos.exit({code})\n}}\n")
        },
        float: |expr| {
            let value = match expr {
                "nan" => "math.nan_f64()",
                "inf" => "math.inf_f64(1)",
                _ => "math.inf_f64(-1)",
            };
            format!("package solution\n\nimport \"core:math\"\n\ntwo_sum :: proc(nums: []int, target: int) -> f64 {{\n\treturn {value}\n}}\n")
        },
        text: || {
            "package solution\n\ntwo_sum :: proc(nums: []int, target: int) -> string {\n\treturn \"a\\xff\"\n}\n".into()
        },
        hoards: "package solution\n\ntwo_sum :: proc(nums: []int, target: int) -> []int {\n\thoard := make([]u8, 300 << 20)\n\tfor i := 0; i < len(hoard); i += 4096 {\n\t\thoard[i] = 1\n\t}\n\tanswer := make([]int, 2)\n\tanswer[0], answer[1] = int(hoard[0]) - 1, 1\n\treturn answer\n}\n",
    };

    /// Writes `source` as an answer file of `lang` in a folder of its own.
    fn answer_file(tag: &str, lang: &Lang, source: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("whlah-ending-{}-{tag}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("answer.{}", lang.ext));
        fs::write(&file, source).unwrap();
        file
    }

    /// Makes Two Sum a problem that returns `returns`, with one test expecting `expected`.
    fn returning(returns: &'static str, expected: Value) -> impl FnOnce(&mut Value, &mut Value) {
        move |problem, tests| {
            problem["signature"]["returns"] = json!(returns);
            problem["comparison"] = json!({"mode": "exact"});
            tests["tests"] = json!([{"input": {"nums": [2, 7], "target": 9}, "output": expected}]);
        }
    }

    /// Every code an answer may choose that Docker, a shell or the harness also uses is the
    /// answer's own Runtime Error, with the attempt recorded; NaN, infinity and text that is
    /// not valid UTF-8 are a Wrong Answer showing what was returned; memory over the limit is a
    /// Memory Limit even when the program is not killed for it.
    fn endings(backend: &dyn Backend, lang: &Lang) {
        let ext = lang.ext;
        for code in [111, 125, 126, 127] {
            let file = answer_file(&format!("{ext}-{code}"), lang, &(lang.exits)(code));
            check_file(backend, &format!("{ext}-exit{code}"), &file, |v| {
                assert!(
                    matches!(&v, Verdict::RuntimeError { test: 1, message, .. }
                        if message.contains(&format!("exited by itself with status {code}"))),
                    "exit {code}: {v:?}"
                )
            });
            let _ = fs::remove_dir_all(file.parent().unwrap());
        }
        for (expr, shown) in [("nan", "NaN"), ("inf", "Infinity"), ("-inf", "-Infinity")] {
            let file = answer_file(&format!("{ext}-{expr}"), lang, &(lang.float)(expr));
            check_changed(
                backend,
                &format!("{ext}-{expr}"),
                &file,
                returning("float", json!(0.5)),
                |v| {
                    assert!(
                        matches!(&v, Verdict::WrongAnswer { test: 1, got, .. } if got == &json!(shown)),
                        "{expr}: {v:?}"
                    )
                },
            );
            let _ = fs::remove_dir_all(file.parent().unwrap());
        }
        let problem = problem::load(&root().join("schema/examples/0001-two-sum")).unwrap();
        let language = language::of_file(Path::new(&format!("answer.{ext}"))).unwrap();
        let starter = (language.adapter().unwrap().starter)(&problem).unwrap();
        let file = answer_file(&format!("{ext}-starter"), lang, &starter);
        check_file(backend, &format!("{ext}-starter"), &file, |v| {
            assert!(
                matches!(
                    &v,
                    Verdict::RuntimeError { .. } | Verdict::WrongAnswer { .. }
                ),
                "untouched starter: {v:?}"
            )
        });
        let _ = fs::remove_dir_all(file.parent().unwrap());
        // The answer is right (the first test expects [0, 1]), so only its memory is wrong.
        let file = answer_file(&format!("{ext}-hoards"), lang, lang.hoards);
        check_file(backend, &format!("{ext}-hoards"), &file, |v| {
            assert!(
                matches!(&v, Verdict::MemoryLimit { test: 1, .. }),
                "300 MB: {v:?}"
            )
        });
        let _ = fs::remove_dir_all(file.parent().unwrap());
        let file = answer_file(&format!("{ext}-text"), lang, &(lang.text)());
        check_changed(
            backend,
            &format!("{ext}-text"),
            &file,
            returning("string", json!("ab")),
            |v| {
                assert!(
                    matches!(&v, Verdict::WrongAnswer { test: 1, got, .. } if got.is_string()),
                    "text: {v:?}"
                )
            },
        );
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }

    /// A harness that cannot use the tests still says so, whatever status an answer may choose.
    fn broken_tests_are_a_harness_failure(backend: &dyn Backend, lang: &Lang) {
        let file = variant_file(lang);
        let (home, user) = setup_with("harness", &file, |_, tests| {
            tests["tests"] = json!(["not a test"]);
        });
        let error = test_in(backend, &home, &user, 1).unwrap_err();
        assert!(error.contains("the harness failed"), "{error}");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    /// The accepted reference of the language of `lang`.
    fn variant_file(lang: &Lang) -> PathBuf {
        let dir = match lang.ext {
            "py" => "python",
            "rs" => "rust",
            "cpp" => "cpp",
            "hs" => "haskell",
            "ml" => "ocaml",
            _ => "odin",
        };
        adapter_variant(dir, lang.ext, "accepted")
    }

    macro_rules! ending_tests {
        ($($lang:ident, $docker:ident, $local:ident);* $(;)?) => {$(
            #[test]
            #[ignore = "needs Docker running"]
            fn $docker() {
                endings(&Docker, &$lang);
                broken_tests_are_a_harness_failure(&Docker, &$lang);
            }

            #[test]
            #[ignore = "needs the toolchain of the language"]
            fn $local() {
                endings(&Local, &$lang);
                broken_tests_are_a_harness_failure(&Local, &$lang);
            }
        )*};
    }

    ending_tests! {
        ODIN, odin_endings_in_docker, odin_endings_without_a_container;
        PYTHON, python_endings_in_docker, python_endings_without_a_container;
        RUST, rust_endings_in_docker, rust_endings_without_a_container;
        CPP, cpp_endings_in_docker, cpp_endings_without_a_container;
        HASKELL, haskell_endings_in_docker, haskell_endings_without_a_container;
        OCAML, ocaml_endings_in_docker, ocaml_endings_without_a_container;
    }
}
