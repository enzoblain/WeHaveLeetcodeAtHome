"""Expected outputs of in-place problems, computed by running the trusted solutions.

The dataset's asserts of an in-place problem all expect None: the answer is the mutated
parameter, which it never states. The official examples state it, so a doocs solution that
reproduces them (or, for a problem with several valid answers, runs them without crashing) is
trusted, and its mutated parameter becomes the expected output of every other test. The
differential cleaning then checks those outputs against the other trusted solutions.
"""

from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass

from .comparison import IMPLIED_CHECKERS, matches
from .differential import run_solution
from .signature import Signature


@dataclass
class Filled:
    """Tests that now all have an output, and why the others were dropped (one per test)."""

    tests: list[dict]
    dropped: list[str]


def _trusted(results: list[dict], tests: list[dict], comparison: dict, checker: bool) -> bool:
    for result, test in zip(results, tests, strict=True):
        if "output" not in test:
            continue
        if result["status"] != "ok":
            return False
        if not checker and not matches(result["output"], test["output"], comparison):
            return False
    return True


def fill_outputs(
    signature: Signature, tests: list[dict], solutions: list[str], slug: str
) -> Filled:
    """Give every test without an `output` the output of the first trusted solution.

    Tests it crashes or times out on are dropped. With no official example, a solution that
    loads is trusted only when it runs every test. With no trusted solution every test without
    an output is dropped.
    """
    with ThreadPoolExecutor() as pool:
        runs = list(pool.map(lambda code: run_solution(code, signature, tests), solutions))
    # The order of a mutated parameter is the answer (sort, move, rotate): compare it exactly.
    comparison = {"mode": "exact"}
    checker = slug in IMPLIED_CHECKERS
    official = any("output" in t for t in tests)
    reference = next(
        (
            run["results"]
            for run in runs
            if "results" in run
            and _trusted(run["results"], tests, comparison, checker)
            and (official or all(r["status"] == "ok" for r in run["results"]))
        ),
        None,
    )
    kept, dropped = [], []
    for i, test in enumerate(tests):
        if "output" in test:
            kept.append(test)
        elif reference is None:
            dropped.append("no trusted solution gives the mutated parameter")
        elif reference[i]["status"] != "ok":
            dropped.append(f"the trusted solution ends with {reference[i]['status']}")
        else:
            kept.append(test | {"output": reference[i]["output"]})
    return Filled(kept, dropped)
