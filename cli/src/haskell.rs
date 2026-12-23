//! Haskell translation of the neutral signature: the starter file and the harness that
//! compiles around it.
//!
//! The rules (types, names, design operations in `IO`, the harness protocol) are
//! described in `adapters/haskell/README.md`.

use std::path::Path;

use crate::problem::{Method, Param, Problem, Signature};

/// The static harness files, written next to the answer as they are named here.
pub const STATIC_FILES: [(&str, &str); 3] = [
    (
        "build.sh",
        include_str!("../../adapters/haskell/harness/build.sh"),
    ),
    (
        "WhlahTypes.hs",
        include_str!("../../adapters/haskell/harness/WhlahTypes.hs"),
    ),
    (
        "WhlahRuntime.hs",
        include_str!("../../adapters/haskell/harness/WhlahRuntime.hs"),
    ),
];

/// Name of the generated harness file, the program's entry point.
pub const MAIN_FILE: &str = "WhlahMain.hs";

/// Haskell keywords, which cannot name a function or parameter.
const KEYWORDS: &[&str] = &[
    "case", "class", "data", "default", "deriving", "do", "else", "foreign", "if", "import", "in",
    "infix", "infixl", "infixr", "instance", "let", "module", "newtype", "of", "then", "type",
    "where",
];

/// Functions the Prelude exports: an answer defining one hides it, so that using its
/// own is not ambiguous.
const PRELUDE: &[&str] = &[
    "abs",
    "all",
    "and",
    "any",
    "appendFile",
    "asTypeOf",
    "atan2",
    "break",
    "ceiling",
    "compare",
    "concat",
    "concatMap",
    "const",
    "cos",
    "curry",
    "cycle",
    "decodeFloat",
    "div",
    "divMod",
    "drop",
    "dropWhile",
    "either",
    "elem",
    "error",
    "even",
    "exp",
    "exponent",
    "fail",
    "filter",
    "flip",
    "floor",
    "fmap",
    "foldMap",
    "foldl",
    "foldl1",
    "foldr",
    "foldr1",
    "fromEnum",
    "fromInteger",
    "fromIntegral",
    "fst",
    "gcd",
    "getChar",
    "getContents",
    "getLine",
    "head",
    "id",
    "init",
    "interact",
    "iterate",
    "last",
    "lcm",
    "length",
    "lex",
    "lines",
    "log",
    "logBase",
    "lookup",
    "map",
    "mapM",
    "mapM_",
    "max",
    "maxBound",
    "maximum",
    "maybe",
    "mconcat",
    "mempty",
    "min",
    "minBound",
    "minimum",
    "mod",
    "negate",
    "not",
    "notElem",
    "null",
    "odd",
    "or",
    "otherwise",
    "pi",
    "pred",
    "print",
    "product",
    "pure",
    "putChar",
    "putStr",
    "putStrLn",
    "quot",
    "quotRem",
    "read",
    "readFile",
    "readIO",
    "readLn",
    "reads",
    "recip",
    "rem",
    "repeat",
    "replicate",
    "return",
    "reverse",
    "round",
    "scanl",
    "scanl1",
    "scanr",
    "scanr1",
    "seq",
    "sequence",
    "sequence_",
    "show",
    "showChar",
    "showString",
    "shows",
    "signum",
    "sin",
    "snd",
    "span",
    "splitAt",
    "sqrt",
    "subtract",
    "succ",
    "sum",
    "tail",
    "take",
    "takeWhile",
    "tan",
    "toEnum",
    "toInteger",
    "traverse",
    "truncate",
    "uncurry",
    "undefined",
    "unlines",
    "until",
    "unwords",
    "unzip",
    "unzip3",
    "words",
    "writeFile",
    "zip",
    "zip3",
    "zipWith",
    "zipWith3",
];

/// Names a design type cannot take: the harness's and the Prelude's types and
/// constructors (the type's constructor has its name).
const TAKEN_TYPES: &[&str] = &[
    "Tree",
    "Node",
    "Nil",
    "Int",
    "Integer",
    "Double",
    "Float",
    "Bool",
    "Char",
    "String",
    "Maybe",
    "Either",
    "IO",
    "Ordering",
    "Word",
    "Just",
    "Nothing",
    "Left",
    "Right",
    "True",
    "False",
    "LT",
    "EQ",
    "GT",
    "Eq",
    "Ord",
    "Show",
    "Read",
    "Enum",
    "Bounded",
    "Num",
    "Integral",
    "Functor",
    "Monad",
    "Applicative",
    "Foldable",
    "Traversable",
    "Semigroup",
    "Monoid",
    "Rational",
    "FilePath",
];

/// The Haskell name of a LeetCode function or parameter: its own camel case with a
/// lower-case first letter, followed by `'` when it is a keyword (`type'`).
pub fn identifier(name: &str) -> String {
    let mut chars = name.chars();
    let lowered: String = match chars.next() {
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
        None => String::new(),
    };
    if KEYWORDS.contains(&lowered.as_str()) {
        format!("{lowered}'")
    } else {
        lowered
    }
}

/// The type of a design class: its own name, followed by `'` when the harness or the
/// Prelude has it (`Tree'`).
pub fn type_name(class_name: &str) -> String {
    if TAKEN_TYPES.contains(&class_name) {
        format!("{class_name}'")
    } else {
        class_name.into()
    }
}

/// The function making a design object: `newLRUCache`.
fn constructor_name(class_name: &str) -> String {
    format!("new{}", type_name(class_name))
}

/// The Haskell name of a design operation: [`identifier`], with the constructor's
/// name taken.
fn method_name(class_name: &str, name: &str) -> String {
    let id = identifier(name);
    if id == constructor_name(class_name) {
        format!("{id}'")
    } else {
        id
    }
}

/// The Haskell type of a neutral type: `[Int]`, `[Int]` for a list node, `Tree`...
pub fn haskell_type(neutral: &str) -> Result<String, String> {
    if let Some(inner) = neutral.strip_prefix("list<") {
        let inner = inner
            .strip_suffix('>')
            .ok_or_else(|| format!("unknown type `{neutral}`"))?;
        return Ok(format!("[{}]", haskell_type(inner)?));
    }
    match neutral {
        "int" => Ok("Int".into()),
        "float" => Ok("Double".into()),
        "bool" => Ok("Bool".into()),
        "string" => Ok("String".into()),
        "ListNode" => Ok("[Int]".into()),
        "TreeNode" => Ok("Tree".into()),
        "void" => Ok("()".into()),
        other => Err(format!("unknown type `{other}`")),
    }
}

/// `name :: A -> B -> C`, with `prefix` types (the design object) before the
/// parameters and the result in `IO` when `io` is set.
fn type_signature(
    name: &str,
    prefix: &[String],
    params: &[Param],
    returns: &str,
    io: bool,
) -> Result<String, String> {
    let mut parts: Vec<String> = prefix.to_vec();
    for p in params {
        parts.push(haskell_type(&p.ty)?);
    }
    let ret = haskell_type(returns)?;
    parts.push(if io { format!("IO {ret}") } else { ret });
    Ok(format!("{name} :: {}", parts.join(" -> ")))
}

/// The parameter names of a definition, each preceded by a space.
fn params_text(params: &[Param]) -> String {
    params
        .iter()
        .map(|p| format!(" {}", identifier(&p.name)))
        .collect()
}

/// The body of a starter operation: `return ()` for `()`, else an error, so the file
/// compiles as written.
fn empty_body(returns: &str, io: bool) -> &'static str {
    if returns == "void" && io {
        "return ()"
    } else if returns == "void" {
        "()"
    } else {
        "error \"not implemented\""
    }
}

/// Every neutral type of the signature, to know whether the starter needs `Tree`.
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

/// The result type of a function: the mutated parameter's type for an in-place problem,
/// whose answer returns the new value.
fn function_returns<'a>(
    params: &'a [Param],
    returns: &'a str,
    mutates: Option<&str>,
) -> Result<&'a str, String> {
    match mutates {
        Some(m) => params
            .iter()
            .find(|p| p.name == m)
            .map(|p| p.ty.as_str())
            .ok_or_else(|| format!("`mutates` names no parameter: {m}")),
        None => Ok(returns),
    }
}

const TREE: &str = "\
import WhlahTypes (Tree (..))
-- Given by the harness: data Tree = Nil | Node Int Tree Tree
";

/// The starter file of a problem: module `Solution`, the `Tree` import when it uses
/// trees, and the function, or the design type with its constructor function and one
/// `IO` function per operation, each with a body that compiles.
///
/// Errors on a type the translation does not know.
pub fn starter(problem: &Problem) -> Result<String, String> {
    let mut defs = String::new();
    let mut names = vec![];
    match &problem.signature {
        Signature::Function {
            name,
            params,
            returns,
            mutates,
        } => {
            let id = identifier(name);
            let ret = function_returns(params, returns, mutates.as_deref())?;
            defs.push_str(&format!(
                "{}\n{id}{} = {}\n",
                type_signature(&id, &[], params, ret, false)?,
                params_text(params),
                empty_body(ret, false)
            ));
            names.push(id);
        }
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => {
            let ty = type_name(class_name);
            let new = constructor_name(class_name);
            defs.push_str(&format!(
                "-- Replace with your fields (an IORef from Data.IORef, a Data.Map...).\n\
                 data {ty} = {ty}\n\n{}\n{new}{} = return {ty}\n",
                type_signature(&new, &[], &constructor.params, "void", true)?
                    .replace("IO ()", &format!("IO {ty}")),
                params_text(&constructor.params)
            ));
            names.push(new);
            for m in methods {
                let id = method_name(class_name, &m.name);
                defs.push_str(&format!(
                    "\n{}\n{id} self{} = {}\n",
                    type_signature(&id, std::slice::from_ref(&ty), &m.params, &m.returns, true)?,
                    params_text(&m.params),
                    empty_body(&m.returns, true)
                ));
                names.push(id);
            }
        }
    }
    let mut out = String::from("module Solution where\n");
    let hidden: Vec<&str> = PRELUDE
        .iter()
        .copied()
        .filter(|p| names.iter().any(|n| n == p))
        .collect();
    let mut imports = String::new();
    if !hidden.is_empty() {
        imports.push_str(&format!("import Prelude hiding ({})\n", hidden.join(", ")));
    }
    if types_of(&problem.signature)
        .iter()
        .any(|t| t.contains("TreeNode"))
    {
        imports.push_str(TREE);
    }
    if !imports.is_empty() {
        out.push('\n');
        out.push_str(&imports);
    }
    out.push('\n');
    out.push_str(&defs);
    Ok(out)
}

/// The body of `whlahCase` for a function problem: the arguments are read, then the
/// answer is called through `measure`.
fn function_case(name: &str, params: &[Param]) -> String {
    let mut out = String::from("whlahCase input = do\n");
    for (i, p) in params.iter().enumerate() {
        out.push_str(&format!("  a{i} <- arg input {:?}\n", p.name));
    }
    let args: String = (0..params.len()).map(|i| format!(" a{i}")).collect();
    out.push_str(&format!(
        "  measure (return (A.{}{args}))\n",
        identifier(name)
    ));
    out
}

/// The body of `whlahCase` for a design problem: each operation is read into a step
/// first; the steps run in order within the measure, each giving its result.
fn design_case(class_name: &str, constructor: &[Param], methods: &[Method]) -> String {
    let mut out = format!(
        "whlahCase input = do\n  ops <- operations input {class_name:?}\n  steps <- mapM step ops\n  \
         measure (newIORef Nothing >>= \\obj -> mapM ($ obj) steps)\n  where\n    \
         step (name, args) = case name of\n"
    );
    let mut ops: Vec<(&str, &[Param], bool)> = vec![(class_name, constructor, true)];
    for m in methods {
        ops.push((&m.name, &m.params, false));
    }
    for (name, params, is_constructor) in ops {
        out.push_str(&format!(
            "      {name:?} -> do\n        arity args {} name\n",
            params.len()
        ));
        for i in 0..params.len() {
            out.push_str(&format!("        a{i} <- opArg args {i} name\n"));
        }
        let args: String = (0..params.len()).map(|i| format!(" a{i}")).collect();
        let call = if is_constructor {
            format!(
                "A.{}{args} >>= writeIORef obj . Just >> return (Out ())",
                constructor_name(class_name)
            )
        } else {
            format!(
                "the obj >>= \\o -> Out <$> A.{} o{args}",
                method_name(class_name, name)
            )
        };
        out.push_str(&format!("        return (\\obj -> {call})\n"));
    }
    out.push_str("      _ -> unknown name\n");
    out
}

/// The generated entry point (`WhlahMain.hs`): the code reading and calling one test,
/// and the test loop.
///
/// Errors on a type the translation does not know.
pub fn harness(problem: &Problem) -> Result<String, String> {
    // The starter's types are checked here too, so an unknown one fails early.
    starter(problem)?;
    let body = match &problem.signature {
        Signature::Function { name, params, .. } => function_case(name, params),
        Signature::Design {
            class_name,
            constructor,
            methods,
        } => design_case(class_name, &constructor.params, methods),
    };
    Ok(format!(
        "-- Generated by whlah for problem {id}: the harness around the answer.\n\
         module Main (main) where\n\
         \n\
         import Data.IORef\n\
         import WhlahRuntime\n\
         import qualified Solution as A\n\
         \n\
         whlahCase :: Json -> IO Outcome\n\
         {body}\n\
         main :: IO ()\n\
         main = run whlahCase\n",
        id = problem.id
    ))
}

/// Builds the answer with the harness into `<out>/harness` with `build.sh`, which runs
/// `ghc -O2`.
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
    fn names_keep_their_camel_case() {
        assert_eq!(identifier("twoSum"), "twoSum");
        assert_eq!(identifier("isValidBST"), "isValidBST");
        assert_eq!(identifier("type"), "type'");
        assert_eq!(identifier("Nums"), "nums");
        assert_eq!(type_name("LRUCache"), "LRUCache");
        assert_eq!(type_name("Tree"), "Tree'");
        assert_eq!(constructor_name("LRUCache"), "newLRUCache");
        assert_eq!(method_name("Foo", "newFoo"), "newFoo'");
    }

    #[test]
    fn types_become_haskell_types() {
        assert_eq!(haskell_type("list<list<string>>").unwrap(), "[[String]]");
        assert_eq!(haskell_type("int").unwrap(), "Int");
        assert_eq!(haskell_type("float").unwrap(), "Double");
        assert_eq!(haskell_type("TreeNode").unwrap(), "Tree");
        assert_eq!(haskell_type("ListNode").unwrap(), "[Int]");
        assert_eq!(haskell_type("list<ListNode>").unwrap(), "[[Int]]");
        assert_eq!(haskell_type("void").unwrap(), "()");
        assert!(haskell_type("list<int").is_err());
        assert!(haskell_type("char").is_err());
    }

    #[test]
    fn starters_are_pure_functions_and_io_operations() {
        let two_sum = starter(&example("0001-two-sum")).unwrap();
        assert_eq!(
            two_sum,
            "module Solution where\n\ntwoSum :: [Int] -> Int -> [Int]\n\
             twoSum nums target = error \"not implemented\"\n"
        );
        let reverse = starter(&example("0206-reverse-linked-list")).unwrap();
        assert!(reverse.contains("reverseList :: [Int] -> [Int]\n"));
        let lru = starter(&example("0146-lru-cache")).unwrap();
        assert!(lru.contains("data LRUCache = LRUCache\n"));
        assert!(lru.contains(
            "newLRUCache :: Int -> IO LRUCache\nnewLRUCache capacity = return LRUCache\n"
        ));
        assert!(lru.contains("get :: LRUCache -> Int -> IO Int\n"));
        assert!(lru
            .contains("put :: LRUCache -> Int -> Int -> IO ()\nput self key value = return ()\n"));
    }

    #[test]
    fn the_harness_calls_the_answer() {
        let text = harness(&example("0146-lru-cache")).unwrap();
        assert!(text.contains("A.newLRUCache a0 >>= writeIORef obj . Just"));
        assert!(text.contains("operations input \"LRUCache\""));
        assert!(text.contains("Out <$> A.put o a0 a1"));
        let text = harness(&example("0001-two-sum")).unwrap();
        assert!(text.contains("  measure (return (A.twoSum a0 a1))\n"));
    }

    #[test]
    fn an_answer_without_the_module_header_gets_a_clear_message() {
        let base =
            std::env::temp_dir().join(format!("whlah-haskell-header-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        for (name, text) in STATIC_FILES {
            fs::write(base.join(name), text).unwrap();
        }
        fs::write(
            base.join("0001-two-sum.hs"),
            "twoSum :: [Int] -> Int -> [Int]\ntwoSum _ _ = []\n",
        )
        .unwrap();
        let command = compile(&base, &base.join("out"), false);
        let result = Command::new(&command[0])
            .args(&command[1..])
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&base);
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("must start with `module Solution where`"),
            "{stderr}"
        );
    }

    #[test]
    fn a_module_header_may_be_indented_or_span_lines() {
        for (n, header) in [
            "  module Solution where\n  ",
            "module\n  Solution\n  where\n",
        ]
        .into_iter()
        .enumerate()
        {
            let base = std::env::temp_dir()
                .join(format!("whlah-haskell-layout-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).unwrap();
            // A stand-in for GHC, absent from some machines: only the header check matters.
            fs::write(base.join("ghc"), "#!/bin/sh\nexit 0\n").unwrap();
            let chmod = Command::new("chmod")
                .arg("+x")
                .arg(base.join("ghc"))
                .status();
            assert!(chmod.unwrap().success());
            fs::write(
                base.join("build.sh"),
                STATIC_FILES
                    .iter()
                    .find(|(f, _)| *f == "build.sh")
                    .unwrap()
                    .1,
            )
            .unwrap();
            fs::write(
                base.join("0001-two-sum.hs"),
                format!("{header}twoSum :: [Int] -> Int -> [Int]\n"),
            )
            .unwrap();
            let path = format!("{}:/usr/bin:/bin", base.display());
            let result = Command::new("sh")
                .args([base.join("build.sh"), base.clone(), base.join("out")])
                .env("PATH", path)
                .output()
                .unwrap();
            let _ = fs::remove_dir_all(&base);
            assert!(result.status.success(), "{:?}", result);
        }
    }

    /// Writes the starter and the harness of a problem in a fresh folder and builds them
    /// with the local compiler.
    pub fn haskell_check(tag: &str, problem: &Problem, file: &str) -> Result<(), String> {
        let base = std::env::temp_dir().join(format!("whlah-haskell-{}-{tag}", std::process::id()));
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
    #[ignore = "needs ghc"]
    fn example_starters_compile() {
        for folder in ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"] {
            haskell_check(
                &format!("example-{folder}"),
                &example(folder),
                &format!("{folder}.hs"),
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
    #[ignore = "needs ghc and the data built by `whlah fetch`"]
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
        // Each check compiles the whole harness: run them on every core.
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
                                haskell_check(folder, &problem, &format!("{folder}.hs")).err()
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
