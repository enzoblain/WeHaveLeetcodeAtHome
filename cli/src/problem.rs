//! Loading `problem.json`: the metadata and language-neutral signature of one problem.

use std::fs;
use std::path::Path;

use serde::Deserialize;

/// One parameter of a function, constructor or method.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Param {
    pub name: String,
    /// Neutral type, such as `list<int>` or `TreeNode`.
    #[serde(rename = "type")]
    pub ty: String,
}

/// One method of a design problem.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Method {
    pub name: String,
    pub params: Vec<Param>,
    /// Neutral type, or `void`.
    pub returns: String,
}

/// The constructor of a design problem.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Constructor {
    pub params: Vec<Param>,
}

/// The neutral signature: one function, or a class driven by method calls.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Signature {
    Function {
        name: String,
        params: Vec<Param>,
        /// Neutral type, or `void`.
        returns: String,
        /// In-place problems: the parameter whose value after the call is the output.
        mutates: Option<String>,
    },
    Design {
        #[serde(rename = "className")]
        class_name: String,
        constructor: Constructor,
        methods: Vec<Method>,
    },
}

/// How an actual output is compared with the expected one (`comparison` in `problem.json`).
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Comparison {
    /// Equal values, lists in order.
    Exact,
    /// `levels` list levels may come in any order, below `ordered` outer levels that keep theirs.
    Unordered {
        levels: u32,
        #[serde(default)]
        ordered: u32,
    },
    /// Floats match within `tolerance`, absolute or (`relative`, for a statement that states
    /// none) scaled by `max(1, |expected|)`; the rest is exact.
    Float {
        tolerance: f64,
        #[serde(default)]
        relative: bool,
    },
    /// A checker built into the CLI judges the output.
    Checker { checker: String },
}

/// Resource limits of one problem (`limits` in `problem.json`).
#[derive(Debug, Deserialize, PartialEq, Clone, Copy)]
pub struct Limits {
    /// Maximum time for one test case, in milliseconds.
    #[serde(rename = "timeMs")]
    pub time_ms: u64,
    /// Maximum peak memory of the process running the tests, in megabytes.
    #[serde(rename = "memoryMb")]
    pub memory_mb: u64,
}

/// The fields of `problem.json` the CLI uses; the others are ignored.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Problem {
    pub id: u32,
    pub slug: String,
    pub title: String,
    pub difficulty: String,
    pub signature: Signature,
    pub comparison: Comparison,
    /// Absent until calibrated from the reference solution.
    pub limits: Option<Limits>,
}

/// Reads `problem.json` from a problem folder.
///
/// Errors when the file is missing or does not match the normalized format.
pub fn load(folder: &Path) -> Result<Problem, String> {
    let path = folder.join("problem.json");
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "cannot read {}: {e}; run `whlah fetch` again",
            path.display()
        )
    })?;
    serde_json::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn example(folder: &str) -> Problem {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../schema/examples")
            .join(folder);
        load(&dir).unwrap()
    }

    #[test]
    fn reads_a_function_signature() {
        let p = example("0001-two-sum");
        assert_eq!(p.id, 1);
        let Signature::Function { name, params, .. } = p.signature else {
            panic!("not a function");
        };
        assert_eq!(name, "twoSum");
        assert_eq!(params[0].ty, "list<int>");
    }

    #[test]
    fn reads_a_design_signature() {
        let p = example("0146-lru-cache");
        let Signature::Design {
            class_name,
            methods,
            ..
        } = p.signature
        else {
            panic!("not a design problem");
        };
        assert_eq!(class_name, "LRUCache");
        assert_eq!(methods.len(), 2);
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(load(Path::new("/nonexistent/whlah")).is_err());
    }
}
