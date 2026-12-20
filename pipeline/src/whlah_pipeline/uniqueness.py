"""Uniqueness promises: tests must keep the single answer their statement guarantees.

Some statements promise one valid answer ("Only one valid answer exists", "exactly one
solution", "the answer is unique"). The CLI then compares outputs exactly, so a test with
several valid answers rejects correct solutions that pick another one: a nested-loop Two Sum
finds the first pair, a hash map the last. The differential cleaning does not see it when all
reference solutions use the same algorithm.

For the problems below, a counter gives how many valid answers a test has, capped at 2. With a
promise in the statement, a test with none or several is dropped (official examples are kept
and reported). Without a promise, several answers are legal: the problem is switched to a
checker instead.
"""

import math
import re
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass

_PROMISE = re.compile(
    r"\bonly one (?:valid )?(?:answer|solution)\b"
    r"|\bexactly one (?:valid )?(?:answer|solution)\b"
    r"|\bunique (?:answer|solution)\b"
    r"|\b(?:answer|solution)\b[^.\n]{0,40}\b(?:is|be) (?:guaranteed to be )?unique\b",
    re.I,
)

Counted = Callable[[dict], int]


def _pairs(nums: list[int], target: int) -> int:
    """Index pairs i < j with nums[i] + nums[j] == target, capped at 2."""
    counts = Counter(nums)
    total = 0
    for value, count in counts.items():
        other = target - value
        if other == value:
            total += count * (count - 1) // 2
        elif other > value:
            total += count * counts.get(other, 0)
    return min(total, 2)


def _closest_sums(nums: list[int], target: int) -> int:
    """Distinct three-element sums at the smallest distance from target (1 or 2)."""
    nums = sorted(nums)
    best: set[int] = set()
    distance = math.inf
    for i in range(len(nums) - 2):
        lo, hi = i + 1, len(nums) - 1
        while lo < hi:
            total = nums[i] + nums[lo] + nums[hi]
            gap = abs(total - target)
            if gap < distance:
                distance, best = gap, {total}
            elif gap == distance:
                best.add(total)
            if total < target:
                lo += 1
            elif total > target:
                hi -= 1
            else:
                return 1
    return min(len(best), 2)


def _min_windows(s: str, t: str) -> int:
    """Distinct shortest substrings of s that contain every character of t, capped at 2."""
    need = Counter(t)
    have: Counter[str] = Counter()
    missing = len(need)
    shortest = math.inf
    lo = 0
    for hi, char in enumerate(s):
        have[char] += 1
        if have[char] == need.get(char, 0):
            missing -= 1
        while missing == 0:
            shortest = min(shortest, hi - lo + 1)
            have[s[lo]] -= 1
            if have[s[lo]] < need.get(s[lo], 0):
                missing += 1
            lo += 1
    if shortest == math.inf:
        # The expected answer is then "", the only one.
        return 1
    size = int(shortest)
    window = Counter(s[:size])
    found = set()
    for i in range(len(s) - size + 1):
        if i:
            window[s[i - 1]] -= 1
            window[s[i + size - 1]] += 1
        if all(window[char] >= n for char, n in need.items()):
            found.add(s[i : i + size])
            if len(found) > 1:
                break
    return min(len(found), 2)


def _gas_starts(gas: list[int], cost: list[int]) -> int:
    """Stations from which the whole circuit can be driven, capped at 2 (none answers -1)."""
    if sum(gas) < sum(cost):
        return 1
    tank, prefix = 0, []
    for g, c in zip(gas, cost, strict=True):
        prefix.append(tank)
        tank += g - c
    # Starting at i works when the tank never falls below its level at i, wrapping once.
    suffix_min = prefix[:]
    for i in range(len(prefix) - 2, -1, -1):
        suffix_min[i] = min(suffix_min[i], suffix_min[i + 1])
    starts, before = 0, math.inf
    for i, level in enumerate(prefix):
        if level <= suffix_min[i] and level <= before + tank:
            starts += 1
        before = min(before, level)
    return min(starts, 2)


def _top_k(nums: list[int], k: int) -> int:
    """1 when the k most frequent values are set apart by their counts, else 2."""
    counts = sorted(Counter(nums).values(), reverse=True)
    return 1 if k >= len(counts) or counts[k - 1] > counts[k] else 2


def _k_closest(points: list[list[int]], k: int) -> int:
    """1 when the k closest points are set apart by their distances, else 2."""
    distances = sorted(x * x + y * y for x, y in points)
    return 1 if k >= len(distances) or distances[k - 1] < distances[k] else 2


def _most_frequent_after_key(nums: list[int], key: int) -> int:
    """How many values share the highest count right after key, capped at 2."""
    counts = Counter(b for a, b in zip(nums, nums[1:], strict=False) if a == key)
    if not counts:
        return 0
    top = max(counts.values())
    return min(sum(c == top for c in counts.values()), 2)


@dataclass(frozen=True)
class Check:
    """How to count the valid answers of one problem's tests.

    `comparison`, when set, replaces the detected mode once ambiguous tests are gone: the
    answer is then unique up to what that mode ignores.
    """

    count: Counted
    comparison: dict | None = None


CHECKS: dict[int, Check] = {
    1: Check(lambda i: _pairs(i["nums"], i["target"])),
    16: Check(lambda i: _closest_sums(i["nums"], i["target"])),
    76: Check(lambda i: _min_windows(i["s"], i["t"])),
    134: Check(lambda i: _gas_starts(i["gas"], i["cost"])),
    167: Check(lambda i: _pairs(i["numbers"], i["target"])),
    347: Check(lambda i: _top_k(i["nums"], i["k"])),
    973: Check(lambda i: _k_closest(i["points"], i["k"]), {"mode": "unordered", "levels": 1}),
    2190: Check(lambda i: _most_frequent_after_key(i["nums"], i["key"])),
}

# Promises that hold by construction: the answer follows from the input by fixed rules, so no
# test can break them and none needs counting.
DETERMINED = {640, 669, 1047, 1209, 1544, 1557, 1632, 1720, 1734, 1957, 2433}


@dataclass
class Outcome:
    """What the uniqueness check did to one problem's tests."""

    tests: list[dict]
    promised: bool
    checked: bool
    dropped: int = 0
    official_broken: int = 0
    comparison: dict | None = None
    reason: str | None = None
    unchecked_reason: str | None = None
    first: dict | None = None


def promises_unique(statement: str) -> bool:
    """Whether the statement guarantees a single valid answer."""
    return bool(_PROMISE.search(statement))


def check(problem_id: int, slug: str, statement: str, tests: list[dict]) -> Outcome:
    """Drop the tests that break the statement's uniqueness promise.

    Without a promise, a problem whose tests have several valid answers gets a checker
    comparison and keeps all its tests. Official examples are never dropped.
    """
    promised = promises_unique(statement)
    rule = CHECKS.get(problem_id)
    if rule is None:
        unchecked = None
        if promised:
            unchecked = (
                "the answer is determined by the input"
                if problem_id in DETERMINED
                else "no answer counter is written for this problem"
            )
        return Outcome(tests, promised, False, unchecked_reason=unchecked)
    counts = [rule.count(t["input"]) for t in tests]
    if not promised:
        if any(c > 1 for c in counts):
            return Outcome(
                tests,
                False,
                True,
                comparison={"mode": "checker", "checker": slug},
                reason="tests have several valid answers and the statement promises none",
            )
        return Outcome(tests, False, True)
    kept, dropped, broken, first = [], 0, 0, None
    for test, count in zip(tests, counts, strict=True):
        if count == 1:
            kept.append(test)
        elif test.get("official"):
            kept.append(test)
            broken += 1
        else:
            dropped += 1
            first = first or {"input": test["input"], "validAnswers": count}
    return Outcome(kept, True, True, dropped, broken, rule.comparison, first=first)
