"""Tests of the conversion, on a small hand-written dataset."""

import json
import re
from pathlib import Path

import pytest

from whlah_pipeline import dataset
from whlah_pipeline.build import build, convert
from whlah_pipeline.cli import main
from whlah_pipeline.comparison import REVIEWED, detect, frees_the_answer_order, lenient, matches
from whlah_pipeline.differential import clean, run_solution
from whlah_pipeline.doocs import python_solutions
from whlah_pipeline.examples import merge_examples, parse_examples
from whlah_pipeline.inplace import fill_outputs
from whlah_pipeline.limits import DEFAULT, Limits, calibrate
from whlah_pipeline.signature import Signature, Unconvertible, parse_signature
from whlah_pipeline.unencodable import constant_output
from whlah_pipeline.values import normalize, parse_io_tests, parse_tests

INPLACE_UNTRUSTED = "in-place problem: no trusted solution gives the mutated parameter"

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
        "    assert candidate(nums = [1, 2],target = 3) == 'x'\n",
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
    (folder / ".revision").write_text(dataset.REVISION + "\n", encoding="utf-8")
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
    written = json.loads((out / "report.json").read_text())
    assert written["converted"] == 3
    # Both Two Sum tests of the fixture expect [0, 1], and nothing explains it.
    assert [(c["slug"], c["count"], c["output"]) for c in written["constantOutput"]] == [
        ("two-sum", 2, [0, 1])
    ]
    assert written["constantOutput"][0]["reason"].startswith("not explained")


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


def test_broken_official_examples_are_skipped():
    sig = parse_signature(
        "class Solution:\n    def getFood(self, grid: List[List[str]]) -> int:\n   ",
        "Solution().getFood",
    )
    blocks = [f'Example {n}:\n\nInput: grid = [["*"]]\nOutput: {n}\n\n' for n in range(1, 5)]
    statement = "Intro\n\n" + "".join(blocks)
    assert [e["output"] for e in parse_examples(statement, sig)] == [1, 2, 3, 4]
    assert [e["output"] for e in parse_examples(statement, sig, 1730)] == [1, 2, 3]
    assert parse_examples(statement, sig, 591) == []
    # Available Captures for Rook: example 2's board has a 7-square row.
    assert [e["output"] for e in parse_examples(statement, sig, 999)] == [1, 3, 4]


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


def test_lenient_mode_ignores_order_of_lists_but_not_of_nodes():
    assert matches([1, 0], [0, 1], lenient("list<int>"))
    assert not matches([1, 0], [0, 1], lenient("ListNode"))
    assert matches(0.1 + 0.2, 0.3, lenient("float"))


def test_matches_follows_each_mode():
    exact = {"mode": "exact"}
    assert matches([1, 2], [1, 2], exact)
    assert not matches([2, 1], [1, 2], exact)
    assert not matches(True, 1, exact)
    one = {"mode": "unordered", "levels": 1}
    assert matches([[1, 2], [3]], [[3], [1, 2]], one)
    assert not matches([[2, 1], [3]], [[3], [1, 2]], one)
    assert matches([[2, 1], [3]], [[3], [1, 2]], {"mode": "unordered", "levels": 2})
    close = {"mode": "float", "tolerance": 1e-5}
    assert matches(2.000001, 2.0, close)
    assert not matches(1e6 + 5, 1e6, close)
    assert not matches(2.1, 2.0, close)
    assert matches("anything", "other", {"mode": "checker", "checker": "x"})


def ok(*outputs):
    return [{"status": "ok", "output": o} for o in outputs]


def test_detect_picks_the_strictest_mode_explaining_the_solutions():
    tests = [{"input": {}, "output": [[1, 2], [3]]}, {"input": {}, "output": [[4]]}]
    returns = "list<list<int>>"
    assert detect("p", returns, "", tests, [ok([[1, 2], [3]], [[4]])]).comparison == {
        "mode": "exact"
    }
    shuffled = ok([[3], [1, 2]], [[4]])
    assert detect("p", returns, "", tests, [shuffled]).comparison == {
        "mode": "unordered",
        "levels": 1,
    }
    inner = ok([[3], [2, 1]], [[4]])
    assert detect("p", returns, "", tests, [inner]).comparison["levels"] == 2
    # A bad expected output is left to the cleaning, it does not loosen the mode.
    assert detect("p", returns, "", tests, [ok([[1, 2], [3]], [[5]])]).comparison == {
        "mode": "exact"
    }
    # The statement allows any order even when the solutions happen to sort.
    any_order = "Return the groups in any order."
    assert detect("p", returns, any_order, tests, []).comparison["mode"] == "unordered"
    assert detect("p", "float", "", tests, []).comparison["mode"] == "float"


def test_detect_finds_problems_with_several_valid_answers():
    tests = [{"input": {}, "output": i, "official": i == 0} for i in range(4)]
    hint = "If there are multiple answers, return any of them."
    found = detect("pick", "int", hint, tests, [])
    assert found.comparison == {"mode": "checker", "checker": "pick"}
    assert found.checker_reason == "the statement accepts any answer"
    smallest = "If there are multiple answers, return the smallest. Rows in any order."
    assert detect("p", "int", smallest, tests, []).comparison == {"mode": "exact"}
    split = detect("pick", "int", "", tests, [ok(0, 1, 2, 3), ok(0, 5, 6, 3)])
    assert split.checker_reason == "trusted solutions give different outputs on 2 tests"
    none = detect("pick", "int", "", tests, [], untrusted_sane=2)
    assert none.checker_reason == "no solution reproduces the official examples"


def test_clean_keeps_tests_with_another_valid_answer_under_a_checker():
    tests = two_sum_tests()
    statement = "You may return any of them."
    result = clean(TWO_SUM_SIGNATURE, tests, [GOOD, GOOD], "two-sum", statement)
    assert result.comparison == {"mode": "checker", "checker": "two-sum"}
    assert (len(result.tests), result.removed, result.failing) == (4, [], [])


def test_clean_reports_solutions_failing_the_kept_tests():
    result = clean(TWO_SUM_SIGNATURE, two_sum_tests(), [GOOD, BROKEN])
    assert result.comparison == {"mode": "unordered", "levels": 1}
    assert result.failing == [
        {
            "solution": 2,
            "tests": 3,
            "input": {"nums": [2, 7], "target": 9},
            "kind": "wrong",
            "expected": [0, 1],
            "got": [9, 9],
            "timeouts": 0,
        }
    ]


def test_clean_reports_why_a_solution_crashes():
    result = clean(TWO_SUM_SIGNATURE, two_sum_tests(), [GOOD, CRASHING])
    (failure,) = result.failing
    assert (failure["solution"], failure["kind"]) == (2, "crash")
    assert failure["error"] == "IndexError: list index out of range"


def test_solutions_are_called_positionally_with_leetcode_names():
    # doocs names the parameters differently and uses names LeetCode's environment provides.
    code = (
        "class Solution:\n"
        "    def twoSum(self, a, b):\n"
        "        assert ascii_lowercase[0] == 'a' and randint(1, 1) == 1\n"
        "        assert deepcopy([1]) == [1] and datetime.date(2019, 8, 31).year == 2019\n"
        "        return [0, pow(3, 2, 2)]\n"
    )
    run = run_solution(code, TWO_SUM_SIGNATURE, two_sum_tests()[:1])
    assert run["results"][0]["output"] == [0, 1]


def test_implied_several_answers_get_a_checker():
    found = detect("longest-palindromic-substring", "string", "", [], [])
    assert found.comparison == {"mode": "checker", "checker": "longest-palindromic-substring"}
    assert found.checker_reason == "several substrings can share the longest length"
    # "Return the size of any such subarray": several sizes can be valid.
    slug = "subarray-with-elements-greater-than-varying-threshold"
    found = detect(slug, "int", "Return the size of any such subarray.", [], [])
    assert found.comparison == {"mode": "checker", "checker": slug}


def test_python_solutions_are_read_from_the_python_tabs():
    readme = (
        "<!-- tabs:start -->\n\n#### Python3\n\n```python\nA = 1\n```\n\n"
        "```python\nB = 2\n```\n\n#### Java\n\n```java\nC\n```\n\n<!-- tabs:end -->\n"
    )
    assert python_solutions(readme) == ["A = 1\n", "B = 2\n"]


def test_empty_python_blocks_are_no_solution():
    readme = "#### Python3\n\n```python\n\n```\n\n<!-- tabs:end -->\n"
    assert python_solutions(readme) == []


def test_build_removes_tests_with_doocs_solutions(source: Path, tmp_path: Path):
    solutions = {1: [GOOD, GOOD.replace("[0, 1]", "[0, 1] if target in (6, 9) else [9, 9]")]}
    out = tmp_path / "out"
    report = build(source, out, solutions=lambda i: solutions.get(i, []))
    assert report.differential_removed == []
    assert [p["slug"] for p in report.few_solutions] == [
        "reverse-list",
        "palindrome",
    ]
    problem = json.loads((out / "problems/0001-two-sum/problem.json").read_text())
    assert problem["comparison"] == {"mode": "exact"}
    written = json.loads((out / "report.json").read_text())
    assert written["comparisonModes"] == {"exact": 3}
    assert (written["needsChecker"], written["failingSolutions"]) == ([], [])


def test_build_lists_problems_needing_a_checker(source: Path, tmp_path: Path):
    records = [json.loads(line) for line in (source / "LeetCodeDataset-train.jsonl").open()]
    records[0]["problem_description"] += "\nIf there are several answers, return any of them.\n"
    (source / "LeetCodeDataset-train.jsonl").write_text(
        "\n".join(json.dumps(r) for r in records) + "\n", encoding="utf-8"
    )
    report = build(source, tmp_path / "out", solutions=lambda i: [GOOD] if i == 1 else [])
    assert report.needs_checker == [
        {"id": 1, "slug": "two-sum", "reason": "the statement accepts any answer"}
    ]
    problem = json.loads((tmp_path / "out/problems/0001-two-sum/problem.json").read_text())
    assert problem["comparison"] == {"mode": "checker", "checker": "two-sum"}


def test_solutions_get_the_names_leetcode_provides():
    code = (
        "class Solution:\n    def twoSum(self, nums, target):\n"
        "        s = SortedList(nums)\n        return [xor(0, 0), s.index(s[-1]) - len(s) + 2]\n"
    )
    result = run_solution(code, TWO_SUM_SIGNATURE, two_sum_tests()[:1])
    assert result["results"][0]["output"] == [0, 1]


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


@pytest.mark.parametrize(
    ("returns", "statement", "mode"),
    [
        # Tolerance wording is a float problem, not several answers (480, 637).
        ("float", "Answers within 10^-5 of the actual answer will be accepted.", "float"),
        ("list<float>", "Answers within 10-5 of the actual value will be accepted.", "float"),
        # 217, 1559: "return true if any ..." has a single answer.
        ("bool", "Return true if any value appears at least twice in the array.", "exact"),
        # 349, 350: another order shown in an example is an any-order problem.
        (
            "list<int>",
            "You may return the result in any order. Explanation: [4,9] is also accepted.",
            "unordered",
        ),
        # 2500, 3170: a choice inside the process, not in the answer.
        ("int", "If multiple such elements exist, delete any of them.", "exact"),
        ("string", "Return any permutation of s that satisfies this property.", "checker"),
        ("list<int>", "If there are multiple answers, return any of them.", "checker"),
        (
            "list<list<int>>",
            "If more than one solution exists, any of them will be accepted.",
            "checker",
        ),
        (
            "list<int>",
            "Any valid answer that sorts the array will be judged as correct.",
            "checker",
        ),
    ],
)
def test_statement_hints_choose_the_mode(returns, statement, mode):
    tests = [{"input": {}, "output": [1]}]
    assert detect("p", returns, statement, tests, []).comparison["mode"] == mode


def test_build_writes_a_sheet_with_header_statement_examples_and_constraints(
    source: Path, tmp_path: Path
):
    out = tmp_path / "out"
    build(source, out)
    sheet = (out / "problems/0001-two-sum/README.md").read_text()
    assert sheet.startswith("# 1. Two Sum\n")
    assert "**Difficulty:** Easy" in sheet
    assert "**Categories:**" in sheet
    for part in ("Find two.", "Example 1:", "Output: [0,1]", "Constraints:"):
        assert part in sheet
    for folder in (out / "problems").iterdir():
        assert (folder / "README.md").is_file()


def test_every_problem_has_limits_and_trusted_solutions_calibrate_them(
    source: Path, tmp_path: Path
):
    out = tmp_path / "out"
    build(source, out, solutions=lambda i: [GOOD] if i == 1 else [])
    for folder in (out / "problems").iterdir():
        limits = json.loads((folder / "problem.json").read_text())["limits"]
        assert limits["timeMs"] >= 1000
        assert limits["memoryMb"] >= 256


def test_calibrate_gives_headroom_over_the_best_reference_and_ignores_failing_runs():
    def run(ms, peak_kb, status="ok"):
        return {"results": [{"status": status, "ms": ms}], "peakKb": peak_kb}

    slow, fast = run(2000, 120_000), run(500, 100_000)
    assert calibrate([slow, fast], [0], 1000) == Limits(1500, 448)
    assert calibrate([run(1, 1, "timeout")], [0], 1000) == DEFAULT
    assert calibrate([], [0], 1000) == DEFAULT
    assert calibrate([run(60_000, 1)], [0], 1000).time_ms == 10_000
    assert calibrate([run(1, 10_000_000)], [0], 1000).memory_mb == 1024


def test_calibrate_takes_the_slowest_solution_of_the_same_idea():
    def run(ms):
        return {"results": [{"status": "ok", "ms": ms}], "peakKb": 1000}

    # 700 ms is within twice the fastest: the same idea, less tuned, which must pass.
    assert calibrate([run(400), run(700), run(500)], [0], 0).time_ms == 2100
    # 900 ms is more than twice 400 ms: another idea, which sets nothing.
    assert calibrate([run(400), run(900)], [0], 0).time_ms == 1200


def test_the_runner_measures_time_and_memory():
    code = "class Solution:\n    def twoSum(self, nums, target):\n        return [0, 1]\n"
    result = run_solution(code, TWO_SUM_SIGNATURE, two_sum_tests()[:1])
    assert result["results"][0]["ms"] >= 0
    assert result["peakKb"] >= 0


@pytest.mark.parametrize("qid", [141, 160, 278])
def test_unencodable_problems_are_rejected(qid):
    rec = record(
        qid,
        "x",
        "class Solution:\n    def f(self, n: int) -> bool:\n        ",
        "def check(candidate):\n    assert candidate(n = 1) == False\n",
    )
    with pytest.raises(Unconvertible, match=r"\w"):
        convert(rec)


@pytest.mark.parametrize("qid", [877, 2396])
def test_known_constant_answers_are_explained(qid):
    tests = [{"input": {"n": n}, "output": qid == 877} for n in range(4, 8)]
    entry = constant_output({"id": qid, "slug": "x"}, tests)
    assert entry is not None
    assert entry["count"] == 4 and entry["output"] == (qid == 877)
    assert not entry["reason"].startswith("not explained")


def test_varied_or_single_outputs_are_not_constant():
    problem = {"id": 1, "slug": "x"}
    assert constant_output(problem, [{"input": {}, "output": [1]}]) is None
    varied = [{"input": {}, "output": [1, 2]}, {"input": {}, "output": [2, 1]}]
    assert constant_output(problem, varied) is None


ROTATE = (
    "class Solution:\n    def rotate(self, nums):\n"
    "        nums.reverse()\n"
    "        return 'ignored: the mutated parameter is the answer'\n"
)


def test_in_place_signature_names_the_mutated_parameter():
    starter = (
        "class Solution:\n"
        "    def merge(self, nums1: List[int], m: int, nums2: List[int], n: int) -> None:\n        "
    )
    sig = parse_signature(starter, "Solution().merge")
    assert (sig.returns, sig.mutates) == ("list<int>", "nums1")
    assert sig.to_json()["returns"] == "void"
    assert sig.to_json()["mutates"] == "nums1"
    assert Signature.from_json(sig.to_json()) == sig


def test_uppercase_parameters_get_a_lowercase_name():
    starter = "class Solution:\n    def f(self, A: List[int], B: int) -> int:\n        "
    sig = parse_signature(starter, "Solution().f")
    assert sig.params == [("a", "list<int>"), ("b", "int")]
    tests, dropped = parse_tests(
        "def check(candidate):\n    assert candidate(A = [1],B = 2) == 3\n", sig
    )
    assert (tests, dropped) == ([{"input": {"a": [1], "b": 2}, "output": 3}], [])
    example = "Example 1:\n\nInput: A = [1,3], B = 2\nOutput: 5\n"
    assert parse_examples(example, sig)[0]["input"] == {"a": [1, 3], "b": 2}


@pytest.mark.parametrize(
    ("value", "type_", "expected"),
    [
        ([(1, 2), (3,)], "list<list<int>>", [[1, 2], [3]]),
        (("a", "b"), "list<string>", ["a", "b"]),
        (32.0, "int", 32),
        ("176472328", "int", 176472328),
        ("-5", "int", -5),
    ],
)
def test_dataset_spellings_of_values_are_normalized(value, type_, expected):
    assert normalize(value, type_) == expected


@pytest.mark.parametrize(("value", "type_"), [(32.5, "int"), ("12a", "int"), (2.0**60, "int")])
def test_values_that_are_not_integers_stay_rejected(value, type_):
    with pytest.raises(ValueError):
        normalize(value, type_)


def test_in_place_outputs_come_from_a_trusted_solution(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    report = build(source, out, solutions=lambda i: {1: [GOOD], 3: [ROTATE]}.get(i, []))
    assert "rotate" not in [u["slug"] for u in report.unconvertible]
    problem = json.loads((out / "problems/0003-rotate/problem.json").read_text())
    assert problem["signature"]["returns"] == "void"
    assert problem["signature"]["mutates"] == "nums"
    tests = json.loads((out / "problems/0003-rotate/tests.json").read_text())["tests"]
    assert tests == [{"input": {"nums": [1]}, "output": [1]}]


def test_in_place_tests_without_a_trusted_solution_are_dropped(source: Path, tmp_path: Path):
    broken = "class Solution:\n    def rotate(self, nums):\n        raise ValueError\n"
    report = build(source, tmp_path / "out", solutions=lambda i: [broken] if i == 3 else [])
    assert {"id": 3, "slug": "rotate", "reason": INPLACE_UNTRUSTED} in report.unconvertible


def test_fill_outputs_trusts_only_solutions_matching_the_examples():
    sig = Signature("rotate", [("nums", "list<int>")], "list<int>", "nums")
    tests = [
        {"input": {"nums": [1, 2]}, "output": [2, 1], "official": True},
        {"input": {"nums": [1, 2, 3]}},
    ]
    sort = "class Solution:\n    def rotate(self, nums):\n        nums.sort()\n"
    filled = fill_outputs(sig, tests, [sort, ROTATE], "rotate")
    assert filled.tests[1] == {"input": {"nums": [1, 2, 3]}, "output": [3, 2, 1]}
    assert filled.dropped == []
    assert fill_outputs(sig, tests, [sort], "rotate").dropped == [
        "no trusted solution gives the mutated parameter"
    ]


def _ten_tests():
    official = [{"input": {"nums": [2, 7], "target": 9}, "output": [0, 1], "official": True}]
    return official + [
        {"input": {"nums": [n, n], "target": 2 * n}, "output": [0, 1]} for n in range(9)
    ]


def _wrong_on(*values: int) -> str:
    return GOOD.replace("return [0, 1]", f"return [1, 1] if nums[0] in {values} else [0, 1]")


def test_a_second_source_counts_and_drops_the_tests_it_disagrees_on():
    result = clean(TWO_SUM_SIGNATURE, _ten_tests(), [GOOD], second=[GOOD, _wrong_on(3)])
    assert (result.found, result.usable, result.excluded) == (3, 3, [])
    assert len(result.tests) == 9
    assert result.removed == ["a second-source solution disagrees with the expected output"]
    assert result.failing == []


def test_a_second_source_alone_cleans_a_problem_without_doocs():
    result = clean(TWO_SUM_SIGNATURE, _ten_tests(), [], second=[GOOD, GOOD])
    assert (result.usable, len(result.tests)) == (2, 10)


def test_a_second_source_that_crashes_or_fails_the_examples_is_excluded():
    crashing = GOOD.replace("return [0, 1]", "return nums[5] if nums[0] == 4 else [0, 1]")
    result = clean(TWO_SUM_SIGNATURE, _ten_tests(), [GOOD], second=[crashing, BROKEN, "x("])
    assert (result.usable, len(result.tests), result.removed, result.failing) == (1, 10, [], [])
    assert [(e["solution"], e["reason"].split(":")[0]) for e in result.excluded] == [
        (1, "crashes"),
        (2, "fails the official examples"),
        (3, "does not load"),
    ]


def test_a_second_source_costing_over_a_fifth_of_the_tests_is_ignored():
    result = clean(TWO_SUM_SIGNATURE, _ten_tests(), [GOOD], second=[_wrong_on(3, 4, 5)])
    assert (result.usable, len(result.tests), result.removed) == (1, 10, [])
    assert result.excluded == [
        {"solution": 1, "reason": "would leave 7 of the 10 tests kept without it"}
    ]


def test_a_second_source_never_meets_a_checker_mode():
    forced = {"comparison": {"mode": "checker", "checker": "two-sum"}, "reason": "any answer"}
    result = clean(TWO_SUM_SIGNATURE, _ten_tests(), [GOOD], forced=forced, second=[GOOD])
    assert result.comparison["mode"] == "checker"
    assert result.usable == 1
    assert result.excluded[0]["reason"].startswith("the problem needs a checker")


def test_ordered_iterables_are_returned_as_lists():
    code = (
        "class Solution:\n    def twoSum(self, nums, target):\n"
        "        return {0: 0, 1: 1}.values()\n"
    )
    gen = (
        "class Solution:\n    def twoSum(self, nums, target):\n        return (i for i in (0, 1))\n"
    )
    tests = _ten_tests()[:1]
    for solution in (code, gen):
        assert run_solution(solution, TWO_SUM_SIGNATURE, tests)["results"][0]["output"] == [0, 1]
    unordered = "class Solution:\n    def twoSum(self, nums, target):\n        return {0, 1}\n"
    assert run_solution(unordered, TWO_SUM_SIGNATURE, tests)["results"][0]["status"] == "crash"


def test_build_reports_the_excluded_walkccc_solutions(source: Path, tmp_path: Path):
    report = build(
        source,
        tmp_path / "out",
        solutions=lambda i: [GOOD] if i == 1 else [],
        second=lambda i: [GOOD, CRASHING] if i == 1 else [],
    )
    excluded = report.to_json()["walkcccExcluded"]
    assert [(p["id"], p["count"]) for p in excluded] == [(1, 1)]
    assert excluded[0]["solutions"][0]["solution"] == 2
    assert report.failing_solutions == []


def test_titles_come_from_the_doocs_heading_else_from_the_slug(source: Path, tmp_path: Path):
    pages = [
        (1, "# [1. Two Sum](https://leetcode.com/problems/two-sum/)\n"),
        (167, "# [167. Two Sum II - Input Array Is Sorted](https://leetcode.com/problems/x/)\n"),
        (653, "# [653. Two Sum IV - Input is a BST](https://leetcode.com/problems/y/)\n"),
    ]
    from whlah_pipeline.build import doocs_titles

    assert doocs_titles(pages)[167] == "Two Sum II - Input Array Is Sorted"
    assert doocs_titles(pages)[653] == "Two Sum IV - Input is a BST"
    report = build(source, tmp_path / "out", solutions=lambda _: [], readmes=pages)
    titles = {
        p["id"]: p["title"]
        for p in json.loads((tmp_path / "out/index.json").read_text())["problems"]
    }
    assert titles[1] == "Two Sum"
    assert titles[4] == "Palindrome"
    written = json.loads((tmp_path / "out/report.json").read_text())["titles"]
    assert written["fromDoocs"] == 1
    assert written["fromSlug"] == report.converted - 1


def test_doocs_premium_lock_is_not_part_of_the_title():
    from whlah_pipeline.build import doocs_titles
    from whlah_pipeline.design import TITLE

    page = "# [156. Binary Tree Upside Down 🔒](https://leetcode.com/problems/binary-tree-upside-down/)\n"
    assert doocs_titles([(156, page)]) == {156: "Binary Tree Upside Down"}
    assert TITLE.search(page).group(2) == "Binary Tree Upside Down"


def test_an_ordered_level_above_an_unordered_one():
    # 2215 and 1489: a pair of lists, each in any order, but the pair keeps its order.
    pair = {"mode": "unordered", "levels": 1, "ordered": 1}
    assert matches([[3, 1], [6, 4]], [[1, 3], [4, 6]], pair)
    assert not matches([[4, 6], [1, 3]], [[1, 3], [4, 6]], pair)
    assert not matches([[1, 3], [4, 7]], [[1, 3], [4, 6]], pair)
    # 15 and 77: the members are sets too.
    sets = {"mode": "unordered", "levels": 2}
    assert matches([[1, 0, -1], [2, -1, -1]], [[-1, -1, 2], [-1, 0, 1]], sets)
    assert not matches([[1, 0, -1]], [[-1, -1, 2], [-1, 0, 1]], sets)


@pytest.mark.parametrize(
    ("statement", "frees"),
    [
        ("Return the answer in any order.", True),
        ("Note that the order of the output and the order of the triplets does not matter.", True),
        ("The order that the days are returned in does not matter.", True),
        ("Return the strongest values in any arbitrary order.", True),
        ("Return a list with any order you want.", True),
        ("You can order the deck in any order you want. Return an ordering of the deck.", False),
        ("Tasks can be completed in any order. Return the least time.", False),
        ("Concatenate the words in any order. Return the shortest string.", False),
        ("Replacing numbers in any arbitrary order will lead to the same result.", False),
        ("Return the answer.", False),
    ],
)
def test_the_wording_must_apply_to_the_answer(statement, frees):
    assert frees_the_answer_order(statement) is frees


def test_a_deck_ordered_in_any_order_stays_exact():
    statement = "You can order the deck in any order you want. Return an ordering of the deck."
    tests = [{"input": {}, "output": [1, 2]}]
    detection = detect("some-deck", "list<int>", statement, tests, [])
    assert detection.comparison == {"mode": "exact"}


def test_the_reviewed_modes_are_in_the_review_file():
    review = (Path(__file__).parents[2] / "docs" / "comparison-review.md").read_text()
    for slug, (comparison, _) in REVIEWED.items():
        assert f"`{slug}` | {comparison['mode']}" in review
        assert detect(slug, "list<list<int>>", "", [], []).comparison == comparison


def test_answer_bits_reads_the_promised_width_from_the_statement():
    from whlah_pipeline.bounds import answer_bits, drop_outside

    assert (
        answer_bits("The test cases are generated so that the answer can fit in a 32-bit integer.")
        == 32
    )
    assert (
        answer_bits("the product of any contiguous sequence will fit into a single 32-bit integer")
        == 32
    )
    assert answer_bits("Return the answer. It fits in 64-bit.") is None
    tests = [
        {"input": {}, "output": 2**31 - 1},
        {"input": {}, "output": [1, 2**31]},
        {"input": {}, "output": 2**40, "official": True},
    ]
    kept, dropped = drop_outside("the answer will fit in a 32-bit integer", tests)
    assert kept == [tests[0], tests[2]] and dropped == [tests[1]]
    assert drop_outside("no promise", tests) == (tests, [])


def test_running_product_since_the_last_zero_must_fit():
    from whlah_pipeline.bounds import drop_outside
    from whlah_pipeline.comparison import stated_tolerance, with_tolerance_kind

    statement = "the product of any contiguous sequence of numbers will fit into a 32-bit integer"
    big = {"operations": ["add"] * 4, "arguments": [[65536], [65536], [0], [3]]}
    ok = {"operations": ["add", "add", "add"], "arguments": [[65536], [0], [65536]]}
    tests = [{"input": big, "output": [None] * 4}, {"input": ok, "output": [None] * 3}]
    assert drop_outside(statement, tests)[1] == [tests[0]]
    assert stated_tolerance("Answers within 10^-5 are accepted")
    assert with_tolerance_kind({"mode": "float", "tolerance": 1e-5}, "x") == {
        "mode": "float",
        "tolerance": 1e-5,
        "relative": True,
    }


STRING_SIGNATURE = parse_signature(
    "class Solution:\n    def f(self, s: str) -> str:\n        ", "Solution().f"
)
BOOL_SIGNATURE = parse_signature(
    "class Solution:\n    def f(self, s: str) -> bool:\n        ", "Solution().f"
)


def test_input_output_reads_quoted_and_unquoted_strings():
    entries = [
        {"input": 's = "hello"', "output": '"holle"'},
        {"input": 's = "HELLO world"', "output": "HoLLO wErld"},
    ]
    tests, dropped = parse_io_tests(entries, STRING_SIGNATURE)
    assert dropped == []
    assert [t["output"] for t in tests] == ["holle", "HoLLO wErld"]


def test_input_output_reads_booleans_and_drops_errors():
    entries = [
        {"input": 's = "a"', "output": "true"},
        {"input": 's = "b"', "output": "True"},
        {"input": 's = "c"', "output": "Error: bad input"},
        {"input": "x = 1", "output": "True"},
    ]
    tests, dropped = parse_io_tests(entries, BOOL_SIGNATURE)
    assert [t["output"] for t in tests] == [True, True]
    assert len(dropped) == 2


def test_extra_tests_are_kept_only_when_a_trusted_solution_agrees(tmp_path: Path):
    solution = "class Solution:\n    def f(self, s):\n        return s[::-1]\n"
    rec = record(
        5,
        "reverse",
        "class Solution:\n    def f(self, s: str) -> str:\n        ",
        'def check(candidate):\n    assert candidate(s = "ab") == "ba"\n',
    )
    rec["input_output"] = [
        {"input": 's = "abc"', "output": "cba"},
        {"input": 's = "xy"', "output": "wrong"},
    ]
    folder = tmp_path / "source"
    folder.mkdir()
    (folder / "LeetCodeDataset-train.jsonl").write_text(json.dumps(rec) + "\n", encoding="utf-8")
    (folder / "LeetCodeDataset-test.jsonl").write_text("", encoding="utf-8")
    (folder / ".revision").write_text(dataset.REVISION + "\n", encoding="utf-8")
    out = tmp_path / "out"
    report = build(folder, out, solutions=lambda i: [solution])
    tests = json.loads((out / "problems/0005-reverse/tests.json").read_text())["tests"]
    assert [t["input"]["s"] for t in tests] == ["ab", "abc"]
    assert report.extra_tests == {"5": 1}
    assert report.few_tests[0]["tests"] == 2
    assert "input_output" in report.few_tests[0]["reason"]
    unchecked = tmp_path / "unchecked"
    build(folder, unchecked)
    tests = json.loads((unchecked / "problems/0005-reverse/tests.json").read_text())["tests"]
    assert [t["input"]["s"] for t in tests] == ["ab"]


def test_unverified_tests_need_every_solution_to_return_their_output_even_in_checker_mode():
    checker = {"comparison": {"mode": "checker"}, "reason": "any pair"}
    tests = two_sum_tests()
    key = json.dumps(tests[2]["input"])
    free = clean(TWO_SUM_SIGNATURE, tests, [GOOD], forced=checker)
    assert [t["output"] for t in free.tests] == [[0, 1], [1, 0], [5, 5], [0, 1]]
    strict = clean(TWO_SUM_SIGNATURE, tests, [GOOD], forced=checker, unverified={key})
    assert [t["output"] for t in strict.tests] == [[0, 1], [1, 0], [0, 1]]
    assert strict.removed == ["no trusted solution confirms the expected output"]


def test_unverified_test_on_which_every_solution_times_out_is_dropped():
    endless = (
        "class Solution:\n    def twoSum(self, nums, target):\n"
        "        while target == 6:\n            pass\n        return [0, 1]\n"
    )
    tests = two_sum_tests()
    key = json.dumps(tests[1]["input"])
    kept = clean(TWO_SUM_SIGNATURE, tests, [endless]).tests
    assert [t["input"]["target"] for t in kept] == [9, 6, 8]
    result = clean(TWO_SUM_SIGNATURE, tests, [endless], unverified={key})
    assert [t["input"]["target"] for t in result.tests] == [9, 8]
