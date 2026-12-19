"""Tests of the conversion, on a small hand-written dataset."""

import json
import re
from pathlib import Path

import pytest

from whlah_pipeline.build import build
from whlah_pipeline.cli import main
from whlah_pipeline.differential import agrees, clean
from whlah_pipeline.doocs import python_solutions
from whlah_pipeline.examples import merge_examples, parse_examples
from whlah_pipeline.signature import Unconvertible, parse_signature

TWO_SUM = (
    "class Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        "
)


def record(qid, slug, starter, test, entry="Solution().f", tags=("Array",)):
    return {
        "task_id": slug,
        "question_id": qid,
        "difficulty": "Easy",
        "tags": list(tags),
        "starter_code": starter,
        "entry_point": entry,
        "test": test,
    }


RECORDS = [
    record(
        1,
        "two-sum",
        TWO_SUM,
        "def check(candidate):\n"
        "    assert candidate(nums = [3, 3],target = 6) == [0, 1]\n"
        "    assert candidate(nums = [1, 2],target = 9) == None\n"
        "    assert candidate(nums = [1, 2],target = 3) == (0, 1)\n",
        "Solution().twoSum",
    )
    | {
        "problem_description": "Find two.\n\nExample 1:\n\nInput: nums = [2,7], target = 9\n"
        "Output: [0,1]\nExplanation: 2 + 7 == 9.\n\nExample 2:\n\n"
        "Input: nums = [3,3], target = 6\nOutput: [0,1]\n\nConstraints:\n\n2 <= n\n"
    },
    record(
        2,
        "reverse-list",
        "class Solution:\n"
        "    def reverseList(self, head: Optional[ListNode]) -> Optional[ListNode]:\n        ",
        "def check(candidate):\n"
        "    assert is_same_list(candidate(head = list_node([1, 2])), list_node([2, 1]))\n"
        "    assert is_same_list(candidate(head = list_node([])), None)\n",
        "Solution().reverseList",
    ),
    record(
        3,
        "rotate",
        "class Solution:\n    def rotate(self, nums: List[int]) -> None:\n        ",
        "def check(candidate):\n    assert candidate(nums = [1]) == None\n",
        "Solution().rotate",
    ),
    record(
        4,
        "palindrome",
        "class Solution:\n    def isPalindrome(self, s: str) -> bool:\n        ",
        'def check(candidate):\n    assert candidate(s = "abba") == True\n',
        "Solution().isPalindrome",
    ),
]


@pytest.fixture
def source(tmp_path: Path) -> Path:
    folder = tmp_path / "source"
    folder.mkdir()
    (folder / "LeetCodeDataset-train.jsonl").write_text(
        "\n".join(json.dumps(r) for r in RECORDS[:2]) + "\n", encoding="utf-8"
    )
    (folder / "LeetCodeDataset-test.jsonl").write_text(
        "\n".join(json.dumps(r) for r in RECORDS[2:]) + "\n", encoding="utf-8"
    )
    return folder


def test_signature_from_annotations():
    sig = parse_signature(TWO_SUM, "Solution().twoSum").to_json()
    assert sig["params"] == [
        {"name": "nums", "type": "list<int>"},
        {"name": "target", "type": "int"},
    ]
    assert sig["returns"] == "list<int>"


@pytest.mark.parametrize(
    "annotation", ["Dict[str, int]", "List[List[List[List[int]]]]", "Optional[int]"]
)
def test_unsupported_types_are_reported(annotation):
    starter = f"class Solution:\n    def f(self, x: {annotation}) -> int:\n        "
    with pytest.raises(Unconvertible):
        parse_signature(starter, "Solution().f")


def test_build_writes_valid_folders_and_reports(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    report = build(source, out)
    assert report.converted == 3
    assert [u["slug"] for u in report.unconvertible] == ["rotate"]
    folders = sorted(p.name for p in (out / "problems").iterdir())
    assert folders == ["0001-two-sum", "0002-reverse-list", "0004-palindrome"]
    tests = json.loads((out / "problems/0001-two-sum/tests.json").read_text())
    assert tests["tests"] == [
        {"input": {"nums": [2, 7], "target": 9}, "output": [0, 1], "official": True},
        {"input": {"nums": [3, 3], "target": 6}, "output": [0, 1], "official": True},
    ]
    assert report.with_examples == 1
    lists = json.loads((out / "problems/0002-reverse-list/tests.json").read_text())
    assert lists["tests"][1]["output"] == []
    assert [d["slug"] for d in report.dropped_tests] == ["two-sum"]
    assert report.dropped_tests[0]["count"] == 2
    index = json.loads((out / "index.json").read_text())
    assert [p["folder"] for p in index["problems"]] == folders
    assert json.loads((out / "report.json").read_text())["converted"] == 3


def test_limit_counts_converted_problems(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    report = build(source, out, limit=2)
    assert report.converted == 2
    assert len(list((out / "problems").iterdir())) == 2


def test_rebuild_replaces_previous_problems(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    build(source, out)
    build(source, out, limit=1)
    assert len(list((out / "problems").iterdir())) == 1


def test_cli_build_uses_given_folders(source: Path, tmp_path: Path, capsys):
    out = tmp_path / "out"
    assert main(["build", "--no-differential", "--source", str(source), "--out", str(out)]) == 0
    assert re.search(r"3 problems written", capsys.readouterr().out)


def test_examples_are_parsed_and_merged():
    sig = parse_signature(
        "class Solution:\n    def f(self, s: str, head: Optional[ListNode], k: int) -> bool:\n   ",
        "Solution().f",
    )
    statement = (
        'Intro\n\nExample 1:\n\nInput: s = "a, k = 1", head = [1,2], k = 3\nOutput: true\n\n'
        "Example 2:\n\nInput: s = x, head = [], k = 3\nOutput: true\n\n"
        'Example 3:\n\nInput: s = "b", head = [], k = 4\nOutput: false\nExplanation: no.\n'
    )
    examples = parse_examples(statement, sig)
    assert examples == [
        {"input": {"s": "a, k = 1", "head": [1, 2], "k": 3}, "output": True, "official": True},
        {"input": {"s": "b", "head": [], "k": 4}, "output": False, "official": True},
    ]
    existing = [{"input": examples[1]["input"], "output": False}, {"input": {}, "output": True}]
    assert merge_examples(existing, examples) == [*examples, existing[1]]


GOOD = "class Solution:\n    def twoSum(self, nums, target):\n        return [0, 1]\n"
CRASHING = "class Solution:\n    def twoSum(self, nums, target):\n        return nums[5]\n"
BROKEN = "class Solution:\n    def twoSum(self, nums, target):\n        return [9, 9]\n"
TWO_SUM_SIGNATURE = parse_signature(TWO_SUM, "Solution().twoSum")


def two_sum_tests():
    return [
        {"input": {"nums": [2, 7], "target": 9}, "output": [0, 1], "official": True},
        {"input": {"nums": [3, 3], "target": 6}, "output": [1, 0]},
        {"input": {"nums": [1, 2], "target": 3}, "output": [5, 5]},
        {"input": {"nums": [4, 4], "target": 8}, "output": [0, 1]},
    ]


def test_clean_removes_tests_where_trusted_solutions_disagree():
    result = clean(TWO_SUM_SIGNATURE, two_sum_tests(), [GOOD, GOOD, BROKEN])
    assert (result.found, result.usable) == (3, 2)
    assert [t["output"] for t in result.tests] == [[0, 1], [1, 0], [0, 1]]
    assert result.removed == ["disagrees with the expected output"]


def test_clean_removes_tests_where_a_trusted_solution_crashes():
    tests = two_sum_tests()
    tests[2]["output"] = [0, 1]
    flaky = GOOD.replace("return [0, 1]", "return nums[5] if nums == [1, 2] else [0, 1]")
    result = clean(TWO_SUM_SIGNATURE, tests, [GOOD, flaky])
    assert result.usable == 2
    assert [t["input"]["nums"] for t in result.tests] == [[2, 7], [3, 3], [4, 4]]
    assert result.removed == ["IndexError: list index out of range"]


def test_clean_never_removes_official_examples_and_ignores_untrusted_solutions():
    result = clean(TWO_SUM_SIGNATURE, two_sum_tests(), [GOOD, CRASHING])
    # CRASHING fails the official example, so only GOOD is trusted; it still cleans.
    assert (result.found, result.usable) == (2, 1)
    assert result.tests[0]["official"] is True


def test_clean_keeps_everything_without_a_trusted_solution():
    result = clean(TWO_SUM_SIGNATURE, two_sum_tests(), [BROKEN, "def broken(:"])
    assert (result.usable, len(result.tests), result.removed) == (0, 4, [])


def test_agrees_ignores_order_of_lists_but_not_of_nodes():
    assert agrees([1, 0], [0, 1], "list<int>")
    assert not agrees([1, 0], [0, 1], "ListNode")
    assert agrees(0.1 + 0.2, 0.3, "float")


def test_python_solutions_are_read_from_the_python_tabs():
    readme = (
        "<!-- tabs:start -->\n\n#### Python3\n\n```python\nA = 1\n```\n\n"
        "```python\nB = 2\n```\n\n#### Java\n\n```java\nC\n```\n\n<!-- tabs:end -->\n"
    )
    assert python_solutions(readme) == ["A = 1\n", "B = 2\n"]


def test_build_removes_tests_with_doocs_solutions(source: Path, tmp_path: Path):
    solutions = {1: [GOOD, GOOD.replace("[0, 1]", "[0, 1] if target in (6, 9) else [9, 9]")]}
    out = tmp_path / "out"
    report = build(source, out, solutions=lambda i: solutions.get(i, []))
    assert report.differential_removed == []
    assert [p["slug"] for p in report.few_solutions] == [
        "reverse-list",
        "palindrome",
    ]


def test_categories_keep_techniques_and_drop_weak_ones():
    from whlah_pipeline.categories import categorize

    assert categorize(["Array", "Hash Table", "Two Pointers"]) == ["two-pointers"]
    assert categorize(["Array", "Dynamic Programming", "Memoization"]) == ["dynamic-programming"]
    assert categorize(["Array", "Hash Table"]) == ["hashing"]
    assert categorize(["Tree", "Binary Tree"]) == ["tree"]


def test_every_problem_has_a_category(source: Path, tmp_path: Path):
    from whlah_pipeline.categories import categorize

    assert categorize(["String"]) == ["ad-hoc"]
    assert categorize([]) == ["ad-hoc"]
    out = tmp_path / "out"
    build(source, out)
    index = json.loads((out / "index.json").read_text())
    assert all(p["categories"] for p in index["problems"])
