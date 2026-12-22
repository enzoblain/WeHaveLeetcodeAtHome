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
# A second source may cost a problem at most a fifth of its tests; beyond that it is ignored there.
MIN_SECOND_KEPT = 0.8
DISAGREES = "disagrees with the expected output"
SECOND_DISAGREES = "a second-source solution disagrees with the expected output"
# Inputs and outputs quoted in the report are cut past this many characters of JSON.
EXCERPT_CHARS = 300
_RUNNER = Path(__file__).with_name("_runner.py")


@dataclass
class Cleaning:
    """Outcome of the differential cleaning of one problem.

    `limits` are calibrated on the trusted solutions (see limits.py).
    `failing` says why each loaded solution that still fails a kept test under `comparison`
    (timeouts aside) fails (see `_failing`); `reason` says why a checker is needed when
    `comparison` is one. `excluded` lists the second-source solutions left out, each as
    `{"solution": number from 1, "reason"}`. `trusted` holds the code of the trusted solutions
    and of the second-source ones used, which the large tests take their outputs from.
    """

    tests: list[dict]
    found: int
    usable: int
    removed: list[str] = field(default_factory=list)
    comparison: dict = field(default_factory=lambda: {"mode": "exact"})
    reason: str | None = None
    failing: list[dict] = field(default_factory=list)
    limits: Limits = DEFAULT
    excluded: list[dict] = field(default_factory=list)
    trusted: list[str] = field(default_factory=list)


def run_solution(
    code: str,
    signature: Signature,
    tests: list[dict],
    limit: float = TEST_LIMIT_SECONDS,
    run_limit: float = RUN_LIMIT_SECONDS,
) -> dict:
    """Run one solution on all tests in a fresh process, `limit` seconds per test at most.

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
        "limit": limit,
    }
    outcome = sandbox.run([sys.executable, "-I", str(_RUNNER)], json.dumps(job), run_limit)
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


UNVERIFIED = "no trusted solution confirms the expected output"


def _keep(
    tests: list[dict],
    runs: list[list[dict]],
    disagree: list[str],
    comparison: dict,
    strict: tuple[set[int], dict] = (set(), {"mode": "exact"}),
) -> tuple[list[int], list[str]]:
    """Indexes of the tests every run passes (or times out on), and why each other test goes.

    `disagree[k]` is the reason given when run `k` returns another output than the expected one.
    Official examples are always kept. A test whose index is in `strict[0]` has an expected
    output nobody vouches for: every run must return it under the mode `strict[1]` (never
    `checker`, which accepts anything), so a timeout does not count for it.
    """
    keep, removed = [], []
    for i, test in enumerate(tests):
        if i in strict[0] and not test.get("official"):
            if not all(_passes(run[i], test, strict[1]) for run in runs):
                removed.append(UNVERIFIED)
                continue
        bad = [
            run[i]["error"] if run[i]["status"] == "crash" else reason
            for run, reason in zip(runs, disagree, strict=True)
            if run[i]["status"] != "timeout" and not _passes(run[i], test, comparison)
        ]
        if bad and not test.get("official"):
            removed.append(bad[0])
        else:
            keep.append(i)
    return keep, removed


def _excluded(run: dict, tests: list[dict], loose: dict, comparison: dict) -> str | None:
    """Why a second-source solution is not used on this problem, None when it is."""
    if "loadError" in run:
        return f"does not load: {run['loadError']}"
    crash = next((r for r in run["results"] if r["status"] == "crash"), None)
    if crash:
        return f"crashes: {crash['error']}"
    if not _trusted(run["results"], tests, loose):
        return (
            "fails the official examples"
            if any(t.get("official") for t in tests)
            else ("fails most tests")
        )
    if comparison["mode"] == "checker":
        return "the problem needs a checker, whose answers only the doocs solutions are checked on"
    return None


def clean(
    signature: Signature,
    tests: list[dict],
    solutions: list[str],
    slug: str = "problem",
    statement: str = "",
    forced: dict | None = None,
    second: list[str] | None = None,
    unverified: set[str] | None = None,
) -> Cleaning:
    """Detect the comparison mode, then drop the tests a trusted solution crashes or fails on.

    Solutions are trusted when they pass the official examples under the loosest mode of the
    return type (see comparison.lenient). Official examples are never dropped. Without
    MIN_SOLUTIONS trusted solutions the tests are returned unchanged; with a checker mode only
    crashes drop a test, since another output may be valid too. `forced` (`{"comparison",
    "reason"}`) replaces the detected mode when the uniqueness check already chose one.

    `second` are the solutions of a second source (walkccc). They never choose the mode, never
    count in `failing` and are used only when none of them crashes, fails the examples or meets
    a checker mode, and when together they keep MIN_SECOND_KEPT of the tests the first source
    keeps; every one left out is in `excluded` with its reason. A test they disagree on is
    dropped.

    `unverified` holds the inputs (as JSON) of tests whose expected output nobody vouches for
    (the `input_output` ones): each is kept only when every solution used returns that output
    under the loosest mode of the return type, even with a `checker` mode, and none times out.
    """
    second = second or []
    unverified = unverified or set()
    with ThreadPoolExecutor() as pool:
        everything = list(
            pool.map(lambda code: run_solution(code, signature, tests), solutions + second)
        )
    runs, second_runs = everything[: len(solutions)], everything[len(solutions) :]
    loose = lenient(signature.returns)
    loaded = [run["results"] for run in runs if "results" in run]
    numbers = [number for number, run in enumerate(runs, 1) if "results" in run]
    trusted_codes = [
        (code, run)
        for code, run in zip(solutions, runs, strict=True)
        if "results" in run and _trusted(run["results"], tests, loose)
    ]
    trusted_runs = [run for _, run in trusted_codes]
    trusted = [run["results"] for run in trusted_runs]
    sane = sum(_sane(results, tests) for results in loaded) - len(trusted)
    detection = (
        Detection(forced["comparison"], forced["reason"])
        if forced
        else detect(slug, signature.returns, statement, tests, trusted, sane)
    )
    comparison = detection.comparison
    cleaning = Cleaning(
        tests,
        len(solutions) + len(second),
        len(trusted),
        comparison=comparison,
        reason=detection.checker_reason,
    )
    used: list[tuple[int, dict]] = []
    for number, run in enumerate(second_runs, 1):
        if reason := _excluded(run, tests, loose, comparison):
            cleaning.excluded.append({"solution": number, "reason": reason})
        else:
            used.append((number, run))
    own = DISAGREES
    strict = ({i for i, t in enumerate(tests) if json.dumps(t["input"]) in unverified}, loose)
    alone, _ = _keep(tests, trusted, [own] * len(trusted), comparison, strict)
    if used:
        runs_used = trusted + [run["results"] for _, run in used]
        reasons = [own] * len(trusted) + [SECOND_DISAGREES] * len(used)
        keep, removed = _keep(tests, runs_used, reasons, comparison, strict)
        if len(keep) < MIN_SECOND_KEPT * len(alone):
            reason = f"would leave {len(keep)} of the {len(alone)} tests kept without it"
            cleaning.excluded += [{"solution": n, "reason": reason} for n, _ in used]
            used = []
    if len(trusted) + len(used) < MIN_SOLUTIONS:
        cleaning.failing = _failing(numbers, loaded, tests, comparison)
        return cleaning
    if not used:
        keep, removed = _keep(tests, trusted, [own] * len(trusted), comparison, strict)
    cleaning.usable = len(trusted) + len(used)
    cleaning.trusted = [code for code, _ in trusted_codes] + [second[n - 1] for n, _ in used]
    cleaning.tests, cleaning.removed = [tests[i] for i in keep], removed
    size = len(json.dumps(cleaning.tests))
    # Limits stay calibrated on doocs where it has a trusted solution, as before this source.
    cleaning.limits = calibrate(trusted_runs or [run for _, run in used], keep, size)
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
