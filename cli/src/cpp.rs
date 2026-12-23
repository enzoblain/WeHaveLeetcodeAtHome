//! C++ translation of the neutral signature: the LeetCode-style starter file and the
//! harness that compiles around it.
//!
//! The rules (types, names, design classes, the harness protocol) are described in
//! `adapters/cpp/README.md`.

use std::path::Path;

use crate::problem::{Method, Param, Problem, Signature};

/// Static part of the harness (`adapters/cpp/harness/runtime.hpp`), written as
/// [`RUNTIME_FILE`] and included by the generated [`MAIN_FILE`].
pub const RUNTIME: &str = include_str!("../../adapters/cpp/harness/runtime.hpp");

/// Name of the static harness file written next to the answer.
pub const RUNTIME_FILE: &str = "whlah_runtime.hpp";

/// Name of the generated harness file, the one translation unit the compiler builds.
pub const MAIN_FILE: &str = "main.cpp";

/// C++20 keywords and alternative tokens, which cannot name a method or parameter.
const KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "class",
    "compl",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
];

/// The C++ name of a LeetCode method or parameter: kept as it is (`twoSum`), or
/// followed by `_` when it is a keyword (`delete_`).
pub fn identifier(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

/// The C++ type of a neutral type: `vector<long long>`, `ListNode*`, `string`... With
/// `std`, standard types are written `std::vector` (in the harness, which does not count
/// on the answer's names).
pub fn cpp_type(neutral: &str, std: bool) -> Result<String, String> {
    let ns = if std { "std::" } else { "" };
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("{ns}vector<{}>", cpp_type(inner, std)?));
    }
    match neutral {
        "int" => Ok("long long".into()),
        "float" => Ok("double".into()),
        "bool" => Ok("bool".into()),
        "string" => Ok(format!("{ns}string")),
        "ListNode" => Ok("ListNode*".into()),
        "TreeNode" => Ok("TreeNode*".into()),
        "void" => Ok("void".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// The parameter list of the starter: vectors by reference as on LeetCode, and the
/// parameter that `mutates` names by reference whatever its type.
fn params_text(params: &[Param], mutates: Option<&str>) -> Result<String, String> {
    let mut parts = Vec::new();
    for p in params {
        let ty = cpp_type(&p.ty, false)?;
        let by_reference = p.ty.starts_with("list<") || mutates == Some(p.name.as_str());
        let amp = if by_reference { "&" } else { "" };
        parts.push(format!("{ty}{amp} {}", identifier(&p.name)));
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
/**
 * Definition for singly-linked list (given by the harness, keep it commented out).
 * struct ListNode {
 *     long long val;
 *     ListNode *next;
 *     ListNode() : val(0), next(nullptr) {}
 *     ListNode(long long x) : val(x), next(nullptr) {}
 *     ListNode(long long x, ListNode *next) : val(x), next(next) {}
 * };
 */
";

const TREE_NODE: &str = "\
/**
 * Definition for a binary tree node (given by the harness, keep it commented out).
 * struct TreeNode {
 *     long long val;
 *     TreeNode *left;
 *     TreeNode *right;
 *     TreeNode() : val(0), left(nullptr), right(nullptr) {}
 *     TreeNode(long long x) : val(x), left(nullptr), right(nullptr) {}
 *     TreeNode(long long x, TreeNode *left, TreeNode *right) : val(x), left(left), right(right) {}
 * };
 */
";

/// The starter file of a problem: the node definitions it uses (commented out, as on
/// LeetCode) and `class Solution` (or the design class) with empty methods.
///
/// Errors on a type the translation does not know.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let types = types_of(&problem.signature);
    let uses = |name: &str| types.iter().any(|t| t.contains(name));
    let mut out = String::new();
    for (name, text) in [("ListNode", LIST_NODE), ("TreeNode", TREE_NODE)] {
        if uses(name) {
            out.push_str(text);
        }
    }
    match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            out.push_str(&format!(
                "class Solution {{\npublic:\n    {} {}({}) {{\n        \n    }}\n}};\n",
                cpp_type(returns, false)?,
                identifier(name),
                params_text(params, mutates.as_deref())?
            ));
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            out.push_str(&format!(
                "class {class_name} {{\npublic:\n    {class_name}({}) {{\n        \n    }}\n",
                params_text(&constructor.params, None)?
            ));
            for m in methods {
                out.push_str(&format!(
                    "    \n    {} {}({}) {{\n        \n    }}\n",
                    cpp_type(&m.returns, false)?,
                    identifier(&m.name),
                    params_text(&m.params, None)?
                ));
            }
            out.push_str("};\n");
        }
    }
    Ok(out)
}

/// The body of `whlah_case` for a function problem: the arguments are read, then the
/// answer is called through `whlah::measure`.
fn function_case(
    name: &str,
    params: &[Param],
    returns: &str,
    mutates: Option<&str>,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, p) in params.iter().enumerate() {
        out.push_str(&format!(
            "    auto a{i} = whlah::arg<{}>(input, {:?});\n",
            cpp_type(&p.ty, true)?,
            p.name
        ));
    }
    let mutated = match mutates {
        None => None,
        Some(m) => Some(
            params
                .iter()
                .position(|p| p.name == m)
                .ok_or_else(|| format!("`mutates` names no parameter: {m}"))?,
        ),
    };
    let args: Vec<String> = (0..params.len()).map(|i| format!("a{i}")).collect();
    let call = format!("whlah_solution.{}({})", identifier(name), args.join(", "));
    let (body, write) = match mutated {
        Some(i) => (
            format!("{call}; return 0;"),
            format!("whlah::to_json(a{i}, out);"),
        ),
        None if returns == "void" => (format!("{call}; return 0;"), "out += \"null\";".into()),
        None => (format!("return {call};"), "whlah::to_json(r, out);".into()),
    };
    // Before the answer's own constructor, which is not loading.
    out.push_str("    whlah::loaded();\n    Solution whlah_solution;\n");
    out.push_str(&format!(
        "    return whlah::measure([&] {{ {body} }}, [&](const auto &r, std::string &out) {{ (void)r; {write} }});\n"
    ));
    Ok(out)
}

/// The body of `whlah_case` for a design problem: the operations are read into one
/// vector of arguments per operation first, then run in order within the measure
/// (results go to vectors reserved before it), and their results written after it.
fn design_case(
    class_name: &str,
    constructor: &[Param],
    methods: &[Method],
) -> Result<String, String> {
    // Index -1 is the constructor, then the methods in order.
    let mut ops: Vec<(String, &[Param], Option<&str>)> =
        vec![(class_name.to_string(), constructor, None)];
    for m in methods {
        ops.push((m.name.clone(), &m.params, Some(m.returns.as_str())));
    }
    let mut out = String::new();
    for (k, (_, params, _)) in ops.iter().enumerate() {
        let fields = params
            .iter()
            .enumerate()
            .map(|(i, p)| Ok(format!("{} a{i};", cpp_type(&p.ty, true)?)))
            .collect::<Result<Vec<_>, String>>()?
            .join(" ");
        out.push_str(&format!(
            "    struct WhlahArgs{k} {{ {fields} }};\n    std::vector<WhlahArgs{k}> whlah_args{k};\n"
        ));
    }
    out.push_str("    std::vector<std::pair<int, size_t>> whlah_order;\n");
    out.push_str(&format!(
        "    for (const whlah::Operation &op : whlah::operations(input, {class_name:?})) {{\n        const std::string &name = *op.name;\n        const whlah::Json &args = *op.args;\n"
    ));
    for (k, (name, params, _)) in ops.iter().enumerate() {
        let reads = (0..params.len())
            .map(|i| {
                Ok(format!(
                    "whlah::op_arg<{}>(args, {i}, name)",
                    cpp_type(&params[i].ty, true)?
                ))
            })
            .collect::<Result<Vec<_>, String>>()?
            .join(", ");
        let keyword = if k == 0 { "if" } else { "} else if" };
        out.push_str(&format!(
            "        {keyword} (name == {name:?}) {{\n            whlah::arity(args, {}, name);\n            whlah_order.push_back({{{k}, whlah_args{k}.size()}});\n            whlah_args{k}.push_back({{{reads}}});\n",
            params.len()
        ));
    }
    out.push_str("        } else {\n            throw whlah::BadTest{\"unknown operation `\" + name + \"`\"};\n        }\n    }\n");
    let mut run = String::new();
    let mut write = String::new();
    for (k, (name, params, returns)) in ops.iter().enumerate() {
        let args = (0..params.len())
            .map(|i| format!("a.a{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let step = match returns {
            None => format!("whlah_object = new {class_name}({args});"),
            Some("void") => format!("whlah_object->{}({args});", identifier(name)),
            // Later operations may change the nodes: they are written as they are now.
            Some(ret) if ret.contains("Node") => {
                out.push_str(&format!(
                    "    std::vector<std::string> whlah_results{k};\n    whlah_results{k}.reserve(whlah_args{k}.size());\n"
                ));
                write.push_str(&format!(
                    "                case {k}: out += whlah_results{k}[whlah_seen[{k}]++]; break;\n"
                ));
                format!(
                    "auto r = whlah_object->{}({args}); std::string text; whlah::to_json(r, text); whlah_results{k}.push_back(std::move(text));",
                    identifier(name)
                )
            }
            Some(ret) => {
                out.push_str(&format!(
                    "    std::vector<{}> whlah_results{k};\n    whlah_results{k}.reserve(whlah_args{k}.size());\n",
                    cpp_type(ret, true)?
                ));
                write.push_str(&format!(
                    "                case {k}: whlah::to_json(whlah_results{k}[whlah_seen[{k}]++], out); break;\n"
                ));
                format!(
                    "whlah_results{k}.push_back(whlah_object->{}({args}));",
                    identifier(name)
                )
            }
        };
        run.push_str(&format!(
            "                case {k}: {{ auto &a = whlah_args{k}[index]; (void)a; {step} break; }}\n"
        ));
    }
    let count = ops.len();
    out.push_str(&format!(
        "    whlah::loaded();\n    return whlah::measure(\n        [&] {{\n            {class_name} *whlah_object = nullptr;\n            for (auto [kind, index] : whlah_order) {{\n                switch (kind) {{\n{run}                }}\n            }}\n            return whlah_object;\n        }},\n        [&](const auto &, std::string &out) {{\n            size_t whlah_seen[{count}] = {{}};\n            (void)whlah_seen;\n            out += '[';\n            for (size_t i = 0; i < whlah_order.size(); i++) {{\n                if (i > 0) out += ',';\n                switch (whlah_order[i].first) {{\n{write}                default: out += \"null\";\n                }}\n            }}\n            out += ']';\n        }});\n"
    ));
    Ok(out)
}

/// The generated translation unit (`main.cpp`): the runtime, the answer, the code
/// reading and calling one test, and `main`.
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
    let answer = format!("{:04}-{}.cpp", problem.id, problem.slug);
    Ok(format!(
        "// Generated by whlah for problem {id}: the harness around the answer.\n\
#include \"{RUNTIME_FILE}\"\n\
\n\
#include \"{answer}\"\n\
\n\
// An answer may `#define int long long`; the harness's own `int main` must not follow it.\n\
#ifdef int\n\
#undef int\n\
#endif\n\
\n\
static whlah::Outcome whlah_case(const whlah::Json &input) {{\n\
{body}}}\n\
\n\
int main(int argc, char **argv) {{ whlah::run(argc, argv, whlah_case); }}\n",
        id = problem.id
    ))
}

/// The compiler arguments shared by the build and the starter check: `g++` in the
/// image, the system's `c++` with `--local`.
fn compiler(src: &Path, container: bool) -> Vec<String> {
    vec![
        if container { "g++" } else { "c++" }.into(),
        "-std=c++20".into(),
        // Warnings are silenced, as LeetCode shows none.
        "-w".into(),
        "-fdiagnostics-color=never".into(),
        src.join(MAIN_FILE).display().to_string(),
    ]
}

/// Compiles the answer with the harness into `<out>/harness` with `-std=c++20 -O2`. A method
/// that ends without its `return` (the untouched starter) stops the program there: the
/// optimizer would let it run on into whatever code follows, which may never end.
pub fn compile(src: &Path, out: &Path, container: bool) -> Vec<String> {
    let mut cmd = compiler(src, container);
    cmd.extend([
        "-O2".into(),
        "-fsanitize=return".into(),
        // The spelling every g++ and clang++ knows; it needs no runtime library.
        "-fsanitize-undefined-trap-on-error".into(),
        "-pthread".into(),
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
    fn keywords_get_an_underscore() {
        assert_eq!(identifier("twoSum"), "twoSum");
        assert_eq!(identifier("delete"), "delete_");
        assert_eq!(identifier("new"), "new_");
    }

    #[test]
    fn types_become_cpp_types() {
        assert_eq!(
            cpp_type("list<list<string>>", false).unwrap(),
            "vector<vector<string>>"
        );
        assert_eq!(
            cpp_type("list<string>", true).unwrap(),
            "std::vector<std::string>"
        );
        assert_eq!(cpp_type("int", false).unwrap(), "long long");
        assert_eq!(cpp_type("TreeNode", false).unwrap(), "TreeNode*");
        assert_eq!(cpp_type("ListNode", false).unwrap(), "ListNode*");
        assert!(cpp_type("list<int", false).is_err());
        assert!(cpp_type("char", false).is_err());
    }

    #[test]
    fn starters_look_like_leetcode() {
        let two_sum = starter(&example("0001-two-sum")).unwrap();
        assert_eq!(
            two_sum,
            "class Solution {\npublic:\n    vector<long long> twoSum(vector<long long>& nums, long long target) {\n        \n    }\n};\n"
        );
        let reverse = starter(&example("0206-reverse-linked-list")).unwrap();
        assert!(reverse.contains(" * struct ListNode {"));
        assert!(reverse.contains("    ListNode* reverseList(ListNode* head) {"));
        let lru = starter(&example("0146-lru-cache")).unwrap();
        assert!(lru.contains("class LRUCache {\npublic:\n    LRUCache(long long capacity) {\n"));
        assert!(lru.contains("    void put(long long key, long long value) {\n"));
    }

    #[test]
    fn the_harness_includes_the_answer() {
        let text = harness(&example("0146-lru-cache")).unwrap();
        assert!(text.contains("#include \"0146-lru-cache.cpp\""));
        assert!(text.contains("#include \"whlah_runtime.hpp\""));
        assert!(text.contains("whlah_object = new LRUCache(a.a0);"));
        let text = harness(&example("0001-two-sum")).unwrap();
        assert!(text.contains("return whlah_solution.twoSum(a0, a1);"));
    }

    #[test]
    fn the_harness_survives_a_macro_that_redefines_int() {
        let text = harness(&example("0001-two-sum")).unwrap();
        let answer = text.find("#include \"0001-two-sum.cpp\"").unwrap();
        let undef = text.find("#undef int").unwrap();
        let main = text.find("int main(").unwrap();
        assert!(answer < undef && undef < main);
    }

    /// Writes the starter and the harness of a problem in a fresh folder and checks them
    /// with the local compiler (`-fsyntax-only`: everything but code generation).
    pub fn cpp_check(tag: &str, problem: &Problem, file: &str) -> Result<(), String> {
        let base = std::env::temp_dir().join(format!("whlah-cpp-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join(file), starter(problem)?).unwrap();
        fs::write(src.join(RUNTIME_FILE), RUNTIME).unwrap();
        fs::write(src.join(MAIN_FILE), harness(problem)?).unwrap();
        let mut command = compiler(&src, false);
        command.push("-fsyntax-only".into());
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .map_err(|e| format!("cannot run c++: {e}"))?;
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
    #[ignore = "needs c++"]
    fn an_answer_defining_int_as_long_long_compiles() {
        let problem = example("0001-two-sum");
        let base = std::env::temp_dir().join(format!("whlah-cpp-define-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let answer = format!("#define int long long\n{}", starter(&problem).unwrap());
        fs::write(base.join("0001-two-sum.cpp"), answer).unwrap();
        fs::write(base.join(RUNTIME_FILE), RUNTIME).unwrap();
        fs::write(base.join(MAIN_FILE), harness(&problem).unwrap()).unwrap();
        let mut command = compiler(&base, false);
        command.push("-fsyntax-only".into());
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&base);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    #[test]
    #[ignore = "needs c++"]
    fn example_starters_compile() {
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            cpp_check(
                &format!("example-{folder}"),
                &example(folder),
                &format!("{folder}.cpp"),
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
    #[ignore = "needs c++ and the data built by `whlah fetch`"]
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
        // Each check compiles the standard headers: run them on every core.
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
                                cpp_check(folder, &problem, &format!("{folder}.cpp")).err()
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
