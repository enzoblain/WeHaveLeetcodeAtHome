"""Tests of the constraint validators, on hand-written statements."""

import json
import socket
from pathlib import Path

import pytest

from whlah_pipeline import predicates
from whlah_pipeline.build import Report, build
from whlah_pipeline.constraints import apply, build_validator, kind
from whlah_pipeline.signature import parse_signature


def signature(params: str, returns: str = "int"):
    starter = f"class Solution:\n    def f(self, {params}) -> {returns}:\n        "
    return parse_signature(starter, "Solution().f")


def statement(*lines: str) -> str:
    return "Some text.\n\nConstraints:\n\n" + "\n".join(lines) + "\n\nFollow-up: faster?\n"


def official(**inputs) -> dict:
    return {"input": inputs, "output": 0, "official": True}


def rejects(parsed, **inputs) -> bool:
    return parsed.validator.rejection(inputs) is not None


def test_chains_restore_lost_exponents_and_split_commas():
    sig = signature("nums: List[int], k: int")
    parsed = build_validator(
        statement("1 <= nums.length <= 104", "-109 <= nums[i] <= 109", "1 <= k, nums.length <= 5"),
        sig,
        [official(nums=[1, 2], k=1)],
    )
    assert parsed.unreadable is None and parsed.unread_lines == 0
    assert not rejects(parsed, nums=[10**9, -(10**9)], k=5)
    assert rejects(parsed, nums=[10**9 + 1], k=1)
    assert rejects(parsed, nums=[], k=1)
    assert rejects(parsed, nums=[1], k=6)
    assert rejects(parsed, nums=[1] * 6, k=1)


def test_powers_of_two_and_defined_names():
    sig = signature("grid: List[List[int]]")
    parsed = build_validator(
        statement(
            "m == grid.length",
            "n == grid[i].length",
            "1 <= m, n <= 3",
            "-231 <= grid[i][j] <= 231 - 1",
        ),
        sig,
        [official(grid=[[1, 2], [3, 4]])],
    )
    assert not rejects(parsed, grid=[[2**31 - 1, -(2**31)]])
    assert rejects(parsed, grid=[[2**31]])
    assert rejects(parsed, grid=[[1, 2, 3, 4]])
    assert rejects(parsed, grid=[[1], [1], [1], [1]])


def test_element_definitions_share_their_index():
    sig = signature("n: int, edges: List[List[int]]")
    parsed = build_validator(
        statement("2 <= n <= 10", "edges[i] = [ai, bi]", "0 <= ai, bi < n", "ai != bi"),
        sig,
        [official(n=3, edges=[[0, 1], [1, 2]])],
    )
    assert not rejects(parsed, n=2, edges=[[1, 0]])
    assert rejects(parsed, n=2, edges=[[0, 2]])
    assert rejects(parsed, n=3, edges=[[1, 1]])


def test_node_counts_and_values():
    sig = signature("root: Optional[TreeNode]")
    parsed = build_validator(
        statement("The number of nodes in the tree is in the range [1, 3].", "-5 <= Node.val <= 5"),
        sig,
        [official(root=[1, None, 2])],
    )
    assert not rejects(parsed, root=[5, None, -5])
    assert rejects(parsed, root=[1, 2, 3, 4])
    assert rejects(parsed, root=[6])
    assert rejects(parsed, root=[])


def test_node_count_names_a_variable():
    sig = signature("head: Optional[ListNode]")
    parsed = build_validator(
        statement("The number of nodes in the list is n.", "1 <= n <= 4", "0 <= Node.val < n"),
        sig,
        [official(head=[0, 1, 2])],
    )
    assert not rejects(parsed, head=[3, 0, 1, 2])
    assert rejects(parsed, head=[0, 1, 2, 3, 4])
    assert rejects(parsed, head=[0, 2])


@pytest.mark.parametrize(
    ("line", "good", "bad"),
    [
        ("s consists of lowercase English letters.", "abc", "aBc"),
        ("s consists only of digits and uppercase English letters.", "A1", "a1"),
        ("s contains only 'L', 'R', and '_'.", "L_R", "l"),
        ("s[i] is either '0' or '1'.", "0110", "012"),
    ],
)
def test_characters_of_strings(line, good, bad):
    parsed = build_validator(statement(line), signature("s: str"), [official(s=good)])
    assert not rejects(parsed, s=good)
    assert rejects(parsed, s=bad)


def test_sentences_about_order_uniqueness_parity_and_sums():
    sig = signature("nums: List[int], groups: List[List[int]], n: int")
    parsed = build_validator(
        statement(
            "nums is sorted in non-decreasing order.",
            "All the values of nums are unique.",
            "All the values of groups[i] are unique.",
            "n is even.",
            "1 <= sum(groups[i].length) <= 3",
            "groups[i][j] is either 0 or 1.",
        ),
        sig,
        [official(nums=[1, 2], groups=[[0], [0, 1]], n=2)],
    )
    assert not rejects(parsed, nums=[1, 5], groups=[[1]], n=4)
    assert rejects(parsed, nums=[2, 1], groups=[[1]], n=4)
    assert rejects(parsed, nums=[1, 1], groups=[[1]], n=4)
    assert rejects(parsed, nums=[1], groups=[[1]], n=3)
    assert rejects(parsed, nums=[1], groups=[[1, 1], [1, 1]], n=2)
    assert rejects(parsed, nums=[1], groups=[[2]], n=2)
    assert rejects(parsed, nums=[1], groups=[[1, 1]], n=2)


def test_clauses_breaking_an_official_example_are_discarded():
    sig = signature("nums: List[int]")
    examples = [official(nums=[300])]
    # The statement means 2^8, but its superscript is lost: the example shows the bound is wrong.
    parsed = build_validator(
        statement("1 <= nums[i] <= 28", "1 <= nums.length <= 3"), sig, examples
    )
    assert parsed.discarded == ["1 <= nums[i] <= 28"]
    assert [c.text for c in parsed.validator.clauses] == ["1 <= nums.length <= 3"]
    assert all(parsed.validator.rejection(e["input"]) is None for e in examples)


@pytest.mark.parametrize(
    ("text", "examples", "reason"),
    [
        ("No constraints here.", [official(x=1)], "no Constraints section"),
        (statement("1 <= x <= 5"), [], "no official example to check the constraints against"),
        (statement("x is a nice number."), [official(x=1)], "no constraint line could be read"),
    ],
)
def test_problems_without_a_validator_say_why(text, examples, reason):
    parsed = build_validator(text, signature("x: int"), examples)
    assert parsed.validator is None
    assert parsed.unreadable == reason


def test_apply_keeps_official_examples_and_drops_broken_tests():
    sig = signature("x: int")
    examples = [official(x=1)]
    parsed = build_validator(statement("1 <= x <= 5"), sig, examples)
    tests = [*examples, {"input": {"x": 9}, "output": 0}, {"input": {"x": 2}, "output": 0}]
    kept, rejected = apply(parsed.validator, tests)
    assert [t["input"]["x"] for t in kept] == [1, 2]
    assert rejected == ["1 <= x <= 5"]


def test_malformed_inputs_are_not_rejected_by_an_unevaluable_clause():
    sig = signature("pairs: List[List[int]]")
    parsed = build_validator(statement("0 <= pairs[i][1] <= 5"), sig, [official(pairs=[[0, 1]])])
    assert not rejects(parsed, pairs=[[0]])


def test_validators_need_no_network(monkeypatch):
    def refuse(*args, **kwargs):
        raise AssertionError("network call")

    monkeypatch.setattr(socket, "socket", refuse)
    monkeypatch.setattr(socket, "create_connection", refuse)
    parsed = build_validator(statement("1 <= x <= 5"), signature("x: int"), [official(x=1)])
    assert parsed.validator is not None


def test_build_drops_tests_breaking_the_constraints(tmp_path: Path):
    source = tmp_path / "source"
    source.mkdir()
    record = {
        "task_id": "small",
        "question_id": 7,
        "difficulty": "Easy",
        "tags": ["Math"],
        "starter_code": "class Solution:\n    def f(self, x: int) -> int:\n        ",
        "entry_point": "Solution().f",
        "test": "def check(candidate):\n"
        "    assert candidate(x = 2) == 2\n"
        "    assert candidate(x = 99) == 99\n",
        "problem_description": "Return x.\n\nExample 1:\n\nInput: x = 1\nOutput: 1\n\n"
        + statement("1 <= x <= 10"),
    }
    (source / "LeetCodeDataset-train.jsonl").write_text(json.dumps(record) + "\n")
    (source / "LeetCodeDataset-test.jsonl").write_text("")
    out = tmp_path / "out"
    report = build(source, out)
    tests = json.loads((out / "problems/0007-small/tests.json").read_text())["tests"]
    assert [t["input"]["x"] for t in tests] == [1, 2]
    written = json.loads((out / "report.json").read_text())
    assert written["withValidator"] == 1
    assert written["constraintsRejected"] == [
        {"id": 7, "slug": "small", "count": 1, "of": 3, "first": "1 <= x <= 10"}
    ]
    assert report.constraints_unread == []


def test_unique_elements_are_compared_whole():
    sig = signature("points: List[List[int]]")
    parsed = build_validator(
        statement("All the points[i] are unique."), sig, [official(points=[[1, 1], [1, 2]])]
    )
    assert not rejects(parsed, points=[[2, 2], [3, 3]])
    assert rejects(parsed, points=[[2, 2], [2, 2]])


def test_a_singular_unique_element_has_no_repeated_values():
    sig = signature("graph: List[List[int]]")
    parsed = build_validator(
        statement("graph[i] is unique."), sig, [official(graph=[[1, 2], [0, 2], [0, 1]])]
    )
    # Two nodes with the same neighbours are allowed: each list only has no repeated value.
    assert not rejects(parsed, graph=[[2, 3, 4], [3, 4], [0, 3, 4], [0, 1, 2], [0, 1, 2]])
    assert rejects(parsed, graph=[[1, 1], [0]])


def test_names_defined_in_the_statement_and_solved_lengths():
    sig = signature("nums: List[int], edges: List[List[int]]")
    text = statement(
        "nums.length == n + 1",
        "1 <= n <= 3",
        "0 <= ai, bi < nums.length",
        "ai != bi",
        "There are no repeated edges.",
    ).replace("Some text.", "Each edges[i] = [ai, bi] joins two nodes.")
    parsed = build_validator(text, sig, [official(nums=[1, 2], edges=[[0, 1]])])
    assert parsed.unread_lines == 0
    assert not rejects(parsed, nums=[1, 2, 3, 4], edges=[[0, 1], [1, 2]])
    assert rejects(parsed, nums=[1] * 5, edges=[])
    assert rejects(parsed, nums=[1, 2], edges=[[1, 1]])
    assert rejects(parsed, nums=[1, 2], edges=[[0, 1], [1, 0]])


def test_trees_search_trees_and_node_values():
    sig = signature("n: int, edges: List[List[int]]")
    parsed = build_validator(
        statement("The input is generated such that edges represents a valid tree."),
        sig,
        [official(n=3, edges=[[0, 1], [1, 2]])],
    )
    assert not rejects(parsed, n=2, edges=[[1, 0]])
    assert rejects(parsed, n=3, edges=[[0, 1], [1, 0]])
    bst = build_validator(
        statement(
            "root is guaranteed to be a valid binary search tree.",
            "Each node has a unique value.",
            "The depth of the tree is in the range [1, 2].",
        ),
        signature("root: Optional[TreeNode]"),
        [official(root=[2, 1, 3])],
    )
    assert bst.unread_lines == 0
    assert not rejects(bst, root=[2, 1])
    assert rejects(bst, root=[2, 3, 1])
    assert rejects(bst, root=[3, 1, None, None, 2])


def test_text_lines_leading_zeros_spaces_alphabets_and_counts():
    sig = signature("num: str, words: List[str], p: str")
    parsed = build_validator(
        statement(
            "num does not contain any leading zeros.",
            "words[i] does not have leading or trailing spaces.",
            "num consists of digits from '1' to '9'.",
            "p contains only lowercase English letters and exactly one '*'.",
            "words[i] consists of English letters (lower-case and upper-case), ',' and '.'.",
        ),
        sig,
        [official(num="12", words=["a,b."], p="a*")],
    )
    assert parsed.unread_lines == 0
    assert not rejects(parsed, num="9", words=["Ab"], p="*")
    assert rejects(parsed, num="019", words=["a"], p="*")
    assert rejects(parsed, num="1", words=[" a"], p="*")
    assert rejects(parsed, num="0", words=["a"], p="*")
    assert rejects(parsed, num="1", words=["a"], p="a**")
    assert rejects(parsed, num="1", words=["a!"], p="*")


def test_guarded_chains_relations_in_words_and_the_answer():
    sig = signature("parent: List[int], nums: List[int]")
    parsed = build_validator(
        statement(
            "0 <= parent[i] < parent.length for all i >= 1",
            "nums[i] < nums[i + 1]",
            "The sum of nums does not exceed 10.",
            "The answer is guaranteed to fit in a 32-bit integer.",
        ),
        sig,
        [official(parent=[-1, 0], nums=[1, 2])],
    )
    assert parsed.unread_lines == 0
    assert not rejects(parsed, parent=[-1, 0, 1], nums=[1, 9])
    assert rejects(parsed, parent=[-1, 5], nums=[1])
    assert rejects(parsed, parent=[-1], nums=[2, 2])
    assert rejects(parsed, parent=[-1], nums=[5, 6])
    validator = parsed.validator
    assert validator.rejection({"parent": [-1], "nums": [1]}, 2**31) is not None
    assert validator.rejection({"parent": [-1], "nums": [1]}, 2**31 - 1) is None


def test_unread_lines_are_kept_with_their_kind():
    parsed = build_validator(
        statement("1 <= n <= 5", "s is a valid expression.", "The rest of s is a riddle."),
        signature("n: int, s: str"),
        [official(n=1, s="1")],
    )
    assert parsed.unread == ["s is a valid expression.", "The rest of s is a riddle."]
    assert [kind(line) for line in parsed.unread] == ["guarantee", "other"]


def test_numbers_counts_sets_and_formats():
    sig = signature("nums: List[int], s: str, m: int, t: List[str], k: int")
    parsed = build_validator(
        statement(
            "nums.length is a power of 2.",
            "m is an even integer.",
            "nums is a permutation of [1, 2, ..., nums.length].",
            "Each element in nums appears once or twice.",
            "There is at least one word in s.",
            "s is a palindrome.",
            't[i] is in the format "HH:MM".',
            "k divides nums.length.",
            "nums.length will be between 1 and 50,000.",
            "s[i] is one of 'a', 'b', or ' '.",
        ),
        sig,
        [official(nums=[2, 1], s="a a", m=2, t=["00:00"], k=2)],
    )
    assert parsed.unread_lines == 0
    good = {"nums": [1, 2, 4, 3], "s": "aba", "m": 4, "t": ["23:59"], "k": 4}
    assert not rejects(parsed, **good)
    for bad in (
        {"nums": [1, 2, 3]},
        {"m": 3},
        {"nums": [1, 2, 2, 4]},
        {"s": "  "},
        {"s": "ab"},
        {"t": ["24:00"]},
        {"k": 3},
        {"s": "aca"},
    ):
        assert rejects(parsed, **(good | bad)), bad


def test_sizes_named_without_definition_are_the_array_length():
    sig = signature("nums: List[int]")
    parsed = build_validator(statement("1 <= n <= 3"), sig, [official(nums=[1])])
    assert parsed.unread_lines == 0
    assert rejects(parsed, nums=[1, 2, 3, 4])
    several = build_validator(
        statement("1 <= n <= 3"), signature("a: List[int], b: List[int]"), [official(a=[1], b=[1])]
    )
    assert several.unread == ["1 <= n <= 3"]
    doubled = build_validator(
        statement("row.length == 2n", "1 <= n <= 3"),
        signature("row: List[int]"),
        [official(row=[1])],
    )
    assert doubled.unread_lines == 2


def test_graph_sentences_connected_and_trees():
    sig = signature("n: int, edges: List[List[int]]")
    parsed = build_validator(
        statement(
            "The graph is connected.",
            "There are no self edges.",
            "All the pairs (ui, vi) are distinct.",
        ),
        sig,
        [official(n=3, edges=[[0, 1], [1, 2]])],
    )
    assert parsed.unread_lines == 0
    assert not rejects(parsed, n=2, edges=[[0, 1]])
    assert rejects(parsed, n=4, edges=[[0, 1], [2, 3]])
    assert rejects(parsed, n=2, edges=[[0, 1], [1, 1]])
    assert rejects(parsed, n=2, edges=[[0, 1], [0, 1]])


def test_guarantees_are_their_own_kind_and_leave_the_rate():
    assert kind("s is a valid expression.") == "guarantee"
    assert kind("The answer is guaranteed to fit in a 32-bit integer.") == "guarantee"
    assert kind("The input is generated such that nums[i] < k.") == "guarantee"
    assert kind("There are exactly two islands in grid.") == "count"
    report = Report(constraint_lines=100, constraint_lines_unread=10)
    report.constraint_lines_by_kind = {"guarantee": [{}] * 6, "count": [{}] * 4}
    assert report.unread_rate(with_guarantees=True) == 0.1
    assert report.unread_rate(with_guarantees=False) == round(4 / 94, 4)


def test_an_equality_across_two_lists_is_checked_in_linear_time():
    sig = signature("rectangles: List[List[int]], points: List[List[int]]")
    parsed = build_validator(
        statement("rectangles[i].length == points[j].length == 2"),
        sig,
        [official(rectangles=[[1, 2]], points=[[2, 1]])],
    )
    many = [[1, 2]] * 50_000
    # A loop over every pair (i, j) took minutes on these.
    assert not rejects(parsed, rectangles=many, points=many)
    assert rejects(parsed, rectangles=many, points=many + [[1, 2, 3]])
    # As in the loop over pairs, nothing is compared when one of the lists is empty.
    assert not rejects(parsed, rectangles=[[1, 2, 3]], points=[])


def test_terms_sharing_an_index_are_read_in_step():
    sig = signature("a: List[List[int]], b: List[List[int]], c: List[List[int]]")
    good = [[1, 2]]
    parsed = build_validator(
        statement("a[i].length == b[i].length == c[j].length == 2"),
        sig,
        [official(a=good, b=good, c=good)],
    )
    # `i` runs over `a`: what `b` holds past its end is not looked at.
    assert not rejects(parsed, a=good, b=good + [[1]], c=good)
    assert rejects(parsed, a=good, b=[[1]], c=good)
    assert rejects(parsed, a=good, b=good, c=[[1]])


def test_a_count_bounding_every_node_is_computed_once():
    sig = signature("root: Optional[TreeNode]")
    parsed = build_validator(
        statement("The number of nodes in the tree is n.", "2 <= n <= 10^5", "1 <= Node.val <= n"),
        sig,
        [official(root=[1, 2])],
    )
    assert "count(root)" in " ".join(c.text for c in parsed.validator.clauses)
    nodes = list(range(1, 100_001))
    assert not rejects(parsed, root=nodes)
    assert rejects(parsed, root=nodes[:-1] + [100_001])


def test_predicates_stay_linear_on_long_chains():
    chain = [-1, *range(100_000)]
    assert predicates.parent_tree(chain)
    assert not predicates.parent_tree([-1, 2, 1])
    assert not predicates.parent_tree([-1, 0, 5])
    dense = [[b for b in range(2_000) if b != a] for a in range(2_000)]
    assert predicates.symmetric(dense)
    assert not predicates.symmetric([[1], []])
