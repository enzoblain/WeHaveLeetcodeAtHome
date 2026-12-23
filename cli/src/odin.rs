//! The Odin adapter: turns a neutral signature into the Odin starter file, and the
//! harness entry file that is assembled with it in the build folder.
//!
//! The conventions (package name, naming, types, design problems) are described in
//! `adapters/odin/README.md`; the harness relies on them.

use crate::problem::{Param, Problem, Signature};

/// Package shared by the answer file and the harness.
pub const PACKAGE: &str = "solution";

/// Definition of `ListNode`, written into the starter file when the signature uses it.
const LIST_NODE: &str = "ListNode :: struct {\n\tval:  int,\n\tnext: ^ListNode,\n}\n";

/// Definition of `TreeNode`, written into the starter file when the signature uses it.
const TREE_NODE: &str =
    "TreeNode :: struct {\n\tval:   int,\n\tleft:  ^TreeNode,\n\tright: ^TreeNode,\n}\n";

/// Names that cannot be used as identifiers: Odin keywords, plus the built-in types
/// and procedures a solution needs, which a parameter of the same name would hide.
const RESERVED: &[&str] = &[
    // Keywords.
    "asm",
    "auto_cast",
    "bit_field",
    "bit_set",
    "break",
    "case",
    "cast",
    "context",
    "continue",
    "defer",
    "distinct",
    "do",
    "dynamic",
    "else",
    "enum",
    "fallthrough",
    "false",
    "for",
    "foreign",
    "if",
    "import",
    "in",
    "map",
    "matrix",
    "nil",
    "not_in",
    "or_break",
    "or_continue",
    "or_else",
    "or_return",
    "package",
    "proc",
    "return",
    "struct",
    "switch",
    "transmute",
    "true",
    "typeid",
    "union",
    "using",
    "when",
    "where",
    // Built-in types.
    "any",
    "bool",
    "byte",
    "cstring",
    "f16",
    "f32",
    "f64",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "int",
    "rawptr",
    "rune",
    "string",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "uint",
    "uintptr",
    // Built-in procedures.
    "abs",
    "append",
    "cap",
    "clamp",
    "copy",
    "delete",
    "free",
    "len",
    "make",
    "max",
    "min",
    "new",
    "size_of",
    // Used by the generated code itself.
    "main",
    "result",
    "this",
];

/// Converts a LeetCode name (`twoSum`, `LRUCache`, `isValidBST`) to snake_case
/// (`two_sum`, `lru_cache`, `is_valid_bst`), the Odin naming convention.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            let boundary = prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_lower);
            if boundary && !out.ends_with('_') {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The Odin identifier for a LeetCode name: snake_case, with `_` appended when it
/// would clash with a keyword or a built-in.
pub fn identifier(name: &str) -> String {
    let snake = snake_case(name);
    if RESERVED.contains(&snake.as_str()) {
        format!("{snake}_")
    } else {
        snake
    }
}

/// The Odin type of a neutral type: `int`, `f64`, `bool`, `string`, `^ListNode`,
/// `^TreeNode`, `[]T` for `list<T>`.
///
/// Errors on a type outside the normalized format.
pub fn odin_type(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral
        .strip_prefix("list<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        return Ok(format!("[]{}", odin_type(inner)?));
    }
    match neutral {
        "int" => Ok("int".into()),
        "float" => Ok("f64".into()),
        "bool" => Ok("bool".into()),
        "string" => Ok("string".into()),
        "ListNode" => Ok("^ListNode".into()),
        "TreeNode" => Ok("^TreeNode".into()),
        other => Err(format!("unsupported type `{other}`")),
    }
}

/// The ` -> T` part of a procedure header, empty for `void`.
fn result_type(returns: &str) -> Result<String, String> {
    if returns == "void" {
        Ok(String::new())
    } else {
        Ok(format!(" -> {}", odin_type(returns)?))
    }
}

/// `name: T, ...` for the parameters, with named or blank (`_`) names.
fn param_list(params: &[Param], named: bool) -> Result<String, String> {
    params
        .iter()
        .map(|p| {
            let name = if named {
                identifier(&p.name)
            } else {
                "_".into()
            };
            Ok(format!("{name}: {}", odin_type(&p.ty)?))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(|v| v.join(", "))
}

/// One Odin procedure the harness calls: its name and its type.
struct Procedure {
    name: String,
    /// The procedure type with blank parameter names, as the harness pins it.
    pinned: String,
    /// The full declaration with an empty body, as the starter file shows it.
    declaration: String,
}

fn procedure(
    name: String,
    receiver: Option<&str>,
    params: &[Param],
    returns: &str,
) -> Result<Procedure, String> {
    let result = result_type(returns)?;
    let receiver_named = receiver.map(|r| format!("this: ^{r}"));
    let receiver_blank = receiver.map(|r| format!("_: ^{r}"));
    let join = |first: Option<String>, rest: String| match (first, rest.is_empty()) {
        (Some(f), true) => f,
        (Some(f), false) => format!("{f}, {rest}"),
        (None, _) => rest,
    };
    let named = join(receiver_named, param_list(params, true)?);
    let blank = join(receiver_blank, param_list(params, false)?);
    let body = if returns == "void" {
        "{\n}\n".to_string()
    } else {
        "{\n\treturn {}\n}\n".to_string()
    };
    Ok(Procedure {
        declaration: format!("{name} :: proc({named}){result} {body}"),
        pinned: format!("proc({blank}){result}"),
        name,
    })
}

/// Every type the signature mentions.
fn types(signature: &Signature) -> Vec<&str> {
    match signature {
        Signature::Function {
            params, returns, ..
        } => params
            .iter()
            .map(|p| p.ty.as_str())
            .chain([returns.as_str()])
            .collect(),
        Signature::Design {
            constructor,
            methods,
            ..
        } => constructor
            .params
            .iter()
            .chain(methods.iter().flat_map(|m| m.params.iter()))
            .map(|p| p.ty.as_str())
            .chain(methods.iter().map(|m| m.returns.as_str()))
            .collect(),
    }
}

/// The node structs the signature needs, in a fixed order.
fn node_definitions(signature: &Signature) -> Vec<&'static str> {
    let used = types(signature);
    let mut defs = Vec::new();
    if used.iter().any(|t| t.contains("ListNode")) {
        defs.push(LIST_NODE);
    }
    if used.iter().any(|t| t.contains("TreeNode")) {
        defs.push(TREE_NODE);
    }
    defs
}

/// Name of the procedure that builds a design object: `<class>_create`.
fn constructor_name(class_name: &str) -> String {
    format!("{}_create", snake_case(class_name))
}

/// The procedures the solution must define, with the struct of a design problem.
///
/// Errors on an unsupported type or when two procedures would get the same name.
fn procedures(signature: &Signature) -> Result<(Option<String>, Vec<Procedure>), String> {
    let (struct_name, procs) = match signature {
        Signature::Function {
            name,
            params,
            returns,
            ..
        } => (
            None,
            vec![procedure(identifier(name), None, params, returns)?],
        ),
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            let ctor_result = format!(" -> ^{class_name}");
            let ctor_named = param_list(&constructor.params, true)?;
            let ctor_blank = param_list(&constructor.params, false)?;
            let ctor = Procedure {
                name: constructor_name(class_name),
                pinned: format!("proc({ctor_blank}){ctor_result}"),
                declaration: format!(
                    "{} :: proc({ctor_named}){ctor_result} {{\n\tthis := new({class_name})\n\treturn this\n}}\n",
                    constructor_name(class_name)
                ),
            };
            let mut procs = vec![ctor];
            for m in methods {
                let name = format!("{}_{}", snake_case(class_name), snake_case(&m.name));
                procs.push(procedure(name, Some(class_name), &m.params, &m.returns)?);
            }
            (Some(class_name.clone()), procs)
        }
    };
    let mut names: Vec<&str> = procs.iter().map(|p| p.name.as_str()).collect();
    names.extend(["ListNode", "TreeNode"]);
    names.extend(struct_name.as_deref());
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() != names.len() {
        return Err("two Odin declarations would get the same name".into());
    }
    Ok((struct_name, procs))
}

/// The starter file of a problem: the package line, a header, the node structs it
/// uses, and an empty procedure (or struct and procedures) to fill in.
///
/// Errors on a signature the adapter cannot translate.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let (struct_name, procs) = procedures(&problem.signature)?;
    let mut out = format!(
        "package {PACKAGE}\n\n// {}. {} ({})\n// Statement: whlah show {}\n",
        problem.id, problem.title, problem.difficulty, problem.id
    );
    if let Signature::Function {
        mutates: Some(param),
        ..
    } = &problem.signature
    {
        out.push_str(&format!(
            "// Modify `{}` in place: its value after the call is the answer.\n",
            identifier(param)
        ));
    }
    let nodes = node_definitions(&problem.signature);
    if !nodes.is_empty() {
        out.push_str("\n// Provided by whlah: the harness builds and reads these nodes.\n");
        for def in nodes {
            out.push('\n');
            out.push_str(def);
        }
    }
    if let Some(name) = struct_name {
        out.push_str(&format!("\n{name} :: struct {{\n}}\n"));
    }
    for p in procs {
        out.push('\n');
        out.push_str(&p.declaration);
    }
    Ok(out)
}

/// The Odin target of the container, which has the architecture of the host. Odin's own
/// detection picks x86-64 in the arm64 image and fails at link time, so it is given explicitly.
pub fn container_target() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "-target:linux_arm64"
    } else {
        "-target:linux_amd64"
    }
}

/// The harness runtime shared by every problem: JSON conversion helpers that the
/// generated `main` relies on. It goes next to the answer file and `main.odin`.
pub const RUNTIME: &str = include_str!("../../adapters/odin/harness/runtime.odin");

/// `whlah_a<i> := whlah_decode(<json>, T)` lines for the parameters, read by name
/// from `whlah_input` (functions) or by position from `whlah_args` (design calls).
fn decode_params(params: &[Param], by_name: bool, indent: &str) -> Result<String, String> {
    let mut out = String::new();
    for (i, p) in params.iter().enumerate() {
        let ty = odin_type(&p.ty)?;
        let value = if by_name {
            format!("whlah_input[{:?}]", p.name)
        } else {
            format!("whlah_args[{i}]")
        };
        out.push_str(&format!(
            "{indent}whlah_a{i} := whlah_decode({value}, {ty})\n"
        ));
    }
    Ok(out)
}

/// The argument list `whlah_a0, whlah_a1, ...`, after `first` when given.
fn call_args(first: Option<&str>, count: usize) -> String {
    first
        .map(String::from)
        .into_iter()
        .chain((0..count).map(|i| format!("whlah_a{i}")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The body of the test loop: decode the inputs, call the solution, emit the output.
fn test_body(signature: &Signature) -> Result<String, String> {
    let mut out = String::new();
    match signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            out.push_str("\t\twhlah_input: json.Object = whlah_input_of(whlah_test)\n");
            out.push_str(&decode_params(params, true, "\t\t")?);
            let call = format!("{}({})", identifier(name), call_args(None, params.len()));
            out.push_str("\t\twhlah_loaded()\n\t\twhlah_start := time.now()\n");
            let shown = match mutates {
                Some(param) => {
                    let i = params
                        .iter()
                        .position(|p| &p.name == param)
                        .ok_or_else(|| format!("`mutates` names an unknown parameter `{param}`"))?;
                    out.push_str(&format!("\t\t{call}\n"));
                    format!("whlah_a{i}")
                }
                None if returns == "void" => {
                    return Err("a void function must name the parameter it mutates".into());
                }
                None => {
                    out.push_str(&format!("\t\twhlah_result := {call}\n"));
                    "whlah_result".to_string()
                }
            };
            out.push_str("\t\twhlah_elapsed := whlah_finished(whlah_start)\n");
            out.push_str(&format!(
                "\t\twhlah_emit(whlah_i, whlah_encode({shown}), whlah_elapsed)\n"
            ));
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            out.push_str("\t\twhlah_input: json.Object = whlah_input_of(whlah_test)\n");
            out.push_str("\t\twhlah_ops := whlah_input[\"operations\"].(json.Array)\n");
            out.push_str("\t\twhlah_all_args := whlah_input[\"arguments\"].(json.Array)\n");
            out.push_str("\t\twhlah_outputs := make(json.Array, len(whlah_ops))\n");
            out.push_str(&format!("\t\twhlah_object: ^{class_name}\n"));
            out.push_str("\t\twhlah_loaded()\n\t\twhlah_start := time.now()\n");
            out.push_str("\t\tfor whlah_op, whlah_k in whlah_ops {\n");
            out.push_str("\t\t\twhlah_args := whlah_all_args[whlah_k].(json.Array)\n");
            out.push_str("\t\t\t_ = whlah_args\n");
            out.push_str("\t\t\tswitch whlah_op.(json.String) {\n");
            out.push_str(&format!("\t\t\tcase {class_name:?}:\n"));
            out.push_str(&decode_params(&constructor.params, false, "\t\t\t\t")?);
            out.push_str(&format!(
                "\t\t\t\twhlah_object = {}({})\n\t\t\t\twhlah_outputs[whlah_k] = json.Null{{}}\n",
                constructor_name(class_name),
                call_args(None, constructor.params.len())
            ));
            for m in methods {
                let proc_name = format!("{}_{}", snake_case(class_name), snake_case(&m.name));
                out.push_str(&format!("\t\t\tcase {:?}:\n", m.name));
                out.push_str(&decode_params(&m.params, false, "\t\t\t\t")?);
                let call = format!(
                    "{proc_name}({})",
                    call_args(Some("whlah_object"), m.params.len())
                );
                if m.returns == "void" {
                    out.push_str(&format!(
                        "\t\t\t\t{call}\n\t\t\t\twhlah_outputs[whlah_k] = json.Null{{}}\n"
                    ));
                } else {
                    out.push_str(&format!(
                        "\t\t\t\twhlah_outputs[whlah_k] = whlah_encode({call})\n"
                    ));
                }
            }
            out.push_str(
                "\t\t\tcase:\n\t\t\t\twhlah_unknown_operation(whlah_op)\n\t\t\t}\n\t\t}\n",
            );
            out.push_str("\t\twhlah_elapsed := whlah_finished(whlah_start)\n");
            out.push_str("\t\twhlah_emit(whlah_i, whlah_outputs, whlah_elapsed)\n");
        }
    }
    Ok(out)
}

/// The harness entry file assembled with the answer file and `RUNTIME` in the
/// build folder.
///
/// Its `main` reads the tests file given as first argument, calls the solution on
/// every test and prints one JSON line per test (`{"test":0,"output":...,"ns":...}`).
/// It first pins every procedure it calls to the exact type it expects, so an answer
/// whose signature drifted fails to compile with a clear error.
// Only the tests call it until `whlah test` (task 3.3) assembles the build folder.
pub fn harness(problem: &Problem) -> Result<String, String> {
    let (_, procs) = procedures(&problem.signature)?;
    let mut out = format!(
        "package {PACKAGE}\n\n// Generated by whlah for problem {}.\n\nimport \"core:encoding/json\"\nimport \"core:time\"\n\nmain :: proc() {{\n",
        problem.id
    );
    let vars: Vec<String> = (0..procs.len()).map(|i| format!("whlah_p{i}")).collect();
    for (p, var) in procs.iter().zip(&vars) {
        out.push_str(&format!("\t{var}: {} = {}\n", p.pinned, p.name));
    }
    let blanks = vec!["_"; vars.len()].join(", ");
    out.push_str(&format!("\t{blanks} = {}\n\n", vars.join(", ")));
    out.push_str("\twhlah_load()\n\tfor whlah_i := 0; ; whlah_i += 1 {\n\t\twhlah_test, whlah_more := whlah_next()\n\t\tif !whlah_more {\n\t\t\tbreak\n\t\t}\n");
    // One heap per test: memory freed during the test is reused, what the test allocates (the
    // solution's leaks included) is released before the next test unless a global still reaches
    // it, and the peak memory is measured from this point.
    out.push_str(
        "\t\twhlah_arena := whlah_begin_test()\n\t\tdefer whlah_end_test(whlah_arena)\n\t\tcontext.allocator = whlah_arena_allocator(whlah_arena)\n",
    );
    out.push_str(&test_body(&problem.signature)?);
    out.push_str("\t}\n}\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problem::{Comparison, Constructor, Method};

    fn param(name: &str, ty: &str) -> Param {
        Param {
            name: name.into(),
            ty: ty.into(),
        }
    }

    fn function(name: &str, params: Vec<Param>, returns: &str) -> Problem {
        Problem {
            id: 1,
            slug: "x".into(),
            title: "X".into(),
            difficulty: "easy".into(),
            signature: Signature::Function {
                name: name.into(),
                params,
                returns: returns.into(),
                mutates: None,
            },
            comparison: Comparison::Exact,
            limits: None,
        }
    }

    fn lru() -> Problem {
        Problem {
            id: 146,
            slug: "lru-cache".into(),
            title: "LRU Cache".into(),
            difficulty: "medium".into(),
            signature: Signature::Design {
                class_name: "LRUCache".into(),
                constructor: Constructor {
                    params: vec![param("capacity", "int")],
                },
                methods: vec![
                    Method {
                        name: "get".into(),
                        params: vec![param("key", "int")],
                        returns: "int".into(),
                    },
                    Method {
                        name: "put".into(),
                        params: vec![param("key", "int"), param("value", "int")],
                        returns: "void".into(),
                    },
                ],
            },
            comparison: Comparison::Exact,
            limits: None,
        }
    }

    #[test]
    fn names_become_snake_case() {
        assert_eq!(snake_case("twoSum"), "two_sum");
        assert_eq!(snake_case("LRUCache"), "lru_cache");
        assert_eq!(snake_case("isValidBST"), "is_valid_bst");
        assert_eq!(snake_case("minCostII"), "min_cost_ii");
        assert_eq!(snake_case("num_people"), "num_people");
        assert_eq!(snake_case("nums2"), "nums2");
        assert_eq!(snake_case("headID"), "head_id");
    }

    #[test]
    fn reserved_names_get_an_underscore() {
        assert_eq!(identifier("matrix"), "matrix_");
        assert_eq!(identifier("len"), "len_");
        assert_eq!(identifier("nums"), "nums");
    }

    #[test]
    fn neutral_types_map_to_odin() {
        assert_eq!(odin_type("int").unwrap(), "int");
        assert_eq!(odin_type("float").unwrap(), "f64");
        assert_eq!(odin_type("list<list<string>>").unwrap(), "[][]string");
        assert_eq!(odin_type("list<ListNode>").unwrap(), "[]^ListNode");
        assert_eq!(odin_type("TreeNode").unwrap(), "^TreeNode");
        assert!(odin_type("Node").is_err());
        assert!(odin_type("list<int").is_err());
    }

    #[test]
    fn two_sum_starter() {
        let p = function(
            "twoSum",
            vec![param("nums", "list<int>"), param("target", "int")],
            "list<int>",
        );
        let text = starter(&p).unwrap();
        assert!(text.starts_with("package solution\n"));
        assert!(
            text.contains("two_sum :: proc(nums: []int, target: int) -> []int {\n\treturn {}\n}\n")
        );
        assert!(!text.contains("ListNode"));
        assert!(!text.contains("main"));
    }

    #[test]
    fn node_structs_only_when_used() {
        let p = function("reverseList", vec![param("head", "ListNode")], "ListNode");
        let text = starter(&p).unwrap();
        assert!(text.contains("ListNode :: struct"));
        assert!(!text.contains("TreeNode"));
        let p = function("merge", vec![param("roots", "list<TreeNode>")], "TreeNode");
        assert!(starter(&p).unwrap().contains("TreeNode :: struct"));
    }

    #[test]
    fn void_procedures_have_no_result() {
        let mut p = function("rotate", vec![param("nums", "list<int>")], "void");
        if let Signature::Function { mutates, .. } = &mut p.signature {
            *mutates = Some("nums".into());
        }
        assert!(starter(&p).unwrap().contains("Modify `nums` in place"));
        assert!(starter(&p)
            .unwrap()
            .contains("rotate :: proc(nums: []int) {\n}\n"));
    }

    #[test]
    fn design_starter_has_a_struct_and_one_procedure_per_method() {
        let text = starter(&lru()).unwrap();
        assert!(text.contains("LRUCache :: struct {\n}\n"));
        assert!(text.contains("lru_cache_create :: proc(capacity: int) -> ^LRUCache {"));
        assert!(text.contains("lru_cache_get :: proc(this: ^LRUCache, key: int) -> int {"));
        assert!(text.contains("lru_cache_put :: proc(this: ^LRUCache, key: int, value: int) {"));
    }

    #[test]
    fn harness_pins_every_procedure_type() {
        let text = harness(&lru()).unwrap();
        assert!(text.contains("whlah_p0: proc(_: int) -> ^LRUCache = lru_cache_create\n"));
        assert!(text.contains("whlah_p1: proc(_: ^LRUCache, _: int) -> int = lru_cache_get\n"));
        assert!(text.contains("main :: proc()"));
    }

    /// Builds the reference solution of a schema example with the runtime and the
    /// generated harness, runs it on the example's tests and returns its output lines.
    fn run_reference(folder: &str) -> Vec<serde_json::Value> {
        use std::process::Command;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let examples = root.join("schema/examples").join(folder);
        let problem = crate::problem::load(&examples).unwrap();
        let build =
            std::env::temp_dir().join(format!("whlah-harness-{}-{folder}", std::process::id()));
        let _ = std::fs::remove_dir_all(&build);
        std::fs::create_dir_all(&build).unwrap();
        let reference = root
            .join("adapters/odin/reference")
            .join(format!("{folder}.odin"));
        std::fs::copy(reference, build.join("answer.odin")).unwrap();
        std::fs::write(build.join("runtime.odin"), RUNTIME).unwrap();
        std::fs::write(build.join("main.odin"), harness(&problem).unwrap()).unwrap();
        let binary = build.join("harness");
        let compiled = Command::new("odin")
            .arg("build")
            .arg(&build)
            .arg("-vet")
            .arg(format!("-out:{}", binary.display()))
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}{}",
            String::from_utf8_lossy(&compiled.stdout),
            String::from_utf8_lossy(&compiled.stderr)
        );
        let tests = std::fs::read_to_string(examples.join("tests.json")).unwrap();
        let tests: serde_json::Value = serde_json::from_str(&tests).unwrap();
        std::fs::write(
            build.join("tests.json"),
            crate::runner::tests_file(&tests).unwrap(),
        )
        .unwrap();
        let run = Command::new(&binary)
            .arg(build.join("tests.json"))
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let _ = std::fs::remove_dir_all(&build);
        String::from_utf8(run.stdout)
            .unwrap()
            .lines()
            .filter(|l| *l != crate::runner::LOADED_MARKER)
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// The expected outputs of the tests of a schema example.
    fn expected(folder: &str) -> Vec<serde_json::Value> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../schema/examples")
            .join(folder)
            .join("tests.json");
        let tests: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        tests["tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["output"].clone())
            .collect()
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn reference_solutions_produce_the_expected_outputs() {
        for folder in ["0146-lru-cache", "0206-reverse-linked-list"] {
            let got: Vec<_> = run_reference(folder)
                .into_iter()
                .map(|l| l["output"].clone())
                .collect();
            assert_eq!(got, expected(folder), "{folder}");
        }
        // Two Sum accepts the indices in any order (`comparison.mode` is `unordered`).
        let sorted = |v: &serde_json::Value| {
            let mut a = v.as_array().unwrap().clone();
            a.sort_by_key(|n| n.as_i64());
            a
        };
        let got: Vec<_> = run_reference("0001-two-sum")
            .into_iter()
            .map(|l| sorted(&l["output"]))
            .collect();
        let want: Vec<_> = expected("0001-two-sum").iter().map(sorted).collect();
        assert_eq!(got, want);
    }

    #[test]
    #[ignore = "needs the odin compiler"]
    fn trees_and_in_place_parameters_round_trip() {
        use std::process::Command;
        let mut in_place = function("zero", vec![param("nums", "list<int>")], "void");
        if let Signature::Function { mutates, .. } = &mut in_place.signature {
            *mutates = Some("nums".into());
        }
        let cases = [
            (
                function("same", vec![param("root", "TreeNode")], "TreeNode"),
                "same :: proc(root: ^TreeNode) -> ^TreeNode {\n\treturn root\n}\n",
                r#"{"root": [3, 9, 20, null, null, 15, 7]}"#,
                "[3,9,20,null,null,15,7]",
            ),
            (
                function("same", vec![param("root", "TreeNode")], "TreeNode"),
                "same :: proc(root: ^TreeNode) -> ^TreeNode {\n\treturn root\n}\n",
                r#"{"root": [1, null, 2, 3]}"#,
                "[1,null,2,3]",
            ),
            // Above 2^53 an `f64` would round these: integers must stay exact.
            (
                function("same", vec![param("n", "int")], "int"),
                "same :: proc(n: int) -> int {\n\treturn n\n}\n",
                r#"{"n": 999999999999999999}"#,
                "999999999999999999",
            ),
            (
                in_place,
                "zero :: proc(nums: []int) {\n\tfor &n in nums {\n\t\tn = 0\n\t}\n}\n",
                r#"{"nums": [4, 5, 6]}"#,
                "[0,0,0]",
            ),
        ];
        for (k, (problem, answer, input, want)) in cases.iter().enumerate() {
            let build =
                std::env::temp_dir().join(format!("whlah-trees-{}-{k}", std::process::id()));
            let _ = std::fs::remove_dir_all(&build);
            std::fs::create_dir_all(&build).unwrap();
            let node = if answer.contains("TreeNode") {
                TREE_NODE
            } else {
                ""
            };
            std::fs::write(
                build.join("answer.odin"),
                format!("package solution\n\n{node}\n{answer}"),
            )
            .unwrap();
            std::fs::write(build.join("runtime.odin"), RUNTIME).unwrap();
            std::fs::write(build.join("main.odin"), harness(problem).unwrap()).unwrap();
            let input: serde_json::Value = serde_json::from_str(input).unwrap();
            let tests = serde_json::json!({"tests": [{"input": input, "output": null}]});
            let tests = crate::runner::tests_file(&tests).unwrap();
            std::fs::write(build.join("tests.json"), tests).unwrap();
            let binary = build.join("harness");
            let compiled = Command::new("odin")
                .arg("build")
                .arg(&build)
                .arg("-vet")
                .arg(format!("-out:{}", binary.display()))
                .output()
                .unwrap();
            assert!(
                compiled.status.success(),
                "{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let run = Command::new(&binary)
                .arg(build.join("tests.json"))
                .output()
                .unwrap();
            let printed = String::from_utf8(run.stdout).unwrap();
            let result = printed.strip_prefix("whlah-loaded\n").unwrap();
            let line: serde_json::Value = serde_json::from_str(result).unwrap();
            let want: serde_json::Value = serde_json::from_str(want).unwrap();
            assert_eq!(line["output"], want);
            let _ = std::fs::remove_dir_all(&build);
        }
    }

    #[test]
    fn clashing_names_are_an_error() {
        let mut p = lru();
        if let Signature::Design { methods, .. } = &mut p.signature {
            methods[0].name = "create".into();
        }
        assert!(starter(&p).is_err());
    }
}
