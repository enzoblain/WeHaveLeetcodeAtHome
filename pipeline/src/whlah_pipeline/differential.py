"""Differential cleaning: run every doocs Python solution on every test and drop the bad tests.

A doocs solution is accepted on LeetCode, so a test on which it crashes, or whose expected output
it contradicts, is more likely wrong than the solution. Solutions that fail the official examples
(or most tests when there are none) are themselves not trusted and are ignored.
"""

import json
import math
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

from .signature import Signature

# Without a trusted solution nothing can tell a bad test from a good one: tests stay unchanged.
MIN_SOLUTIONS = 1
# With a single trusted solution a bug it shares with the expected output goes unseen: reported.
ENOUGH_SOLUTIONS = 2
TEST_LIMIT_SECONDS = 2.0
RUN_LIMIT_SECONDS = 120.0
_RUNNER = Path(__file__).with_name("_runner.py")


@dataclass
class Cleaning:
    """Outcome of the differential cleaning of one problem."""

    tests: list[dict]
    found: int
    usable: int
    removed: list[str] = field(default_factory=list)


def run_solution(code: str, signature: Signature, tests: list[dict]) -> dict:
    """Run one solution on all tests in a fresh process.

    Returns `{"loadError": reason}` or `{"results": [...]}` with one entry per test.
    """
    job = {
        "code": code,
        "method": signature.name,
        "params": signature.params,
        "returns": signature.returns,
        "tests": tests,
        "limit": TEST_LIMIT_SECONDS,
    }
    try:
        done = subprocess.run(
            [sys.executable, "-I", str(_RUNNER)],
            input=json.dumps(job),
            capture_output=True,
            text=True,
            timeout=RUN_LIMIT_SECONDS,
        )
        return json.loads(done.stdout)
    except subprocess.TimeoutExpired:
        return {"loadError": "timed out"}
    except ValueError:
        return {"loadError": "the process died without a result"}


def _canon(value: object, ordered: bool) -> object:
    if isinstance(value, float):
        return float(f"{value:.6g}") if math.isfinite(value) else value
    if isinstance(value, list):
        items = [_canon(v, ordered) for v in value]
        return items if ordered else sorted(items, key=lambda v: json.dumps(v))
    return value


def agrees(got: object, expected: object, returns: str) -> bool:
    """Whether two outputs match. Lists are also compared ignoring order, except for nodes.

    Order and float tolerance belong to the comparison modes (task 1.5); here an output that only
    differs by them must not make a test look wrong.
    """
    ordered = returns in ("ListNode", "TreeNode")
    return _canon(got, ordered) == _canon(expected, ordered)


def _passes(result: dict, test: dict, returns: str) -> bool:
    return result["status"] == "ok" and agrees(result["output"], test["output"], returns)


def _trusted(results: list[dict], tests: list[dict], returns: str) -> bool:
    passed = [_passes(r, t, returns) for r, t in zip(results, tests, strict=True)]
    official = [p for p, t in zip(passed, tests, strict=True) if t.get("official")]
    return all(official) if official else sum(passed) * 2 > len(tests)


def clean(signature: Signature, tests: list[dict], solutions: list[str]) -> Cleaning:
    """Drop the tests on which a trusted solution crashes or disagrees with the expected output.

    Official examples are never dropped. Without MIN_SOLUTIONS trusted solutions the tests are
    returned unchanged.
    """
    with ThreadPoolExecutor() as pool:
        runs = list(pool.map(lambda code: run_solution(code, signature, tests), solutions))
    trusted = [
        run["results"]
        for run in runs
        if "results" in run and _trusted(run["results"], tests, signature.returns)
    ]
    if len(trusted) < MIN_SOLUTIONS:
        return Cleaning(tests, len(solutions), len(trusted))
    kept, removed = [], []
    for i, test in enumerate(tests):
        bad = [
            run[i]["error"] if run[i]["status"] == "crash" else "disagrees with the expected output"
            for run in trusted
            if run[i]["status"] != "timeout" and not _passes(run[i], test, signature.returns)
        ]
        if bad and not test.get("official"):
            removed.append(bad[0])
        else:
            kept.append(test)
    return Cleaning(kept, len(solutions), len(trusted), removed)
