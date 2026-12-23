"""Tests of the large inputs generated near the stated maximum size."""

import json

import pytest

from whlah_pipeline import large, uniqueness
from whlah_pipeline.constraints import build_validator
from whlah_pipeline.limits import DEFAULT_TIME_MS, Limits, widest
from whlah_pipeline.signature import parse_signature

MAX_SUBARRAY = "class Solution:\n    def f(self, nums: List[int], k: int) -> int:\n        "
FAST = "class Solution:\n    def f(self, nums, k):\n        return max(nums) + k\n"
ALSO_FAST = "class Solution:\n    def f(self, nums, k):\n        return sorted(nums)[-1] + k\n"
NEGATIVE = "class Solution:\n    def f(self, nums, k):\n        return -1\n"
WRONG = "class Solution:\n    def f(self, nums, k):\n        return nums[0] + k\n"


def statement(*lines: str) -> str:
    return "Some text.\n\nConstraints:\n\n" + "\n".join(lines) + "\n\nFollow-up: faster?\n"


def job(solutions: list[str], *lines: str, starter: str = MAX_SUBARRAY) -> large.Job:
    sig = parse_signature(starter, "Solution().f")
    examples = [{"input": {"nums": [1, 2], "k": 1}, "output": 3, "official": True}]
    if "self, s:" in starter:
        examples = [{"input": {"s": "ab"}, "output": 2, "official": True}]
    text = statement(*lines)
    validator = build_validator(text, sig, examples).validator
    assert validator is not None
    return large.Job(7, "seven", sig, validator, {"mode": "exact"}, solutions, text)


def test_inputs_are_near_the_maximum_and_follow_every_pattern():
    task = job(
        [FAST], "1 <= nums.length <= 10^5", "-10^4 <= nums[i] <= 10^4", "1 <= k <= nums.length"
    )
    size, inputs = large.candidates(task)
    assert size == 10**5
    # 20001 values cannot fill more than half of 10^5 items without a duplicate: no distinct one.
    assert len(inputs) == len(large.PATTERNS) - 1
    for test in inputs:
        assert len(test["nums"]) > size // 2
        assert all(-(10**4) <= x <= 10**4 for x in test["nums"])
        assert 1 <= test["k"] <= len(test["nums"])
    random_, ordered, equal, alternating = (t["nums"] for t in inputs)
    assert ordered == sorted(ordered) and len(set(equal)) == 1
    assert alternating[:2] == [-(10**4), 10**4]


def test_generation_is_reproducible():
    lines = ("1 <= nums.length <= 10^4", "0 <= nums[i] <= 10^9", "1 <= k <= 100")
    first = large.candidates(job([FAST], *lines))
    second = large.candidates(job([FAST], *lines))
    assert json.dumps(first) == json.dumps(second)


def test_validator_rejections_shrink_or_skip_a_pattern():
    # Distinct values cannot all be equal: that pattern is skipped, the others kept.
    task = job(
        [FAST],
        "1 <= nums.length <= 10^4",
        "0 <= nums[i] <= 10^9",
        "All the integers of nums are unique.",
        "1 <= k <= 5",
    )
    _, inputs = large.candidates(task)
    assert inputs and all(len(set(t["nums"])) == len(t["nums"]) for t in inputs)


def test_the_distinct_pattern_holds_no_duplicate():
    task = job([FAST], "1 <= nums.length <= 10^5", "-10^9 <= nums[i] <= 10^9", "0 <= k <= 10^5")
    size, inputs = large.candidates(task)
    distinct = inputs[large.PATTERNS.index("distinct")]["nums"]
    assert len(distinct) > size // 2 and len(set(distinct)) == len(distinct)
    assert all(len(set(t["nums"])) < len(t["nums"]) for t in inputs if t["nums"] != distinct)


def test_strictly_increasing_lists_fall_back_on_increasing_values():
    task = job(
        [FAST],
        "1 <= nums.length <= 10^4",
        "0 <= nums[i] <= 10^9",
        "nums is sorted in strictly increasing order.",
        "1 <= k <= 5",
    )
    _, inputs = large.candidates(task)
    assert len(inputs) == 1
    nums = inputs[0]["nums"]
    assert len(nums) > 5000 and all(a < b for a, b in zip(nums, nums[1:], strict=False))


def test_bounds_that_refer_to_each_other_are_broken_by_the_list():
    task = job([FAST], "1 <= k <= nums.length <= 10^5", "-10^4 <= nums[i] <= 10^4")
    size, inputs = large.candidates(task)
    assert size == 10**5 and inputs
    for test in inputs:
        assert len(test["nums"]) > size // 2 and 1 <= test["k"] <= len(test["nums"])


def test_lists_of_equal_length_keep_the_stated_maximum():
    starter = "class Solution:\n    def f(self, nums: List[int], k: List[int]) -> int:\n        "
    sig = parse_signature(starter, "Solution().f")
    examples = [{"input": {"nums": [0, 1], "k": [3, 4]}, "output": 0, "official": True}]
    text = statement(
        "1 <= nums.length == k.length <= 10^5", "nums[i] is either 0 or 1.", "0 <= k[i] <= 10^4"
    )
    validator = build_validator(text, sig, examples).validator
    task = large.Job(7, "seven", sig, validator, {"mode": "exact"}, [], text, examples)
    size, inputs = large.candidates(task)
    assert inputs
    for test in inputs:
        assert len(test["nums"]) == len(test["k"]) > size // 2
        assert set(test["nums"]) <= {0, 1}


def test_rows_with_no_stated_length_take_the_width_of_the_examples():
    starter = "class Solution:\n    def f(self, points: List[List[int]]) -> int:\n        "
    sig = parse_signature(starter, "Solution().f")
    examples = [{"input": {"points": [[1, 2], [3, 4]]}, "output": 0, "official": True}]
    text = statement("1 <= points.length <= 10^4", "-10^8 <= points[i][j] <= 10^8")
    validator = build_validator(text, sig, examples).validator
    task = large.Job(7, "seven", sig, validator, {"mode": "exact"}, [], text, examples)
    _, inputs = large.candidates(task)
    assert inputs and all({len(row) for row in t["points"]} == {2} for t in inputs)
    no_examples = large.Job(7, "seven", sig, validator, {"mode": "exact"}, [], text)
    with pytest.raises(large.Unfit, match="no stated length"):
        large.candidates(no_examples)


def test_two_sum_inputs_have_exactly_one_pair_and_it_comes_last():
    starter = "class Solution:\n    def f(self, nums: List[int], target: int) -> List[int]:\n"
    sig = parse_signature(starter + "        ", "Solution().f")
    examples = [{"input": {"nums": [2, 7], "target": 9}, "output": [0, 1], "official": True}]
    text = statement(
        "2 <= nums.length <= 10^4", "-10^9 <= nums[i] <= 10^9", "-10^9 <= target <= 10^9"
    )
    validator = build_validator(text, sig, examples).validator
    task = large.Job(1, "two-sum", sig, validator, {"mode": "exact"}, [], text, examples)
    _, inputs = large.candidates(task)
    assert inputs
    for test in inputs:
        nums, target = test["nums"], test["target"]
        assert len(nums) > 5000 and uniqueness._pairs(nums, target) == 1
        assert abs(target) <= 10**9 and all(abs(x) <= 10**9 for x in nums)
    last = inputs[large.PATTERNS.index("distinct")]
    assert last["nums"][-2] + last["nums"][-1] == last["target"]


def test_sliding_window_inputs_cover_half_of_the_list():
    starter = "class Solution:\n    def f(self, nums: List[int], k: int) -> List[int]:\n"
    sig = parse_signature(starter + "        ", "Solution().f")
    examples = [{"input": {"nums": [1, 3, 2], "k": 2}, "output": [3, 3], "official": True}]
    text = statement(
        "1 <= nums.length <= 10^5", "-10^4 <= nums[i] <= 10^4", "1 <= k <= nums.length"
    )
    validator = build_validator(text, sig, examples).validator
    task = large.Job(239, "window", sig, validator, {"mode": "exact"}, [], text, examples)
    _, inputs = large.candidates(task)
    assert inputs
    assert all(len(t["nums"]) > 5000 and t["k"] == len(t["nums"]) // 2 for t in inputs)


def test_small_problems_get_no_large_test():
    outcome = large.generate(
        job([FAST], "1 <= nums.length <= 500", "0 <= nums[i] <= 9", "1 <= k <= 5")
    )
    assert outcome.tests == [] and outcome.size == 500


def test_a_validation_that_runs_too_long_is_stopped_and_reported(monkeypatch):
    slow = job([FAST], "1 <= nums.length <= 10^5", "1 <= nums[i] <= 10^9", "1 <= k <= 5")

    def endless(*_: object) -> None:
        while True:
            pass

    monkeypatch.setattr(slow.validator, "rejection", endless)
    monkeypatch.setattr(large, "CANDIDATES_SECONDS", 0.2)
    outcome = large.generate(slow)
    assert outcome.tests == [] and outcome.size == 10**5
    assert outcome.reason == "generating and validating the inputs takes over 0.2 s"


def test_a_missing_range_is_the_reason_reported():
    outcome = large.generate(job([FAST], "1 <= nums.length <= 10^5", "1 <= k <= 5"))
    assert outcome.tests == [] and outcome.reason == "no stated range for the values of nums"


def test_strings_take_their_alphabet_from_the_statement():
    starter = "class Solution:\n    def f(self, s: str) -> int:\n        "
    task = job(
        [], "1 <= s.length <= 5 * 10^4", "s consists of lowercase English letters.", starter=starter
    )
    _, inputs = large.candidates(task)
    assert inputs and all(set(t["s"]) <= set("abcdefghijklmnopqrstuvwxyz") for t in inputs)


def test_expected_outputs_come_from_solutions_that_agree():
    lines = ("1 <= nums.length <= 10^4", "-10^4 <= nums[i] <= 10^4", "1 <= k <= 5")
    outcome = large.generate(job([FAST, ALSO_FAST], *lines))
    assert len(outcome.tests) == len(large.PATTERNS)
    for test in outcome.tests:
        assert test["output"] == max(test["input"]["nums"]) + test["input"]["k"]
    assert outcome.largest > outcome.size // 2
    disagreeing = large.generate(job([FAST, WRONG], *lines))
    # Only the inputs whose first value is their maximum (all equal) leave them agreeing.
    assert len(disagreeing.tests) < len(large.PATTERNS)
    never = large.generate(job([FAST, NEGATIVE], *lines))
    assert never.tests == [] and never.reason == "the trusted solutions disagree"


def test_the_file_is_a_compressed_tests_document():
    tests = [{"input": {"nums": [1] * 10_000, "k": 1}, "output": 2}]
    data = large.encode(7, tests)
    assert len(data) < 1000
    assert json.loads(large.decode(data)) == {
        "formatVersion": 1,
        "problemId": 7,
        "kind": "function",
        "tests": tests,
    }
    assert large.encode(7, tests) == data


def test_the_large_tests_calibrate_the_limits_again():
    lines = ("1 <= nums.length <= 10^4", "-10^4 <= nums[i] <= 10^4", "1 <= k <= 5")
    outcome = large.generate(job([FAST, ALSO_FAST], *lines))
    assert outcome.limits is not None
    assert outcome.limits.time_ms >= DEFAULT_TIME_MS
    assert large.generate(job([FAST, NEGATIVE], *lines)).limits is None
    wide = widest(Limits(1000, 512), Limits(3000, 256))
    assert (wide.time_ms, wide.memory_mb) == (3000, 512)
