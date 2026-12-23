//! Python translation of the neutral signature: the LeetCode-style starter file and the
//! harness that runs it.
//!
//! The rules (type hints, names, design classes, the harness protocol) are described in
//! `adapters/python/README.md`.

use std::path::Path;

use serde_json::{json, Value};

use crate::problem::{Param, Problem, Signature};

/// Static part of the harness (`adapters/python/harness/runtime.py`); [`harness`] appends
/// the problem's description and the call to `whlah_main`.
pub const RUNTIME: &str = include_str!("../../adapters/python/harness/runtime.py");

/// The pinned copy of `sortedcontainers` 2.4.0 (Apache 2.0, with its license), written under
/// `whlah_site/` next to the harness so answers can use it without installing anything.
pub const SITE_FILES: [(&str, &str); 5] = [
    (
        "whlah_site/sortedcontainers/__init__.py",
        include_str!("../../adapters/python/vendor/sortedcontainers/__init__.py"),
    ),
    (
        "whlah_site/sortedcontainers/sortedlist.py",
        include_str!("../../adapters/python/vendor/sortedcontainers/sortedlist.py"),
    ),
    (
        "whlah_site/sortedcontainers/sorteddict.py",
        include_str!("../../adapters/python/vendor/sortedcontainers/sorteddict.py"),
    ),
    (
        "whlah_site/sortedcontainers/sortedset.py",
        include_str!("../../adapters/python/vendor/sortedcontainers/sortedset.py"),
    ),
    (
        "whlah_site/sortedcontainers/LICENSE",
        include_str!("../../adapters/python/vendor/LICENSE-sortedcontainers"),
    ),
];

/// Name of the harness file written next to the answer.
pub const HARNESS_FILE: &str = "whlah_main.py";

/// Python keywords, and `self`, which a parameter name must not be.
const RESERVED: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "self",
];

/// The Python name of a LeetCode name: unchanged, with `_` appended to a keyword.
pub fn identifier(name: &str) -> String {
    if RESERVED.contains(&name) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

/// The type hint of a neutral type: `List[int]`, `Optional[ListNode]`, `str`...
pub fn python_type(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("List[{}]", python_type(inner)?));
    }
    match neutral {
        "int" => Ok("int".into()),
        "float" => Ok("float".into()),
        "bool" => Ok("bool".into()),
        "string" => Ok("str".into()),
        "ListNode" | "TreeNode" => Ok(format!("Optional[{neutral}]")),
        other => Err(format!("unknown type `{other}`")),
    }
}

fn params_text(params: &[Param]) -> Result<String, String> {
    let mut text = String::from("self");
    for p in params {
        text.push_str(&format!(
            ", {}: {}",
            identifier(&p.name),
            python_type(&p.ty)?
        ));
    }
    Ok(text)
}

fn returns_text(returns: &str) -> Result<String, String> {
    if returns == "void" {
        Ok("None".into())
    } else {
        python_type(returns)
    }
}

/// Every neutral type of the signature, to know which node classes the starter defines.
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
# Definition for singly-linked list; the harness builds and reads it, keep it as written.
class ListNode:
    def __init__(self, val=0, next=None):
        self.val = val
        self.next = next
";

const TREE_NODE: &str = "\
# Definition for a binary tree node; the harness builds and reads it, keep it as written.
class TreeNode:
    def __init__(self, val=0, left=None, right=None):
        self.val = val
        self.left = left
        self.right = right
";

/// The starter file of a problem: imports, the node classes it uses, and `class Solution`
/// (or the design class) whose methods do nothing yet.
///
/// Errors on a type the translation does not know.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let types = types_of(&problem.signature);
    let uses = |name: &str| types.iter().any(|t| t.contains(name));
    let mut out = String::from("from typing import List, Optional\n\n\n");
    for (name, text) in [("ListNode", LIST_NODE), ("TreeNode", TREE_NODE)] {
        if uses(name) {
            out.push_str(text);
            out.push_str("\n\n");
        }
    }
    match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            out.push_str("class Solution:\n");
            out.push_str(&format!(
                "    def {}({}) -> {}:\n",
                identifier(name),
                params_text(params)?,
                returns_text(returns)?
            ));
            if let Some(m) = mutates {
                out.push_str(&format!(
                    "        \"\"\"Do not return anything, modify {} in-place instead.\"\"\"\n",
                    identifier(m)
                ));
            }
            out.push_str("        pass\n");
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            out.push_str(&format!("class {class_name}:\n\n"));
            out.push_str(&format!(
                "    def __init__({}):\n        pass\n",
                params_text(&constructor.params)?
            ));
            for m in methods {
                out.push_str(&format!(
                    "\n    def {}({}) -> {}:\n        pass\n",
                    identifier(&m.name),
                    params_text(&m.params)?,
                    returns_text(&m.returns)?
                ));
            }
        }
    }
    Ok(out)
}

fn param_specs(params: &[Param]) -> Value {
    params
        .iter()
        .map(|p| json!({ "name": p.name, "type": p.ty }))
        .collect()
}

/// The description of the signature the harness reads (`WHLAH_SPEC`).
fn spec(problem: &Problem) -> Result<Value, String> {
    // The same translation as the starter: an unknown type fails here too.
    for ty in types_of(&problem.signature) {
        returns_text(ty)?;
    }
    Ok(match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            let mutates = match mutates {
                None => -1,
                Some(m) => params
                    .iter()
                    .position(|p| &p.name == m)
                    .ok_or_else(|| format!("`mutates` names no parameter: {m}"))?
                    as i64,
            };
            json!({
                "kind": "function",
                "method": identifier(name),
                "params": param_specs(params),
                "returns": returns,
                "mutates": mutates,
            })
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            let methods: serde_json::Map<String, Value> = methods
                .iter()
                .map(|m| {
                    let types: Vec<&str> = m.params.iter().map(|p| p.ty.as_str()).collect();
                    (
                        m.name.clone(),
                        json!({ "name": identifier(&m.name), "params": types, "returns": m.returns }),
                    )
                })
                .collect();
            let constructor: Vec<&str> = constructor.params.iter().map(|p| p.ty.as_str()).collect();
            json!({
                "kind": "design",
                "class": class_name,
                "constructor": constructor,
                "methods": methods,
            })
        }
    })
}

/// The harness file (`whlah_main.py`): the runtime followed by the problem's description.
///
/// Errors on a type the translation does not know.
pub fn harness(problem: &Problem) -> Result<String, String> {
    let spec = serde_json::to_string(&spec(problem)?).map_err(|e| e.to_string())?;
    // A JSON string is also a valid Python string literal.
    let literal = serde_json::to_string(&spec).map_err(|e| e.to_string())?;
    Ok(format!(
        "{RUNTIME}\n\nWHLAH_SPEC = json.loads({literal})\n\nif __name__ == \"__main__\":\n    whlah_main(WHLAH_SPEC)\n"
    ))
}

/// Checks the answer in `src` and copies it with the harness into `out`.
pub fn compile(src: &Path, out: &Path, _container: bool) -> Vec<String> {
    vec![
        "python3".into(),
        "-I".into(),
        "-B".into(),
        src.join(HARNESS_FILE).display().to_string(),
        "--compile".into(),
        out.display().to_string(),
    ]
}

/// Runs the harness copied into `out` on the tests file `tests`.
pub fn run(out: &Path, tests: &Path) -> Vec<String> {
    vec![
        "python3".into(),
        "-I".into(),
        "-B".into(),
        out.join(HARNESS_FILE).display().to_string(),
        tests.display().to_string(),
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
    fn types_become_type_hints() {
        assert_eq!(
            python_type("list<list<string>>").unwrap(),
            "List[List[str]]"
        );
        assert_eq!(python_type("TreeNode").unwrap(), "Optional[TreeNode]");
        assert_eq!(python_type("float").unwrap(), "float");
        assert!(python_type("list<int").is_err());
        assert!(python_type("char").is_err());
    }

    #[test]
    fn keywords_and_self_get_an_underscore() {
        assert_eq!(identifier("from"), "from_");
        assert_eq!(identifier("self"), "self_");
        assert_eq!(identifier("twoSum"), "twoSum");
    }

    #[test]
    fn starters_look_like_leetcode() {
        let two_sum = starter(&example("0001-two-sum")).unwrap();
        assert!(two_sum.contains(
            "class Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        pass\n"
        ));
        assert!(!two_sum.contains("ListNode"));
        let reverse = starter(&example("0206-reverse-linked-list")).unwrap();
        assert!(reverse.contains("class ListNode:"));
        assert!(reverse.contains("-> Optional[ListNode]:"));
        let lru = starter(&example("0146-lru-cache")).unwrap();
        assert!(lru.contains("class LRUCache:\n\n    def __init__(self, capacity: int):\n"));
        assert!(lru.contains("    def put(self, key: int, value: int) -> None:\n"));
    }

    #[test]
    fn the_harness_carries_the_spec() {
        let text = harness(&example("0146-lru-cache")).unwrap();
        assert!(text.starts_with(RUNTIME));
        assert!(text.contains("WHLAH_SPEC = json.loads(\"{"));
        assert!(text.contains("whlah_main(WHLAH_SPEC)"));
    }

    /// Writes the starter and the harness of a problem in a fresh folder and runs the
    /// harness's compile step on it: the starter must import and expose what is called.
    pub fn python_check(tag: &str, problem: &Problem, file: &str) -> Result<(), String> {
        let base = std::env::temp_dir().join(format!("whlah-py-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (src, out) = (base.join("src"), base.join("out"));
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(src.join(file), starter(problem)?).unwrap();
        fs::write(src.join(HARNESS_FILE), harness(problem)?).unwrap();
        let command = compile(&src, &out, false);
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .map_err(|e| format!("cannot run python3: {e}"))?;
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
    #[ignore = "needs python3"]
    fn example_starters_compile() {
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            python_check(folder, &example(folder), &format!("{folder}.py")).unwrap();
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
    #[ignore = "needs python3 and the data built by `whlah fetch`"]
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
                python_check(
                    &format!("sampled-{folder}"),
                    &problem,
                    &format!("{folder}.py"),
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
