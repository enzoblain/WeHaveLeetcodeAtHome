// Static part of the Rust harness for `whlah test`; the CLI writes it as
// `whlah_runtime.rs` next to the answer and a generated `main.rs` that includes it.
// Only the standard library is used: nothing is downloaded to build an answer.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::{BufRead as _, Write as _};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

// Node types, as LeetCode defines them: the answer only names them.

/// Definition for singly-linked list.
#[derive(PartialEq, Eq, Clone, Debug)]
pub struct ListNode {
    pub val: i64,
    pub next: Option<Box<ListNode>>,
}

impl ListNode {
    #[inline]
    pub fn new(val: i64) -> Self {
        ListNode { next: None, val }
    }
}

/// Definition for a binary tree node.
#[derive(Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub val: i64,
    pub left: Option<Rc<RefCell<TreeNode>>>,
    pub right: Option<Rc<RefCell<TreeNode>>>,
}

impl TreeNode {
    #[inline]
    pub fn new(val: i64) -> Self {
        TreeNode {
            val,
            left: None,
            right: None,
        }
    }
}

/// What the answer module sees without importing it, as on LeetCode.
pub mod whlah_prelude {
    pub use super::{ListNode, TreeNode};
    pub use std::cell::RefCell;
    pub use std::rc::Rc;
}

// Memory: every allocation of the program goes through this counter, so the peak of a
// test is exact and does not depend on how the system allocator reuses pages.

static WHLAH_LIVE: AtomicUsize = AtomicUsize::new(0);
static WHLAH_PEAK: AtomicUsize = AtomicUsize::new(0);

struct WhlahCounting;

fn whlah_grow(bytes: usize) {
    let live = WHLAH_LIVE.fetch_add(bytes, Ordering::Relaxed) + bytes;
    WHLAH_PEAK.fetch_max(live, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for WhlahCounting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            whlah_grow(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            whlah_grow(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        WHLAH_LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            WHLAH_LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
            whlah_grow(new_size);
        }
        p
    }
}

#[global_allocator]
static WHLAH_ALLOCATOR: WhlahCounting = WhlahCounting;

/// The result of one test: its output as JSON text, the time of the call and the peak of
/// the memory allocated during it.
pub struct WhlahOutcome {
    pub text: String,
    pub ns: u128,
    pub kb: usize,
}

/// Where the result lines go: a copy of the real standard output.
static WHLAH_RESULTS: OnceLock<std::fs::File> = OnceLock::new();

fn whlah_write(line: &str) {
    let written = WHLAH_RESULTS
        .get()
        .map(|mut results| results.write_all(line.as_bytes()));
    if !matches!(written, Some(Ok(()))) {
        whlah_bad_tests("cannot write the results");
    }
}

/// Times `call` and measures the memory it allocates, then writes its result with
/// `write`, outside the measure. What was alive before (inputs, leaks of earlier tests)
/// is not counted. The inputs are ready here: a marker line tells the CLI, whose clock
/// starts there, so reading them is never part of the answer's time.
pub fn whlah_measure<R>(
    call: impl FnOnce() -> R,
    write: impl FnOnce(&R, &mut String),
) -> WhlahOutcome {
    whlah_write("whlah-loaded\n");
    let before = WHLAH_LIVE.load(Ordering::Relaxed);
    WHLAH_PEAK.store(before, Ordering::Relaxed);
    let started = Instant::now();
    let result = call();
    let ns = started.elapsed().as_nanos();
    let peak = WHLAH_PEAK.load(Ordering::Relaxed);
    let mut text = String::new();
    write(&result, &mut text);
    // Dropping a large result is the answer's cost, but not part of its time.
    drop(result);
    // Rounded up: a test that allocates anything shows at least 1 KB.
    let kb = (peak.saturating_sub(before) + 1023) / 1024;
    WhlahOutcome { text, ns, kb }
}

// JSON: a small reader for the tests file. Numbers keep their text, so integers stay
// exact whatever their size.

#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// The value of `key` in an object.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

struct WhlahParser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl WhlahParser<'_> {
    fn fail<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} at byte {}", self.at))
    }

    fn skip_space(&mut self) {
        while self.at < self.bytes.len()
            && matches!(self.bytes[self.at], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip_space();
        if self.bytes.get(self.at) == Some(&byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(value)
        } else {
            self.fail("unexpected word")
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip_space();
        match self.bytes.get(self.at) {
            None => self.fail("unexpected end"),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.value()?);
                    if self.eat(b']') {
                        return Ok(Json::Arr(items));
                    }
                    if !self.eat(b',') {
                        return self.fail("expected `,` or `]`");
                    }
                }
            }
            Some(b'{') => {
                self.at += 1;
                let mut fields = Vec::new();
                if self.eat(b'}') {
                    return Ok(Json::Obj(fields));
                }
                loop {
                    self.skip_space();
                    if self.bytes.get(self.at) != Some(&b'"') {
                        return self.fail("expected a key");
                    }
                    let key = self.string()?;
                    if !self.eat(b':') {
                        return self.fail("expected `:`");
                    }
                    fields.push((key, self.value()?));
                    if self.eat(b'}') {
                        return Ok(Json::Obj(fields));
                    }
                    if !self.eat(b',') {
                        return self.fail("expected `,` or `}`");
                    }
                }
            }
            Some(b'-' | b'0'..=b'9') => {
                let start = self.at;
                while self.at < self.bytes.len()
                    && matches!(
                        self.bytes[self.at],
                        b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                    )
                {
                    self.at += 1;
                }
                let text = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or("");
                Ok(Json::Num(text.to_string()))
            }
            Some(_) => self.fail("unexpected character"),
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .bytes
            .get(self.at..self.at + 4)
            .ok_or("cut \\u escape")?;
        let text = std::str::from_utf8(digits).map_err(|e| e.to_string())?;
        self.at += 4;
        u32::from_str_radix(text, 16).map_err(|e| e.to_string())
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let Some(&byte) = self.bytes.get(self.at) else {
                return self.fail("unterminated string");
            };
            self.at += 1;
            match byte {
                b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
                b'\\' => {
                    let Some(&escape) = self.bytes.get(self.at) else {
                        return self.fail("unterminated string");
                    };
                    self.at += 1;
                    let c = match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code)
                                && self.bytes[self.at..].starts_with(b"\\u")
                            {
                                self.at += 2;
                                let low = self.hex4()?;
                                code = 0x10000
                                    + ((code - 0xD800) << 10)
                                    + (low.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(code).unwrap_or('\u{FFFD}')
                        }
                        _ => return self.fail("bad escape"),
                    };
                    let mut buffer = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
                other => out.push(other),
            }
        }
    }
}

/// Parses a whole JSON document.
pub fn whlah_parse(text: &str) -> Result<Json, String> {
    let mut parser = WhlahParser {
        bytes: text.as_bytes(),
        at: 0,
    };
    let value = parser.value()?;
    parser.skip_space();
    if parser.at != parser.bytes.len() {
        return parser.fail("trailing characters");
    }
    Ok(value)
}

/// A value of the answer's type made from its JSON form in the tests.
pub trait WhlahFrom: Sized {
    fn whlah_from(json: &Json) -> Result<Self, String>;
}

/// A value of the answer's type written as JSON.
pub trait WhlahTo {
    fn whlah_to(&self, out: &mut String);
}

fn whlah_expected<T>(what: &str, json: &Json) -> Result<T, String> {
    let mut shown = format!("{json:?}");
    shown.truncate(80);
    Err(format!("expected {what}, got {shown}"))
}

impl WhlahFrom for i64 {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        match json {
            Json::Num(text) => text.parse().or_else(|_| whlah_expected("an integer", json)),
            _ => whlah_expected("an integer", json),
        }
    }
}

impl WhlahFrom for f64 {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        match json {
            Json::Num(text) => text.parse().or_else(|_| whlah_expected("a number", json)),
            _ => whlah_expected("a number", json),
        }
    }
}

impl WhlahFrom for bool {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        match json {
            Json::Bool(b) => Ok(*b),
            _ => whlah_expected("a boolean", json),
        }
    }
}

impl WhlahFrom for String {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        match json {
            Json::Str(s) => Ok(s.clone()),
            _ => whlah_expected("a string", json),
        }
    }
}

impl<T: WhlahFrom> WhlahFrom for Vec<T> {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        match json {
            Json::Arr(items) => items.iter().map(T::whlah_from).collect(),
            _ => whlah_expected("an array", json),
        }
    }
}

impl WhlahFrom for Option<Box<ListNode>> {
    fn whlah_from(json: &Json) -> Result<Self, String> {
        let values: Vec<i64> = WhlahFrom::whlah_from(json)?;
        let mut head = None;
        for &val in values.iter().rev() {
            head = Some(Box::new(ListNode { val, next: head }));
        }
        Ok(head)
    }
}

impl WhlahFrom for Option<Rc<RefCell<TreeNode>>> {
    /// A tree from its level-order array, `null` marking missing children.
    fn whlah_from(json: &Json) -> Result<Self, String> {
        let Json::Arr(items) = json else {
            return whlah_expected("an array", json);
        };
        let value = |item: &Json| -> Result<Option<i64>, String> {
            match item {
                Json::Null => Ok(None),
                other => i64::whlah_from(other).map(Some),
            }
        };
        let Some(first) = items.first().map(value).transpose()?.flatten() else {
            return Ok(None);
        };
        let root = Rc::new(RefCell::new(TreeNode::new(first)));
        let mut parents = std::collections::VecDeque::from([Rc::clone(&root)]);
        let mut i = 1;
        while i < items.len() {
            let Some(parent) = parents.pop_front() else {
                break;
            };
            for left in [true, false] {
                if let Some(Some(val)) = items.get(i).map(value).transpose()? {
                    let child = Rc::new(RefCell::new(TreeNode::new(val)));
                    parents.push_back(Rc::clone(&child));
                    let mut node = parent.borrow_mut();
                    if left {
                        node.left = Some(child);
                    } else {
                        node.right = Some(child);
                    }
                }
                i += 1;
            }
        }
        Ok(Some(root))
    }
}

impl WhlahTo for i64 {
    fn whlah_to(&self, out: &mut String) {
        let _ = write!(out, "{self}");
    }
}

impl WhlahTo for f64 {
    fn whlah_to(&self, out: &mut String) {
        if self.is_finite() {
            let _ = write!(out, "{self:?}");
        } else if self.is_nan() {
            out.push_str("\"NaN\"");
        } else {
            out.push_str(if *self > 0.0 { "\"Infinity\"" } else { "\"-Infinity\"" });
        }
    }
}

impl WhlahTo for bool {
    fn whlah_to(&self, out: &mut String) {
        out.push_str(if *self { "true" } else { "false" });
    }
}

impl WhlahTo for String {
    fn whlah_to(&self, out: &mut String) {
        out.push('"');
        // Read as bytes: a `String` made with `from_utf8_unchecked` may hold bytes that are not
        // UTF-8, which `chars` must not be asked to decode. They become U+FFFD, never expected.
        for c in String::from_utf8_lossy(self.as_bytes()).chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    let _ = write!(out, "\\u{:04x}", c as u32);
                }
                c => out.push(c),
            }
        }
        out.push('"');
    }
}

impl<T: WhlahTo> WhlahTo for Vec<T> {
    fn whlah_to(&self, out: &mut String) {
        out.push('[');
        for (i, item) in self.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            item.whlah_to(out);
        }
        out.push(']');
    }
}

/// Above this many nodes a returned list or tree is taken for a cycle.
const WHLAH_MAX_NODES: usize = 50_000_000;

impl WhlahTo for Option<Box<ListNode>> {
    /// An empty list is an empty array, as in the tests.
    fn whlah_to(&self, out: &mut String) {
        out.push('[');
        let mut node = self.as_deref();
        let mut first = true;
        while let Some(n) = node {
            if !first {
                out.push(',');
            }
            first = false;
            n.val.whlah_to(out);
            node = n.next.as_deref();
        }
        out.push(']');
    }
}

impl WhlahTo for Option<Rc<RefCell<TreeNode>>> {
    /// Level order with `null` gaps, trailing ones cut; an empty tree is `[]`.
    fn whlah_to(&self, out: &mut String) {
        let mut items: Vec<Option<i64>> = Vec::new();
        let mut level: Vec<Option<Rc<RefCell<TreeNode>>>> = vec![self.clone()];
        while !level.is_empty() {
            let mut following = Vec::new();
            for node in &level {
                match node {
                    None => items.push(None),
                    Some(n) => {
                        let n = n.borrow();
                        items.push(Some(n.val));
                        following.push(n.left.clone());
                        following.push(n.right.clone());
                    }
                }
            }
            if items.len() > WHLAH_MAX_NODES {
                panic!("the returned tree does not end (a cycle?)");
            }
            level = if following.iter().any(Option::is_some) {
                following
            } else {
                Vec::new()
            };
        }
        while items.last() == Some(&None) {
            items.pop();
        }
        out.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            match item {
                None => out.push_str("null"),
                Some(v) => v.whlah_to(out),
            }
        }
        out.push(']');
    }
}

/// The argument `name` of a function test.
pub fn whlah_arg<T: WhlahFrom>(input: &Json, name: &str) -> Result<T, String> {
    let value = input
        .get(name)
        .ok_or_else(|| format!("the input has no `{name}`"))?;
    T::whlah_from(value).map_err(|e| format!("`{name}`: {e}"))
}

/// Checks that operation `op` of a design test has `count` arguments.
pub fn whlah_arity(args: &[Json], count: usize, op: &str) -> Result<(), String> {
    if args.len() == count {
        Ok(())
    } else {
        Err(format!("{op} takes {count} arguments, got {}", args.len()))
    }
}

/// Argument `index` of operation `op` of a design test.
pub fn whlah_op_arg<T: WhlahFrom>(args: &[Json], index: usize, op: &str) -> Result<T, String> {
    let value = args
        .get(index)
        .ok_or_else(|| format!("{op} needs argument {index}"))?;
    T::whlah_from(value).map_err(|e| format!("{op}: {e}"))
}

/// The operations and their arguments of a design test, checked against the class name.
pub fn whlah_operations<'a>(
    input: &'a Json,
    class: &str,
) -> Result<Vec<(&'a str, &'a [Json])>, String> {
    let (Some(Json::Arr(ops)), Some(Json::Arr(args))) =
        (input.get("operations"), input.get("arguments"))
    else {
        return Err("a design test needs `operations` and `arguments`".into());
    };
    if ops.len() != args.len() || ops.is_empty() {
        return Err("`operations` and `arguments` differ in length".into());
    }
    let mut out = Vec::with_capacity(ops.len());
    for (i, (op, arg)) in ops.iter().zip(args).enumerate() {
        let (Json::Str(op), Json::Arr(arg)) = (op, arg) else {
            return Err(format!("operation {i} is malformed"));
        };
        if (i == 0) != (op == class) {
            return Err(format!(
                "operation {i} is `{op}`: the class must be made first, and once"
            ));
        }
        out.push((op.as_str(), arg.as_slice()));
    }
    Ok(out)
}

extern "C" {
    fn dup(fd: i32) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
}

/// A test the harness cannot read: exit status 111, the CLI's own error.
fn whlah_bad_tests(message: &str) -> ! {
    eprintln!("whlah harness: {message}\nwhlah-harness-failure");
    std::process::exit(111)
}

/// The tests file, read one test at a time so that only the running one is in memory: the
/// CLI writes `{"tests":[`, each test on a line of its own (all but the last end with a
/// comma), then `]}`.
struct WhlahTests(std::io::BufReader<std::fs::File>);

impl WhlahTests {
    fn open(path: &str) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut tests = WhlahTests(std::io::BufReader::new(file));
        if tests.line()? != "{\"tests\":[" {
            return Err("the tests file does not start with `tests`".into());
        }
        Ok(tests)
    }

    fn line(&mut self) -> Result<String, String> {
        let mut line = String::new();
        match self.0.read_line(&mut line) {
            Ok(0) => return Err("the tests file is cut".into()),
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        if line.ends_with('\n') {
            line.pop();
        }
        Ok(line)
    }

    /// The next test, or `None` after the last one.
    fn next(&mut self) -> Result<Option<Json>, String> {
        let line = self.line()?;
        if line == "]}" {
            return Ok(None);
        }
        whlah_parse(line.strip_suffix(',').unwrap_or(&line)).map(Some)
    }
}

/// Runs every test of the file named on the command line through `case`, printing one
/// JSON line per test (`{"test":0,"output":...,"ns":...,"kb":...}`).
///
/// `case` reads a test's input, then calls the answer through [`whlah_measure`].
pub fn whlah_main(case: fn(&Json) -> Result<WhlahOutcome, String>) {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        whlah_bad_tests("usage: harness <tests.json>");
    }
    let mut tests = WhlahTests::open(&args[1])
        .unwrap_or_else(|e| whlah_bad_tests(&format!("cannot read {}: {e}", args[1])));
    // The answer's printing goes to stderr so it never mixes with the results, which
    // keep a copy of the real standard output.
    let results = unsafe {
        let fd = dup(1);
        if fd < 0 || dup2(2, 1) < 0 {
            whlah_bad_tests("cannot redirect the standard output");
        }
        <std::fs::File as std::os::unix::io::FromRawFd>::from_raw_fd(fd)
    };
    let _ = WHLAH_RESULTS.set(results);
    // A panic shows where and why, without the backtrace note.
    std::panic::set_hook(Box::new(|info| eprintln!("{info}")));
    // Recursive answers on deep lists and trees need a large stack.
    let worker = std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || {
            for i in 0.. {
                let Some(test) = tests
                    .next()
                    .unwrap_or_else(|e| whlah_bad_tests(&format!("test {i}: {e}")))
                else {
                    break;
                };
                let input = test
                    .get("input")
                    .unwrap_or_else(|| whlah_bad_tests(&format!("test {i} has no input")));
                let outcome =
                    case(input).unwrap_or_else(|e| whlah_bad_tests(&format!("test {i}: {e}")));
                whlah_write(&format!(
                    "{{\"test\":{i},\"output\":{},\"ns\":{},\"kb\":{}}}\n",
                    outcome.text, outcome.ns, outcome.kb
                ));
            }
        })
        .unwrap_or_else(|e| whlah_bad_tests(&format!("cannot start the answer's thread: {e}")));
    if worker.join().is_err() {
        // The panic hook has printed the message.
        std::process::exit(1);
    }
}
