//! Plausible wrong outputs that every comparison must refuse.
//!
//! The mutations below turn an expected output into the wrong answers a learner is likely to
//! write: the input handed back, lists swapped, the order ignored, one element dropped,
//! duplicated or altered. Small hand-written fixtures run in CI, one per comparison mode and
//! level; an ignored test runs every unordered and checker problem of the catalogue.

use serde_json::Value;

/// A wrong output and the mutation that made it.
pub struct Wrong {
    pub kind: &'static str,
    pub output: Value,
}

/// How a mutation is known to be wrong whatever the comparison mode.
#[derive(Clone, Copy, PartialEq)]
enum Why {
    /// The multiset of leaves differs at some level, so no mode may accept it.
    Content,
    /// Only the order differs: wrong for a mode that keeps that order, which `wrong_for` checks.
    Order,
}

/// Every plausible wrong output for `expected` and the test `input`, with the reason it is wrong.
fn mutations(input: &Value, expected: &Value) -> Vec<(Wrong, Why)> {
    let mut all = Vec::new();
    let mut push = |kind, output: Option<Value>, why| {
        if let Some(output) = output {
            all.push((Wrong { kind, output }, why));
        }
    };
    if let Value::Object(params) = input {
        for value in params.values() {
            push("input unchanged", Some(value.clone()), Why::Content);
        }
    }
    push(
        "element dropped",
        edit_leaf_list(expected, drop_one),
        Why::Content,
    );
    push(
        "element duplicated",
        edit_leaf_list(expected, dup_one),
        Why::Content,
    );
    push("element altered", alter_first(expected), Why::Content);
    push(
        "element moved to another list",
        move_between_lists(expected),
        Why::Content,
    );
    push("lists swapped", swap_outer(expected), Why::Order);
    push("order ignored", reverse_outer(expected), Why::Order);
    all
}

/// Whether `candidate` is certainly a wrong answer to `expected` for a mode that keeps the order
/// of the outer `ordered` levels (`None`: every level, as `exact` does).
fn wrong_for(why: Why, expected: &Value, candidate: &Value, ordered: Option<u32>) -> bool {
    match why {
        Why::Content => sorted(expected) != sorted(candidate),
        Why::Order => match ordered {
            None => expected != candidate,
            Some(0) => false,
            // The outer level keeps its order: elements that differ even once sorted inside
            // cannot change place.
            Some(_) => match (expected, candidate) {
                (Value::Array(e), Value::Array(c)) => {
                    e.len() == c.len() && e.iter().zip(c).any(|(e, c)| sorted(e) != sorted(c))
                }
                _ => false,
            },
        },
    }
}

/// Whether two values differ by more than 1% of the expected number somewhere (or in shape):
/// what a float comparison must refuse, whatever its tolerance is.
fn far(expected: &Value, candidate: &Value) -> bool {
    match (expected, candidate) {
        (Value::Number(e), Value::Number(c)) => match (e.as_f64(), c.as_f64()) {
            (Some(e), Some(c)) => (e - c).abs() > 0.01 * e.abs().max(1.0),
            _ => true,
        },
        (Value::Array(e), Value::Array(c)) => {
            e.len() != c.len() || e.iter().zip(c).any(|(e, c)| far(e, c))
        }
        _ => expected != candidate,
    }
}

/// The value with every list sorted at every level: the coarsest comparison there is.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Array(items) => {
            let mut items: Vec<Value> = items.iter().map(sorted).collect();
            items.sort_by_key(|v| v.to_string());
            Value::Array(items)
        }
        other => other.clone(),
    }
}

/// Applies `edit` to the first list that holds scalars, found depth first.
fn edit_leaf_list(value: &Value, edit: fn(&mut Vec<Value>) -> bool) -> Option<Value> {
    let Value::Array(items) = value else {
        return None;
    };
    let mut items = items.clone();
    if items.iter().any(|v| !v.is_array()) {
        return edit(&mut items).then_some(Value::Array(items));
    }
    for i in 0..items.len() {
        if let Some(inner) = edit_leaf_list(&items[i], edit) {
            items[i] = inner;
            return Some(Value::Array(items));
        }
    }
    None
}

fn drop_one(items: &mut Vec<Value>) -> bool {
    items.pop().is_some()
}

fn dup_one(items: &mut Vec<Value>) -> bool {
    match items.first().cloned() {
        Some(first) => {
            items.push(first);
            true
        }
        None => false,
    }
}

/// The first number or string changed, or the first boolean flipped.
fn alter_first(value: &Value) -> Option<Value> {
    match value {
        // 2% off, far beyond any tolerance the catalogue uses.
        Value::Number(n) if n.is_f64() => {
            let n = n.as_f64()?;
            Some(Value::from(n + 0.02 * n.abs().max(1.0)))
        }
        Value::Number(n) => Some(Value::from(n.as_i64()?.checked_add(1)?)),
        Value::String(s) => Some(Value::from(format!("{s}x"))),
        Value::Bool(b) => Some(Value::Bool(!b)),
        Value::Array(items) => {
            let mut items = items.clone();
            for i in 0..items.len() {
                if let Some(changed) = alter_first(&items[i]) {
                    items[i] = changed;
                    return Some(Value::Array(items));
                }
            }
            None
        }
        _ => None,
    }
}

/// The last leaf of the first inner list moved to the end of the second one: the same leaves,
/// grouped differently.
fn move_between_lists(value: &Value) -> Option<Value> {
    let Value::Array(items) = value else {
        return None;
    };
    let mut items = items.clone();
    let lists: Vec<usize> = (0..items.len()).filter(|&i| items[i].is_array()).collect();
    let [a, b, ..] = lists[..] else {
        return None;
    };
    let moved = items[a].as_array_mut()?.pop()?;
    items[b].as_array_mut()?.push(moved);
    Some(Value::Array(items))
}

fn swap_outer(value: &Value) -> Option<Value> {
    let Value::Array(items) = value else {
        return None;
    };
    let mut items = items.clone();
    let last = items.len().checked_sub(1)?;
    (last > 0).then(|| {
        items.swap(0, last);
        Value::Array(items)
    })
}

fn reverse_outer(value: &Value) -> Option<Value> {
    let Value::Array(items) = value else {
        return None;
    };
    let mut items = items.clone();
    items.reverse();
    Some(Value::Array(items))
}

/// The wrong outputs that every mode of `comparison` must refuse for this test.
///
/// For a checker only the content mutations are certain: others may be valid answers, so the
/// caller judges them. `ordered` is how many outer levels keep their order.
pub fn certainly_wrong(
    comparison: &crate::problem::Comparison,
    input: &Value,
    expected: &Value,
) -> Vec<Wrong> {
    use crate::problem::Comparison;
    let ordered = match comparison {
        Comparison::Exact | Comparison::Float { .. } => None,
        Comparison::Unordered { ordered, .. } => Some(*ordered),
        Comparison::Checker { .. } => Some(0),
    };
    let float = matches!(comparison, Comparison::Float { .. });
    mutations(input, expected)
        .into_iter()
        .filter(|(w, why)| {
            if float {
                // Numbers that agree within 1% (a parameter equal to the answer, big values
                // that differ in their last digits) are not a wrong answer for a tolerance.
                far(expected, &w.output)
            } else {
                wrong_for(*why, expected, &w.output, ordered)
            }
        })
        .map(|(w, _)| w)
        .collect()
}

/// Every mutation that differs from `expected`, certain or not: what a checker is run against.
pub fn all_wrong(input: &Value, expected: &Value) -> Vec<Wrong> {
    mutations(input, expected)
        .into_iter()
        .map(|(w, _)| w)
        .filter(|w| w.output != *expected)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::matches;
    use crate::problem::{Comparison, Constructor, Problem, Signature};
    use serde_json::json;

    fn problem(comparison: Comparison, design: bool) -> Problem {
        let signature = if design {
            Signature::Design {
                class_name: "C".into(),
                constructor: Constructor { params: vec![] },
                methods: vec![],
            }
        } else {
            Signature::Function {
                name: "f".into(),
                params: vec![],
                returns: "int".into(),
                mutates: None,
            }
        };
        Problem {
            id: 1,
            slug: "x".into(),
            title: "X".into(),
            difficulty: "easy".into(),
            signature,
            comparison,
            limits: None,
        }
    }

    /// The expected output is accepted and every certain wrong output is refused; returns the
    /// kinds of mutation that were exercised.
    fn refuses_the_wrong(p: &Problem, input: Value, expected: Value) -> Vec<&'static str> {
        assert!(matches(p, &input, &expected, &expected).unwrap());
        let wrong = certainly_wrong(&p.comparison, &input, &expected);
        for w in &wrong {
            assert!(
                !matches(p, &input, &expected, &w.output).unwrap(),
                "{}: {} accepted for {expected}",
                w.kind,
                w.output
            );
        }
        wrong.iter().map(|w| w.kind).collect()
    }

    fn has_all(kinds: &[&str], wanted: &[&str]) {
        for kind in wanted {
            assert!(kinds.contains(kind), "no `{kind}` among {kinds:?}");
        }
    }

    #[test]
    fn exact_refuses_every_mutation() {
        let p = problem(Comparison::Exact, false);
        let kinds = refuses_the_wrong(
            &p,
            json!({"nums": [9, 9], "target": 3}),
            json!([[1, 2], [3, 4], [5]]),
        );
        has_all(
            &kinds,
            &[
                "input unchanged",
                "element dropped",
                "element duplicated",
                "element altered",
                "element moved to another list",
                "lists swapped",
                "order ignored",
            ],
        );
        refuses_the_wrong(&p, json!({"nums": [3, 1, 2, 7]}), json!([1, 2, 3]));
        refuses_the_wrong(&p, json!({"s": "ab"}), json!("ba"));
    }

    #[test]
    fn one_unordered_level_refuses_what_changes_the_content() {
        let p = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 0,
            },
            false,
        );
        let kinds = refuses_the_wrong(&p, json!({"nums": [3, 1, 2, 7]}), json!([1, 2, 3]));
        has_all(
            &kinds,
            &["input unchanged", "element dropped", "element duplicated"],
        );
        // The order is free at that level: reversing is not a wrong answer.
        assert!(!kinds.contains(&"order ignored"));
        // Inner lists of an answer that frees one level only keep their order.
        let nested = json!([[1, 2], [3]]);
        let kinds = refuses_the_wrong(&p, json!({"n": 3}), nested);
        has_all(&kinds, &["element moved to another list"]);
    }

    #[test]
    fn two_unordered_levels_refuse_regrouped_leaves() {
        let p = problem(
            Comparison::Unordered {
                levels: 2,
                ordered: 0,
            },
            false,
        );
        let kinds = refuses_the_wrong(
            &p,
            json!({"nums": [-1, 0, 1, 2, -1, -4]}),
            json!([[-1, -1, 2], [-1, 0, 1]]),
        );
        has_all(
            &kinds,
            &[
                "element dropped",
                "element duplicated",
                "element altered",
                "element moved to another list",
            ],
        );
    }

    #[test]
    fn an_ordered_level_above_an_unordered_one_refuses_swapped_lists() {
        let p = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 1,
            },
            false,
        );
        let kinds = refuses_the_wrong(
            &p,
            json!({"nums1": [1, 2, 3], "nums2": [2, 4, 6]}),
            json!([[1, 3], [4, 6]]),
        );
        has_all(
            &kinds,
            &["lists swapped", "order ignored", "element dropped"],
        );
        let kinds = refuses_the_wrong(
            &p,
            json!({"root": [1, 2, 3, 4, 5]}),
            json!([[4, 5, 3], [2], [1]]),
        );
        has_all(&kinds, &["lists swapped", "order ignored"]);
    }

    #[test]
    fn float_refuses_a_shifted_value() {
        let p = problem(
            Comparison::Float {
                tolerance: 1e-5,
                relative: false,
            },
            false,
        );
        let kinds = refuses_the_wrong(&p, json!({"nums": [1, 2]}), json!(2.5));
        has_all(&kinds, &["element altered"]);
        refuses_the_wrong(&p, json!({"nums": [1, 2]}), json!([1.5, 2.25]));
    }

    #[test]
    fn design_outputs_refuse_a_missing_or_extra_operation() {
        for comparison in [
            Comparison::Exact,
            Comparison::Unordered {
                levels: 1,
                ordered: 0,
            },
        ] {
            let p = problem(comparison, true);
            let kinds = refuses_the_wrong(
                &p,
                json!({"operations": ["push", "top"], "arguments": [[1], []]}),
                json!([null, 1]),
            );
            has_all(&kinds, &["element dropped", "element duplicated"]);
        }
    }

    #[test]
    fn checkers_refuse_the_wrong_outputs_they_judge() {
        let gray = problem(
            Comparison::Checker {
                checker: "gray-code".into(),
            },
            false,
        );
        let input = json!({"n": 2});
        let expected = json!([0, 1, 3, 2]);
        assert!(matches(&gray, &input, &expected, &expected).unwrap());
        // A valid answer other than the expected one stays accepted.
        assert!(matches(&gray, &input, &expected, &json!([0, 2, 3, 1])).unwrap());
        let wrong = all_wrong(&input, &expected);
        assert!(wrong.len() >= 5);
        for w in wrong {
            assert!(
                !matches(&gray, &input, &expected, &w.output).unwrap(),
                "{}: {}",
                w.kind,
                w.output
            );
        }
        let peak = problem(
            Comparison::Checker {
                checker: "find-peak-element".into(),
            },
            false,
        );
        let input = json!({"nums": [1, 2, 1, 3, 5, 6, 4]});
        for w in all_wrong(&input, &json!(5)) {
            assert!(
                !matches(&peak, &input, &json!(5), &w.output).unwrap(),
                "{}: {}",
                w.kind,
                w.output
            );
        }
    }

    #[test]
    fn a_mutation_equal_to_the_expected_output_is_not_wrong() {
        // Two released numbers of a phone directory: swapping or reversing changes nothing.
        let expected = json!([null, null]);
        let input = json!({"operations": ["release", "release"], "arguments": [[1], [2]]});
        let wrong = all_wrong(&input, &expected);
        assert!(!wrong.is_empty());
        assert!(wrong.iter().all(|w| w.output != expected));
    }

    /// Checker problems on which a mutation is itself a valid answer, so accepting it is right:
    /// the statement takes any valid answer, and on a tiny or degenerate test (equal values, a
    /// symmetric input, the input already satisfying the statement) the mutated output is one of
    /// them. Each entry was read against its statement; for 379, `get` may give any free number,
    /// and for 3313 any of the nodes marked last.
    const VALID_ANSWERS: &[u32] = &[
        280, 324, 368, 379, 411, 451, 667, 742, 751, 760, 767, 791, 870, 888, 905, 927, 932, 936,
        942, 969, 1042, 1054, 1111, 1125, 1253, 1282, 1304, 1317, 1382, 1417, 1488, 1548, 1605,
        1743, 1968, 1982, 2028, 2097, 2099, 2122, 2178, 2212, 2334, 2371, 2610, 2647, 2699, 2732,
        2733, 2903, 2905, 2966, 3063, 3311, 3313,
    ];

    /// Runs every wrong output against every unordered and checker problem of the catalogue, and
    /// the exact and float ones with the mutations that are certainly wrong: none may be
    /// accepted, unless the problem is in `VALID_ANSWERS`.
    #[test]
    #[ignore = "needs the data built by `whlah fetch`"]
    fn no_wrong_output_is_accepted_in_the_catalogue() {
        let data = crate::home::data_dir().unwrap();
        let index = crate::index::load(&data).unwrap();
        let mut accepted: Vec<String> = Vec::new();
        let mut unexplained = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let (mut runs, mut problems) = (0, 0);
        for entry in &index.problems {
            let folder = data.join("problems").join(&entry.folder);
            let p = crate::problem::load(&folder).unwrap();
            let tests: Value =
                serde_json::from_str(&std::fs::read_to_string(folder.join("tests.json")).unwrap())
                    .unwrap();
            let checker = match &p.comparison {
                Comparison::Checker { checker } if !crate::checkers::is_built_in(checker) => {
                    continue
                }
                Comparison::Checker { .. } => true,
                _ => false,
            };
            problems += 1;
            for test in tests["tests"].as_array().unwrap() {
                let (input, expected) = (&test["input"], &test["output"]);
                let wrong = if checker {
                    all_wrong(input, expected)
                } else {
                    certainly_wrong(&p.comparison, input, expected)
                };
                for w in wrong {
                    runs += 1;
                    let verdict = std::panic::catch_unwind(|| {
                        matches(&p, input, expected, &w.output).unwrap_or(false)
                    });
                    if !verdict.unwrap_or(false) {
                        continue;
                    }
                    if checker && VALID_ANSWERS.contains(&p.id) {
                        seen.insert(p.id);
                    } else {
                        let line = format!("{} {}: {}", p.id, p.slug, w.kind);
                        if !accepted.contains(&line) {
                            accepted.push(line.clone());
                            unexplained.push(format!("{line} on {input} -> {}", w.output));
                        }
                    }
                }
            }
        }
        println!("{runs} wrong outputs run on {problems} problems");
        let stale: Vec<_> = VALID_ANSWERS
            .iter()
            .filter(|id| !seen.contains(id))
            .collect();
        assert!(
            stale.is_empty(),
            "explained but no longer accepted: {stale:?}"
        );
        assert!(
            unexplained.is_empty(),
            "wrong outputs accepted:\n{}",
            unexplained.join("\n")
        );
    }
}
