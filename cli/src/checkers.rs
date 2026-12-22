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
    ("wiggle-sort", wiggle_sort),
    ("wiggle-sort-ii", wiggle_sort_ii),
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
    ("fraction-to-recurring-decimal", fraction_to_decimal),
    ("alien-dictionary", alien_dictionary),
    (
        "minimum-unique-word-abbreviation",
        minimum_unique_abbreviation,
    ),
    ("encode-string-with-shortest-length", shortest_encoding),
    ("insert-into-a-binary-search-tree", insert_into_bst),
    ("ip-to-cidr", ip_to_cidr),
    ("cracking-the-safe", cracking_the_safe),
    ("split-array-into-fibonacci-sequence", fibonacci_split),
    (
        "construct-binary-tree-from-preorder-and-postorder-traversal",
        tree_from_pre_post,
    ),
    ("three-equal-parts", three_equal_parts),
    ("find-the-shortest-superstring", shortest_superstring),
    ("longest-duplicate-substring", longest_duplicate_substring),
    (
        "longest-palindromic-substring",
        longest_palindromic_substring,
    ),
    (
        "shortest-common-supersequence",
        shortest_common_supersequence,
    ),
    ("smallest-sufficient-team", smallest_sufficient_team),
    ("alphabet-board-path", alphabet_board_path),
    (
        "remove-zero-sum-consecutive-nodes-from-linked-list",
        remove_zero_sum_runs,
    ),
    (
        "sort-items-by-groups-respecting-dependencies",
        sort_items_by_groups,
    ),
    ("reconstruct-a-2-row-binary-matrix", two_row_matrix),
    ("balance-a-binary-search-tree", balance_bst),
    ("avoid-flood-in-the-city", avoid_flood),
    ("the-most-similar-path-in-a-graph", most_similar_path),
    ("map-of-highest-peak", highest_peak),
    ("find-array-given-subset-sums", array_from_subset_sums),
    ("valid-arrangement-of-pairs", valid_arrangement),
    ("recover-the-original-array", recover_original_array),
    (
        "maximum-points-in-an-archery-competition",
        archery_competition,
    ),
    (
        "minimize-result-by-adding-parentheses-to-expression",
        minimize_parenthesized,
    ),
    ("minimize-maximum-value-in-a-grid", minimize_grid_maximum),
    ("build-a-matrix-with-conditions", matrix_with_conditions),
    ("color-the-triangle-red", color_the_triangle),
    ("modify-graph-edge-weights", modify_edge_weights),
    ("find-a-good-subset-of-the-matrix", good_subset),
    (
        "longest-unequal-adjacent-groups-subsequence-i",
        unequal_groups_i,
    ),
    (
        "longest-unequal-adjacent-groups-subsequence-ii",
        unequal_groups_ii,
    ),
    ("construct-2d-grid-matching-graph-layout", grid_layout),
    (
        "convert-sorted-array-to-binary-search-tree",
        sorted_array_to_bst,
    ),
    (
        "convert-sorted-list-to-binary-search-tree",
        sorted_list_to_bst,
    ),
    ("closest-leaf-in-a-binary-tree", closest_leaf),
    ("stamping-the-sequence", stamping_the_sequence),
    ("reformat-the-string", reformat_the_string),
    (
        "find-valid-matrix-given-row-and-column-sums",
        matrix_from_sums,
    ),
    ("maximum-split-of-positive-even-integers", even_split),
    (
        "subarray-with-elements-greater-than-varying-threshold",
        varying_threshold_subarray,
    ),
    ("linked-list-frequency", linked_list_frequency),
    ("matrix-cells-in-distance-order", cells_by_distance),
    ("find-the-last-marked-nodes-in-tree", last_marked_nodes),
    ("design-phone-directory", phone_directory),
    ("find-peak-element", find_peak),
    ("similar-rgb-color", similar_rgb),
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

/// In place: `nums` reordered so that nums[0] <= nums[1] >= nums[2] <= ...
fn wiggle_sort(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(
        same_multiset(&out, &ints(&input["nums"])?)
            && out.windows(2).enumerate().all(|(i, w)| {
                if i % 2 == 0 {
                    w[0] <= w[1]
                } else {
                    w[0] >= w[1]
                }
            }),
    )
}

/// In place: `nums` reordered so that nums[0] < nums[1] > nums[2] < ...
fn wiggle_sort_ii(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let out = ints(actual)?;
    Some(
        same_multiset(&out, &ints(&input["nums"])?)
            && out.windows(2).enumerate().all(
                |(i, w)| {
                    if i % 2 == 0 {
                        w[0] < w[1]
                    } else {
                        w[0] > w[1]
                    }
                },
            ),
    )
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

/// Whether `actual` is empty exactly when `expected` is, the statement's "no answer" case.
/// `None` when both hold an answer, which the caller then checks.
fn no_answer(expected: &Value, actual: &Value) -> Option<bool> {
    let empty = |v: &Value| v.as_array().is_some_and(Vec::is_empty) || v.as_str() == Some("");
    (empty(expected) || empty(actual)).then(|| empty(expected) && empty(actual))
}

/// A binary tree read from its level-order encoding; children always come after their parent.
struct Tree {
    val: Vec<i64>,
    left: Vec<Option<usize>>,
    right: Vec<Option<usize>>,
}

impl Tree {
    fn decode(v: &Value) -> Option<Tree> {
        let mut tree = Tree {
            val: Vec::new(),
            left: Vec::new(),
            right: Vec::new(),
        };
        let mut slots = v.as_array()?.iter();
        match slots.next() {
            None | Some(Value::Null) => return slots.all(Value::is_null).then_some(tree),
            Some(root) => tree.push(int(root)?),
        };
        let mut parent = 0;
        while parent < tree.val.len() {
            for left in [true, false] {
                let Some(slot) = slots.next() else {
                    return Some(tree);
                };
                if slot.is_null() {
                    continue;
                }
                let child = tree.push(int(slot)?);
                if left {
                    tree.left[parent] = Some(child);
                } else {
                    tree.right[parent] = Some(child);
                }
            }
            parent += 1;
        }
        slots.all(Value::is_null).then_some(tree)
    }

    fn push(&mut self, val: i64) -> usize {
        self.val.push(val);
        self.left.push(None);
        self.right.push(None);
        self.val.len() - 1
    }

    fn root(&self) -> Option<usize> {
        (!self.val.is_empty()).then_some(0)
    }

    fn preorder(&self) -> Vec<i64> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.root().into_iter().collect();
        while let Some(node) = stack.pop() {
            out.push(self.val[node]);
            stack.extend(self.right[node]);
            stack.extend(self.left[node]);
        }
        out
    }

    fn postorder(&self) -> Vec<i64> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.root().into_iter().collect();
        while let Some(node) = stack.pop() {
            out.push(self.val[node]);
            stack.extend(self.left[node]);
            stack.extend(self.right[node]);
        }
        out.reverse();
        out
    }

    fn inorder(&self) -> Vec<i64> {
        let mut out = Vec::new();
        let mut stack = Vec::new();
        let mut node = self.root();
        while node.is_some() || !stack.is_empty() {
            while let Some(n) = node {
                stack.push(n);
                node = self.left[n];
            }
            let n = stack.pop().expect("the stack is not empty");
            out.push(self.val[n]);
            node = self.right[n];
        }
        out
    }

    /// Whether the heights of the two subtrees of every node differ by at most one.
    fn balanced(&self) -> bool {
        let mut height = vec![0i64; self.val.len()];
        let h = |child: Option<usize>, height: &[i64]| child.map_or(0, |c| height[c]);
        for node in (0..self.val.len()).rev() {
            let (l, r) = (h(self.left[node], &height), h(self.right[node], &height));
            if (l - r).abs() > 1 {
                return false;
            }
            height[node] = l.max(r) + 1;
        }
        true
    }
}

fn strictly_increasing(items: &[i64]) -> bool {
    items.windows(2).all(|w| w[0] < w[1])
}

/// A decimal written `[-]int[.digits[(repeating)]]`, reduced so that equal values compare equal.
fn decimal(s: &str) -> Option<(bool, String, String, String)> {
    let (negative, s) = s.strip_prefix('-').map_or((false, s), |rest| (true, rest));
    let (whole, fraction) = s.split_once('.').unwrap_or((s, ""));
    let (mut fixed, mut repeating) = match fraction.split_once('(') {
        Some((fixed, rest)) => (fixed.to_string(), rest.strip_suffix(')')?.to_string()),
        None => (fraction.to_string(), String::new()),
    };
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty()
        || (whole.len() > 1 && whole.starts_with('0'))
        || !digits(whole)
        || !digits(&fixed)
        || !digits(&repeating)
        || (s.contains('.') && fixed.is_empty() && repeating.is_empty())
        || (s.contains('(') && repeating.is_empty())
    {
        return None;
    }
    if repeating.bytes().all(|b| b == b'0') {
        repeating.clear();
    }
    while !repeating.is_empty() && fixed.ends_with(&repeating[repeating.len() - 1..]) {
        fixed.pop();
        let last = repeating.pop().expect("repeating is not empty");
        repeating.insert(0, last);
    }
    if let Some(p) = (1..=repeating.len()).find(|&p| {
        repeating.len() % p == 0 && repeating == repeating[..p].repeat(repeating.len() / p)
    }) {
        repeating.truncate(p);
    }
    if repeating.is_empty() {
        fixed.truncate(fixed.trim_end_matches('0').len());
    }
    let zero = whole == "0" && fixed.is_empty() && repeating.is_empty();
    Some((negative && !zero, whole.to_string(), fixed, repeating))
}

fn fraction_to_decimal(_: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let actual = decimal(text(actual)?);
    Some(actual.is_some() && actual == decimal(text(expected)?))
}

/// Every letter of the words once, in an order that sorts the words, or `""` when none exists.
fn alien_dictionary(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let words = texts(&input["words"])?;
    let order: Vec<char> = text(actual)?.chars().collect();
    let letters: HashSet<char> = words.iter().flat_map(|w| w.chars()).collect();
    let rank: HashMap<char, usize> = order.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    if rank.len() != order.len() || rank.keys().copied().collect::<HashSet<_>>() != letters {
        return Some(false);
    }
    Some(words.windows(2).all(
        |w| match w[0].chars().zip(w[1].chars()).find(|(a, b)| a != b) {
            Some((a, b)) => rank[&a] < rank[&b],
            None => w[0].len() <= w[1].len(),
        },
    ))
}

/// The parts of an abbreviation: `Ok(letter)` or `Err(skipped count)`.
fn abbreviation(abbr: &str) -> Option<Vec<Result<char, usize>>> {
    let mut parts = Vec::new();
    let mut chars = abbr.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit() {
            parts.push(Ok(c));
            continue;
        }
        if c == '0' {
            return None;
        }
        let mut count = c.to_digit(10)? as usize;
        while let Some(d) = chars.peek().and_then(|d| d.to_digit(10)) {
            count = count.checked_mul(10)?.checked_add(d as usize)?;
            chars.next();
        }
        parts.push(Err(count));
    }
    Some(parts)
}

fn abbreviates(parts: &[Result<char, usize>], word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    let mut at = 0;
    for part in parts {
        match part {
            Ok(c) if word.get(at) == Some(c) => at += 1,
            Ok(_) => return false,
            Err(n) => at = at.saturating_add(*n),
        }
    }
    at == word.len()
}

/// A shortest abbreviation of the target that abbreviates no word of the dictionary.
fn minimum_unique_abbreviation(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let target = text(&input["target"])?;
    let parts = abbreviation(text(actual)?)?;
    Some(
        parts.len() == abbreviation(text(expected)?)?.len()
            && abbreviates(&parts, target)
            && texts(&input["dictionary"])?
                .iter()
                .all(|w| !abbreviates(&parts, w)),
    )
}

/// Expands `k[...]` encodings; `None` when malformed or longer than `limit`.
fn expand(code: &[u8], at: &mut usize, limit: usize) -> Option<String> {
    let mut out = String::new();
    while *at < code.len() && code[*at] != b']' {
        if code[*at].is_ascii_digit() {
            let start = *at;
            while *at < code.len() && code[*at].is_ascii_digit() {
                *at += 1;
            }
            let k: usize = std::str::from_utf8(&code[start..*at]).ok()?.parse().ok()?;
            if k == 0 || code[start] == b'0' || code.get(*at) != Some(&b'[') {
                return None;
            }
            *at += 1;
            let inner = expand(code, at, limit)?;
            if code.get(*at) != Some(&b']') || inner.len().checked_mul(k)? > limit {
                return None;
            }
            *at += 1;
            out.push_str(&inner.repeat(k));
        } else {
            out.push(code[*at] as char);
            *at += 1;
        }
        if out.len() > limit {
            return None;
        }
    }
    Some(out)
}

fn shortest_encoding(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let s = text(&input["s"])?;
    let code = text(actual)?;
    let mut at = 0;
    let decoded = expand(code.as_bytes(), &mut at, s.len())?;
    Some(at == code.len() && decoded == s && code.len() == text(expected)?.len())
}

fn insert_into_bst(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let mut values = Tree::decode(&input["root"])?.val;
    values.push(int(&input["val"])?);
    let inorder = Tree::decode(actual)?.inorder();
    Some(strictly_increasing(&inorder) && inorder == sorted(&values))
}

fn balance_bst(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let tree = Tree::decode(actual)?;
    Some(tree.balanced() && tree.inorder() == Tree::decode(&input["root"])?.inorder())
}

fn ipv4(s: &str) -> Option<u64> {
    let bytes: Vec<u64> = s
        .split('.')
        .map(|b| b.parse().ok())
        .collect::<Option<_>>()?;
    (bytes.len() == 4 && bytes.iter().all(|&b| b < 256))
        .then(|| bytes.iter().fold(0, |ip, b| ip << 8 | b))
}

/// As few CIDR blocks as the expected output, covering exactly the `n` addresses from `ip`.
fn ip_to_cidr(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let mut blocks = Vec::new();
    for block in texts(actual)? {
        let (ip, prefix) = block.split_once('/')?;
        let prefix: u32 = prefix.parse().ok().filter(|&p| p <= 32)?;
        let (start, size) = (ipv4(ip)?, 1u64 << (32 - prefix));
        if start % size != 0 {
            return Some(false);
        }
        blocks.push((start, size));
    }
    blocks.sort();
    let mut next = ipv4(text(&input["ip"])?)?;
    for (start, size) in &blocks {
        if *start != next {
            return Some(false);
        }
        next += size;
    }
    Some(
        next == ipv4(text(&input["ip"])?)? + int(&input["n"])? as u64
            && blocks.len() == expected.as_array()?.len(),
    )
}

/// A shortest string holding every `n`-digit code over the digits `0..k`.
fn cracking_the_safe(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])? as usize;
    let k = int(&input["k"])? as u32;
    let out = text(actual)?.as_bytes();
    let codes = (k as usize).checked_pow(n as u32)?;
    if out.len() != codes + n - 1 || out.iter().any(|&b| !(b'0'..b'0' + k as u8).contains(&b)) {
        return Some(false);
    }
    Some(out.windows(n).collect::<HashSet<_>>().len() == codes)
}

fn fibonacci_split(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let seq = ints(actual)?;
    let joined: String = seq.iter().map(i64::to_string).collect();
    Some(
        seq.len() >= 3
            && seq.iter().all(|&x| (0..1 << 31).contains(&x))
            && seq.windows(3).all(|w| w[0] + w[1] == w[2])
            && joined == text(&input["num"])?,
    )
}

fn tree_from_pre_post(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let tree = Tree::decode(actual)?;
    Some(
        tree.preorder() == ints(&input["preorder"])?
            && tree.postorder() == ints(&input["postorder"])?,
    )
}

/// Cuts `[i, j]` into three parts of the same binary value, or `[-1, -1]` when impossible.
fn three_equal_parts(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let arr = ints(&input["arr"])?;
    let cut = ints(actual)?;
    if ints(expected)? == [-1, -1] {
        return Some(cut == [-1, -1]);
    }
    let [i, j] = cut[..] else {
        return Some(false);
    };
    if i < 0 || i + 1 >= j || j as usize >= arr.len() {
        return Some(false);
    }
    let value = |part: &[i64]| -> Vec<i64> {
        let first = part.iter().position(|&b| b != 0).unwrap_or(part.len());
        part[first..].to_vec()
    };
    let (i, j) = (i as usize, j as usize);
    let (a, b, c) = (value(&arr[..=i]), value(&arr[i + 1..j]), value(&arr[j..]));
    Some(a == b && b == c)
}

fn shortest_superstring(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let out = text(actual)?;
    Some(
        out.len() == text(expected)?.len()
            && texts(&input["words"])?.iter().all(|w| out.contains(w)),
    )
}

/// A substring as long as the expected one that occurs at least twice, or `""` when none does.
fn longest_duplicate_substring(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let s = text(&input["s"])?;
    let out = text(actual)?;
    let twice = s.find(out).is_some_and(|i| s[i + 1..].contains(out));
    Some(out.len() == text(expected)?.len() && twice)
}

fn longest_palindromic_substring(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let out = text(actual)?;
    let palindrome = out.chars().eq(out.chars().rev());
    Some(out.len() == text(expected)?.len() && palindrome && text(&input["s"])?.contains(out))
}

fn shortest_common_supersequence(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let out: Vec<char> = text(actual)?.chars().collect();
    let holds = |s: &str| subsequence(&s.chars().collect::<Vec<_>>(), &out);
    Some(
        out.len() == text(expected)?.chars().count()
            && holds(text(&input["str1"])?)
            && holds(text(&input["str2"])?),
    )
}

fn smallest_sufficient_team(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let people: Vec<Vec<&str>> = input["people"]
        .as_array()?
        .iter()
        .map(texts)
        .collect::<Option<_>>()?;
    let team = ints(actual)?;
    let mut covered = HashSet::new();
    for &p in &team {
        covered.extend(people.get(usize::try_from(p).ok()?)?.iter().copied());
    }
    Some(
        team.len() == ints(expected)?.len()
            && team.iter().collect::<HashSet<_>>().len() == team.len()
            && texts(&input["req_skills"])?
                .iter()
                .all(|s| covered.contains(s)),
    )
}

/// Moves on the alphabet board that spell the target, as few as in the expected output.
fn alphabet_board_path(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let on_board = |r: i64, c: i64| (0..5).contains(&r) && (0..5).contains(&c) || (r, c) == (5, 0);
    let (mut r, mut c) = (0i64, 0i64);
    let mut spelled = String::new();
    let moves = text(actual)?;
    for m in moves.chars() {
        match m {
            'U' => r -= 1,
            'D' => r += 1,
            'L' => c -= 1,
            'R' => c += 1,
            '!' => spelled.push((b'a' + (r * 5 + c) as u8) as char),
            _ => return Some(false),
        }
        if !on_board(r, c) {
            return Some(false);
        }
    }
    Some(spelled == text(&input["target"])? && moves.len() == text(expected)?.len())
}

/// What is left after removing zero-sum runs until none is left.
///
/// Each gap between kept nodes sums to zero, so a kept node `x` sits at a place of the input
/// where the prefix sum equals the output's; the earliest such place is always a safe pick.
fn remove_zero_sum_runs(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let list = ints(&input["head"])?;
    let out = ints(actual)?;
    let mut prefix = vec![0i64];
    for x in &list {
        prefix.push(prefix.last()? + x);
    }
    let mut out_prefix = vec![0i64];
    for x in &out {
        out_prefix.push(out_prefix.last()? + x);
    }
    if out_prefix.iter().collect::<HashSet<_>>().len() != out_prefix.len() {
        return Some(false);
    }
    let mut at = 0;
    for (k, x) in out.iter().enumerate() {
        match (at..list.len()).find(|&i| list[i] == *x && prefix[i] == out_prefix[k]) {
            Some(i) => at = i + 1,
            None => return Some(false),
        }
    }
    Some(prefix.last() == out_prefix.last())
}

/// An order of the items that respects `beforeItems` and keeps each group together.
fn sort_items_by_groups(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let n = int(&input["n"])? as usize;
    let group = ints(&input["group"])?;
    let order = ints(actual)?;
    if order.len() != n || !permutation_from(&order, 0) {
        return Some(false);
    }
    let mut position = vec![0; n];
    for (i, &item) in order.iter().enumerate() {
        position[item as usize] = i;
    }
    let before = int_rows(&input["beforeItems"])?;
    let respected = before.iter().enumerate().all(|(item, list)| {
        list.iter()
            .all(|&b| usize::try_from(b).is_ok_and(|b| b < n && position[b] < position[item]))
    });
    let groups: Vec<i64> = order.iter().map(|&i| group[i as usize]).collect();
    let runs: Vec<i64> = groups
        .chunk_by(|a, b| a == b)
        .map(|r| r[0])
        .filter(|&g| g >= 0)
        .collect();
    Some(respected && runs.iter().collect::<HashSet<_>>().len() == runs.len())
}

fn two_row_matrix(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let rows = int_rows(actual)?;
    let colsum = ints(&input["colsum"])?;
    let [upper, lower] = &rows[..] else {
        return Some(false);
    };
    Some(
        upper.len() == colsum.len()
            && lower.len() == colsum.len()
            && rows.iter().flatten().all(|&b| b == 0 || b == 1)
            && upper.iter().sum::<i64>() == int(&input["upper"])?
            && lower.iter().sum::<i64>() == int(&input["lower"])?
            && colsum
                .iter()
                .enumerate()
                .all(|(i, &s)| upper[i] + lower[i] == s),
    )
}

/// Dry days that keep every lake from flooding, or `[]` when a flood cannot be avoided.
fn avoid_flood(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let rains = ints(&input["rains"])?;
    let plan = ints(actual)?;
    if plan.len() != rains.len() {
        return Some(false);
    }
    let mut full = HashSet::new();
    for (&lake, &dry) in rains.iter().zip(&plan) {
        let fine = if lake > 0 {
            dry == -1 && full.insert(lake)
        } else {
            full.remove(&dry);
            (1..=1_000_000_000).contains(&dry)
        };
        if !fine {
            return Some(false);
        }
    }
    Some(true)
}

/// A path along the roads, as close to the target names as the expected path.
fn most_similar_path(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let names = texts(&input["names"])?;
    let target = texts(&input["targetPath"])?;
    let roads: HashSet<(i64, i64)> = int_rows(&input["roads"])?
        .iter()
        .filter_map(|r| Some((*r.first()?, *r.get(1)?)))
        .flat_map(|(a, b)| [(a, b), (b, a)])
        .collect();
    let distance = |path: &[i64]| {
        path.iter()
            .zip(&target)
            .filter(|(&v, t)| names[v as usize] != **t)
            .count()
    };
    let path = ints(actual)?;
    if path.len() != target.len() || path.iter().any(|&v| !(0..n).contains(&v)) {
        return Some(false);
    }
    Some(
        path.windows(2).all(|w| roads.contains(&(w[0], w[1])))
            && distance(&path) == distance(&ints(expected)?),
    )
}

/// Heights with water at 0, neighbours at most 1 apart, and the expected highest peak.
fn highest_peak(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let water = int_rows(&input["isWater"])?;
    let heights = int_rows(actual)?;
    if heights.len() != water.len() || heights.iter().zip(&water).any(|(h, w)| h.len() != w.len()) {
        return Some(false);
    }
    for (r, row) in heights.iter().enumerate() {
        for (c, &h) in row.iter().enumerate() {
            let right = row.get(c + 1).is_none_or(|&x| (x - h).abs() <= 1);
            let down = heights
                .get(r + 1)
                .is_none_or(|next| (next[c] - h).abs() <= 1);
            if h < 0 || (water[r][c] == 1 && h != 0) || !right || !down {
                return Some(false);
            }
        }
    }
    let peak = |rows: &[Vec<i64>]| rows.iter().flatten().max().copied();
    Some(peak(&heights) == peak(&int_rows(expected)?))
}

fn array_from_subset_sums(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let arr = ints(actual)?;
    if arr.len() != int(&input["n"])? as usize || arr.len() > 20 {
        return Some(false);
    }
    let mut sums = vec![0i64];
    for x in &arr {
        let more: Vec<i64> = sums
            .iter()
            .map(|s| s.checked_add(*x))
            .collect::<Option<_>>()?;
        sums.extend(more);
    }
    Some(same_multiset(&sums, &ints(&input["sums"])?))
}

fn valid_arrangement(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let pairs = int_rows(actual)?;
    Some(
        same_multiset(&pairs, &int_rows(&input["pairs"])?)
            && pairs.iter().all(|p| p.len() == 2)
            && pairs.windows(2).all(|w| w[0][1] == w[1][0]),
    )
}

/// An array `arr` and a `k > 0` such that `arr - k` and `arr + k` together are `nums`.
fn recover_original_array(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let nums = ints(&input["nums"])?;
    let arr = ints(actual)?;
    let k = arr.iter().min()? - nums.iter().min()?;
    let both: Vec<i64> = arr
        .iter()
        .flat_map(|a| [a.checked_sub(k), a.checked_add(k)])
        .collect::<Option<_>>()?;
    Some(k > 0 && same_multiset(&both, &nums))
}

/// Bob's arrows, all of them shot, scoring as many points as the expected ones.
fn archery_competition(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let alice = ints(&input["aliceArrows"])?;
    let points = |bob: &[i64]| -> i64 {
        (0..bob.len())
            .filter(|&i| bob[i] > alice[i])
            .map(|i| i as i64)
            .sum()
    };
    let bob = ints(actual)?;
    Some(
        bob.len() == alice.len()
            && bob.iter().all(|&a| a >= 0)
            && bob.iter().sum::<i64>() == int(&input["numArrows"])?
            && points(&bob) == points(&ints(expected)?),
    )
}

/// The value of `a(b+c)d`, where an empty `a` or `d` stands for 1; `None` when malformed.
fn parenthesized(expression: &str) -> Option<(String, u128)> {
    let (a, rest) = expression.split_once('(')?;
    let (b, rest) = rest.split_once('+')?;
    let (c, d) = rest.split_once(')')?;
    let number = |s: &str| -> Option<u128> {
        (!s.is_empty() && s.bytes().all(|x| x.is_ascii_digit())).then(|| s.parse().ok())?
    };
    let factor = |s: &str| if s.is_empty() { Some(1) } else { number(s) };
    let value = factor(a)? * (number(b)? + number(c)?) * factor(d)?;
    Some((format!("{a}{b}+{c}{d}"), value))
}

fn minimize_parenthesized(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let (bare, value) = parenthesized(text(actual)?)?;
    Some(bare == text(&input["expression"])? && value == parenthesized(text(expected)?)?.1)
}

/// Positive values in each row and column ordered as in the grid, as small as the expected.
fn minimize_grid_maximum(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let grid = int_rows(&input["grid"])?;
    let out = int_rows(actual)?;
    if out.len() != grid.len() || out.iter().zip(&grid).any(|(o, g)| o.len() != g.len()) {
        return Some(false);
    }
    let ordered = |cells: Vec<(i64, i64)>| {
        let mut cells = cells;
        cells.sort();
        cells.windows(2).all(|w| w[0].1 < w[1].1)
    };
    let rows_ok = (0..grid.len()).all(|r| {
        ordered(
            (0..grid[r].len())
                .map(|c| (grid[r][c], out[r][c]))
                .collect(),
        )
    });
    let width = grid.first().map_or(0, Vec::len);
    let cols_ok =
        (0..width).all(|c| ordered((0..grid.len()).map(|r| (grid[r][c], out[r][c])).collect()));
    let peak = |rows: &[Vec<i64>]| rows.iter().flatten().max().copied();
    Some(
        rows_ok
            && cols_ok
            && out.iter().flatten().all(|&v| v >= 1)
            && peak(&out) == peak(&int_rows(expected)?),
    )
}

/// A `k` x `k` matrix holding 1..=k once each, rows and columns ordered as the conditions say.
fn matrix_with_conditions(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let k = int(&input["k"])? as usize;
    let rows = int_rows(actual)?;
    if rows.len() != k || rows.iter().any(|r| r.len() != k) {
        return Some(false);
    }
    let mut place = vec![None; k + 1];
    for (r, row) in rows.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if v == 0 {
                continue;
            }
            let slot = usize::try_from(v).ok().filter(|&v| v >= 1);
            match slot.and_then(|v| place.get_mut(v)) {
                Some(slot) if slot.is_none() => *slot = Some((r, c)),
                _ => return Some(false),
            }
        }
    }
    let Some(place) = place[1..].iter().copied().collect::<Option<Vec<_>>>() else {
        return Some(false);
    };
    let ordered = |conditions: &Value, axis: fn((usize, usize)) -> usize| {
        int_rows(conditions).is_some_and(|cs| {
            cs.iter().all(|c| {
                c.len() == 2
                    && c.iter().all(|&v| (1..=k as i64).contains(&v))
                    && axis(place[c[0] as usize - 1]) < axis(place[c[1] as usize - 1])
            })
        })
    };
    Some(ordered(&input["rowConditions"], |p| p.0) && ordered(&input["colConditions"], |p| p.1))
}

/// As few red cells as the expected output, from which the spreading rule colours the triangle.
///
/// Row `i` holds cells `1..=2i-1`; an odd cell shares its base with cell `j+1` of the row
/// below, an even cell its top with cell `j-1` of the row above. A cell turns red once two of
/// its neighbours are.
fn color_the_triangle(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let cells = int_rows(actual)?;
    if cells.len() != expected.as_array()?.len() || !(1..=1000).contains(&n) {
        return Some(false);
    }
    let id = |i: i64, j: i64| ((i - 1) * (i - 1) + j - 1) as usize;
    let inside = |i: i64, j: i64| (1..=n).contains(&i) && (1..2 * i).contains(&j);
    let mut red = vec![false; (n * n) as usize];
    let mut queue = Vec::new();
    for cell in &cells {
        let [i, j] = cell[..] else {
            return Some(false);
        };
        if !inside(i, j) || red[id(i, j)] {
            return Some(false);
        }
        red[id(i, j)] = true;
        queue.push((i, j));
    }
    let mut touches = vec![0u8; red.len()];
    while let Some((i, j)) = queue.pop() {
        let across = if j % 2 == 1 {
            (i + 1, j + 1)
        } else {
            (i - 1, j - 1)
        };
        for (a, b) in [(i, j - 1), (i, j + 1), across] {
            if inside(a, b) && !red[id(a, b)] {
                touches[id(a, b)] += 1;
                if touches[id(a, b)] >= 2 {
                    red[id(a, b)] = true;
                    queue.push((a, b));
                }
            }
        }
    }
    Some(red.iter().all(|&r| r))
}

/// Weights for the `-1` edges that make the shortest source-destination path `target` long.
fn modify_edge_weights(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let n = int(&input["n"])? as usize;
    let edges = int_rows(&input["edges"])?;
    let out = int_rows(actual)?;
    if out.len() != edges.len() {
        return Some(false);
    }
    // The statement returns the edges in any order, each possibly written the other way round:
    // every given edge must come back once, with its weight kept or, for a `-1`, a valid one.
    let key = |a: i64, b: i64| (a.min(b), a.max(b));
    let mut given: HashMap<(i64, i64), i64> = HashMap::new();
    for e in &edges {
        if e.len() != 3 || given.insert(key(e[0], e[1]), e[2]).is_some() {
            return None;
        }
    }
    let mut adjacent = vec![Vec::new(); n];
    for o in &out {
        let fine = o.len() == 3
            && match given.remove(&key(o[0], o[1])) {
                Some(-1) => (1..=2_000_000_000).contains(&o[2]),
                Some(w) => o[2] == w,
                None => false,
            };
        if !fine {
            return Some(false);
        }
        let (a, b) = (usize::try_from(o[0]).ok()?, usize::try_from(o[1]).ok()?);
        adjacent.get_mut(a)?.push((b, o[2]));
        adjacent.get_mut(b)?.push((a, o[2]));
    }
    let mut distance = vec![i64::MAX; n];
    let mut done = vec![false; n];
    distance[usize::try_from(int(&input["source"])?).ok()?] = 0;
    while let Some(u) = (0..n)
        .filter(|&u| !done[u] && distance[u] < i64::MAX)
        .min_by_key(|&u| distance[u])
    {
        done[u] = true;
        for &(v, w) in &adjacent[u] {
            distance[v] = distance[v].min(distance[u] + w);
        }
    }
    Some(distance[usize::try_from(int(&input["destination"])?).ok()?] == int(&input["target"])?)
}

/// Rows, in increasing order, whose sum in every column is at most half their number.
fn good_subset(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(verdict) = no_answer(expected, actual) {
        return Some(verdict);
    }
    let grid = int_rows(&input["grid"])?;
    let rows = ints(actual)?;
    if !strictly_increasing(&rows) || rows.iter().any(|&r| !(0..grid.len() as i64).contains(&r)) {
        return Some(false);
    }
    let width = grid.first().map_or(0, Vec::len);
    Some(
        (0..width).all(|c| {
            2 * rows.iter().map(|&r| grid[r as usize][c]).sum::<i64>() <= rows.len() as i64
        }),
    )
}

/// Whether `chosen` can be read in order in `words` so that each pair of neighbours `fits`.
fn chosen_in_order(words: &[&str], chosen: &[&str], fits: impl Fn(usize, usize) -> bool) -> bool {
    let mut reachable: Vec<usize> = Vec::new();
    for (k, word) in chosen.iter().enumerate() {
        reachable = (0..words.len())
            .filter(|&i| words[i] == *word)
            .filter(|&i| k == 0 || reachable.iter().any(|&j| j < i && fits(j, i)))
            .collect();
        if reachable.is_empty() {
            return false;
        }
    }
    true
}

fn unequal_groups_i(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let words = texts(&input["words"])?;
    let groups = ints(&input["groups"])?;
    let chosen = texts(actual)?;
    Some(
        chosen.len() == expected.as_array()?.len()
            && chosen_in_order(&words, &chosen, |j, i| groups[j] != groups[i]),
    )
}

fn unequal_groups_ii(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let words = texts(&input["words"])?;
    let groups = ints(&input["groups"])?;
    let chosen = texts(actual)?;
    let one_apart = |a: &str, b: &str| {
        a.len() == b.len() && a.bytes().zip(b.bytes()).filter(|(x, y)| x != y).count() == 1
    };
    Some(
        chosen.len() == expected.as_array()?.len()
            && chosen_in_order(&words, &chosen, |j, i| {
                groups[j] != groups[i] && one_apart(words[j], words[i])
            }),
    )
}

/// A grid holding every node once, where two cells touch exactly when an edge joins them.
fn grid_layout(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let n = int(&input["n"])?;
    let grid = int_rows(actual)?;
    let width = grid.first().map_or(0, Vec::len);
    let all: Vec<i64> = grid.iter().flatten().copied().collect();
    if width == 0
        || grid.iter().any(|r| r.len() != width)
        || all.len() != n as usize
        || !permutation_from(&all, 0)
    {
        return Some(false);
    }
    let pair = |a: i64, b: i64| (a.min(b), a.max(b));
    let mut touching = HashSet::new();
    for (r, row) in grid.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if let Some(&right) = row.get(c + 1) {
                touching.insert(pair(v, right));
            }
            if let Some(below) = grid.get(r + 1) {
                touching.insert(pair(v, below[c]));
            }
        }
    }
    let edges: HashSet<(i64, i64)> = int_rows(&input["edges"])?
        .iter()
        .filter_map(|e| Some(pair(*e.first()?, *e.get(1)?)))
        .collect();
    Some(touching == edges)
}

/// A height-balanced binary search tree holding exactly the given sorted values.
fn balanced_bst_of(values: &[i64], actual: &Value) -> Option<bool> {
    let tree = Tree::decode(actual)?;
    Some(tree.balanced() && tree.inorder() == values)
}

fn sorted_array_to_bst(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    balanced_bst_of(&ints(&input["nums"])?, actual)
}

fn sorted_list_to_bst(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    balanced_bst_of(&ints(&input["head"])?, actual)
}

/// Edges from the node valued `from` to every node, or `None` when no node has that value.
fn distances_from(tree: &Tree, from: i64) -> Option<Vec<Option<usize>>> {
    let start = tree.val.iter().position(|&v| v == from)?;
    let mut links = vec![Vec::new(); tree.val.len()];
    for node in 0..tree.val.len() {
        for child in [tree.left[node], tree.right[node]].into_iter().flatten() {
            links[node].push(child);
            links[child].push(node);
        }
    }
    let mut distance = vec![None; tree.val.len()];
    distance[start] = Some(0);
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for &next in &links[node] {
            if distance[next].is_none() {
                distance[next] = Some(distance[node]? + 1);
                queue.push_back(next);
            }
        }
    }
    Some(distance)
}

/// A leaf as close to node `k` as the expected one (values are unique, so a value is a node).
fn closest_leaf(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let tree = Tree::decode(&input["root"])?;
    let distance = distances_from(&tree, int(&input["k"])?)?;
    let leaf_distance = |value: i64| {
        let node = tree.val.iter().position(|&v| v == value)?;
        let leaf = tree.left[node].is_none() && tree.right[node].is_none();
        leaf.then_some(distance[node]?)
    };
    let best = leaf_distance(int(expected)?)?;
    Some(leaf_distance(int(actual)?) == Some(best))
}

/// Stamps, in order, that turn a blank string into the target within 10 * target.length moves.
fn stamping_the_sequence(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(same) = no_answer(expected, actual) {
        return Some(same);
    }
    let stamp = text(&input["stamp"])?.as_bytes();
    let target = text(&input["target"])?.as_bytes();
    let moves = ints(actual)?;
    if moves.len() > 10 * target.len() || stamp.len() > target.len() {
        return Some(false);
    }
    let mut built = vec![None; target.len()];
    for at in moves {
        let Some(at) = usize::try_from(at)
            .ok()
            .filter(|&a| a + stamp.len() <= target.len())
        else {
            return Some(false);
        };
        for (slot, &c) in built[at..].iter_mut().zip(stamp) {
            *slot = Some(c);
        }
    }
    Some(built.iter().zip(target).all(|(b, &t)| *b == Some(t)))
}

/// The input's characters with letters and digits alternating, or "" when none exists.
fn reformat_the_string(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(same) = no_answer(expected, actual) {
        return Some(same);
    }
    let got = text(actual)?;
    let digits: Vec<bool> = got.chars().map(|c| c.is_ascii_digit()).collect();
    Some(same_letters(text(&input["s"])?, got) && digits.windows(2).all(|w| w[0] != w[1]))
}

/// A matrix of non-negative integers with the given row and column sums.
fn matrix_from_sums(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let (rows, cols) = (ints(&input["rowSum"])?, ints(&input["colSum"])?);
    let grid = int_rows(actual)?;
    if grid.len() != rows.len() || grid.iter().any(|r| r.len() != cols.len()) {
        return Some(false);
    }
    let col_sum = |c: usize| grid.iter().map(|r| r[c]).sum::<i64>();
    Some(
        grid.iter().flatten().all(|&v| v >= 0)
            && grid
                .iter()
                .zip(&rows)
                .all(|(r, &s)| r.iter().sum::<i64>() == s)
            && cols.iter().enumerate().all(|(c, &s)| col_sum(c) == s),
    )
}

/// As many distinct positive even integers as the expected split, summing to finalSum.
fn even_split(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    if let Some(same) = no_answer(expected, actual) {
        return Some(same);
    }
    let parts = ints(actual)?;
    Some(
        parts.len() == ints(expected)?.len()
            && parts.iter().all(|&p| p > 0 && p % 2 == 0)
            && parts.iter().collect::<HashSet<_>>().len() == parts.len()
            && parts.iter().sum::<i64>() == int(&input["finalSum"])?,
    )
}

/// -1 exactly when the expected answer is -1, else a length k such that some subarray of k
/// elements has every element greater than threshold / k.
fn varying_threshold_subarray(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let (k, none) = (int(actual)?, int(expected)? == -1);
    if k == -1 || none {
        return Some(k == -1 && none);
    }
    let nums = ints(&input["nums"])?;
    let threshold = i128::from(int(&input["threshold"])?);
    let len = usize::try_from(k)
        .ok()
        .filter(|&k| (1..=nums.len()).contains(&k))?;
    let mut run = 0;
    for &n in &nums {
        run = if i128::from(n) * i128::from(k) > threshold {
            run + 1
        } else {
            0
        };
        if run >= len {
            return Some(true);
        }
    }
    Some(false)
}

/// The frequency of each distinct value of the list, in any order.
fn linked_list_frequency(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let mut counts: HashMap<i64, i64> = HashMap::new();
    for v in ints(&input["head"])? {
        *counts.entry(v).or_default() += 1;
    }
    let frequencies: Vec<i64> = counts.into_values().collect();
    Some(same_multiset(&ints(actual)?, &frequencies))
}

/// Every cell of the matrix once, from the nearest to the farthest from the centre.
fn cells_by_distance(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let (rows, cols) = (int(&input["rows"])?, int(&input["cols"])?);
    let (r0, c0) = (int(&input["rCenter"])?, int(&input["cCenter"])?);
    let cells = int_rows(actual)?;
    let inside =
        |c: &Vec<i64>| c.len() == 2 && (0..rows).contains(&c[0]) && (0..cols).contains(&c[1]);
    let distance = |c: &Vec<i64>| (c[0] - r0).abs() + (c[1] - c0).abs();
    if !cells.iter().all(inside) {
        return Some(false);
    }
    let distinct: HashSet<(i64, i64)> = cells.iter().map(|c| (c[0], c[1])).collect();
    Some(
        cells.len() as i64 == rows * cols
            && distinct.len() == cells.len()
            && cells.windows(2).all(|w| distance(&w[0]) <= distance(&w[1])),
    )
}

/// Nodes of a tree read from its edge list: the distances from `start` to every node.
fn tree_distances(adjacent: &[Vec<usize>], start: usize) -> Vec<i64> {
    let mut distance = vec![-1; adjacent.len()];
    distance[start] = 0;
    let mut queue = vec![start];
    while let Some(u) = queue.pop() {
        for &v in &adjacent[u] {
            if distance[v] < 0 {
                distance[v] = distance[u] + 1;
                queue.push(v);
            }
        }
    }
    distance
}

/// For each node, a node at the largest distance from it (the last one marked when the fire
/// spreads from it); the farthest nodes are told by the two ends of a diameter.
fn last_marked_nodes(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let edges = int_rows(&input["edges"])?;
    let n = edges.len() + 1;
    let mut adjacent = vec![Vec::new(); n];
    for e in &edges {
        let (a, b) = (usize::try_from(e[0]).ok()?, usize::try_from(e[1]).ok()?);
        adjacent.get_mut(a)?.push(b);
        adjacent.get_mut(b)?.push(a);
    }
    let last = ints(actual)?;
    if last.len() != n || last.iter().any(|&v| !(0..n as i64).contains(&v)) {
        return Some(false);
    }
    let farthest = |d: &[i64]| (0..n).max_by_key(|&v| d[v]).unwrap_or(0);
    let a = farthest(&tree_distances(&adjacent, 0));
    let from_a = tree_distances(&adjacent, a);
    let b = farthest(&from_a);
    let from_b = tree_distances(&adjacent, b);
    // Walking up from the two nodes to their common ancestor gives their distance; the tests
    // are small, so the walk is not sped up.
    let from_root = tree_distances(&adjacent, 0);
    let mut parent = vec![0; n];
    for u in 0..n {
        for &v in &adjacent[u] {
            if from_root[v] < from_root[u] {
                parent[u] = v;
            }
        }
    }
    let distance = |mut x: usize, mut y: usize| {
        let mut steps = 0;
        while x != y {
            if from_root[x] >= from_root[y] {
                x = parent[x];
            } else {
                y = parent[y];
            }
            steps += 1;
        }
        steps
    };
    Some((0..n).all(|i| distance(i, last[i] as usize) == from_a[i].max(from_b[i])))
}

/// A phone directory replayed operation by operation: `get` gives a free number (-1 when none
/// is left), `check` says whether a number is free, `release` frees it again.
fn phone_directory(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let operations = texts(&input["operations"])?;
    let arguments = input["arguments"].as_array()?;
    let outputs = actual.as_array()?;
    if outputs.len() != operations.len() {
        return Some(false);
    }
    let mut free: HashSet<i64> = HashSet::new();
    for ((op, args), out) in operations.iter().zip(arguments).zip(outputs) {
        let arg = args.as_array()?.first().and_then(int);
        let fine = match *op {
            "PhoneDirectory" => {
                free = (0..arg?).collect();
                out.is_null()
            }
            "get" => match out.as_i64() {
                Some(-1) => free.is_empty(),
                Some(v) => free.remove(&v),
                None => false,
            },
            "check" => out.as_bool() == Some(free.contains(&arg?)),
            // The reference adds any released number to the pool, even one outside the
            // directory, and the generated tests do release such numbers.
            "release" => {
                free.insert(arg?);
                out.is_null()
            }
            _ => false,
        };
        if !fine {
            return Some(false);
        }
    }
    Some(true)
}

/// An index whose value is greater than both neighbours (the ends see minus infinity).
fn find_peak(input: &Value, _: &Value, actual: &Value) -> Option<bool> {
    let nums = ints(&input["nums"])?;
    let i = usize::try_from(int(actual)?).ok()?;
    let at = |j: Option<usize>| j.and_then(|j| nums.get(j)).copied().unwrap_or(i64::MIN);
    Some(i < nums.len() && nums[i] > at(i.checked_sub(1)) && nums[i] > at(i.checked_add(1)))
}

/// `-(sum of squared channel gaps)` between two `#rrggbb` colours, as the statement defines it.
fn rgb_similarity(a: &str, b: &str) -> Option<i64> {
    let channel = |s: &str, k: usize| i64::from_str_radix(s.get(1 + 2 * k..3 + 2 * k)?, 16).ok();
    let mut total = 0;
    for k in 0..3 {
        total -= (channel(a, k)? - channel(b, k)?).pow(2);
    }
    Some(total)
}

/// A shorthand colour (`#rgb` written out, each channel two equal digits) as similar to the
/// input as the expected one.
fn similar_rgb(input: &Value, expected: &Value, actual: &Value) -> Option<bool> {
    let got = text(actual)?;
    let shorthand = got.len() == 7
        && got.starts_with('#')
        && got.as_bytes()[1..].chunks(2).all(|p| p[0] == p[1]);
    let color = text(&input["color"])?;
    Some(shorthand && rgb_similarity(color, got)? == rgb_similarity(color, text(expected)?)?)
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
    fn wiggle_sort() {
        let name = "wiggle-sort";
        let input = json!({"nums": [3, 5, 2, 1, 6, 4]});
        let expected = json!([3, 5, 1, 6, 2, 4]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, 6, 2, 5, 3, 4])
        ));
        assert!(ok(
            name,
            json!({"nums": [6, 6, 5, 6, 3, 8]}),
            json!([6, 6, 5, 6, 3, 8]),
            json!([6, 6, 5, 6, 3, 8])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, 2, 3, 4, 5, 6])
        ));
        assert!(!ok(name, input, expected, json!([1, 6, 2, 5, 3, 3])));
    }

    #[test]
    fn wiggle_sort_ii() {
        let name = "wiggle-sort-ii";
        let input = json!({"nums": [1, 5, 1, 1, 6, 4]});
        let expected = json!([1, 6, 1, 5, 1, 4]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, 4, 1, 5, 1, 6])
        ));
        assert!(!ok(
            name,
            json!({"nums": [1, 1, 2, 2]}),
            json!([1, 2, 1, 2]),
            json!([1, 2, 2, 1])
        ));
        assert!(!ok(name, input, expected, json!([1, 1, 5, 1, 6, 4])));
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

    #[test]
    fn fraction_to_decimal() {
        let name = "fraction-to-recurring-decimal";
        let input = json!({"numerator": 1, "denominator": 3});
        for good in ["0.(3)", "0.(33)", "0.3(3)"] {
            assert!(
                ok(name, input.clone(), json!("0.(3)"), json!(good)),
                "{good}"
            );
        }
        for bad in ["0.3", "0.(30)", "0.(3", ".(3)", "00.(3)", "-0.(3)"] {
            assert!(
                !ok(name, input.clone(), json!("0.(3)"), json!(bad)),
                "{bad}"
            );
        }
        let half = json!({"numerator": -1, "denominator": 2});
        assert!(ok(name, half.clone(), json!("-0.5"), json!("-0.50")));
        assert!(!ok(name, half, json!("-0.5"), json!("0.5")));
    }

    #[test]
    fn alien_dictionary() {
        let name = "alien-dictionary";
        let input = json!({"words": ["wrt", "wrf", "er", "ett", "rftt"]});
        assert!(ok(name, input.clone(), json!("wertf"), json!("wertf")));
        assert!(!ok(name, input.clone(), json!("wertf"), json!("ewrtf")));
        assert!(!ok(name, input.clone(), json!("wertf"), json!("wert")));
        assert!(!ok(name, input, json!("wertf"), json!("wertff")));
        let free = json!({"words": ["ab", "adc"]});
        assert!(ok(name, free.clone(), json!("abcd"), json!("cbda")));
        assert!(!ok(name, free, json!("abcd"), json!("dbca")));
        let none = json!({"words": ["z", "x", "z"]});
        assert!(ok(name, none.clone(), json!(""), json!("")));
        assert!(!ok(name, none, json!(""), json!("zx")));
    }

    #[test]
    fn minimum_unique_abbreviation() {
        let name = "minimum-unique-word-abbreviation";
        let input = json!({"target": "apple", "dictionary": ["blade", "plain", "amber"]});
        for good in ["1p3", "ap3", "2p2"] {
            assert!(ok(name, input.clone(), json!("1p3"), json!(good)), "{good}");
        }
        for bad in ["a4", "a1p2", "5", "1p03", "1q3"] {
            assert!(!ok(name, input.clone(), json!("1p3"), json!(bad)), "{bad}");
        }
    }

    #[test]
    fn shortest_encoding() {
        let name = "encode-string-with-shortest-length";
        let input = json!({"s": "aaaaaaaaaa"});
        assert!(ok(name, input.clone(), json!("a9[a]"), json!("9[a]a")));
        assert!(ok(name, input.clone(), json!("a9[a]"), json!("10[a]")));
        assert!(ok(name, input.clone(), json!("a9[a]"), json!("5[aa]")));
        assert!(!ok(name, input.clone(), json!("a9[a]"), json!("5[a]5[a]")));
        assert!(!ok(name, input.clone(), json!("a9[a]"), json!("9[a]b")));
        assert!(!ok(name, input, json!("a9[a]"), json!("a9[a")));
        let huge = json!({"s": "ab"});
        assert!(!ok(
            name,
            huge,
            json!("ab"),
            json!("9[9[9[9[9[9[9[9[9[9[ab]]]]]]]]]]")
        ));
    }

    #[test]
    fn insert_into_bst() {
        let name = "insert-into-a-binary-search-tree";
        let input = json!({"root": [4, 2, 7, 1, 3], "val": 5});
        assert!(ok(
            name,
            input.clone(),
            json!([4, 2, 7, 1, 3, 5]),
            json!([4, 2, 7, 1, 3, 5])
        ));
        assert!(ok(
            name,
            input.clone(),
            json!([4, 2, 7, 1, 3, 5]),
            json!([5, 2, 7, 1, 3, null, null, null, null, null, 4])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([4, 2, 7, 1, 3, 5]),
            json!([4, 2, 7, 1, 3, null, 5, 6])
        ));
        assert!(!ok(
            name,
            input,
            json!([4, 2, 7, 1, 3, 5]),
            json!([4, 2, 7, 1, 3, null, 5])
        ));
    }

    #[test]
    fn ip_to_cidr() {
        let name = "ip-to-cidr";
        let input = json!({"ip": "255.0.0.7", "n": 10});
        let expected = json!(["255.0.0.7/32", "255.0.0.8/29", "255.0.0.16/32"]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!(["255.0.0.16/32", "255.0.0.7/32", "255.0.0.8/29"])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([
                "255.0.0.7/32",
                "255.0.0.8/30",
                "255.0.0.12/30",
                "255.0.0.16/32"
            ])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!(["255.0.0.7/32", "255.0.0.9/29", "255.0.0.16/32"])
        ));
        assert!(!ok(name, input, expected, json!(["255.0.0.0/28"])));
    }

    #[test]
    fn cracking_the_safe() {
        let name = "cracking-the-safe";
        let input = json!({"n": 2, "k": 2});
        assert!(ok(name, input.clone(), json!("01100"), json!("00110")));
        assert!(!ok(name, input.clone(), json!("01100"), json!("00101")));
        assert!(!ok(name, input.clone(), json!("01100"), json!("001102")));
        assert!(ok(name, json!({"n": 1, "k": 1}), json!("0"), json!("0")));
    }

    #[test]
    fn fibonacci_split() {
        let name = "split-array-into-fibonacci-sequence";
        let input = json!({"num": "1101111"});
        assert!(ok(
            name,
            input.clone(),
            json!([11, 0, 11, 11]),
            json!([110, 1, 111])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([11, 0, 11, 11]),
            json!([1, 10, 11, 11])
        ));
        assert!(!ok(name, input, json!([11, 0, 11, 11]), json!([])));
        assert!(ok(name, json!({"num": "0123"}), json!([]), json!([])));
        assert!(!ok(
            name,
            json!({"num": "0123"}),
            json!([]),
            json!([0, 1, 1])
        ));
    }

    #[test]
    fn tree_from_pre_post() {
        let name = "construct-binary-tree-from-preorder-and-postorder-traversal";
        let input = json!({"preorder": [1, 2, 3], "postorder": [3, 2, 1]});
        assert!(ok(
            name,
            input.clone(),
            json!([1, 2, null, 3]),
            json!([1, null, 2, 3])
        ));
        assert!(ok(
            name,
            input.clone(),
            json!([1, 2, null, 3]),
            json!([1, 2, null, null, 3])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([1, 2, null, 3]),
            json!([1, 2, 3])
        ));
        assert!(!ok(
            name,
            input,
            json!([1, 2, null, 3]),
            json!([1, 2, null, 3, 4])
        ));
    }

    #[test]
    fn three_equal_parts() {
        let name = "three-equal-parts";
        let input = json!({"arr": [1, 0, 1, 0, 1]});
        assert!(ok(name, input.clone(), json!([0, 3]), json!([0, 3])));
        assert!(!ok(name, input.clone(), json!([0, 3]), json!([0, 2])));
        assert!(!ok(name, input.clone(), json!([0, 3]), json!([-1, -1])));
        let zeros = json!({"arr": [0, 0, 0, 0]});
        assert!(ok(name, zeros.clone(), json!([0, 2]), json!([1, 3])));
        assert!(!ok(name, zeros, json!([0, 2]), json!([1, 4])));
        let none = json!({"arr": [1, 1, 0, 1, 1]});
        assert!(ok(name, none.clone(), json!([-1, -1]), json!([-1, -1])));
        assert!(!ok(name, none, json!([-1, -1]), json!([0, 2])));
    }

    #[test]
    fn shortest_superstring() {
        let name = "find-the-shortest-superstring";
        let input = json!({"words": ["alex", "loves", "leetcode"]});
        assert!(ok(
            name,
            input.clone(),
            json!("alexlovesleetcode"),
            json!("lovesalexleetcode")
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!("alexlovesleetcode"),
            json!("alexlovesleetcodx")
        ));
        assert!(!ok(
            name,
            input,
            json!("alexlovesleetcode"),
            json!("xalexlovesleetcode")
        ));
    }

    #[test]
    fn longest_duplicate_substring() {
        let name = "longest-duplicate-substring";
        let input = json!({"s": "banana"});
        assert!(ok(name, input.clone(), json!("ana"), json!("ana")));
        assert!(!ok(name, input.clone(), json!("ana"), json!("an")));
        assert!(!ok(name, input.clone(), json!("ana"), json!("ban")));
        assert!(ok(name, json!({"s": "abab"}), json!("ab"), json!("ab")));
        assert!(ok(name, json!({"s": "abcd"}), json!(""), json!("")));
        assert!(!ok(name, json!({"s": "abcd"}), json!(""), json!("a")));
    }

    #[test]
    fn longest_palindromic_substring() {
        let name = "longest-palindromic-substring";
        let input = json!({"s": "babad"});
        assert!(ok(name, input.clone(), json!("bab"), json!("bab")));
        assert!(ok(name, input.clone(), json!("bab"), json!("aba")));
        assert!(!ok(name, input.clone(), json!("bab"), json!("b")));
        assert!(!ok(name, input.clone(), json!("bab"), json!("bad")));
        assert!(!ok(name, input.clone(), json!("bab"), json!("cdc")));
        assert!(!ok(name, input, json!("bab"), json!(3)));
    }

    #[test]
    fn shortest_common_supersequence() {
        let name = "shortest-common-supersequence";
        let input = json!({"str1": "abac", "str2": "cab"});
        assert!(ok(name, input.clone(), json!("cabac"), json!("cabac")));
        assert!(!ok(name, input.clone(), json!("cabac"), json!("abacab")));
        assert!(!ok(name, input, json!("cabac"), json!("cbaac")));
    }

    #[test]
    fn smallest_sufficient_team() {
        let name = "smallest-sufficient-team";
        let input = json!({
            "req_skills": ["java", "nodejs", "reactjs"],
            "people": [["java"], ["nodejs"], ["nodejs", "reactjs"], ["java", "reactjs"]]
        });
        assert!(ok(name, input.clone(), json!([0, 2]), json!([3, 1])));
        assert!(!ok(name, input.clone(), json!([0, 2]), json!([0, 1])));
        assert!(!ok(name, input.clone(), json!([0, 2]), json!([0, 1, 2])));
        assert!(!ok(name, input, json!([0, 2]), json!([0, 4])));
    }

    #[test]
    fn alphabet_board_path() {
        let name = "alphabet-board-path";
        let input = json!({"target": "zb"});
        assert!(ok(
            name,
            input.clone(),
            json!("DDDDD!UUUUUR!"),
            json!("DDDDD!UUUUUR!")
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!("DDDDD!UUUUUR!"),
            json!("DDDDRD!UUUUU!")
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!("DDDDD!UUUUUR!"),
            json!("RDDDDD!")
        ));
        assert!(!ok(
            name,
            input,
            json!("DDDDD!UUUUUR!"),
            json!("DDDDD!UUUUURRL!")
        ));
        let leet = json!({"target": "bg"});
        assert!(ok(name, leet.clone(), json!("R!D!"), json!("R!D!")));
        assert!(!ok(name, leet, json!("R!D!"), json!("R!R!")));
    }

    #[test]
    fn remove_zero_sum_runs() {
        let name = "remove-zero-sum-consecutive-nodes-from-linked-list";
        let input = json!({"head": [1, 2, -3, 3, 1]});
        assert!(ok(name, input.clone(), json!([3, 1]), json!([3, 1])));
        assert!(ok(name, input.clone(), json!([3, 1]), json!([1, 2, 1])));
        assert!(!ok(
            name,
            input.clone(),
            json!([3, 1]),
            json!([1, 2, -3, 3, 1])
        ));
        assert!(!ok(name, input.clone(), json!([3, 1]), json!([1, 3, 1])));
        assert!(!ok(name, input, json!([3, 1]), json!([4])));
        assert!(ok(name, json!({"head": [1, -1]}), json!([]), json!([])));
    }

    #[test]
    fn sort_items_by_groups() {
        let name = "sort-items-by-groups-respecting-dependencies";
        let input = json!({
            "n": 8, "m": 2, "group": [-1, -1, 1, 0, 0, 1, 0, -1],
            "beforeItems": [[], [6], [5], [6], [3, 6], [], [], []]
        });
        let expected = json!([6, 3, 4, 1, 5, 2, 0, 7]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([7, 0, 5, 2, 6, 3, 4, 1])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([6, 3, 1, 4, 5, 2, 0, 7])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([6, 4, 3, 1, 5, 2, 0, 7])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected,
            json!([6, 3, 4, 1, 5, 2, 0])
        ));
        assert!(ok(name, input, json!([]), json!([])));
    }

    #[test]
    fn two_row_matrix() {
        let name = "reconstruct-a-2-row-binary-matrix";
        let input = json!({"upper": 2, "lower": 1, "colsum": [1, 1, 1]});
        assert!(ok(
            name,
            input.clone(),
            json!([[1, 1, 0], [0, 0, 1]]),
            json!([[1, 0, 1], [0, 1, 0]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([[1, 1, 0], [0, 0, 1]]),
            json!([[1, 1, 1], [0, 0, 0]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([[1, 1, 0], [0, 0, 1]]),
            json!([[2, 0, 0], [0, 0, 1]])
        ));
        assert!(!ok(name, input, json!([[1, 1, 0], [0, 0, 1]]), json!([])));
        let none = json!({"upper": 2, "lower": 3, "colsum": [2, 2, 1, 1]});
        assert!(ok(name, none, json!([]), json!([])));
    }

    #[test]
    fn avoid_flood() {
        let name = "avoid-flood-in-the-city";
        let input = json!({"rains": [1, 2, 0, 0, 2, 1]});
        let expected = json!([-1, -1, 2, 1, -1, -1]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([-1, -1, 1, 2, -1, -1])
        ));
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([-1, -1, 2, 1, -1, -1])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([-1, -1, 2, 2, -1, -1])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([-1, -1, 2, 0, -1, -1])
        ));
        assert!(!ok(name, input, expected, json!([-1, -1, 2, 1, -1])));
        let flood = json!({"rains": [1, 2, 0, 1, 2]});
        assert!(ok(name, flood.clone(), json!([]), json!([])));
        assert!(!ok(name, flood, json!([]), json!([-1, -1, 1, -1, -1])));
    }

    #[test]
    fn most_similar_path() {
        let name = "the-most-similar-path-in-a-graph";
        let input = json!({
            "n": 4, "roads": [[1, 0], [2, 0], [3, 0], [2, 1], [3, 2]],
            "names": ["ATL", "PEK", "LAX", "DXB"], "targetPath": ["ATL", "DXB", "HND", "LAX"]
        });
        let expected = json!([0, 3, 0, 2]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([0, 2, 0, 2])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([0, 3, 1, 2])
        ));
        assert!(!ok(name, input.clone(), expected, json!([0, 3, 0])));
        let tie = json!({
            "n": 3, "roads": [[0, 1], [0, 2]],
            "names": ["ATL", "PEK", "LAX"], "targetPath": ["ATL", "HND"]
        });
        assert!(ok(name, tie, json!([0, 1]), json!([0, 2])));
    }

    #[test]
    fn highest_peak() {
        let name = "map-of-highest-peak";
        let input = json!({"isWater": [[0, 0, 1], [1, 0, 0], [0, 0, 0]]});
        let expected = json!([[1, 1, 0], [0, 1, 1], [1, 2, 2]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1, 0], [0, 1, 1], [1, 2, 1]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1, 0], [0, 1, 1], [1, 1, 1]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1, 0], [0, 1, 1], [1, 2, 3]])
        ));
        assert!(!ok(
            name,
            input,
            expected,
            json!([[1, 1, 1], [0, 1, 1], [1, 2, 2]])
        ));
    }

    #[test]
    fn array_from_subset_sums() {
        let name = "find-array-given-subset-sums";
        let input = json!({"n": 3, "sums": [-3, -2, -1, 0, 0, 1, 2, 3]});
        assert!(ok(
            name,
            input.clone(),
            json!([1, 2, -3]),
            json!([-1, -2, 3])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([1, 2, -3]),
            json!([1, 2, 3])
        ));
        assert!(!ok(name, input, json!([1, 2, -3]), json!([1, 2])));
    }

    #[test]
    fn valid_arrangement() {
        let name = "valid-arrangement-of-pairs";
        let input = json!({"pairs": [[5, 1], [4, 5], [11, 9], [9, 4]]});
        let expected = json!([[11, 9], [9, 4], [4, 5], [5, 1]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[9, 4], [11, 9], [4, 5], [5, 1]])
        ));
        assert!(!ok(name, input, expected, json!([[11, 9], [9, 4], [4, 5]])));
        let cycle = json!({"pairs": [[1, 2], [2, 1]]});
        assert!(ok(
            name,
            cycle,
            json!([[1, 2], [2, 1]]),
            json!([[2, 1], [1, 2]])
        ));
    }

    #[test]
    fn recover_original_array() {
        let name = "recover-the-original-array";
        let input = json!({"nums": [2, 10, 6, 4, 8, 12]});
        assert!(ok(
            name,
            input.clone(),
            json!([3, 7, 11]),
            json!([11, 3, 7])
        ));
        assert!(ok(name, input.clone(), json!([3, 7, 11]), json!([5, 7, 9])));
        assert!(!ok(name, input.clone(), json!([3, 7, 11]), json!([3, 7])));
        assert!(!ok(name, input, json!([3, 7, 11]), json!([2, 6, 10])));
    }

    #[test]
    fn archery_competition() {
        let name = "maximum-points-in-an-archery-competition";
        let input = json!({"numArrows": 5, "aliceArrows": [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2]});
        let expected = json!([1, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0]);
        let bob = |arrows: Value| ok(name, input.clone(), expected.clone(), arrows);
        assert!(bob(json!([0, 0, 0, 0, 0, 0, 0, 2, 1, 1, 1, 0])));
        assert!(!bob(json!([0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2])));
        assert!(!bob(json!([0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0])));
        assert!(!bob(json!([1, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1])));
    }

    #[test]
    fn minimize_parenthesized() {
        let name = "minimize-result-by-adding-parentheses-to-expression";
        let input = json!({"expression": "12+34"});
        assert!(ok(name, input.clone(), json!("1(2+3)4"), json!("1(2+3)4")));
        assert!(!ok(name, input.clone(), json!("1(2+3)4"), json!("(12+34)")));
        assert!(!ok(name, input.clone(), json!("1(2+3)4"), json!("1(2+)34")));
        assert!(!ok(name, input, json!("1(2+3)4"), json!("1(2+3)5")));
        let tie = json!({"expression": "1+1"});
        assert!(ok(name, tie, json!("(1+1)"), json!("(1+1)")));
    }

    #[test]
    fn minimize_grid_maximum() {
        let name = "minimize-maximum-value-in-a-grid";
        let input = json!({"grid": [[3, 1], [2, 5]]});
        let expected = json!([[2, 1], [1, 2]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[2, 1], [1, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1], [1, 2]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[2, 1], [2, 1]])
        ));
        let wide = json!({"grid": [[1, 2, 3]]});
        assert!(!ok(name, wide, json!([[1, 2, 3]]), json!([[0, 1, 2]])));
    }

    #[test]
    fn matrix_with_conditions() {
        let name = "build-a-matrix-with-conditions";
        let input =
            json!({"k": 3, "rowConditions": [[1, 2], [3, 2]], "colConditions": [[2, 1], [3, 2]]});
        let expected = json!([[3, 0, 0], [0, 0, 1], [0, 2, 0]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[0, 0, 1], [3, 0, 0], [0, 2, 0]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[0, 0, 1], [0, 2, 0], [3, 0, 0]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[3, 0, 0], [0, 0, 1], [0, 1, 0]])
        ));
        assert!(!ok(name, input, expected, json!([])));
        let none = json!({"k": 2, "rowConditions": [[1, 2], [2, 1]], "colConditions": []});
        assert!(ok(name, none, json!([]), json!([])));
    }

    #[test]
    fn color_the_triangle() {
        let name = "color-the-triangle-red";
        let input = json!({"n": 3});
        let expected = json!([[1, 1], [2, 1], [2, 3], [3, 1], [3, 5]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1], [2, 1], [2, 3], [3, 1], [3, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[1, 1], [2, 1], [2, 3], [3, 1]])
        ));
        assert!(!ok(
            name,
            input,
            expected,
            json!([[1, 1], [2, 1], [2, 3], [3, 1], [3, 6]])
        ));
        assert!(ok(name, json!({"n": 1}), json!([[1, 1]]), json!([[1, 1]])));
    }

    #[test]
    fn modify_edge_weights() {
        let name = "modify-graph-edge-weights";
        let input = json!({
            "n": 4, "edges": [[0, 1, -1], [1, 2, -1], [3, 1, -1], [3, 2, 3]],
            "source": 0, "destination": 2, "target": 6
        });
        let expected = json!([[0, 1, 5], [1, 2, 1], [3, 1, 1], [3, 2, 3]]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[0, 1, 3], [1, 2, 3], [3, 1, 9], [3, 2, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[0, 1, 1], [1, 2, 1], [3, 1, 1], [3, 2, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([[0, 1, 5], [1, 2, 1], [3, 1, 1], [3, 2, 2]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected,
            json!([[0, 1, 5], [1, 2, 1], [3, 1, 0], [3, 2, 3]])
        ));
        assert!(ok(name, input, json!([]), json!([])));
    }

    #[test]
    fn modify_edge_weights_accepts_the_edges_in_any_order_and_direction() {
        let name = "modify-graph-edge-weights";
        let input = json!({
            "n": 4, "edges": [[0, 1, -1], [1, 2, -1], [3, 1, -1], [3, 2, 3]],
            "source": 0, "destination": 2, "target": 6
        });
        let expected = json!([[0, 1, 5], [1, 2, 1], [3, 1, 1], [3, 2, 3]]);
        let shuffled = json!([[2, 3, 3], [1, 0, 5], [1, 3, 1], [2, 1, 1]]);
        assert!(ok(name, input.clone(), expected.clone(), shuffled));
        // An edge given twice and another one left out, a made-up edge, a changed fixed weight.
        for wrong in [
            json!([[0, 1, 5], [0, 1, 5], [3, 1, 1], [3, 2, 3]]),
            json!([[0, 1, 5], [1, 2, 1], [3, 1, 1], [0, 3, 3]]),
            json!([[0, 1, 5], [1, 2, 1], [3, 1, 1]]),
        ] {
            assert!(!ok(name, input.clone(), expected.clone(), wrong));
        }
    }

    #[test]
    fn cells_by_distance() {
        let name = "matrix-cells-in-distance-order";
        let input = json!({"rows": 2, "cols": 3, "rCenter": 1, "cCenter": 2});
        let near_first = json!([[1, 2], [0, 2], [1, 1], [0, 1], [1, 0], [0, 0]]);
        let tie_swapped = json!([[1, 2], [1, 1], [0, 2], [1, 0], [0, 1], [0, 0]]);
        assert!(ok(
            name,
            input.clone(),
            near_first.clone(),
            near_first.clone()
        ));
        assert!(ok(name, input.clone(), near_first, tie_swapped.clone()));
        let row_major = json!([[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2]]);
        let twice = json!([[1, 2], [1, 2], [0, 2], [1, 1], [0, 1], [1, 0]]);
        for wrong in [
            row_major,
            twice,
            json!([[1, 2], [0, 2]]),
            json!([[1]]),
            json!([[]]),
        ] {
            assert!(!ok(name, input.clone(), tie_swapped.clone(), wrong));
        }
    }

    #[test]
    fn last_marked_nodes() {
        let name = "find-the-last-marked-nodes-in-tree";
        // A star around 0 with a tail 2 - 3: node 3 is the last one from 0, 1 and 2.
        let input = json!({"edges": [[0, 1], [0, 2], [2, 3]]});
        let expected = json!([3, 3, 1, 1]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, 3, 1, 1])
        ));
        assert!(!ok(name, input.clone(), expected.clone(), json!([3, 3, 1])));
        let star = json!({"edges": [[0, 1], [0, 2]]});
        assert!(ok(name, star.clone(), json!([1, 2, 1]), json!([2, 2, 1])));
        assert!(!ok(name, star, json!([1, 2, 1]), json!([0, 2, 1])));
    }

    #[test]
    fn phone_directory() {
        let name = "design-phone-directory";
        let input = json!({
            "operations": ["PhoneDirectory", "get", "get", "check", "get", "check", "release", "check"],
            "arguments": [[3], [], [], [2], [], [2], [2], [2]]
        });
        let expected = json!([null, 0, 1, true, 2, false, null, true]);
        assert!(ok(name, input.clone(), expected.clone(), expected.clone()));
        let other_numbers = json!([null, 2, 1, false, 0, false, null, true]);
        assert!(ok(name, input.clone(), expected.clone(), other_numbers));
        for wrong in [
            json!([null, 0, 0, true, 2, false, null, true]),
            json!([null, 0, 1, true, 5, false, null, true]),
            json!([null, 0, 1, false, 2, false, null, true]),
            json!([null, 0, 1, true, -1, false, null, true]),
            json!([null, 0, 1, true, 2, false, null]),
        ] {
            assert!(!ok(name, input.clone(), expected.clone(), wrong));
        }
        let full =
            json!({"operations": ["PhoneDirectory", "get", "get"], "arguments": [[1], [], []]});
        assert!(ok(
            name,
            full.clone(),
            json!([null, 0, -1]),
            json!([null, 0, -1])
        ));
        assert!(!ok(name, full, json!([null, 0, -1]), json!([null, 0, 0])));
    }

    #[test]
    fn find_peak() {
        let name = "find-peak-element";
        let input = json!({"nums": [1, 2, 1, 3, 5, 6, 4]});
        assert!(ok(name, input.clone(), json!(5), json!(1)));
        assert!(ok(name, input.clone(), json!(1), json!(5)));
        for wrong in [json!(0), json!(2), json!(7), json!(-1)] {
            assert!(!ok(name, input.clone(), json!(5), wrong));
        }
        assert!(ok(name, json!({"nums": [1]}), json!(0), json!(0)));
    }

    #[test]
    fn similar_rgb() {
        let name = "similar-rgb-color";
        let input = json!({"color": "#09f166"});
        assert!(ok(name, input.clone(), json!("#11ee66"), json!("#11ee66")));
        for wrong in [
            json!("#09f166"),
            json!("#000000"),
            json!("#11ee67"),
            json!(7),
        ] {
            assert!(!ok(name, input.clone(), json!("#11ee66"), wrong));
        }
    }

    #[test]
    fn good_subset() {
        let name = "find-a-good-subset-of-the-matrix";
        let input = json!({"grid": [[0, 1, 1, 0], [0, 0, 0, 1], [1, 1, 1, 1]]});
        assert!(ok(name, input.clone(), json!([0, 1]), json!([0, 1])));
        assert!(!ok(name, input.clone(), json!([0, 1]), json!([1, 0])));
        assert!(!ok(name, input.clone(), json!([0, 1]), json!([0, 2])));
        assert!(!ok(name, input, json!([0, 1]), json!([])));
        let none = json!({"grid": [[1, 1, 1]]});
        assert!(ok(name, none.clone(), json!([]), json!([])));
        assert!(!ok(name, none, json!([]), json!([0])));
    }

    #[test]
    fn unequal_groups() {
        let name = "longest-unequal-adjacent-groups-subsequence-i";
        let input = json!({"words": ["a", "b", "c", "d"], "groups": [1, 0, 1, 1]});
        assert!(ok(
            name,
            input.clone(),
            json!(["a", "b", "c"]),
            json!(["a", "b", "d"])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!(["a", "b", "c"]),
            json!(["a", "c", "d"])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!(["a", "b", "c"]),
            json!(["b", "a", "c"])
        ));
        assert!(!ok(name, input, json!(["a", "b", "c"]), json!(["a", "b"])));
        let repeated = json!({"words": ["a", "a", "b"], "groups": [0, 1, 0]});
        assert!(ok(name, repeated, json!(["a", "b"]), json!(["a", "b"])));

        let name = "longest-unequal-adjacent-groups-subsequence-ii";
        let input = json!({"words": ["bab", "dab", "cab"], "groups": [1, 2, 2]});
        assert!(ok(
            name,
            input.clone(),
            json!(["bab", "cab"]),
            json!(["bab", "dab"])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!(["bab", "cab"]),
            json!(["dab", "cab"])
        ));
        assert!(!ok(name, input, json!(["bab", "cab"]), json!(["bab"])));
        let far = json!({"words": ["ab", "cd"], "groups": [0, 1]});
        assert!(!ok(name, far, json!(["ab"]), json!(["ab", "cd"])));
    }

    #[test]
    fn grid_layout() {
        let name = "construct-2d-grid-matching-graph-layout";
        let input = json!({"n": 4, "edges": [[0, 1], [0, 2], [1, 3], [2, 3]]});
        assert!(ok(
            name,
            input.clone(),
            json!([[3, 1], [2, 0]]),
            json!([[0, 1], [2, 3]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([[3, 1], [2, 0]]),
            json!([[0, 3], [2, 1]])
        ));
        assert!(!ok(
            name,
            input.clone(),
            json!([[3, 1], [2, 0]]),
            json!([[0, 1, 3, 2]])
        ));
        assert!(!ok(
            name,
            input,
            json!([[3, 1], [2, 0]]),
            json!([[0, 1], [2]])
        ));
        let path = json!({"n": 3, "edges": [[0, 1], [1, 2]]});
        assert!(ok(
            name,
            path.clone(),
            json!([[0, 1, 2]]),
            json!([[2], [1], [0]])
        ));
    }

    #[test]
    fn balance_bst() {
        let name = "balance-a-binary-search-tree";
        let input = json!({"root": [1, null, 2, null, 3, null, 4]});
        let expected = json!([2, 1, 3, null, null, null, 4]);
        assert!(ok(
            name,
            input.clone(),
            expected.clone(),
            json!([3, 1, 4, null, 2])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([1, null, 2, null, 3, null, 4])
        ));
        assert!(!ok(
            name,
            input.clone(),
            expected.clone(),
            json!([3, 2, 5, 1])
        ));
        assert!(!ok(name, input, expected, json!([2, 1, 3])));
    }

    /// Problems whose expected outputs only are checked: premium ones whose doocs page has no
    /// Python solution, and design ones, whose expected outputs come from the doocs solutions.
    const WITHOUT_DOOCS: &[&str] = &[
        "minimum-unique-word-abbreviation",
        "ip-to-cidr",
        "design-phone-directory",
    ];

    /// Every doocs solution of a problem with a built-in checker passes it on every kept test,
    /// and so does the expected output.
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
            assert!(
                !solutions.is_empty() || WITHOUT_DOOCS.contains(&name),
                "{name}: no doocs solution"
            );
            covered.insert(name);
            if let Some(test) = tests
                .iter()
                .find(|t| check(name, &t["input"], &t["output"], &t["output"]) != Some(true))
            {
                failures.push(format!(
                    "{name}: expected output rejected on {}",
                    test["input"]
                ));
            }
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

    #[test]
    fn sorted_array_and_list_to_bst() {
        let nums = json!({"nums": [-10, -3, 0, 5, 9]});
        let expected = json!([0, -3, 9, -10, null, 5]);
        for actual in [expected.clone(), json!([0, -10, 5, null, -3, null, 9])] {
            assert!(ok(
                "convert-sorted-array-to-binary-search-tree",
                nums.clone(),
                expected.clone(),
                actual
            ));
        }
        // Not balanced, then not the same values.
        assert!(!ok(
            "convert-sorted-array-to-binary-search-tree",
            nums.clone(),
            expected.clone(),
            json!([-10, null, -3, null, 0, null, 5, null, 9])
        ));
        assert!(!ok(
            "convert-sorted-array-to-binary-search-tree",
            nums,
            expected.clone(),
            json!([0, -3, 9, -10, null, 6])
        ));
        let head = json!({"head": [1, 3]});
        assert!(ok(
            "convert-sorted-list-to-binary-search-tree",
            head.clone(),
            json!([3, 1]),
            json!([1, null, 3])
        ));
        assert!(!ok(
            "convert-sorted-list-to-binary-search-tree",
            head,
            json!([3, 1]),
            json!([1, 3])
        ));
    }

    #[test]
    fn closest_leaf() {
        let input = json!({"root": [1, 3, 2], "k": 1});
        assert!(ok(
            "closest-leaf-in-a-binary-tree",
            input.clone(),
            json!(2),
            json!(3)
        ));
        assert!(!ok(
            "closest-leaf-in-a-binary-tree",
            input.clone(),
            json!(2),
            json!(1)
        ));
        assert!(!ok(
            "closest-leaf-in-a-binary-tree",
            input,
            json!(2),
            json!(7)
        ));
        let deep = json!({"root": [1, 2, 3, 4, null, null, null, 5, null, 6], "k": 2});
        assert!(ok(
            "closest-leaf-in-a-binary-tree",
            deep.clone(),
            json!(3),
            json!(3)
        ));
        assert!(!ok(
            "closest-leaf-in-a-binary-tree",
            deep,
            json!(3),
            json!(6)
        ));
    }

    #[test]
    fn stamping_the_sequence() {
        let input = json!({"stamp": "abc", "target": "ababc"});
        for actual in [json!([0, 2]), json!([1, 0, 2])] {
            assert!(ok(
                "stamping-the-sequence",
                input.clone(),
                json!([0, 2]),
                actual
            ));
        }
        for actual in [
            json!([2, 0]),
            json!([0, 3]),
            json!([]),
            Value::from(vec![0; 51]),
        ] {
            assert!(!ok(
                "stamping-the-sequence",
                input.clone(),
                json!([0, 2]),
                actual
            ));
        }
        let impossible = json!({"stamp": "abc", "target": "abd"});
        assert!(ok(
            "stamping-the-sequence",
            impossible.clone(),
            json!([]),
            json!([])
        ));
        assert!(!ok(
            "stamping-the-sequence",
            impossible,
            json!([]),
            json!([0])
        ));
    }

    #[test]
    fn reformat_the_string() {
        let input = json!({"s": "a0b1c2"});
        for actual in ["0a1b2c", "a0b1c2", "c2a0b1"] {
            assert!(ok(
                "reformat-the-string",
                input.clone(),
                json!("0a1b2c"),
                json!(actual)
            ));
        }
        for actual in ["ab012c", "a0b1c3", ""] {
            assert!(!ok(
                "reformat-the-string",
                input.clone(),
                json!("0a1b2c"),
                json!(actual)
            ));
        }
        assert!(ok(
            "reformat-the-string",
            json!({"s": "leetcode"}),
            json!(""),
            json!("")
        ));
    }

    #[test]
    fn matrix_from_sums() {
        let input = json!({"rowSum": [5, 7, 10], "colSum": [8, 6, 8]});
        let expected = json!([[0, 5, 0], [6, 1, 0], [2, 0, 8]]);
        let other = json!([[5, 0, 0], [3, 4, 0], [0, 2, 8]]);
        assert!(ok(
            "find-valid-matrix-given-row-and-column-sums",
            input.clone(),
            expected.clone(),
            other
        ));
        for actual in [
            json!([[6, -1, 0], [2, 5, 0], [0, 2, 8]]),
            json!([[5, 0, 0], [3, 4, 0]]),
            json!([[5, 0, 0], [3, 4, 0], [0, 2, 9]]),
        ] {
            assert!(!ok(
                "find-valid-matrix-given-row-and-column-sums",
                input.clone(),
                expected.clone(),
                actual
            ));
        }
    }

    #[test]
    fn even_split() {
        let input = json!({"finalSum": 28});
        assert!(ok(
            "maximum-split-of-positive-even-integers",
            input.clone(),
            json!([6, 8, 2, 12]),
            json!([2, 4, 6, 16])
        ));
        for actual in [
            json!([2, 26]),
            json!([2, 4, 4, 18]),
            json!([2, 4, 6, 14]),
            json!([-2, 4, 6, 20]),
        ] {
            assert!(!ok(
                "maximum-split-of-positive-even-integers",
                input.clone(),
                json!([6, 8, 2, 12]),
                actual
            ));
        }
        assert!(ok(
            "maximum-split-of-positive-even-integers",
            json!({"finalSum": 7}),
            json!([]),
            json!([])
        ));
    }

    #[test]
    fn varying_threshold_subarray() {
        let name = "subarray-with-elements-greater-than-varying-threshold";
        let any = json!({"nums": [6, 5, 6, 5, 8], "threshold": 7});
        for k in 1..=5 {
            assert!(ok(name, any.clone(), json!(1), json!(k)));
        }
        let input = json!({"nums": [1, 3, 4, 3, 1], "threshold": 6});
        assert!(ok(name, input.clone(), json!(3), json!(3)));
        for k in [-1, 0, 1, 2, 4, 5, 6] {
            assert!(!ok(name, input.clone(), json!(3), json!(k)));
        }
        let none = json!({"nums": [1, 1], "threshold": 5});
        assert!(ok(name, none.clone(), json!(-1), json!(-1)));
        assert!(!ok(name, none, json!(-1), json!(2)));
        assert!(!ok(name, input, json!(3), json!("3")));
    }

    #[test]
    fn linked_list_frequency() {
        let input = json!({"head": [1, 1, 2, 1, 2, 3]});
        assert!(ok(
            "linked-list-frequency",
            input.clone(),
            json!([3, 2, 1]),
            json!([1, 2, 3])
        ));
        assert!(!ok(
            "linked-list-frequency",
            input.clone(),
            json!([3, 2, 1]),
            json!([3, 2])
        ));
        assert!(!ok(
            "linked-list-frequency",
            input,
            json!([3, 2, 1]),
            json!([3, 1, 1])
        ));
    }
}
