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

# Wordings freeing an order: "in any order", "in any arbitrary order", "the order ... does not
# matter", "in no particular order".
_ANY_ORDER = re.compile(
    r"\bany\s+(?:arbitrary\s+)?order\b|\barbitrary\s+order\b|\bno\s+particular\s+order\b"
    r"|\border\b[^.]{0,60}\b(?:does\s+not|doesn't|do\s+not|is\s+not|isn't)\s+matter\b",
    re.I,
)
# A sentence about the order of what the solver does or receives, not of the answer: "You can
# order the deck in any order you want", "complete the tasks in any order", "concatenating them
# in any order", "The input is not given in any order".
_INPUT_ORDER = re.compile(
    r"\b(?:you|we|they|he|she)\s+(?:can|may|could|must|are\s+allowed\s+to)\s+(?!(?:return|output|print|give|provide|present|list|write)\b)\w+\b[^.]*"
    r"\bany\s+(?:arbitrary\s+)?order\b"
    r"|\b(?:concatenat\w+|rearrang\w+|reorder\w*)\b[^.]*\bany\s+(?:arbitrary\s+)?order\b"
    r"|\b(?:can|may)\s+be\s+(?!(?:in|returned|output|printed|given|listed|presented|written)\b)\w+\b[^.]*"
    r"\bany\s+(?:arbitrary\s+)?order\b"
    r"|\bany\s+(?:arbitrary\s+)?order\s+will\s+lead\b"
    r"|\binput\b[^.]*\bany\s+order\b"
    r"|\bany\s+order\b[^.]*\b(?:input|operations?)\b",
    re.I,
)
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


# Problems whose review (docs/comparison-review.md) found a mode other than the one the
# wording gives: the statement frees the order of something else than the answer, frees the
# order inside the answer too, or accepts several answers without saying it.
def _unordered(levels: int, ordered: int = 0) -> dict:
    return {"mode": "unordered", "levels": levels} | ({"ordered": ordered} if ordered else {})


def _checker(slug: str) -> dict:
    return {"mode": "checker", "checker": slug}


_SETS = "every member is a set (a combination, a triplet, a group): its order is free as well"
_ROUNDS = "a pair of lists whose members come in any order, but the two lists have their place"
REVIEWED: dict[str, tuple[dict, str]] = {
    "reveal-cards-in-increasing-order": (
        {"mode": "exact"},
        "'in any order' frees the order of the input deck; the answer is one fixed ordering",
    ),
    "matrix-cells-in-distance-order": (
        _checker("matrix-cells-in-distance-order"),
        "cells at the same distance come in any order, but the distances must not decrease",
    ),
    "find-the-difference-of-two-arrays": (_unordered(1, 1), _ROUNDS),
    "find-critical-and-pseudo-critical-edges-in-minimum-spanning-tree": (_unordered(1, 1), _ROUNDS),
    "find-leaves-of-binary-tree": (
        _unordered(1, 1),
        "the leaves of one round come in any order, the rounds keep theirs",
    ),
    "3sum": (_unordered(2), _SETS),
    "combinations": (_unordered(2), _SETS),
    "critical-connections-in-a-network": (
        _unordered(2),
        "an edge is a pair of servers, in any order",
    ),
    "design-phone-directory": (
        _checker("design-phone-directory"),
        "get() gives any free number; the output is replayed against the free numbers",
    ),
    "the-k-strongest-values-in-an-array": (
        _unordered(1),
        "the statement returns the k strongest values 'in any arbitrary order'",
    ),
    "find-good-days-to-rob-the-bank": (
        _unordered(1),
        "the order the days are returned in does not matter",
    ),
    "find-the-last-marked-nodes-in-tree": (
        _checker("find-the-last-marked-nodes-in-tree"),
        "when several nodes are marked last, any of them is accepted",
    ),
    "find-peak-element": (_checker("find-peak-element"), "any peak index is accepted"),
    "similar-rgb-color": (
        _checker("similar-rgb-color"),
        "any shorthand colour with the best similarity is accepted",
    ),
    "4sum": (_unordered(2), _SETS),
    "combination-sum": (_unordered(2), _SETS),
    "combination-sum-ii": (_unordered(2), _SETS + "; the wording only asks for no duplicates"),
    "subsets": (_unordered(2), _SETS),
    "subsets-ii": (_unordered(2), _SETS),
    "combination-sum-iii": (_unordered(2), _SETS),
    "factor-combinations": (_unordered(2), _SETS),
    "group-shifted-strings": (
        _unordered(2),
        "the groups come in any order, so do the strings of a group",
    ),
    "find-duplicate-file-in-system": (
        _unordered(2),
        "the groups come in any order, so do the paths of a group",
    ),
    "palindrome-partitioning": (
        _unordered(1),
        "'all possible' partitions with no order given; each partition keeps its order",
    ),
    "path-sum-ii": (_unordered(1), "'all paths' with no order given; each path keeps its order"),
    "palindrome-pairs": (_unordered(1), "'all pairs' with no order given; each pair is (i, j)"),
    "finding-3-digit-even-numbers": (
        {"mode": "exact"},
        "'any arbitrary order' is about the digits used; the answer is sorted",
    ),
}


def frees_the_answer_order(statement: str) -> bool:
    """Whether a sentence frees the order of the answer, not of the input or of a choice."""
    sentences = re.split(r"(?<=[.!?])\s+", statement)
    return any(_ANY_ORDER.search(s) and not _INPUT_ORDER.search(s) for s in sentences)


def list_depth(returns: str) -> int:
    """How many list levels a return type has (`list<list<int>>` is 2); nodes count for none."""
    depth = 0
    while returns.startswith("list<"):
        depth += 1
        returns = returns[5:-1]
    return depth


def _equal(a: object, b: object, tolerance: float, relative: bool = False) -> bool:
    if isinstance(a, bool) or isinstance(b, bool):
        return type(a) is type(b) and a == b
    if isinstance(a, int | float) and isinstance(b, int | float):
        if tolerance and (isinstance(a, float) or isinstance(b, float)):
            if not (math.isfinite(a) and math.isfinite(b)):
                return a == b
            return abs(a - b) <= tolerance * (max(1.0, abs(b)) if relative else 1.0)
        return a == b
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(
            _equal(x, y, tolerance, relative) for x, y in zip(a, b, strict=True)
        )
    return type(a) is type(b) and a == b


def _sorted(value: object, ordered: int, levels: int) -> object:
    """The value with `levels` list levels sorted below `ordered` outer levels left in order."""
    if not isinstance(value, list):
        return value
    if ordered > 0:
        return [_sorted(v, ordered - 1, levels) for v in value]
    if levels <= 0:
        return value
    return sorted((_sorted(v, 0, levels - 1) for v in value), key=json.dumps)


def matches(got: object, expected: object, comparison: dict) -> bool:
    """Whether an actual output matches the expected one under a comparison mode.

    A `checker` mode needs a checker of its own: here any output of the right shape passes.
    """
    mode = comparison["mode"]
    if mode == "checker":
        return True
    if mode == "unordered":
        ordered, levels = comparison.get("ordered", 0), comparison["levels"]
        return _equal(_sorted(got, ordered, levels), _sorted(expected, ordered, levels), 0)
    return _equal(
        got,
        expected,
        comparison["tolerance"] if mode == "float" else 0,
        comparison.get("relative", False),
    )


_STATED_TOLERANCE = re.compile(r"10\s*\^?\s*\{?-\s*\d|\d\s*e-\d|within\s+\d*\.\d+", re.I)


def stated_tolerance(statement: str) -> bool:
    """Whether the statement gives the error its float answers may have (`within 10^-5`)."""
    return bool(_STATED_TOLERANCE.search(statement))


def with_tolerance_kind(comparison: dict, statement: str) -> dict:
    """A float comparison whose statement states no tolerance is relative; others as they are."""
    if comparison["mode"] == "float" and not stated_tolerance(statement):
        return comparison | {"relative": True}
    return comparison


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
    # One ordered level above an unordered one: a pair of lists whose members come in any order.
    below = [{"mode": "unordered", "levels": 1, "ordered": 1}] if depth >= 2 else []
    candidates = [*unordered[:1], *below, *unordered[1:]]
    return candidates if any_order and candidates else [{"mode": "exact"}, *candidates]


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
    if slug in REVIEWED:
        comparison, reason = REVIEWED[slug]
        return Detection(comparison, reason if comparison["mode"] == "checker" else None)
    if "float" in returns:
        return Detection(lenient(returns))
    if slug in IMPLIED_CHECKERS:
        return Detection({"mode": "checker", "checker": slug}, IMPLIED_CHECKERS[slug])
    if _SEVERAL_ANSWERS.search(statement):
        return Detection({"mode": "checker", "checker": slug}, "the statement accepts any answer")
    candidates = _candidates(returns, frees_the_answer_order(statement))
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
