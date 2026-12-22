//! Comparing an actual output with the expected one, the same way for every language.

use serde_json::Value;

use crate::checkers;
use crate::problem::{Comparison, Problem, Signature};

/// True when `actual` matches `expected` under the problem's comparison mode.
///
/// For design problems the mode applies to each operation's output. A `checker` mode is
/// judged by the built-in checker of that name, which also reads the test `input`; errors
/// when no such checker is built in.
pub fn matches(
    problem: &Problem,
    input: &Value,
    expected: &Value,
    actual: &Value,
) -> Result<bool, String> {
    if let Comparison::Checker { checker } = &problem.comparison {
        return checkers::check(checker, input, expected, actual)
            .ok_or_else(|| format!("no checker named `{checker}` is built in yet"));
    }
    if matches!(problem.signature, Signature::Design { .. }) {
        return Ok(match (expected, actual) {
            (Value::Array(e), Value::Array(a)) => {
                e.len() == a.len()
                    && e.iter()
                        .zip(a)
                        .all(|(e, a)| same(&problem.comparison, e, a))
            }
            _ => false,
        });
    }
    Ok(same(&problem.comparison, expected, actual))
}

fn same(mode: &Comparison, expected: &Value, actual: &Value) -> bool {
    match mode {
        Comparison::Exact | Comparison::Checker { .. } => expected == actual,
        Comparison::Unordered { levels, ordered } => {
            canonical(expected, *ordered, *levels) == canonical(actual, *ordered, *levels)
        }
        Comparison::Float {
            tolerance,
            relative,
        } => close(expected, actual, *tolerance, *relative),
    }
}

/// The value with `levels` list levels sorted below `ordered` outer levels that keep their
/// order, so equal multisets compare equal (an answer made of an ordered pair of unordered lists
/// is `ordered` 1, `levels` 1).
fn canonical(value: &Value, ordered: u32, levels: u32) -> Value {
    match value {
        Value::Array(items) if ordered > 0 => Value::Array(
            items
                .iter()
                .map(|v| canonical(v, ordered - 1, levels))
                .collect(),
        ),
        Value::Array(items) if levels > 0 => {
            let mut items: Vec<Value> = items.iter().map(|v| canonical(v, 0, levels - 1)).collect();
            items.sort_by_key(|v| v.to_string());
            Value::Array(items)
        }
        other => other.clone(),
    }
}

/// Floats within `tolerance` of the expected one, absolute as the statements give it (scaled by
/// `max(1, |expected|)` when `relative`); every other value exact.
fn close(expected: &Value, actual: &Value, tolerance: f64, relative: bool) -> bool {
    match (expected, actual) {
        (Value::Number(e), Value::Number(a)) if e.is_f64() || a.is_f64() => {
            match (e.as_f64(), a.as_f64()) {
                (Some(e), Some(a)) => {
                    (a - e).abs() <= tolerance * if relative { e.abs().max(1.0) } else { 1.0 }
                }
                _ => false,
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len()
                && e.iter()
                    .zip(a)
                    .all(|(e, a)| close(e, a, tolerance, relative))
        }
        _ => expected == actual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn problem(comparison: Comparison, design: bool) -> Problem {
        let signature = if design {
            Signature::Design {
                class_name: "C".into(),
                constructor: crate::problem::Constructor { params: vec![] },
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

    #[test]
    fn exact_keeps_the_order() {
        let p = problem(Comparison::Exact, false);
        assert!(matches(&p, &Value::Null, &json!([0, 1]), &json!([0, 1])).unwrap());
        assert!(!matches(&p, &Value::Null, &json!([0, 1]), &json!([1, 0])).unwrap());
    }

    #[test]
    fn unordered_frees_only_the_given_levels() {
        let one = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 0,
            },
            false,
        );
        assert!(matches(&one, &Value::Null, &json!([0, 1]), &json!([1, 0])).unwrap());
        assert!(!matches(
            &one,
            &Value::Null,
            &json!([[1, 2], [3]]),
            &json!([[3], [2, 1]])
        )
        .unwrap());
        let two = problem(
            Comparison::Unordered {
                levels: 2,
                ordered: 0,
            },
            false,
        );
        assert!(matches(
            &two,
            &Value::Null,
            &json!([[1, 2], [3]]),
            &json!([[3], [2, 1]])
        )
        .unwrap());
        assert!(!matches(
            &two,
            &Value::Null,
            &json!([[1, 2], [3]]),
            &json!([[3], [2, 2]])
        )
        .unwrap());
    }

    #[test]
    fn an_ordered_level_above_an_unordered_one_keeps_its_order() {
        // 2215: [numbers only in nums1, numbers only in nums2], each list in any order.
        let p = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 1,
            },
            false,
        );
        let expected = json!([[1, 3], [4, 6]]);
        assert!(matches(&p, &Value::Null, &expected, &json!([[3, 1], [6, 4]])).unwrap());
        assert!(!matches(&p, &Value::Null, &expected, &json!([[4, 6], [1, 3]])).unwrap());
        assert!(!matches(&p, &Value::Null, &expected, &json!([[1, 3], [4, 7]])).unwrap());
    }

    #[test]
    fn a_set_of_sets_frees_the_inner_lists_too() {
        // 15 and 77: the triplets and the combinations are sets, in any order.
        let p = problem(
            Comparison::Unordered {
                levels: 2,
                ordered: 0,
            },
            false,
        );
        let expected = json!([[-1, -1, 2], [-1, 0, 1]]);
        assert!(matches(
            &p,
            &Value::Null,
            &expected,
            &json!([[1, 0, -1], [2, -1, -1]])
        )
        .unwrap());
        assert!(!matches(&p, &Value::Null, &expected, &json!([[-1, 0, 1]])).unwrap());
        assert!(!matches(&p, &Value::Null, &expected, &json!([[1, 0, -1], [0, 0, 0]])).unwrap());
    }

    #[test]
    fn leaves_keep_their_rounds_but_not_the_order_inside_one() {
        // 366: the leaves of each round come in any order, the rounds do not.
        let p = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 1,
            },
            false,
        );
        let expected = json!([[4, 5, 3], [2], [1]]);
        assert!(matches(&p, &Value::Null, &expected, &json!([[3, 5, 4], [2], [1]])).unwrap());
        assert!(!matches(&p, &Value::Null, &expected, &json!([[1], [2], [4, 5, 3]])).unwrap());
    }

    #[test]
    fn unordered_counts_duplicates() {
        let p = problem(
            Comparison::Unordered {
                levels: 1,
                ordered: 0,
            },
            false,
        );
        assert!(!matches(&p, &Value::Null, &json!([1, 1, 2]), &json!([1, 2, 2])).unwrap());
    }

    #[test]
    fn float_uses_an_absolute_tolerance() {
        let p = problem(
            Comparison::Float {
                tolerance: 1e-5,
                relative: false,
            },
            false,
        );
        assert!(matches(&p, &Value::Null, &json!(2.5), &json!(2.500001)).unwrap());
        assert!(!matches(&p, &Value::Null, &json!(2.5), &json!(2.51)).unwrap());
        assert!(matches(&p, &Value::Null, &json!([1.0, 2]), &json!([1.0000001, 2])).unwrap());
        assert!(!matches(&p, &Value::Null, &json!([1.0, 2]), &json!([1.0, 3])).unwrap());
        // A rounded average is off by more than 10^-5 whatever the size of the answer.
        assert!(!matches(&p, &Value::Null, &json!(2666.66667), &json!(2666.7)).unwrap());
        assert!(!matches(&p, &Value::Null, &json!(2500.0), &json!(2500.0001)).unwrap());
    }

    #[test]
    fn float_without_a_stated_tolerance_is_relative() {
        let p = problem(
            Comparison::Float {
                tolerance: 1e-5,
                relative: true,
            },
            false,
        );
        assert!(matches(&p, &Value::Null, &json!(9999999999.999989), &json!(1e10)).unwrap());
        assert!(!matches(&p, &Value::Null, &json!(2.5), &json!(2.51)).unwrap());
    }

    #[test]
    fn design_outputs_are_compared_per_operation() {
        let p = problem(Comparison::Exact, true);
        assert!(matches(
            &p,
            &Value::Null,
            &json!([null, 1, -1]),
            &json!([null, 1, -1])
        )
        .unwrap());
        assert!(!matches(&p, &Value::Null, &json!([null, 1, -1]), &json!([null, 1])).unwrap());
    }

    #[test]
    fn an_unknown_checker_is_an_error() {
        let p = problem(
            Comparison::Checker {
                checker: "x".into(),
            },
            false,
        );
        assert!(matches(&p, &Value::Null, &json!(1), &json!(1)).is_err());
    }

    #[test]
    fn a_built_in_checker_reads_the_input() {
        let p = problem(
            Comparison::Checker {
                checker: "gray-code".into(),
            },
            false,
        );
        let n = json!({"n": 1});
        assert!(matches(&p, &n, &json!([0, 1]), &json!([0, 1])).unwrap());
        assert!(!matches(&p, &n, &json!([0, 1]), &json!([1, 0])).unwrap());
    }
}
