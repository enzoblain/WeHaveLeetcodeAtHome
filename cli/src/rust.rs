//! Rust translation of the neutral signature: the LeetCode-style starter file and the
//! harness that compiles around it.
//!
//! The rules (types, names, design structs, the harness protocol) are described in
//! `adapters/rust/README.md`.

use std::path::Path;

use crate::problem::{Param, Problem, Signature};

/// Static part of the harness (`adapters/rust/harness/runtime.rs`), written as
/// [`RUNTIME_FILE`] and included by the generated [`MAIN_FILE`].
pub const RUNTIME: &str = include_str!("../../adapters/rust/harness/runtime.rs");

/// Name of the static harness file written next to the answer.
pub const RUNTIME_FILE: &str = "whlah_runtime.rs";

/// Name of the generated harness file, the crate root rustc compiles.
pub const MAIN_FILE: &str = "main.rs";

/// Rust keywords, strict and reserved (edition 2021).
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "if", "impl", "in",
    "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// `twoSum` as `two_sum`, `isValidBST` as `is_valid_bst`, as LeetCode names Rust methods.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev = i.checked_sub(1).map(|j| chars[j]);
            let next = chars.get(i + 1);
            let starts_word = match prev {
                None | Some('_') => false,
                Some(p) if p.is_ascii_lowercase() || p.is_ascii_digit() => true,
                Some(p) => p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()),
            };
            if starts_word {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The Rust name of a LeetCode method or parameter: snake case, a keyword made raw
/// (`r#type`), or followed by `_` for the few that cannot be raw.
pub fn identifier(name: &str) -> String {
    let name = snake_case(name);
    match name.as_str() {
        "self" | "super" | "crate" | "_" => format!("{name}_"),
        n if KEYWORDS.contains(&n) => format!("r#{n}"),
        _ => name,
    }
}

/// The Rust type of a neutral type: `Vec<i64>`, `Option<Box<ListNode>>`, `String`...
pub fn rust_type(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("Vec<{}>", rust_type(inner)?));
    }
    match neutral {
        "int" => Ok("i64".into()),
        "float" => Ok("f64".into()),
        "bool" => Ok("bool".into()),
        "string" => Ok("String".into()),
        "ListNode" => Ok("Option<Box<ListNode>>".into()),
        "TreeNode" => Ok("Option<Rc<RefCell<TreeNode>>>".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// ` -> T`, or nothing for `void`.
fn returns_text(returns: &str) -> Result<String, String> {
    if returns == "void" {
        Ok(String::new())
    } else {
        Ok(format!(" -> {}", rust_type(returns)?))
    }
}

/// The parameter list; `mutates` is passed as `&mut`.
fn params_text(receiver: &str, params: &[Param], mutates: Option<&str>) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();
    if !receiver.is_empty() {
        parts.push(receiver.to_string());
    }
    for p in params {
        let ty = rust_type(&p.ty)?;
        let ty = if mutates == Some(p.name.as_str()) {
            format!("&mut {ty}")
        } else {
            ty
        };
        parts.push(format!("{}: {ty}", identifier(&p.name)));
    }
    Ok(parts.join(", "))
}

/// Every neutral type of the signature, to know which node definitions the starter shows.
fn types_of(signature: &Signature) -> Vec<&str> {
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
            .map(|p| p.ty.as_str())
            .chain(methods.iter().flat_map(|m| {
                m.params
                    .iter()
                    .map(|p| p.ty.as_str())
                    .chain([m.returns.as_str()])
            }))
            .collect(),
    }
}

const LIST_NODE: &str = "\
// Definition for singly-linked list (given by the harness, keep it commented out).
// #[derive(PartialEq, Eq, Clone, Debug)]
// pub struct ListNode {
//   pub val: i64,
//   pub next: Option<Box<ListNode>>
// }
//
// impl ListNode {
//   #[inline]
//   fn new(val: i64) -> Self {
//     ListNode {
//       next: None,
//       val
//     }
//   }
// }
";

const TREE_NODE: &str = "\
// Definition for a binary tree node (given by the harness, keep it commented out).
// #[derive(Debug, PartialEq, Eq)]
// pub struct TreeNode {
//   pub val: i64,
//   pub left: Option<Rc<RefCell<TreeNode>>>,
//   pub right: Option<Rc<RefCell<TreeNode>>>,
// }
//
// impl TreeNode {
//   #[inline]
//   pub fn new(val: i64) -> Self {
//     TreeNode {
//       val,
//       left: None,
//       right: None
//     }
//   }
// }
use std::rc::Rc;
use std::cell::RefCell;
";

/// The starter file of a problem: the node definitions it uses (commented out, as on
/// LeetCode) and `impl Solution` (or the design struct) whose methods are `todo!()`.
///
/// Errors on a type the translation does not know.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let types = types_of(&problem.signature);
    let uses = |name: &str| types.iter().any(|t| t.contains(name));
    let mut out = String::new();
    for (name, text) in [("ListNode", LIST_NODE), ("TreeNode", TREE_NODE)] {
        if uses(name) {
            out.push_str(text);
            out.push('\n');
        }
    }
    match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            out.push_str("impl Solution {\n");
            out.push_str(&format!(
                "    pub fn {}({}){} {{\n        todo!()\n    }}\n}}\n",
                identifier(name),
                params_text("", params, mutates.as_deref())?,
                returns_text(returns)?
            ));
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            out.push_str(&format!("struct {class_name} {{\n\n}}\n\n"));
            out.push_str(
                "/**\n * `&self` means the method takes an immutable reference.\n * If you need a mutable reference, change it to `&mut self` instead.\n */\n",
            );
            out.push_str(&format!("impl {class_name} {{\n\n"));
            out.push_str(&format!(
                "    fn new({}) -> Self {{\n        todo!()\n    }}\n",
                params_text("", &constructor.params, None)?
            ));
            for m in methods {
                out.push_str(&format!(
                    "\n    fn {}({}){} {{\n        todo!()\n    }}\n",
                    identifier(&m.name),
                    params_text("&self", &m.params, None)?,
                    returns_text(&m.returns)?
                ));
            }
            out.push_str("}\n");
        }
    }
    Ok(out)
}

/// The statements reading the arguments `a0`, `a1`... of a function test.
fn read_args(params: &[Param]) -> Result<String, String> {
    let mut out = String::new();
    for (i, p) in params.iter().enumerate() {
        out.push_str(&format!(
            "        let a{i}: {} = super::whlah_arg(input, {:?})?;\n",
            rust_type(&p.ty)?,
            p.name
        ));
    }
    Ok(out)
}

/// The body of `whlah_case` for a function problem.
fn function_case(
    name: &str,
    params: &[Param],
    returns: &str,
    mutates: Option<&str>,
) -> Result<String, String> {
    let mut out = read_args(params)?;
    let mutated = match mutates {
        None => None,
        Some(m) => Some(
            params
                .iter()
                .position(|p| p.name == m)
                .ok_or_else(|| format!("`mutates` names no parameter: {m}"))?,
        ),
    };
    let args: Vec<String> = (0..params.len())
        .map(|i| {
            if Some(i) == mutated {
                format!("&mut a{i}")
            } else {
                format!("a{i}")
            }
        })
        .collect();
    let call = format!("Solution::{}({})", identifier(name), args.join(", "));
    let (body, write) = match mutated {
        Some(i) => (
            format!("let mut a{i} = a{i}; {call}; a{i}"),
            "super::WhlahTo::whlah_to(r, out)",
        ),
        None if returns == "void" => (format!("{call};"), "out.push_str(\"null\")"),
        None => (call, "super::WhlahTo::whlah_to(r, out)"),
    };
    out.push_str(&format!(
        "        Ok(super::whlah_measure(move || {{ {body} }}, |r, out| {{ let _ = &r; {write} }}))\n"
    ));
    Ok(out)
}

/// The body of `whlah_case` for a design problem: the operations are read into an enum
/// first, then run in order within the measure, and their results written after it.
fn design_case(
    class_name: &str,
    constructor: &[Param],
    methods: &[crate::problem::Method],
) -> Result<String, String> {
    let fields = |params: &[Param]| -> Result<String, String> {
        Ok(params
            .iter()
            .map(|p| rust_type(&p.ty))
            .collect::<Result<Vec<_>, _>>()?
            .join(", "))
    };
    let names = |count: usize| {
        (0..count)
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let reads = |params: &[Param]| -> String {
        (0..params.len())
            .map(|i| format!("super::whlah_op_arg(args, {i}, op)?"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut ops = format!("            C({}),\n", fields(constructor)?);
    let mut rets = String::from("            Null,\n");
    let mut parse = format!(
        "                {class_name:?} => {{ super::whlah_arity(args, {}, op)?; WhlahOp::C({}) }}\n",
        constructor.len(),
        reads(constructor)
    );
    let mut run = format!(
        "                    WhlahOp::C({}) => {{ obj = Some({class_name}::new({})); rets.push(WhlahRet::Null); }}\n",
        names(constructor.len()),
        names(constructor.len())
    );
    let mut write = String::from("                    WhlahRet::Null => out.push_str(\"null\"),\n");
    for (i, m) in methods.iter().enumerate() {
        ops.push_str(&format!("            M{i}({}),\n", fields(&m.params)?));
        parse.push_str(&format!(
            "                {:?} => {{ super::whlah_arity(args, {}, op)?; WhlahOp::M{i}({}) }}\n",
            m.name,
            m.params.len(),
            reads(&m.params)
        ));
        let call = format!(
            "obj.as_mut().expect(\"the object is made first\").{}({})",
            identifier(&m.name),
            names(m.params.len())
        );
        let pushed = if m.returns == "void" {
            format!("{call}; rets.push(WhlahRet::Null);")
        } else if m.returns.contains("Node") {
            // Later operations may change shared nodes: they are written as they are now.
            rets.push_str(&format!("            M{i}(String),\n"));
            write.push_str(&format!(
                "                    WhlahRet::M{i}(v) => out.push_str(v),\n"
            ));
            format!("let v = {call}; let mut text = String::new(); super::WhlahTo::whlah_to(&v, &mut text); rets.push(WhlahRet::M{i}(text));")
        } else {
            rets.push_str(&format!("            M{i}({}),\n", rust_type(&m.returns)?));
            write.push_str(&format!(
                "                    WhlahRet::M{i}(v) => super::WhlahTo::whlah_to(v, out),\n"
            ));
            format!("let v = {call}; rets.push(WhlahRet::M{i}(v));")
        };
        run.push_str(&format!(
            "                    WhlahOp::M{i}({}) => {{ {pushed} }}\n",
            names(m.params.len())
        ));
    }
    Ok(format!(
        "        enum WhlahOp {{\n{ops}        }}\n        enum WhlahRet {{\n{rets}        }}\n        let mut ops = Vec::new();\n        for (op, args) in super::whlah_operations(input, {class_name:?})? {{\n            ops.push(match op {{\n{parse}                other => return Err(format!(\"unknown operation `{{other}}`\")),\n            }});\n        }}\n        Ok(super::whlah_measure(\n            move || {{\n                let mut obj: Option<{class_name}> = None;\n                let mut rets = Vec::with_capacity(ops.len());\n                for op in ops {{\n                    match op {{\n{run}                    }}\n                }}\n                (obj, rets)\n            }},\n            |(_, rets), out| {{\n                out.push('[');\n                for (i, ret) in rets.iter().enumerate() {{\n                    if i > 0 {{\n                        out.push(',');\n                    }}\n                    match ret {{\n{write}                    }}\n                }}\n                out.push(']');\n            }},\n        ))\n"
    ))
}

/// The generated crate root (`main.rs`): the runtime, the answer in its own module with
/// what LeetCode gives it, the code reading and calling one test, and `main`.
///
/// Errors on a type the translation does not know.
pub fn harness(problem: &Problem) -> Result<String, String> {
    let (solution, body) = match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => (
            "    pub struct Solution;\n",
            function_case(name, params, returns, mutates.as_deref())?,
        ),
        // A design class may itself be called `Solution` (384, 528...).
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => ("", design_case(class_name, &constructor.params, methods)?),
    };
    let answer = format!("{:04}-{}.rs", problem.id, problem.slug);
    Ok(format!(
        "// Generated by whlah for problem {id}: the harness around the answer.\n\
#![allow(warnings)]\n\
\n\
include!(\"{RUNTIME_FILE}\");\n\
\n\
mod whlah_answer {{\n\
    use super::whlah_prelude::*;\n\
{solution}\n\
    include!(\"{answer}\");\n\
\n\
    pub fn whlah_case(input: &super::Json) -> Result<super::WhlahOutcome, String> {{\n\
{body}    }}\n\
}}\n\
\n\
fn main() {{\n\
    whlah_main(whlah_answer::whlah_case);\n\
}}\n",
        id = problem.id
    ))
}

/// The rustc arguments shared by the build and the starter check.
fn rustc(src: &Path) -> Vec<String> {
    vec![
        "rustc".into(),
        "--edition".into(),
        "2021".into(),
        "--crate-name".into(),
        "harness".into(),
        // Messages and panics name the answer's file alone, not the build folder.
        format!("--remap-path-prefix={}/=", src.display()),
        src.join(MAIN_FILE).display().to_string(),
    ]
}

/// Compiles the answer with the harness into `<out>/harness` with `rustc -O`.
pub fn compile(src: &Path, out: &Path, _container: bool) -> Vec<String> {
    let mut cmd = rustc(src);
    cmd.extend([
        "-O".into(),
        "-C".into(),
        "debuginfo=0".into(),
        "-o".into(),
        out.join("harness").display().to_string(),
    ]);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problem;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    fn example(folder: &str) -> Problem {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../schema/examples")
            .join(folder);
        problem::load(&dir).unwrap()
    }

    #[test]
    fn names_become_snake_case() {
        assert_eq!(snake_case("twoSum"), "two_sum");
        assert_eq!(snake_case("isValidBST"), "is_valid_bst");
        assert_eq!(snake_case("getHTMLText"), "get_html_text");
        assert_eq!(snake_case("nums1"), "nums1");
        assert_eq!(snake_case("A"), "a");
        assert_eq!(identifier("type"), "r#type");
        assert_eq!(identifier("move"), "r#move");
        assert_eq!(identifier("self"), "self_");
    }

    #[test]
    fn types_become_rust_types() {
        assert_eq!(rust_type("list<list<string>>").unwrap(), "Vec<Vec<String>>");
        assert_eq!(rust_type("int").unwrap(), "i64");
        assert_eq!(
            rust_type("TreeNode").unwrap(),
            "Option<Rc<RefCell<TreeNode>>>"
        );
        assert_eq!(rust_type("ListNode").unwrap(), "Option<Box<ListNode>>");
        assert!(rust_type("list<int").is_err());
        assert!(rust_type("char").is_err());
    }

    #[test]
    fn starters_look_like_leetcode() {
        let two_sum = starter(&example("0001-two-sum")).unwrap();
        assert!(two_sum.contains(
            "impl Solution {\n    pub fn two_sum(nums: Vec<i64>, target: i64) -> Vec<i64> {\n        todo!()\n    }\n}\n"
        ));
        assert!(!two_sum.contains("ListNode"));
        let reverse = starter(&example("0206-reverse-linked-list")).unwrap();
        assert!(reverse.contains("// pub struct ListNode {"));
        assert!(reverse.contains("-> Option<Box<ListNode>> {"));
        let lru = starter(&example("0146-lru-cache")).unwrap();
        assert!(lru.contains("struct LRUCache {\n\n}\n"));
        assert!(lru.contains("    fn new(capacity: i64) -> Self {\n"));
        assert!(lru.contains("    fn put(&self, key: i64, value: i64) {\n"));
    }

    #[test]
    fn the_harness_includes_the_answer() {
        let text = harness(&example("0146-lru-cache")).unwrap();
        assert!(text.contains("include!(\"0146-lru-cache.rs\");"));
        assert!(text.contains("include!(\"whlah_runtime.rs\");"));
        assert!(!text.contains("pub struct Solution;"));
        let text = harness(&example("0001-two-sum")).unwrap();
        assert!(text.contains("pub struct Solution;"));
        assert!(text.contains("Solution::two_sum(a0, a1)"));
    }

    /// Writes the starter and the harness of a problem in a fresh folder and type-checks
    /// them with rustc (`--emit=metadata`: everything but code generation).
    pub fn rust_check(tag: &str, problem: &Problem, file: &str) -> Result<(), String> {
        let base = std::env::temp_dir().join(format!("whlah-rs-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join(file), starter(problem)?).unwrap();
        fs::write(src.join(RUNTIME_FILE), RUNTIME).unwrap();
        fs::write(src.join(MAIN_FILE), harness(problem)?).unwrap();
        let mut command = rustc(&src);
        command.extend([
            "--emit=metadata".into(),
            "-o".into(),
            base.join("harness.rmeta").display().to_string(),
        ]);
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .map_err(|e| format!("cannot run rustc: {e}"))?;
        let _ = fs::remove_dir_all(&base);
        if result.status.success() {
            Ok(())
        } else {
            Err(format!(
                "{tag}: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            ))
        }
    }

    #[test]
    #[ignore = "needs rustc"]
    fn example_starters_compile() {
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            rust_check(folder, &example(folder), &format!("{folder}.rs")).unwrap();
        }
    }

    /// `count` items spread evenly over `items` (all of them when there are fewer).
    fn spread<T: Clone>(items: &[T], count: usize) -> Vec<T> {
        if items.len() <= count {
            return items.to_vec();
        }
        (0..count)
            .map(|i| items[i * items.len() / count].clone())
            .collect()
    }

    #[test]
    #[ignore = "needs rustc and the data built by `whlah fetch`"]
    fn sampled_catalogue_starters_compile() {
        let data = crate::home::data_dir().unwrap();
        let index = crate::index::load(&data).unwrap();
        let (mut all, mut lists, mut trees, mut designs, mut in_place) =
            (vec![], vec![], vec![], vec![], vec![]);
        for e in &index.problems {
            let problem = problem::load(&data.join("problems").join(&e.folder)).unwrap();
            let types = types_of(&problem.signature).join(" ");
            let item = e.folder.clone();
            if types.contains("ListNode") {
                lists.push(item.clone());
            }
            if types.contains("TreeNode") {
                trees.push(item.clone());
            }
            match &problem.signature {
                Signature::Design { .. } => designs.push(item.clone()),
                Signature::Function {
                    mutates: Some(_), ..
                } => in_place.push(item.clone()),
                _ => {}
            }
            all.push(item);
        }
        let mut sample = spread(&all, 120);
        sample.extend(spread(&lists, 12));
        sample.extend(spread(&trees, 12));
        sample.extend(spread(&designs, 12));
        sample.extend(in_place.iter().cloned());
        sample.sort();
        sample.dedup();
        let failures: Vec<String> = sample
            .iter()
            .filter_map(|folder| {
                let problem = problem::load(&data.join("problems").join(folder)).unwrap();
                // Its own folder: another test checks some of the same problems meanwhile.
                rust_check(
                    &format!("sampled-{folder}"),
                    &problem,
                    &format!("{folder}.rs"),
                )
                .err()
            })
            .collect();
        println!(
            "{} sampled problems ({} with ListNode, {} with TreeNode, {} design, {} in place in the catalogue)",
            sample.len(),
            lists.len(),
            trees.len(),
            designs.len(),
            in_place.len()
        );
        assert!(sample.len() >= 150, "only {} problems", sample.len());
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
