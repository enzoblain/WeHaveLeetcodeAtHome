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
    #[cfg_attr(not(test), allow(dead_code))]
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

/// The harness entry file assembled with the answer file in the build folder.
///
/// For now it pins every procedure the harness will call to the exact type it
/// expects, so an answer whose signature drifted fails to compile with a clear
/// error; reading the tests and calling the solution come with the harness itself.
// Only the tests call it until `whlah test` (task 3.3) assembles the build folder.
#[cfg_attr(not(test), allow(dead_code))]
pub fn harness(problem: &Problem) -> Result<String, String> {
    let (_, procs) = procedures(&problem.signature)?;
    let mut out = format!(
        "package {PACKAGE}\n\n// Generated by whlah for problem {}.\n\nmain :: proc() {{\n",
        problem.id
    );
    let vars: Vec<String> = (0..procs.len()).map(|i| format!("whlah_p{i}")).collect();
    for (p, var) in procs.iter().zip(&vars) {
        out.push_str(&format!("\t{var}: {} = {}\n", p.pinned, p.name));
    }
    let blanks = vec!["_"; vars.len()].join(", ");
    out.push_str(&format!("\t{blanks} = {}\n}}\n", vars.join(", ")));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problem::{Constructor, Method};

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

    #[test]
    fn clashing_names_are_an_error() {
        let mut p = lru();
        if let Signature::Design { methods, .. } = &mut p.signature {
            methods[0].name = "create".into();
        }
        assert!(starter(&p).is_err());
    }
}
