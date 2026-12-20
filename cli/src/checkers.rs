//! Built-in checkers for the problems that accept any valid answer.
//!
//! A checker is named after the problem's slug (the `checker` field of `problem.json`). It
//! judges the actual output from the test input and, where the statement asks for an optimum
//! (longest, fewest...), from the expected output, which gives the optimal size or value. An
//! output of the wrong shape is simply wrong.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

type Check = fn(&Value, &Value, &Value) -> Option<bool>;

/// The built-in checkers, by name: each one takes the input, the expected and the actual output.
const CHECKERS: &[(&str, Check)] = &[
    ("gray-code", gray_code),
    ("course-schedule-ii", course_schedule_ii),
    ("largest-divisible-subset", largest_divisible_subset),
    ("sort-characters-by-frequency", sort_characters_by_frequency),
    ("beautiful-arrangement-ii", beautiful_arrangement_ii),
    ("find-anagram-mappings", find_anagram_mappings),
    ("reorganize-string", reorganize_string),
    ("custom-sort-string", custom_sort_string),
    ("advantage-shuffle", advantage_shuffle),
    ("fair-candy-swap", fair_candy_swap),
    ("sort-array-by-parity", sort_array_by_parity),
    ("sort-array-by-parity-ii", sort_array_by_parity_ii),
    ("beautiful-array", beautiful_array),
    ("di-string-match", di_string_match),
    ("pancake-sorting", pancake_sorting),
    ("string-without-aaa-or-bbb", string_without_aaa_or_bbb),
    ("flower-planting-with-no-adjacent", flower_planting),
    ("distant-barcodes", distant_barcodes),
    (
        "maximum-nesting-depth-of-two-valid-parentheses-strings",
        split_parentheses,
    ),
    (
        "circular-permutation-in-binary-representation",
        circular_permutation,
    ),
    (
        "minimum-remove-to-make-valid-parentheses",
        minimum_remove_parentheses,
    ),
    (
        "group-the-people-given-the-group-size-they-belong-to",
        group_the_people,
    ),
    ("find-n-unique-integers-sum-up-to-zero", sum_zero),
    (
        "convert-integer-to-the-sum-of-two-no-zero-integers",
        no_zero_integers,
    ),
    (
        "generate-a-string-with-characters-that-have-odd-counts",
        odd_counts,
    ),
    ("longest-happy-string", longest_happy_string),
    ("build-an-array-with-stack-operations", stack_operations),
    (
        "replace-all-s-to-avoid-consecutive-repeating-characters",
        replace_question_marks,
    ),
    ("restore-the-array-from-adjacent-pairs", restore_from_pairs),
    (
        "array-with-elements-not-equal-to-average-of-neighbors",
        not_average_of_neighbors,
    ),
    ("find-unique-binary-string", unique_binary_string),
    ("find-missing-observations", missing_observations),
    (
        "find-subsequence-of-length-k-with-the-largest-sum",
        largest_sum_subsequence,
    ),
    (
        "convert-an-array-into-a-2d-array-with-conditions",
        distinct_rows,
    ),
    ("neither-minimum-nor-maximum", neither_min_nor_max),
    (
        "find-indices-with-index-and-value-difference-i",
        index_and_value_difference,
    ),
    (
        "find-indices-with-index-and-value-difference-ii",
        index_and_value_difference,
    ),
    (
        "divide-array-into-arrays-with-max-difference",
        divide_with_max_difference,
    ),
];

/// Whether a checker with this name is built in.
pub fn is_built_in(name: &str) -> bool {
    CHECKERS.iter().any(|(n, _)| *n == name)
}

/// Judges `actual` with the checker `name`; `None` when no such checker is built in.
pub fn check(name: &str, input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let (_, checker) = CHECKERS.iter().find(|(n, _)| *n == name)?;
    Some(checker(input, expected, actual).unwrap_or(false))
}

fn int(v: &Value) -> Option<i64> {
    v.as_i64()
}

fn ints(v: &Value) -> Option<Vec<i64>> {
    v.as_array()?.iter().map(int).collect()
}

fn int_rows(v: &Value) -> Option<Vec<Vec<i64>>> {
    v.as_array()?.iter().map(ints).collect()
}

fn text(v: &Value) -> Option<&str> {
    v.as_str()
}

fn texts(v: &Value) -> Option<Vec<&str>> {
    v.as_array()?.iter().map(text).collect()
}

fn sorted<T: Ord + Clone>(items: &[T]) -> Vec<T> {
    let mut items = items.to_vec();
    items.sort();
    items
}

/// Whether `a` holds the same items as `b`, counting duplicates.
fn same_multiset<T: Ord + Clone>(a: &[T], b: &[T]) -> bool {
    sorted(a) == sorted(b)
}

fn same_letters(a: &str, b: &str) -> bool {
    same_multiset(
        &a.chars().collect::<Vec<_>>(),
        &b.chars().collect::<Vec<_>>(),
    )
}

/// Whether `items` is a permutation of `start..start + len`.
fn permutation_from(items: &[i64], start: i64) -> bool {
    sorted(items)
        .iter()
        .enumerate()
        .all(|(i, &v)| v == start + i as i64)
}

fn no_adjacent_equal<T: PartialEq>(items: &[T]) -> bool {
    items.windows(2).all(|w| w[0] != w[1])
}

/// Whether `sub` can be read in order inside `whole`.
fn subsequence<T: PartialEq>(sub: &[T], whole: &[T]) -> bool {
    let mut rest = whole.iter();
    sub.iter().all(|x| rest.any(|y| y == x))
}

/// A Gray-code cycle of `2^n` values starting at `start`.
fn gray_cycle(n: i64, start: i64, actual: &[i64]) -> bool {
    if !(0..=20).contains(&n) {
        return false;
    }
    let size = 1usize << n;
    actual.len() == size
        && actual.first() == Some(&start)
        && permutation_from(actual, 0)
        && (0..size).all(|i| (actual[i] ^ actual[(i + 1) % size]).count_ones() == 1 || size == 1)
}

fn gray_code(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    Some(gray_cycle(int(&input["n"])?, 0, &ints(actual)?))
}

fn circular_permutation(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    Some(gray_cycle(
        int(&input["n"])?,
        int(&input["start"])?,
        &ints(actual)?,
    ))
}

/// A topological order of the courses, or no order when the expected output says none exists.
fn course_schedule_ii(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["numCourses"])?;
    let order = ints(actual)?;
    if ints(expected)?.is_empty() {
        return Some(order.is_empty());
    }
    if order.len() != n as usize || !permutation_from(&order, 0) {
        return Some(false);
    }
    let mut position = vec![0; order.len()];
    for (i, &c) in order.iter().enumerate() {
        position[c as usize] = i;
    }
    let prerequisites = int_rows(&input["prerequisites"])?;
    Some(prerequisites.iter().all(|p| {
        p.len() == 2
            && (0..n).contains(&p[0])
            && (0..n).contains(&p[1])
            && position[p[1] as usize] < position[p[0] as usize]
    }))
}

fn largest_divisible_subset(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let nums: HashSet<i64> = ints(&input["nums"])?.into_iter().collect();
    let subset = sorted(&ints(actual)?);
    Some(
        subset.len() == ints(expected)?.len()
            && no_adjacent_equal(&subset)
            && subset.iter().all(|x| nums.contains(x))
            && subset.windows(2).all(|w| w[0] != 0 && w[1] % w[0] == 0),
    )
}

fn sort_characters_by_frequency(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let s = text(&input["s"])?;
    let out: Vec<char> = text(actual)?.chars().collect();
    if !same_letters(s, &out.iter().collect::<String>()) {
        return Some(false);
    }
    let runs: Vec<(char, usize)> = out
        .chunk_by(|a, b| a == b)
        .map(|r| (r[0], r.len()))
        .collect();
    let letters: HashSet<char> = runs.iter().map(|r| r.0).collect();
    Some(letters.len() == runs.len() && runs.windows(2).all(|w| w[0].1 >= w[1].1))
}

fn beautiful_arrangement_ii(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let k = int(&input["k"])?;
    let a = ints(actual)?;
    let gaps: HashSet<i64> = a.windows(2).map(|w| (w[0] - w[1]).abs()).collect();
    Some(a.len() == n as usize && permutation_from(&a, 1) && gaps.len() == k as usize)
}

fn find_anagram_mappings(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let nums1 = ints(&input["nums1"])?;
    let nums2 = ints(&input["nums2"])?;
    let map = ints(actual)?;
    Some(
        map.len() == nums1.len()
            && map
                .iter()
                .zip(&nums1)
                .all(|(&j, &x)| usize::try_from(j).is_ok_and(|j| nums2.get(j) == Some(&x))),
    )
}

/// A rearrangement of `s` with no two equal neighbours, or `""` when the expected says none exists.
fn reorganize_string(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let s = text(&input["s"])?;
    let out = text(actual)?;
    if text(expected)?.is_empty() {
        return Some(out.is_empty());
    }
    Some(same_letters(s, out) && no_adjacent_equal(&out.chars().collect::<Vec<_>>()))
}

fn custom_sort_string(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let order = text(&input["order"])?;
    let out = text(actual)?;
    let ranks: Vec<usize> = out.chars().filter_map(|c| order.find(c)).collect();
    Some(same_letters(text(&input["s"])?, out) && ranks.windows(2).all(|w| w[0] <= w[1]))
}

fn advantage(a: &[i64], b: &[i64]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x > y).count()
}

fn advantage_shuffle(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let nums1 = ints(&input["nums1"])?;
    let nums2 = ints(&input["nums2"])?;
    let out = ints(actual)?;
    Some(
        same_multiset(&out, &nums1)
            && out.len() == nums2.len()
            && advantage(&out, &nums2) == advantage(&ints(expected)?, &nums2),
    )
}

fn fair_candy_swap(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let alice = ints(&input["aliceSizes"])?;
    let bob = ints(&input["bobSizes"])?;
    let swap = ints(actual)?;
    let [x, y] = swap[..] else {
        return Some(false);
    };
    let (sa, sb): (i64, i64) = (alice.iter().sum(), bob.iter().sum());
    Some(alice.contains(&x) && bob.contains(&y) && sa - x + y == sb - y + x)
}

fn sort_array_by_parity(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    let odd_from = out.iter().position(|x| x % 2 != 0).unwrap_or(out.len());
    Some(same_multiset(&out, &ints(&input["nums"])?) && out[odd_from..].iter().all(|x| x % 2 != 0))
}

fn sort_array_by_parity_ii(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(
        same_multiset(&out, &ints(&input["nums"])?)
            && out
                .iter()
                .enumerate()
                .all(|(i, x)| x.rem_euclid(2) == i as i64 % 2),
    )
}

/// A permutation of 1..=n where no value is the average of two values on either side of it.
fn beautiful_array(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let a = ints(actual)?;
    if a.len() != n as usize || !permutation_from(&a, 1) {
        return Some(false);
    }
    let mut position = vec![0; a.len() + 1];
    for (i, &v) in a.iter().enumerate() {
        position[v as usize] = i;
    }
    for i in 0..a.len() {
        for j in i + 1..a.len() {
            if (a[i] + a[j]) % 2 == 0 {
                let middle = position[((a[i] + a[j]) / 2) as usize];
                if i < middle && middle < j {
                    return Some(false);
                }
            }
        }
    }
    Some(true)
}

fn di_string_match(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let s = text(&input["s"])?;
    let a = ints(actual)?;
    Some(
        a.len() == s.len() + 1
            && permutation_from(&a, 0)
            && s.chars().zip(a.windows(2)).all(|(c, w)| match c {
                'I' => w[0] < w[1],
                _ => w[0] > w[1],
            }),
    )
}

/// At most `10 * n` flips of a prefix of size 1..=n that leave the array sorted.
fn pancake_sorting(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let mut arr = ints(&input["arr"])?;
    let flips = ints(actual)?;
    if flips.len() > 10 * arr.len() {
        return Some(false);
    }
    for k in flips {
        if !(1..=arr.len() as i64).contains(&k) {
            return Some(false);
        }
        arr[..k as usize].reverse();
    }
    Some(arr.windows(2).all(|w| w[0] <= w[1]))
}

/// Whether `s` has no run of three equal letters.
fn no_triple(s: &str) -> bool {
    s.as_bytes()
        .windows(3)
        .all(|w| !(w[0] == w[1] && w[1] == w[2]))
}

fn count(s: &str, c: char) -> i64 {
    s.chars().filter(|&x| x == c).count() as i64
}

fn string_without_aaa_or_bbb(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = text(actual)?;
    Some(
        count(out, 'a') == int(&input["a"])?
            && count(out, 'b') == int(&input["b"])?
            && out.len() as i64 == int(&input["a"])? + int(&input["b"])?
            && no_triple(out),
    )
}

fn flower_planting(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let colors = ints(actual)?;
    let paths = int_rows(&input["paths"])?;
    let color = |garden: i64| colors.get(usize::try_from(garden - 1).ok()?).copied();
    Some(
        colors.len() == n as usize
            && colors.iter().all(|c| (1..=4).contains(c))
            && paths
                .iter()
                .all(|p| p.len() == 2 && color(p[0]).zip(color(p[1])).is_some_and(|(a, b)| a != b)),
    )
}

fn distant_barcodes(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(same_multiset(&out, &ints(&input["barcodes"])?) && no_adjacent_equal(&out))
}

/// The depth of a valid parentheses string, or `None` when it is not valid.
fn depth(s: impl Iterator<Item = char>) -> Option<i64> {
    let (mut level, mut deepest) = (0i64, 0);
    for c in s {
        level += if c == '(' { 1 } else { -1 };
        if level < 0 {
            return None;
        }
        deepest = deepest.max(level);
    }
    (level == 0).then_some(deepest)
}

/// The larger depth of the two strings the split `owners` makes of `seq`.
fn split_depth(seq: &str, owners: &[i64]) -> Option<i64> {
    let part = |owner| {
        depth(
            seq.chars()
                .zip(owners)
                .filter(move |(_, &o)| o == owner)
                .map(|(c, _)| c),
        )
    };
    Some(part(0)?.max(part(1)?))
}

fn split_parentheses(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let seq = text(&input["seq"])?;
    let owners = ints(actual)?;
    Some(
        owners.len() == seq.len()
            && owners.iter().all(|o| (0..=1).contains(o))
            && split_depth(seq, &owners).is_some()
            && split_depth(seq, &owners) == split_depth(seq, &ints(expected)?),
    )
}

fn minimum_remove_parentheses(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let s: Vec<char> = text(&input["s"])?.chars().collect();
    let out: Vec<char> = text(actual)?.chars().collect();
    let brackets = out.iter().copied().filter(|c| matches!(c, '(' | ')'));
    Some(
        out.len() == text(expected)?.chars().count()
            && subsequence(&out, &s)
            && depth(brackets).is_some(),
    )
}

fn group_the_people(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let sizes = ints(&input["groupSizes"])?;
    let groups = int_rows(actual)?;
    let people: Vec<i64> = groups.iter().flatten().copied().collect();
    Some(
        people.len() == sizes.len()
            && permutation_from(&people, 0)
            && groups
                .iter()
                .all(|g| g.iter().all(|&p| sizes[p as usize] == g.len() as i64)),
    )
}

fn sum_zero(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = sorted(&ints(actual)?);
    Some(
        out.len() as i64 == int(&input["n"])?
            && no_adjacent_equal(&out)
            && out.iter().sum::<i64>() == 0,
    )
}

fn no_zero_integers(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    let no_zero = |x: &i64| *x > 0 && !x.to_string().contains('0');
    Some(out.len() == 2 && out.iter().all(no_zero) && out[0] + out[1] == int(&input["n"])?)
}

fn odd_counts(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = text(actual)?;
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in out.chars() {
        *counts.entry(c).or_default() += 1;
    }
    Some(
        out.len() as i64 == int(&input["n"])?
            && out.chars().all(|c| c.is_ascii_lowercase())
            && counts.values().all(|n| n % 2 == 1),
    )
}

/// As long as the expected string, within the allowed counts, and without three equal letters.
fn longest_happy_string(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let out = text(actual)?;
    let within = ["a", "b", "c"]
        .iter()
        .all(|&c| Some(count(out, c.chars().next().unwrap())) <= int(&input[c]));
    Some(
        out.len() == text(expected)?.len()
            && out.chars().all(|c| matches!(c, 'a'..='c'))
            && within
            && no_triple(out),
    )
}

/// Replays the operations on the stream 1..=n: they must leave exactly `target` on the stack,
/// and none may follow the moment the stack first equals `target`.
fn stack_operations(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let target = ints(&input["target"])?;
    let n = int(&input["n"])?;
    let (mut stack, mut next) = (Vec::new(), 1);
    for op in texts(actual)? {
        if stack == target {
            return Some(false);
        }
        match op {
            "Push" if next <= n => {
                stack.push(next);
                next += 1;
            }
            "Pop" if stack.pop().is_some() => {}
            _ => return Some(false),
        }
    }
    Some(stack == target)
}

fn replace_question_marks(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let s: Vec<char> = text(&input["s"])?.chars().collect();
    let out: Vec<char> = text(actual)?.chars().collect();
    Some(
        out.len() == s.len()
            && s.iter()
                .zip(&out)
                .all(|(&a, &b)| b.is_ascii_lowercase() && (a == '?' || a == b))
            && no_adjacent_equal(&out),
    )
}

fn unordered_pairs(pairs: impl Iterator<Item = (i64, i64)>) -> Vec<(i64, i64)> {
    let mut pairs: Vec<_> = pairs.map(|(a, b)| (a.min(b), a.max(b))).collect();
    pairs.sort();
    pairs
}

/// The neighbours in the array are exactly the given adjacent pairs.
fn restore_from_pairs(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let given = int_rows(&input["adjacentPairs"])?;
    if given.iter().any(|p| p.len() != 2) {
        return None;
    }
    let out = ints(actual)?;
    let in_array = unordered_pairs(out.windows(2).map(|w| (w[0], w[1])));
    Some(in_array == unordered_pairs(given.iter().map(|p| (p[0], p[1]))))
}

fn not_average_of_neighbors(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(
        same_multiset(&out, &ints(&input["nums"])?)
            && out.windows(3).all(|w| 2 * w[1] != w[0] + w[2]),
    )
}

fn unique_binary_string(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let nums = texts(&input["nums"])?;
    let out = text(actual)?;
    Some(
        out.len() == nums.len()
            && out.chars().all(|c| matches!(c, '0' | '1'))
            && !nums.contains(&out),
    )
}

/// `n` dice giving the mean, or none when the expected output says it is impossible.
fn missing_observations(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let rolls = ints(&input["rolls"])?;
    let n = int(&input["n"])?;
    let out = ints(actual)?;
    if ints(expected)?.is_empty() {
        return Some(out.is_empty());
    }
    let total = int(&input["mean"])? * (rolls.len() as i64 + n);
    Some(
        out.len() as i64 == n
            && out.iter().all(|d| (1..=6).contains(d))
            && rolls.iter().sum::<i64>() + out.iter().sum::<i64>() == total,
    )
}

fn largest_sum_subsequence(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(
        out.len() as i64 == int(&input["k"])?
            && subsequence(&out, &ints(&input["nums"])?)
            && out.iter().sum::<i64>() == ints(expected)?.iter().sum::<i64>(),
    )
}

/// As few rows as the expected output, each of distinct values, holding all of `nums`.
fn distinct_rows(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let rows = int_rows(actual)?;
    let all: Vec<i64> = rows.iter().flatten().copied().collect();
    Some(
        rows.len() == expected.as_array()?.len()
            && rows.iter().all(|r| no_adjacent_equal(&sorted(r)))
            && same_multiset(&all, &ints(&input["nums"])?),
    )
}

fn neither_min_nor_max(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let nums = ints(&input["nums"])?;
    let out = int(actual)?;
    if int(expected)? == -1 {
        return Some(out == -1);
    }
    let (lo, hi) = (*nums.iter().min()?, *nums.iter().max()?);
    Some(nums.contains(&out) && out != lo && out != hi)
}

/// Two indices far enough apart in position and value, or `[-1, -1]` when the expected says none.
fn index_and_value_difference(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let nums = ints(&input["nums"])?;
    let out = ints(actual)?;
    if ints(expected)? == [-1, -1] {
        return Some(out == [-1, -1]);
    }
    let [i, j] = out[..] else {
        return Some(false);
    };
    let value = |k: i64| nums.get(usize::try_from(k).ok()?).copied();
    let (Some(a), Some(b)) = (value(i), value(j)) else {
        return Some(false);
    };
    Some(
        (i - j).abs() >= int(&input["indexDifference"])?
            && (a - b).abs() >= int(&input["valueDifference"])?,
    )
}

/// Rows of three values within `k` of each other holding all of `nums`, or none when impossible.
fn divide_with_max_difference(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let rows = int_rows(actual)?;
    if expected.as_array()?.is_empty() {
        return Some(rows.is_empty());
    }
    let k = int(&input["k"])?;
    let all: Vec<i64> = rows.iter().flatten().copied().collect();
    let close = |r: &Vec<i64>| {
        r.len() == 3
            && r.iter()
                .max()
                .zip(r.iter().min())
                .is_some_and(|(hi, lo)| hi - lo <= k)
    };
    Some(rows.iter().all(close) && same_multiset(&all, &ints(&input["nums"])?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Runs the checker `name` on one input, expected output and actual output.
    fn ok(name: &str, input: Value, expected: Value, actual: Value) -> bool {
        check(name, &input, &expected, &actual).expect("the checker is built in")
    }

    #[test]
    fn unknown_checkers_are_not_built_in() {
        assert!(!is_built_in("x"));
        assert_eq!(check("x", &json!({}), &json!(1), &json!(1)), None);
        assert!(is_built_in("gray-code"));
    }

    #[test]
    fn gray_code() {
        let n = json!({"n": 2});
        assert!(ok(
            "gray-code",
            n.clone(),
            json!([0, 1, 3, 2]),
            json!([0, 2, 3, 1])
        ));
        assert!(!ok(
            "gray-code",
            n.clone(),
            json!([0, 1, 3, 2]),
            json!([0, 1, 2, 3])
        ));
        assert!(!ok(
            "gray-code",
            n.clone(),
            json!([0, 1, 3, 2]),
            json!([1, 3, 2, 0])
        ));
        assert!(!ok("gray-code", n, json!([0, 1, 3, 2]), json!("0132")));
        assert!(ok("gray-code", json!({"n": 0}), json!([0]), json!([0])));
    }

    #[test]
    fn circular_permutation() {
        let name = "circular-permutation-in-binary-representation";
        let input = json!({"n": 2, "start": 3});
        assert!(ok(
            name,
            input.clone(),
            json!([3, 2, 0, 1]),
            json!([3, 1, 0, 2])
        ));
        assert!(!ok(name, input, json!([3, 2, 0, 1]), json!([0, 1, 3, 2])));
    }

    #[test]
    fn course_schedule_ii() {
        let name = "course-schedule-ii";
        let input = json!({"numCourses": 4, "prerequisites": [[1, 0], [2, 0], [3, 1], [3, 2]]});
        assert!(ok(
            name,
            input.clone(),
            json!([0, 1, 2, 3]),
            json!([0, 2, 1, 3])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([0, 1, 2, 3]),
            json!([1, 0, 2, 3])
        ));
        assert!(!ok(name, input, json!([0, 1, 2, 3]), json!([0, 1, 2])));
        let cycle = json!({"numCourses": 2, "prerequisites": [[1, 0], [0, 1]]});
        assert!(ok(name, cycle.clone(), json!([]), json!([])));
        assert!(!ok(name, cycle, json!([]), json!([0, 1])));
    }

    #[test]
    fn largest_divisible_subset() {
        let name = "largest-divisible-subset";
        let input = json!({"nums": [1, 2, 3]});
        assert!(ok(name, input.clone(), json!([1, 2]), json!([3, 1])));
        assert!(!ok(name, input.clone(), json!([1, 2]), json!([2, 3])));
        assert!(!ok(name, input, json!([1, 2]), json!([1])));
    }

    #[test]
    fn sort_characters_by_frequency() {
        let name = "sort-characters-by-frequency";
        let input = json!({"s": "tree"});
        assert!(ok(name, input.clone(), json!("eert"), json!("eetr")));
        assert!(!ok(name, input.clone(), json!("eert"), json!("tree")));
        assert!(!ok(name, input.clone(), json!("eert"), json!("ertr")));
        assert!(!ok(name, input, json!("eert"), json!("eetre")));
    }

    #[test]
    fn beautiful_arrangement_ii() {
        let name = "beautiful-arrangement-ii";
        let input = json!({"n": 3, "k": 2});
        assert!(ok(name, input.clone(), json!([1, 3, 2]), json!([2, 3, 1])));
        assert!(!ok(name, input, json!([1, 3, 2]), json!([1, 2, 3])));
    }

    #[test]
    fn find_anagram_mappings() {
        let name = "find-anagram-mappings";
        let input = json!({"nums1": [5, 5, 1], "nums2": [1, 5, 5]});
        assert!(ok(name, input.clone(), json!([1, 2, 0]), json!([1, 1, 0])));
        assert!(!ok(name, input.clone(), json!([1, 2, 0]), json!([0, 2, 0])));
        assert!(!ok(name, input, json!([1, 2, 0]), json!([1, 2, 3])));
    }

    #[test]
    fn reorganize_string() {
        let name = "reorganize-string";
        assert!(ok(name, json!({"s": "aab"}), json!("aba"), json!("aba")));
        assert!(!ok(name, json!({"s": "aab"}), json!("aba"), json!("aab")));
        assert!(ok(name, json!({"s": "aaab"}), json!(""), json!("")));
        assert!(!ok(name, json!({"s": "aaab"}), json!(""), json!("abaa")));
    }

    #[test]
    fn custom_sort_string() {
        let name = "custom-sort-string";
        let input = json!({"order": "cba", "s": "abcd"});
        assert!(ok(name, input.clone(), json!("cbad"), json!("dcba")));
        assert!(!ok(name, input.clone(), json!("cbad"), json!("abcd")));
        assert!(!ok(name, input, json!("cbad"), json!("cba")));
    }

    #[test]
    fn advantage_shuffle() {
        let name = "advantage-shuffle";
        let input = json!({"nums1": [2, 7, 11, 15], "nums2": [1, 10, 4, 1]});
        assert!(ok(
            name,
            input.clone(),
            json!([2, 11, 7, 15]),
            json!([7, 11, 15, 2])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([2, 11, 7, 15]),
            json!([2, 7, 11, 15])
        ));
        assert!(!ok(
            name,
            input,
            json!([2, 11, 7, 15]),
            json!([7, 11, 3, 15])
        ));
    }

    #[test]
    fn fair_candy_swap() {
        let name = "fair-candy-swap";
        let input = json!({"aliceSizes": [1, 2, 5], "bobSizes": [2, 4]});
        assert!(ok(name, input.clone(), json!([5, 4]), json!([5, 4])));
        assert!(!ok(name, input.clone(), json!([5, 4]), json!([1, 2])));
        assert!(!ok(name, input, json!([5, 4]), json!([5])));
        let several = json!({"aliceSizes": [1, 3], "bobSizes": [2, 4]});
        assert!(ok(name, several.clone(), json!([1, 2]), json!([3, 4])));
    }

    #[test]
    fn sort_array_by_parity() {
        let name = "sort-array-by-parity";
        let input = json!({"nums": [3, 1, 2, 4]});
        assert!(ok(
            name,
            input.clone(),
            json!([2, 4, 3, 1]),
            json!([4, 2, 1, 3])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([2, 4, 3, 1]),
            json!([2, 3, 4, 1])
        ));
        assert!(!ok(name, input, json!([2, 4, 3, 1]), json!([2, 4, 3, 3])));
    }

    #[test]
    fn sort_array_by_parity_ii() {
        let name = "sort-array-by-parity-ii";
        let input = json!({"nums": [4, 2, 5, 7]});
        assert!(ok(
            name,
            input.clone(),
            json!([4, 5, 2, 7]),
            json!([2, 7, 4, 5])
        ));
        assert!(!ok(name, input, json!([4, 5, 2, 7]), json!([5, 4, 7, 2])));
    }

    #[test]
    fn beautiful_array() {
        let name = "beautiful-array";
        let input = json!({"n": 4});
        assert!(ok(
            name,
            input.clone(),
            json!([2, 1, 4, 3]),
            json!([1, 3, 2, 4])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([2, 1, 4, 3]),
            json!([1, 2, 3, 4])
        ));
        assert!(!ok(name, input, json!([2, 1, 4, 3]), json!([2, 1, 4])));
    }

    #[test]
    fn di_string_match() {
        let name = "di-string-match";
        let input = json!({"s": "IDID"});
        assert!(ok(
            name,
            input.clone(),
            json!([0, 4, 1, 3, 2]),
            json!([1, 4, 0, 3, 2])
        ));
        assert!(!ok(
            name,
            input,
            json!([0, 4, 1, 3, 2]),
            json!([0, 1, 4, 3, 2])
        ));
    }

    #[test]
    fn pancake_sorting() {
        let name = "pancake-sorting";
        let input = json!({"arr": [3, 2, 4, 1]});
        assert!(ok(
            name,
            input.clone(),
            json!([4, 2, 4, 3]),
            json!([3, 4, 2, 3, 1, 2])
        ));
        assert!(!ok(name, input.clone(), json!([4, 2, 4, 3]), json!([3, 4])));
        assert!(!ok(name, input, json!([4, 2, 4, 3]), json!([5])));
        assert!(ok(name, json!({"arr": [1, 2]}), json!([]), json!([])));
    }

    #[test]
    fn string_without_aaa_or_bbb() {
        let name = "string-without-aaa-or-bbb";
        let input = json!({"a": 4, "b": 1});
        assert!(ok(name, input.clone(), json!("aabaa"), json!("aabaa")));
        assert!(!ok(name, input.clone(), json!("aabaa"), json!("aaaba")));
        assert!(!ok(name, input, json!("aabaa"), json!("aaba")));
    }

    #[test]
    fn flower_planting() {
        let name = "flower-planting-with-no-adjacent";
        let input = json!({"n": 3, "paths": [[1, 2], [2, 3], [3, 1]]});
        assert!(ok(name, input.clone(), json!([1, 2, 3]), json!([4, 2, 1])));
        assert!(!ok(name, input.clone(), json!([1, 2, 3]), json!([1, 2, 1])));
        assert!(!ok(name, input, json!([1, 2, 3]), json!([1, 2, 5])));
        let path_out = json!({"n": 2, "paths": [[1, 3]]});
        assert!(!ok(name, path_out, json!([1, 2]), json!([1, 2])));
    }

    #[test]
    fn distant_barcodes() {
        let name = "distant-barcodes";
        let input = json!({"barcodes": [1, 1, 2]});
        assert!(ok(name, input.clone(), json!([1, 2, 1]), json!([1, 2, 1])));
        assert!(!ok(name, input.clone(), json!([1, 2, 1]), json!([1, 1, 2])));
        assert!(!ok(name, input, json!([1, 2, 1]), json!([1, 2, 3])));
    }

    #[test]
    fn split_parentheses() {
        let name = "maximum-nesting-depth-of-two-valid-parentheses-strings";
        let input = json!({"seq": "(()())"});
        let expected = json!([0, 1, 1, 1, 1, 0]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, 0, 0, 0, 0, 1])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([0, 0, 0, 0, 0, 0])
        ));
        assert!(!ok(name, input, expected, json!([0, 1, 0, 1, 1, 0])));
        // An invalid split is wrong even when the expected one is invalid too.
        let bad = json!([0, 0, 0, 0, 0, 1]);
        assert!(!ok(name, json!({"seq": "(()())"}), bad.clone(), bad));
    }

    #[test]
    fn minimum_remove_parentheses() {
        let name = "minimum-remove-to-make-valid-parentheses";
        let input = json!({"s": "lee(t(c)o)de)"});
        let expected = json!("lee(t(c)o)de");
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!("lee(t(co)de)")
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!("lee(t(c)o)de)")
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!("leetcode")
        ));
        assert!(!ok(name, input, expected, json!("lee(t(c)o)ed")));
    }

    #[test]
    fn group_the_people() {
        let name = "group-the-people-given-the-group-size-they-belong-to";
        let input = json!({"groupSizes": [2, 1, 2]});
        assert!(ok(
            name,
            input.clone(),
            json!([[1], [0, 2]]),
            json!([[2, 0], [1]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([[1], [0, 2]]),
            json!([[0, 1], [2]])
        ));
        assert!(!ok(name, input, json!([[1], [0, 2]]), json!([[1], [0, 0]])));
    }

    #[test]
    fn sum_zero() {
        let name = "find-n-unique-integers-sum-up-to-zero";
        let input = json!({"n": 3});
        assert!(ok(
            name,
            input.clone(),
            json!([-1, 0, 1]),
            json!([-7, 3, 4])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([-1, 0, 1]),
            json!([0, 0, 0])
        ));
        assert!(!ok(name, input, json!([-1, 0, 1]), json!([1, 2, 3])));
    }

    #[test]
    fn no_zero_integers() {
        let name = "convert-integer-to-the-sum-of-two-no-zero-integers";
        let input = json!({"n": 11});
        assert!(ok(name, input.clone(), json!([2, 9]), json!([3, 8])));
        assert!(!ok(name, input.clone(), json!([2, 9]), json!([1, 10])));
        assert!(!ok(name, input, json!([2, 9]), json!([3, 7])));
    }

    #[test]
    fn odd_counts() {
        let name = "generate-a-string-with-characters-that-have-odd-counts";
        let input = json!({"n": 4});
        assert!(ok(name, input.clone(), json!("pppz"), json!("aaab")));
        assert!(!ok(name, input.clone(), json!("pppz"), json!("aabb")));
        assert!(!ok(name, input, json!("pppz"), json!("aaa")));
    }

    #[test]
    fn longest_happy_string() {
        let name = "longest-happy-string";
        let input = json!({"a": 1, "b": 1, "c": 7});
        assert!(ok(
            name,
            input.clone(),
            json!("ccaccbcc"),
            json!("ccbccacc")
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!("ccaccbcc"),
            json!("cccaccbc")
        ));
        assert!(!ok(name, input.clone(), json!("ccaccbcc"), json!("ccacc")));
        assert!(!ok(name, input, json!("ccaccbcc"), json!("ccaccacc")));
    }

    #[test]
    fn stack_operations() {
        let name = "build-an-array-with-stack-operations";
        let input = json!({"target": [1, 3], "n": 3});
        let expected = json!(["Push", "Push", "Pop", "Push"]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        // Nothing may follow once the stack equals the target, even a Push undone by a Pop.
        let one = json!({"target": [1], "n": 2});
        assert!(ok(name, one.clone(), json!(["Push"]), json!(["Push"])));
        assert!(!ok(
            name,
            one,
            json!(["Push"]),
            json!(["Push", "Push", "Pop"])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!(["Push", "Push", "Push"])
        ));
        assert!(!ok(
            name,
            input,
            expected,
            json!(["Pop", "Push", "Push", "Pop", "Push"])
        ));
    }

    #[test]
    fn replace_question_marks() {
        let name = "replace-all-s-to-avoid-consecutive-repeating-characters";
        let input = json!({"s": "?zs"});
        assert!(ok(name, input.clone(), json!("azs"), json!("bzs")));
        assert!(!ok(name, input.clone(), json!("azs"), json!("zzs")));
        assert!(!ok(name, input.clone(), json!("azs"), json!("bzt")));
        assert!(!ok(name, input, json!("azs"), json!("?zs")));
    }

    #[test]
    fn restore_from_pairs() {
        let name = "restore-the-array-from-adjacent-pairs";
        let input = json!({"adjacentPairs": [[2, 1], [3, 4], [3, 2]]});
        assert!(ok(
            name,
            input.clone(),
            json!([1, 2, 3, 4]),
            json!([4, 3, 2, 1])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([1, 2, 3, 4]),
            json!([1, 3, 2, 4])
        ));
        assert!(!ok(name, input, json!([1, 2, 3, 4]), json!([1, 2, 3])));
    }

    #[test]
    fn not_average_of_neighbors() {
        let name = "array-with-elements-not-equal-to-average-of-neighbors";
        let input = json!({"nums": [1, 2, 3, 4, 5]});
        assert!(ok(
            name,
            input.clone(),
            json!([1, 2, 4, 5, 3]),
            json!([3, 1, 2, 5, 4])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([1, 2, 4, 5, 3]),
            json!([1, 2, 3, 4, 5])
        ));
        assert!(!ok(
            name,
            input,
            json!([1, 2, 4, 5, 3]),
            json!([1, 2, 4, 5, 6])
        ));
    }

    #[test]
    fn unique_binary_string() {
        let name = "find-unique-binary-string";
        let input = json!({"nums": ["01", "10"]});
        assert!(ok(name, input.clone(), json!("11"), json!("00")));
        assert!(!ok(name, input.clone(), json!("11"), json!("01")));
        assert!(!ok(name, input.clone(), json!("11"), json!("111")));
        assert!(!ok(name, input, json!("11"), json!("12")));
    }

    #[test]
    fn missing_observations() {
        let name = "find-missing-observations";
        let input = json!({"rolls": [3, 2, 4, 3], "mean": 4, "n": 2});
        assert!(ok(name, input.clone(), json!([6, 6]), json!([6, 6])));
        assert!(!ok(name, input.clone(), json!([6, 6]), json!([5, 7])));
        assert!(!ok(name, input, json!([6, 6]), json!([6, 5])));
        let impossible = json!({"rolls": [1, 2, 3, 4], "mean": 6, "n": 4});
        assert!(ok(name, impossible.clone(), json!([]), json!([])));
        assert!(!ok(name, impossible, json!([]), json!([6, 6, 6, 6])));
        let several = json!({"rolls": [1], "mean": 3, "n": 2});
        assert!(ok(name, several, json!([4, 4]), json!([2, 6])));
    }

    #[test]
    fn largest_sum_subsequence() {
        let name = "find-subsequence-of-length-k-with-the-largest-sum";
        let input = json!({"nums": [3, 4, 3, 3], "k": 2});
        assert!(ok(name, input.clone(), json!([3, 4]), json!([4, 3])));
        assert!(!ok(name, input.clone(), json!([3, 4]), json!([3, 3])));
        assert!(!ok(name, input, json!([3, 4]), json!([4, 4])));
    }

    #[test]
    fn distinct_rows() {
        let name = "convert-an-array-into-a-2d-array-with-conditions";
        let input = json!({"nums": [1, 3, 4, 1, 2, 3, 1]});
        let expected = json!([[1, 3, 4, 2], [1, 3], [1]]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1], [3, 1], [2, 4, 1, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1], [3, 3], [4, 2, 1]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1], [3], [1], [4, 2, 1, 3]])
        ));
        assert!(!ok(name, input, expected, json!([[1], [3, 1], [2, 4, 1]])));
    }

    #[test]
    fn neither_min_nor_max() {
        let name = "neither-minimum-nor-maximum";
        let input = json!({"nums": [3, 2, 1, 4]});
        assert!(ok(name, input.clone(), json!(2), json!(3)));
        assert!(!ok(name, input.clone(), json!(2), json!(4)));
        assert!(!ok(name, input, json!(2), json!(5)));
        assert!(ok(name, json!({"nums": [1, 2]}), json!(-1), json!(-1)));
        assert!(!ok(name, json!({"nums": [1, 2]}), json!(-1), json!(1)));
    }

    #[test]
    fn index_and_value_difference() {
        for name in [
            "find-indices-with-index-and-value-difference-i",
            "find-indices-with-index-and-value-difference-ii",
        ] {
            let input = json!({"nums": [5, 1, 4, 1], "indexDifference": 2, "valueDifference": 4});
            assert!(ok(name, input.clone(), json!([0, 3]), json!([3, 0])));
            assert!(!ok(name, input.clone(), json!([0, 3]), json!([0, 1])));
            assert!(!ok(name, input.clone(), json!([0, 3]), json!([0, 9])));
            assert!(!ok(name, input.clone(), json!([0, 3]), json!([-1, -1])));
            let none = json!({"nums": [1, 2, 3], "indexDifference": 2, "valueDifference": 4});
            assert!(ok(name, none.clone(), json!([-1, -1]), json!([-1, -1])));
            assert!(!ok(name, none, json!([-1, -1]), json!([0, 2])));
        }
    }

    #[test]
    fn divide_with_max_difference() {
        let name = "divide-array-into-arrays-with-max-difference";
        let input = json!({"nums": [1, 3, 4, 8, 7, 9, 3, 5, 1], "k": 2});
        let expected = json!([[1, 1, 3], [3, 4, 5], [7, 8, 9]]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[9, 8, 7], [1, 3, 1], [5, 4, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1, 4], [3, 3, 5], [7, 8, 9]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1, 3], [3, 4, 5], [7, 8]])
        ));
        assert!(!ok(name, input, expected, json!([])));
        let none = json!({"nums": [1, 5, 9], "k": 2});
        assert!(ok(name, none.clone(), json!([]), json!([])));
        assert!(!ok(name, none, json!([]), json!([[1, 5, 9]])));
    }

    /// Every doocs solution of a problem with a built-in checker passes it on every kept test.
    ///
    /// Reads the outputs `pipeline outputs` saves in `<data>/checker-outputs.json`.
    #[test]
    #[ignore = "needs data built by `whlah fetch` and `pipeline outputs`"]
    fn doocs_solutions_pass_the_checkers() {
        let data = crate::home::data_dir().unwrap();
        let saved = std::fs::read_to_string(data.join("checker-outputs.json"))
            .expect("run `uv run pipeline outputs` in pipeline/ first");
        let saved: Value = serde_json::from_str(&saved).unwrap();
        let mut failures = Vec::new();
        let mut covered = HashSet::new();
        for problem in saved["problems"].as_array().unwrap() {
            let name = problem["checker"].as_str().unwrap();
            if !is_built_in(name) {
                continue;
            }
            let folder = data
                .join("problems")
                .join(problem["folder"].as_str().unwrap());
            let tests: Value =
                serde_json::from_str(&std::fs::read_to_string(folder.join("tests.json")).unwrap())
                    .unwrap();
            let tests = tests["tests"].as_array().unwrap();
            let solutions = problem["solutions"].as_array().unwrap();
            assert!(!solutions.is_empty(), "{name}: no doocs solution");
            covered.insert(name);
            for (s, run) in solutions.iter().enumerate() {
                let Some(results) = run["results"].as_array() else {
                    failures.push(format!("{name} #{s}: {}", run["loadError"]));
                    continue;
                };
                for (test, result) in tests.iter().zip(results) {
                    let passed = result["status"] == "ok"
                        && check(name, &test["input"], &test["output"], &result["output"])
                            == Some(true);
                    if !passed {
                        failures.push(format!("{name} #{s}: {} -> {result}", test["input"]));
                        break;
                    }
                }
            }
        }
        let missing: Vec<_> = CHECKERS
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| !covered.contains(n))
            .collect();
        assert!(
            missing.is_empty(),
            "checkers without a problem: {missing:?}"
        );
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
