"""Comparison modes: compare outputs like the CLI does, and detect the mode of each problem.

The rules mirror docs/architecture.md (`exact`, `unordered`, `float`, `checker`). A mode is
detected from the return type, from what the statement allows ("in any order", "return any of
them") and from how the doocs solutions differ from the expected outputs.
"""

import json
import math
import re
from dataclasses import dataclass

FLOAT_TOLERANCE = 1e-5
# Trusted solutions giving different outputs on this share of the tests (and at least
# MIN_SPLIT_TESTS of them) point to several valid answers rather than to one buggy solution.
SPLIT_SHARE = 0.05
MIN_SPLIT_TESTS = 2

_ANY_ORDER = re.compile(r"\bin any order\b", re.I)
# Phrases about several acceptable answers: "return any of them", "return any permutation",
# "any valid answer", "any of them will be accepted". Not "return true if any value...", not
# "delete any of them", and not tolerance wording ("answers within 10^-5 ... will be accepted")
# nor "[4,9] is also accepted", which only shows another order.
_SEVERAL_ANSWERS = re.compile(
    r"\bany\s+(?:one\s+)?of\s+them\s+(?:will\s+be|is|are|would\s+be)\s+(?:\w+\s+)?"
    r"(?:correct|accepted|valid)\b"
    r"|\b(?:return|output|print)\s+any\b(?!\s+order)"
    r"|\bany\s+(?:valid|possible|correct)\s+(?:answers?|solutions?|results?|outputs?)\b",
    re.I,
)

# Problems with several valid answers that the wording above misses, by slug, and why. With
# a single trusted solution the split between valid answers cannot be seen in the runs.
IMPLIED_CHECKERS: dict[str, str] = {
    "wiggle-sort": "any order with nums[0] <= nums[1] >= nums[2] <= ... is accepted",
    "wiggle-sort-ii": "any order with nums[0] < nums[1] > nums[2] < ... is accepted",
    "longest-palindromic-substring": "several substrings can share the longest length",
    "subarray-with-elements-greater-than-varying-threshold": (
        "the size of any subarray whose elements exceed threshold / size is accepted"
    ),
}


def list_depth(returns: str) -> int:
    """How many list levels a return type has (`list<list<int>>` is 2); nodes count for none."""
    depth = 0
    while returns.startswith("list<"):
        depth += 1
        returns = returns[5:-1]
    return depth


def _equal(a: object, b: object, tolerance: float) -> bool:
    if isinstance(a, bool) or isinstance(b, bool):
        return type(a) is type(b) and a == b
    if isinstance(a, int | float) and isinstance(b, int | float):
        if tolerance and (isinstance(a, float) or isinstance(b, float)):
            if not (math.isfinite(a) and math.isfinite(b)):
                return a == b
            return abs(a - b) <= tolerance * max(1.0, abs(b))
        return a == b
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(_equal(x, y, tolerance) for x, y in zip(a, b, strict=True))
    return type(a) is type(b) and a == b


def _sorted(value: object, levels: int) -> object:
    if levels <= 0 or not isinstance(value, list):
        return value
    return sorted((_sorted(v, levels - 1) for v in value), key=json.dumps)


def matches(got: object, expected: object, comparison: dict) -> bool:
    """Whether an actual output matches the expected one under a comparison mode.

    A `checker` mode needs a checker of its own: here any output of the right shape passes.
    """
    mode = comparison["mode"]
    if mode == "checker":
        return True
    if mode == "unordered":
        levels = comparison["levels"]
        return _equal(_sorted(got, levels), _sorted(expected, levels), 0)
    return _equal(got, expected, comparison["tolerance"] if mode == "float" else 0)


def lenient(returns: str) -> dict:
    """The most permissive mode, short of a checker, that suits a return type."""
    if "float" in returns:
        return {"mode": "float", "tolerance": FLOAT_TOLERANCE}
    if depth := list_depth(returns):
        return {"mode": "unordered", "levels": depth}
    return {"mode": "exact"}


@dataclass
class Detection:
    """The detected comparison mode of a problem, and why a checker is needed when it is."""

    comparison: dict
    checker_reason: str | None = None


def _candidates(returns: str, any_order: bool) -> list[dict]:
    if "float" in returns:
        return [lenient(returns)]
    depth = list_depth(returns)
    unordered = [{"mode": "unordered", "levels": n} for n in range(1, depth + 1)]
    return unordered if any_order and unordered else [{"mode": "exact"}, *unordered]


def _failures(runs: list[list[dict]], tests: list[dict], comparison: dict) -> int:
    return sum(
        r["status"] == "ok" and not matches(r["output"], t["output"], comparison)
        for run in runs
        for r, t in zip(run, tests, strict=True)
    )


def _split_tests(runs: list[list[dict]], comparison: dict) -> int:
    split = 0
    for results in zip(*runs, strict=True):
        outputs = [r["output"] for r in results if r["status"] == "ok"]
        split += any(not matches(o, outputs[0], comparison) for o in outputs[1:])
    return split


def detect(
    slug: str,
    returns: str,
    statement: str,
    tests: list[dict],
    trusted: list[list[dict]],
    untrusted_sane: int = 0,
) -> Detection:
    """Choose the comparison mode of one problem.

    `trusted` holds the per-test results of the trusted solutions; `untrusted_sane` counts the
    solutions that load and run the official examples without crashing but do not reproduce them.
    Of the candidate modes, the strictest one that explains as many outputs as the loosest wins:
    a test that still disagrees is a bad test, left to the differential cleaning.
    """
    if "float" in returns:
        return Detection(lenient(returns))
    if slug in IMPLIED_CHECKERS:
        return Detection({"mode": "checker", "checker": slug}, IMPLIED_CHECKERS[slug])
    if _SEVERAL_ANSWERS.search(statement):
        return Detection({"mode": "checker", "checker": slug}, "the statement accepts any answer")
    candidates = _candidates(returns, bool(_ANY_ORDER.search(statement)))
    if not trusted:
        if untrusted_sane and any(t.get("official") for t in tests):
            return Detection(
                {"mode": "checker", "checker": slug},
                "no solution reproduces the official examples",
            )
        return Detection(candidates[0])
    counts = [_failures(trusted, tests, c) for c in candidates]
    chosen = candidates[counts.index(min(counts))]
    split = _split_tests(trusted, chosen)
    if len(trusted) > 1 and split >= max(MIN_SPLIT_TESTS, SPLIT_SHARE * len(tests)):
        return Detection(
            {"mode": "checker", "checker": slug},
            f"trusted solutions give different outputs on {split} tests",
        )
    return Detection(chosen)
