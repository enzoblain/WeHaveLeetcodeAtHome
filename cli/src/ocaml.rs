//! OCaml translation of the neutral signature: the starter file and the harness that
//! compiles around it.
//!
//! The rules (types, names, design records, the harness protocol) are described in
//! `adapters/ocaml/README.md`.

use std::path::Path;

use crate::problem::{Method, Param, Problem, Signature};

/// The static harness files, written next to the answer as they are named here.
pub const STATIC_FILES: [(&str, &str); 3] = [
    (
        "build.sh",
        include_str!("../../adapters/ocaml/harness/build.sh"),
    ),
    (
        "whlah_types.ml",
        include_str!("../../adapters/ocaml/harness/whlah_types.ml"),
    ),
    (
        "whlah_runtime.ml",
        include_str!("../../adapters/ocaml/harness/whlah_runtime.ml"),
    ),
];

/// Name of the generated harness file, the program's entry point.
pub const MAIN_FILE: &str = "whlah_main.ml";

/// OCaml keywords, which cannot name a function or parameter.
const KEYWORDS: &[&str] = &[
    "and",
    "as",
    "asr",
    "assert",
    "begin",
    "class",
    "constraint",
    "do",
    "done",
    "downto",
    "else",
    "effect",
    "end",
    "exception",
    "external",
    "false",
    "for",
    "fun",
    "function",
    "functor",
    "if",
    "in",
    "include",
    "inherit",
    "initializer",
    "land",
    "lazy",
    "let",
    "lor",
    "lsl",
    "lsr",
    "lxor",
    "match",
    "method",
    "mod",
    "module",
    "mutable",
    "new",
    "nonrec",
    "object",
    "of",
    "open",
    "or",
    "private",
    "rec",
    "sig",
    "struct",
    "then",
    "to",
    "true",
    "try",
    "type",
    "val",
    "virtual",
    "when",
    "while",
    "with",
];

/// Names a design type cannot take: the harness's types and the built-in ones.
const TAKEN_TYPES: &[&str] = &[
    "list_node",
    "tree",
    "int",
    "float",
    "bool",
    "string",
    "unit",
    "array",
    "list",
    "option",
    "char",
    "bytes",
    "exn",
];

/// `twoSum` → `two_sum`, `LRUCache` → `lru_cache`, `isValidBST` → `is_valid_bst`: an
/// underscore before a capital that follows a lower-case letter or a digit, or that
/// starts a word after a run of capitals.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_lower)
            {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The OCaml name of a LeetCode function or parameter: in snake case (`two_sum`),
/// followed by `_` when it is a keyword (`to_`).
pub fn identifier(name: &str) -> String {
    let snake = snake_case(name);
    if KEYWORDS.contains(&snake.as_str()) {
        format!("{snake}_")
    } else {
        snake
    }
}

/// The OCaml name of a design function: [`identifier`], with `create` (the
/// constructor's name) taken.
fn method_name(name: &str) -> String {
    let id = identifier(name);
    if id == "create" {
        "create_".into()
    } else {
        id
    }
}

/// The record type of a design class: `LRUCache` → `lru_cache`.
pub fn type_name(class_name: &str) -> String {
    let id = identifier(class_name);
    if TAKEN_TYPES.contains(&id.as_str()) {
        format!("{id}_")
    } else {
        id
    }
}

/// The OCaml type of a neutral type: `int array`, `list_node`, `tree`...
pub fn ocaml_type(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("{} array", ocaml_type(inner)?));
    }
    match neutral {
        "int" | "float" | "bool" | "string" => Ok(neutral.into()),
        "ListNode" => Ok("list_node".into()),
        "TreeNode" => Ok("tree".into()),
        "void" => Ok("unit".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// The runtime's reader of a neutral type: `(array_of int_of)`.
fn reader(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("(array_of {})", reader(inner)?));
    }
    match neutral {
        "int" | "float" | "bool" | "string" => Ok(format!("{neutral}_of")),
        "ListNode" => Ok("list_node_of".into()),
        "TreeNode" => Ok("tree_of".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// The runtime's writer of a neutral type: `(write_array write_int)`.
fn writer(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("(write_array {})", writer(inner)?));
    }
    match neutral {
        "int" | "float" | "bool" | "string" => Ok(format!("write_{neutral}")),
        "ListNode" => Ok("write_list_node".into()),
        "TreeNode" => Ok("write_tree".into()),
        "void" => Ok("write_null".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// The parameters of a starter function, `(nums : int array) (target : int)`, or `()`
/// when there are none.
fn params_text(params: &[Param]) -> Result<String, String> {
    if params.is_empty() {
        return Ok("()".into());
    }
    let parts = params
        .iter()
        .map(|p| {
            Ok(format!(
                "({} : {})",
                identifier(&p.name),
                ocaml_type(&p.ty)?
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(parts.join(" "))
}

/// The body of a starter function: `()` for `unit`, else an exception, so the file
/// compiles as written.
fn empty_body(returns: &str) -> &'static str {
    if returns == "void" {
        "()"
    } else {
        "failwith \"not implemented\""
    }
}

/// Every neutral type of the signature, to know which node types the starter shows.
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
(* Given by the harness (keep it commented out):
type list_node = Nil | Cons of { mutable value : int; mutable next : list_node } *)
";

const TREE: &str = "\
(* Given by the harness (keep it commented out):
type tree = Leaf | Node of { mutable value : int; mutable left : tree; mutable right : tree } *)
";

/// The starter file of a problem: the node types it uses (commented out) and the
/// function, or the design record with `create` and one function per operation, each
/// with a body that compiles.
///
/// Errors on a type the translation does not know.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let types = types_of(&problem.signature);
    let uses = |name: &str| types.iter().any(|t| t.contains(name));
    let mut out = String::new();
    for (name, text) in [("ListNode", LIST_NODE), ("TreeNode", TREE)] {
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
            ..
        } => {
            out.push_str(&format!(
                "let {} {} : {} =\n  {}\n",
                identifier(name),
                params_text(params)?,
                ocaml_type(returns)?,
                empty_body(returns)
            ));
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            let ty = type_name(class_name);
            out.push_str(&format!(
                "type {ty} = {{\n  mutable placeholder : unit; (* replace with your fields *)\n}}\n\n\
                 let create {} : {ty} =\n  {{ placeholder = () }}\n",
                params_text(&constructor.params)?
            ));
            for m in methods {
                out.push_str(&format!(
                    "\nlet {} (self : {ty}){}{} : {} =\n  {}\n",
                    method_name(&m.name),
                    if m.params.is_empty() { "" } else { " " },
                    if m.params.is_empty() {
                        String::new()
                    } else {
                        params_text(&m.params)?
                    },
                    ocaml_type(&m.returns)?,
                    empty_body(&m.returns)
                ));
            }
        }
    }
    Ok(out)
}

/// The body of `whlah_case` for a function problem: the arguments are read, then the
/// answer is called through `measure`.
fn function_case(
    name: &str,
    params: &[Param],
    returns: &str,
    mutates: Option<&str>,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, p) in params.iter().enumerate() {
        out.push_str(&format!(
            "  let a{i} = arg input {:?} {} in\n",
            p.name,
            reader(&p.ty)?
        ));
    }
    let args = if params.is_empty() {
        " ()".to_string()
    } else {
        (0..params.len()).map(|i| format!(" a{i}")).collect()
    };
    let call = format!("Whlah_answer.{}{args}", identifier(name));
    let write = match mutates {
        Some(m) => {
            let (i, p) = params
                .iter()
                .enumerate()
                .find(|(_, p)| p.name == m)
                .ok_or_else(|| format!("`mutates` names no parameter: {m}"))?;
            format!("(fun b _ -> {} b a{i})", writer(&p.ty)?)
        }
        None => writer(returns)?,
    };
    out.push_str(&format!("  measure (fun () -> {call}) {write}\n"));
    Ok(out)
}

/// The body of `whlah_case` for a design problem: each operation is read into a step
/// first; the steps run in order within the measure, each giving the writer of its
/// result, and the results are written after it.
fn design_case(
    class_name: &str,
    constructor: &[Param],
    methods: &[Method],
) -> Result<String, String> {
    let mut out = String::from(
        "  let steps =\n    Array.map\n      (fun (name, args) ->\n        match name with\n",
    );
    let mut ops: Vec<(&str, &[Param], Option<&str>)> = vec![(class_name, constructor, None)];
    for m in methods {
        ops.push((&m.name, &m.params, Some(m.returns.as_str())));
    }
    for (name, params, returns) in ops {
        out.push_str(&format!(
            "        | {name:?} ->\n          arity args {} name;\n",
            params.len()
        ));
        for (i, p) in params.iter().enumerate() {
            out.push_str(&format!(
                "          let a{i} = op_arg args {i} name {} in\n",
                reader(&p.ty)?
            ));
        }
        let args: String = (0..params.len()).map(|i| format!(" a{i}")).collect();
        let step = match returns {
            None => {
                let args = if params.is_empty() {
                    " ()".into()
                } else {
                    args
                };
                format!("obj := Some (Whlah_answer.create{args}); fun b -> write_null b ()")
            }
            Some("void") => format!(
                "Whlah_answer.{} (the obj){args}; fun b -> write_null b ()",
                method_name(name)
            ),
            // Later operations may change the array or the nodes: they are written as they
            // are now.
            Some(ret) if ret.contains("list<") || ret.contains("Node") => format!(
                "let r = Whlah_answer.{} (the obj){args} in let s = Buffer.create 64 in {} s r; fun b -> Buffer.add_buffer b s",
                method_name(name),
                writer(ret)?
            ),
            Some(ret) => format!(
                "let r = Whlah_answer.{} (the obj){args} in fun b -> {} b r",
                method_name(name),
                writer(ret)?
            ),
        };
        out.push_str(&format!("          (fun obj -> {step})\n"));
    }
    out.push_str(&format!(
        "        | _ -> bad (\"unknown operation `\" ^ name ^ \"`\"))\n      (operations input {class_name:?})\n  in\n\
         \x20 measure\n    (fun () ->\n      let obj = ref None in\n      Array.map (fun step -> step obj) steps)\n    (write_array (fun b w -> w b))\n"
    ));
    Ok(out)
}

/// The generated entry point (`whlah_main.ml`): the code reading and calling one test,
/// and the test loop.
///
/// Errors on a type the translation does not know.
pub fn harness(problem: &Problem) -> Result<String, String> {
    let body = match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => function_case(name, params, returns, mutates.as_deref())?,
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => design_case(class_name, &constructor.params, methods)?,
    };
    Ok(format!(
        "(* Generated by whlah for problem {id}: the harness around the answer. *)\n\
         open Whlah_runtime\n\
         \n\
         let whlah_case input =\n\
         {body}\n\
         let () = run whlah_case\n",
        id = problem.id
    ))
}

/// Builds the answer with the harness into `<out>/harness` with `build.sh`, which uses
/// `ocamlfind ocamlopt -O3` where flambda is there, else `ocamlopt`.
pub fn compile(src: &Path, out: &Path, _container: bool) -> Vec<String> {
    vec![
        "sh".into(),
        src.join("build.sh").display().to_string(),
        src.display().to_string(),
        out.display().to_string(),
    ]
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
        assert_eq!(identifier("twoSum"), "two_sum");
        assert_eq!(identifier("isValidBST"), "is_valid_bst");
        assert_eq!(identifier("nums1"), "nums1");
        assert_eq!(identifier("to"), "to_");
        assert_eq!(type_name("LRUCache"), "lru_cache");
        assert_eq!(type_name("MyHashMap"), "my_hash_map");
        assert_eq!(type_name("Tree"), "tree_");
        assert_eq!(method_name("create"), "create_");
    }

    #[test]
    fn types_become_ocaml_types() {
        assert_eq!(
            ocaml_type("list<list<string>>").unwrap(),
            "string array array"
        );
        assert_eq!(ocaml_type("int").unwrap(), "int");
        assert_eq!(ocaml_type("TreeNode").unwrap(), "tree");
        assert_eq!(ocaml_type("list<ListNode>").unwrap(), "list_node array");
        assert_eq!(ocaml_type("void").unwrap(), "unit");
        assert!(ocaml_type("list<int").is_err());
        assert!(ocaml_type("char").is_err());
        assert_eq!(reader("list<int>").unwrap(), "(array_of int_of)");
        assert_eq!(writer("list<int>").unwrap(), "(write_array write_int)");
    }

    #[test]
    fn starters_are_plain_functions_and_records() {
        let two_sum = starter(&example("0001-two-sum")).unwrap();
        assert_eq!(
            two_sum,
            "let two_sum (nums : int array) (target : int) : int array =\n  failwith \"not implemented\"\n"
        );
        let reverse = starter(&example("0206-reverse-linked-list")).unwrap();
        assert!(reverse.contains("type list_node = Nil | Cons"));
        assert!(reverse.contains("let reverse_list (head : list_node) : list_node ="));
        let lru = starter(&example("0146-lru-cache")).unwrap();
        assert!(lru.contains("type lru_cache = {\n"));
        assert!(lru.contains("let create (capacity : int) : lru_cache =\n"));
        assert!(
            lru.contains("let put (self : lru_cache) (key : int) (value : int) : unit =\n  ()\n")
        );
    }

    #[test]
    fn the_harness_calls_the_answer() {
        let text = harness(&example("0146-lru-cache")).unwrap();
        assert!(text.contains("obj := Some (Whlah_answer.create a0)"));
        assert!(text.contains("(operations input \"LRUCache\")"));
        let text = harness(&example("0001-two-sum")).unwrap();
        assert!(
            text.contains("measure (fun () -> Whlah_answer.two_sum a0 a1) (write_array write_int)")
        );
    }

    /// Writes the starter and the harness of a problem in a fresh folder and builds them
    /// with the local compiler.
    pub fn ocaml_check(tag: &str, problem: &Problem, file: &str) -> Result<(), String> {
        let base = std::env::temp_dir().join(format!("whlah-ocaml-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        let out = base.join("out");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(src.join(file), starter(problem)?).unwrap();
        for (name, text) in STATIC_FILES {
            fs::write(src.join(name), text).unwrap();
        }
        fs::write(src.join(MAIN_FILE), harness(problem)?).unwrap();
        let command = compile(&src, &out, false);
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .map_err(|e| format!("cannot run sh: {e}"))?;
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
    #[ignore = "needs ocamlopt"]
    fn example_starters_compile() {
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            ocaml_check(
                &format!("example-{folder}"),
                &example(folder),
                &format!("{folder}.ml"),
            )
            .unwrap();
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
    #[ignore = "needs ocamlopt and the data built by `whlah fetch`"]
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
        // Each check runs the compiler five times: run them on every core.
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
        let chunks: Vec<&[String]> = sample.chunks(sample.len().div_ceil(workers)).collect();
        let failures: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunks
                .iter()
                .map(|chunk| {
                    let data = &data;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .filter_map(|folder| {
                                let problem =
                                    problem::load(&data.join("problems").join(folder)).unwrap();
                                ocaml_check(folder, &problem, &format!("{folder}.ml")).err()
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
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
