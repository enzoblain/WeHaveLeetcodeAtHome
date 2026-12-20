"""Differential cleaning: run every doocs Python solution on every test and drop the bad tests.

The same runs choose the problem's comparison mode (see comparison.py) before any test is judged.

A doocs solution is accepted on LeetCode, so a test on which it crashes, or whose expected output
it contradicts, is more likely wrong than the solution. Solutions that fail the official examples
(or most tests when there are none) are themselves not trusted and are ignored.
"""

import json
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

from . import sandbox
from .comparison import Detection, detect, lenient, matches
from .limits import DEFAULT, Limits, calibrate
from .signature import Signature

# Without a trusted solution nothing can tell a bad test from a good one: tests stay unchanged.
MIN_SOLUTIONS = 1
# With a single trusted solution a bug it shares with the expected output goes unseen: reported.
ENOUGH_SOLUTIONS = 2
TEST_LIMIT_SECONDS = 2.0
RUN_LIMIT_SECONDS = 120.0
# Inputs and outputs quoted in the report are cut past this many characters of JSON.
EXCERPT_CHARS = 300
_RUNNER = Path(__file__).with_name("_runner.py")


@dataclass
class Cleaning:
    """Outcome of the differential cleaning of one problem.

    `limits` are calibrated on the trusted solutions (see limits.py).
    `failing` says why each loaded solution that still fails a kept test under `comparison`
    (timeouts aside) fails (see `_failing`); `reason` says why a checker is needed when
    `comparison` is one.
    """

    tests: list[dict]
    found: int
    usable: int
    removed: list[str] = field(default_factory=list)
    comparison: dict = field(default_factory=lambda: {"mode": "exact"})
    reason: str | None = None
    failing: list[dict] = field(default_factory=list)
    limits: Limits = DEFAULT


def run_solution(code: str, signature: Signature, tests: list[dict]) -> dict:
    """Run one solution on all tests in a fresh process.

    Returns `{"loadError": reason}` or `{"results": [...]}` with one entry per test.
    """
    job = {
        "code": code,
        "method": signature.name,
        "params": signature.params,
        "returns": signature.returns,
        "mutates": [n for n, _ in signature.params].index(signature.mutates)
        if signature.mutates
        else None,
        "tests": tests,
        "limit": TEST_LIMIT_SECONDS,
    }
    outcome = sandbox.run([sys.executable, "-I", str(_RUNNER)], json.dumps(job), RUN_LIMIT_SECONDS)
    try:
        # Processes a solution forked inherit stdout and may add results: only the first counts.
        return json.JSONDecoder().raw_decode(outcome.stdout.lstrip())[0]
    except ValueError:
        return {"loadError": outcome.stopped or "the process died without a result"}


def _passes(result: dict, test: dict, comparison: dict) -> bool:
    return result["status"] == "ok" and matches(result["output"], test["output"], comparison)


def _trusted(results: list[dict], tests: list[dict], comparison: dict) -> bool:
    passed = [_passes(r, t, comparison) for r, t in zip(results, tests, strict=True)]
    official = [p for p, t in zip(passed, tests, strict=True) if t.get("official")]
    return all(official) if official else sum(passed) * 2 > len(tests)


def _sane(results: list[dict], tests: list[dict]) -> bool:
    return all(
        r["status"] == "ok" for r, t in zip(results, tests, strict=True) if t.get("official")
    )


def clean(
    signature: Signature,
    tests: list[dict],
    solutions: list[str],
    slug: str = "problem",
    statement: str = "",
    forced: dict | None = None,
) -> Cleaning:
    """Detect the comparison mode, then drop the tests a trusted solution crashes or fails on.

    Solutions are trusted when they pass the official examples under the loosest mode of the
    return type (see comparison.lenient). Official examples are never dropped. Without
    MIN_SOLUTIONS trusted solutions the tests are returned unchanged; with a checker mode only
    crashes drop a test, since another output may be valid too. `forced` (`{"comparison",
    "reason"}`) replaces the detected mode when the uniqueness check already chose one.
    """
    with ThreadPoolExecutor() as pool:
        runs = list(pool.map(lambda code: run_solution(code, signature, tests), solutions))
    loose = lenient(signature.returns)
    loaded = [run["results"] for run in runs if "results" in run]
    numbers = [number for number, run in enumerate(runs, 1) if "results" in run]
    trusted_runs = [
        run for run in runs if "results" in run and _trusted(run["results"], tests, loose)
    ]
    trusted = [run["results"] for run in trusted_runs]
    sane = sum(_sane(results, tests) for results in loaded) - len(trusted)
    detection = (
        Detection(forced["comparison"], forced["reason"])
        if forced
        else detect(slug, signature.returns, statement, tests, trusted, sane)
    )
    comparison = detection.comparison
    cleaning = Cleaning(
        tests, len(solutions), len(trusted), comparison=comparison, reason=detection.checker_reason
    )
    if len(trusted) < MIN_SOLUTIONS:
        cleaning.failing = _failing(numbers, loaded, tests, comparison)
        return cleaning
    keep, removed = [], []
    for i, test in enumerate(tests):
        bad = [
            run[i]["error"] if run[i]["status"] == "crash" else "disagrees with the expected output"
            for run in trusted
            if run[i]["status"] != "timeout" and not _passes(run[i], test, comparison)
        ]
        if bad and not test.get("official"):
            removed.append(bad[0])
        else:
            keep.append(i)
    cleaning.tests, cleaning.removed = [tests[i] for i in keep], removed
    size = len(json.dumps(cleaning.tests))
    cleaning.limits = calibrate(trusted_runs, keep, size)
    cleaning.failing = _failing(
        numbers, [[r[i] for i in keep] for r in loaded], cleaning.tests, comparison
    )
    return cleaning


def _excerpt(value: object) -> object:
    """`value` itself when short, else the start of its JSON, so the report stays readable."""
    text = json.dumps(value)
    return value if len(text) <= EXCERPT_CHARS else text[:EXCERPT_CHARS] + "..."


def _failing(
    numbers: list[int], runs: list[list[dict]], tests: list[dict], comparison: dict
) -> list[dict]:
    """Why each loaded solution fails a test under the mode (timeouts aside).

    One entry per failing solution: its number among the problem's doocs solutions (from 1),
    its first failure (`wrong` with the input, expected and actual output, or `crash` with the
    input and error) and how many tests it timed out on.
    """
    failures = []
    for number, run in zip(numbers, runs, strict=True):
        bad = [
            (r, t)
            for r, t in zip(run, tests, strict=True)
            if r["status"] != "timeout" and not _passes(r, t, comparison)
        ]
        if not bad:
            continue
        result, test = bad[0]
        entry = {"solution": number, "tests": len(bad), "input": _excerpt(test["input"])}
        if result["status"] == "crash":
            entry |= {"kind": "crash", "error": result["error"]}
        else:
            entry |= {
                "kind": "wrong",
                "expected": _excerpt(test["output"]),
                "got": _excerpt(result["output"]),
            }
        entry["timeouts"] = sum(r["status"] == "timeout" for r in run)
        failures.append(entry)
    return failures
