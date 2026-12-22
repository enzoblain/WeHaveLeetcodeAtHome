"""Outputs of the doocs solutions on the tests of the `checker` problems.

The checkers are built into the CLI, which has no Python: this module runs every doocs solution
of each `checker` problem on its kept tests and writes what they return, so a CLI test can check
that the built-in checkers accept every one of them.
"""

import json
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from .differential import run_solution
from .signature import Signature


def _signature(problem: dict) -> Signature:
    return Signature.from_json(problem["signature"])


def checker_outputs(data: Path, solutions: Callable[[int], list[str]]) -> dict:
    """Run the doocs solutions of every problem with a `checker` mode in `data`.

    A design problem is listed without any run: its expected outputs already are what its doocs
    solutions return.

    Returns `{"problems": [{"folder", "checker", "solutions": [run, ...]}]}`, where each run is
    what differential.run_solution gives: `{"loadError": ...}` or `{"results": [...]}`.
    """
    jobs = []
    for folder in sorted((data / "problems").iterdir()):
        problem = json.loads((folder / "problem.json").read_text())
        comparison = problem["comparison"]
        if comparison["mode"] != "checker":
            continue
        tests = json.loads((folder / "tests.json").read_text())["tests"]
        jobs.append((folder.name, comparison["checker"], problem, tests))

    def run(job: tuple) -> dict:
        name, checker, problem, tests = job
        if problem["signature"]["kind"] != "function":
            return {"folder": name, "checker": checker, "solutions": []}
        signature = _signature(problem)
        runs = [run_solution(code, signature, tests) for code in solutions(problem["id"])]
        return {"folder": name, "checker": checker, "solutions": runs}

    with ThreadPoolExecutor() as pool:
        return {"problems": list(pool.map(run, jobs))}
