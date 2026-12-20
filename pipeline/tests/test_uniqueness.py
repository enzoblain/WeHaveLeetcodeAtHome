"""Tests of the uniqueness check: tests breaking a 'single answer' promise are dropped."""

import itertools
import json
import random
from collections import Counter
from pathlib import Path

import pytest

from whlah_pipeline.build import build
from whlah_pipeline.differential import run_solution
from whlah_pipeline.signature import parse_signature
from whlah_pipeline.uniqueness import CHECKS, check, promises_unique

TWO_SUM = (
    "class Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        "
)
PROMISE = "You may assume that each input would have exactly one solution.\n"
NESTED_LOOPS = (
    "class Solution:\n"
    "    def twoSum(self, nums, target):\n"
    "        for i in range(len(nums)):\n"
    "            for j in range(i + 1, len(nums)):\n"
    "                if nums[i] + nums[j] == target:\n"
    "                    return [i, j]\n"
)
HASH_MAP = (
    "class Solution:\n"
    "    def twoSum(self, nums, target):\n"
    "        seen = {}\n"
    "        for j, x in enumerate(nums):\n"
    "            if target - x in seen:\n"
    "                return [seen[target - x], j]\n"
    "            seen[x] = j\n"
)


def capped(n: int) -> int:
    return min(n, 2)


def brute_pairs(nums, target):
    return capped(
        sum(nums[i] + nums[j] == target for i, j in itertools.combinations(range(len(nums)), 2))
    )


def brute_closest(nums, target):
    sums = {sum(c) for c in itertools.combinations(nums, 3)}
    best = min(abs(s - target) for s in sums)
    return capped(sum(abs(s - target) == best for s in sums))


def brute_windows(s, t):
    need = Counter(t)
    windows = [
        s[a:b]
        for a in range(len(s))
        for b in range(a + 1, len(s) + 1)
        if not need - Counter(s[a:b])
    ]
    if not windows:
        return 1
    shortest = min(map(len, windows))
    return capped(len({w for w in windows if len(w) == shortest}))


def brute_gas(gas, cost):
    n, starts = len(gas), 0
    for start in range(n):
        tank = 0
        for k in range(n):
            tank += gas[(start + k) % n] - cost[(start + k) % n]
            if tank < 0:
                break
        else:
            starts += 1
    return 1 if starts == 0 else capped(starts)


def test_statements_promising_one_answer_are_recognized():
    assert promises_unique("Only one valid answer exists.")
    assert promises_unique(PROMISE)
    assert promises_unique("The test cases are generated so that the answer is unique.")
    assert promises_unique("It is guaranteed that a unique solution exists.")
    assert not promises_unique("Return the answer in any order.")
    assert not promises_unique("Each element of the result must be unique.")


@pytest.mark.parametrize("seed", range(40))
def test_counters_agree_with_brute_force(seed):
    rng = random.Random(seed)
    nums = [rng.randint(-4, 4) for _ in range(rng.randint(3, 8))]
    target = rng.randint(-6, 6)
    assert CHECKS[1].count({"nums": nums, "target": target}) == brute_pairs(nums, target)
    assert CHECKS[16].count({"nums": nums, "target": target}) == brute_closest(nums, target)
    s = "".join(rng.choice("abc") for _ in range(rng.randint(1, 9)))
    t = "".join(rng.choice("abc") for _ in range(rng.randint(1, 3)))
    assert CHECKS[76].count({"s": s, "t": t}) == brute_windows(s, t)
    gas = [rng.randint(0, 3) for _ in range(rng.randint(1, 6))]
    cost = [rng.randint(0, 3) for _ in gas]
    assert CHECKS[134].count({"gas": gas, "cost": cost}) == brute_gas(gas, cost)


def test_ties_make_top_k_closest_points_and_most_frequent_ambiguous():
    assert CHECKS[347].count({"nums": [1, 1, 2, 2, 3], "k": 1}) == 2
    assert CHECKS[347].count({"nums": [1, 1, 2, 2, 3], "k": 2}) == 1
    assert CHECKS[973].count({"points": [[1, 0], [0, 1], [2, 2]], "k": 1}) == 2
    assert CHECKS[973].count({"points": [[1, 0], [0, 1], [2, 2]], "k": 2}) == 1
    assert CHECKS[2190].count({"nums": [1, 2, 1, 3], "key": 1}) == 2
    assert CHECKS[2190].count({"nums": [1, 2, 1, 2, 1, 3], "key": 1}) == 1


SUDOKU = [
    "53..7....",
    "6..195...",
    ".98....6.",
    "8...6...3",
    "4..8.3..1",
    "7...2...6",
    ".6....28.",
    "...419..5",
    "....8..79",
]


def test_sudoku_boards_count_their_completions():
    board = [list(row) for row in SUDOKU]
    assert CHECKS[37].count({"board": board}) == 1
    assert CHECKS[37].count({"board": [["."] * 9 for _ in range(9)]}) == 2
    clash = [row[:] for row in board]
    clash[0][2] = "5"
    assert CHECKS[37].count({"board": clash}) == 0


def test_tests_breaking_the_promise_are_dropped_but_official_examples_kept():
    tests = [
        {"input": {"nums": [2, 7, 11], "target": 9}, "output": [0, 1], "official": True},
        {"input": {"nums": [1, 2, 3, 4], "target": 5}, "output": [1, 2]},
        {"input": {"nums": [1, 2], "target": 9}, "output": []},
        {"input": {"nums": [3, 3, 3], "target": 6}, "output": [0, 1], "official": True},
        {"input": {"nums": [3, 4], "target": 7}, "output": [0, 1]},
    ]
    outcome = check(1, "two-sum", PROMISE, tests)
    assert outcome.tests == [tests[0], tests[3], tests[4]]
    assert (outcome.dropped, outcome.official_broken) == (2, 1)
    assert outcome.first == {"input": {"nums": [1, 2, 3, 4], "target": 5}, "validAnswers": 2}


def test_without_a_promise_several_answers_switch_to_a_checker():
    tests = [{"input": {"nums": [1, 2, 3, 4], "target": 5}, "output": [1, 2]}]
    outcome = check(1, "two-sum", "Find two numbers.", tests)
    assert outcome.tests == tests
    assert outcome.comparison == {"mode": "checker", "checker": "two-sum"}
    unique = [{"input": {"nums": [3, 4], "target": 7}, "output": [0, 1]}]
    assert check(1, "two-sum", "Find two numbers.", unique).comparison is None


def test_unchecked_promises_say_why():
    assert (
        check(1047, "s", "It can be proven that the answer is unique.", []).unchecked_reason is None
    )
    assert check(9999, "s", "The answer is unique.", []).unchecked_reason == (
        "no answer counter is written for this problem"
    )
    assert check(9999, "s", "No promise.", []).unchecked_reason is None


def test_build_drops_ambiguous_two_sum_tests_and_a_nested_loop_passes(tmp_path: Path):
    source = tmp_path / "source"
    source.mkdir()
    record = {
        "task_id": "two-sum",
        "question_id": 1,
        "difficulty": "Easy",
        "tags": ["Array"],
        "starter_code": TWO_SUM,
        "entry_point": "Solution().twoSum",
        "test": "def check(candidate):\n"
        "    assert candidate(nums = [1, 2, 3, 4],target = 5) == [1, 2]\n"
        "    assert candidate(nums = [3, 3],target = 6) == [0, 1]\n"
        "    assert candidate(nums = [1, 5, 2, 4],target = 6) == [2, 3]\n"
        "    assert candidate(nums = [5, 1, 9],target = 10) == [1, 2]\n",
        "problem_description": "Find two.\n\n" + PROMISE + "\nConstraints:\n\n2 <= nums.length\n",
    }
    (source / "LeetCodeDataset-train.jsonl").write_text(json.dumps(record) + "\n")
    (source / "LeetCodeDataset-test.jsonl").write_text("")
    out = tmp_path / "out"
    build(source, out, solutions=lambda _: [HASH_MAP])
    report = json.loads((out / "report.json").read_text())
    assert report["uniqueness"]["total"] == 2
    assert report["uniqueness"]["dropped"] == [
        {
            "id": 1,
            "slug": "two-sum",
            "count": 2,
            "of": 4,
            "officialBroken": 0,
            "first": {"input": {"nums": [1, 2, 3, 4], "target": 5}, "validAnswers": 2},
        }
    ]
    tests = json.loads((out / "problems/0001-two-sum/tests.json").read_text())["tests"]
    assert [t["input"]["nums"] for t in tests] == [[3, 3], [5, 1, 9]]
    signature = parse_signature(TWO_SUM, "Solution().twoSum")
    results = run_solution(NESTED_LOOPS, signature, tests)["results"]
    assert [r["output"] for r in results] == [t["output"] for t in tests]


PROMISED = "It can be proven that the answer is unique."


@pytest.mark.parametrize(
    ("problem", "good", "bad"),
    [
        (640, {"equation": "x+5-3+x=6+x-2"}, {"equation": "2x=3"}),
        (640, {"equation": "x=x"}, {"equation": "x=1=2"}),
        (
            669,
            {"root": [3, 0, 4, None, 2, None, None, 1], "low": 1, "high": 3},
            {"root": [3, 4, 0], "low": 1, "high": 3},
        ),
        (1047, {"s": "abbaca"}, {"s": "aB"}),
        (1209, {"s": "deeedbbcccbdaa", "k": 3}, {"s": "abc", "k": 1}),
        (1520, {"s": "adefaddaccc"}, {"s": "A"}),
        (1544, {"s": "leEeetcode"}, {"s": "a1"}),
        (1557, {"n": 3, "edges": [[0, 1], [0, 2]]}, {"n": 3, "edges": [[0, 1], [1, 2], [2, 1]]}),
        (1632, {"matrix": [[1, 2], [3, 4]]}, {"matrix": [[1, 2], [3]]}),
        (1720, {"encoded": [1, 2, 3], "first": 1}, {"encoded": [1, "2"], "first": 1}),
        (1734, {"encoded": [6, 5, 4, 6]}, {"encoded": [3, 1, 1]}),
        (1734, {"encoded": [3, 1]}, {"encoded": [3]}),
        (1957, {"s": "leeetcode"}, {"s": "LEET"}),
        (2433, {"pref": [5, 2, 0, 3, 1]}, {"pref": [5, None]}),
    ],
)
def test_determined_promises_drop_malformed_tests(problem, good, bad):
    tests = [{"input": good, "output": None}, {"input": bad, "output": None}]
    outcome = check(problem, "slug", PROMISED, tests)
    assert outcome.checked
    assert outcome.tests == tests[:1]
    assert outcome.dropped == 1
