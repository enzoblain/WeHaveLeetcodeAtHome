"""Runs Python solutions on tests. Executed in its own process by differential.py and design.py.

A job of kind "design" is handled by `design_main` (see its docstring). Any other job runs one
function solution: it reads one JSON job on stdin ({code, method, params, returns, mutates,
tests, limit}) and writes
one JSON result on stdout: {"loadError": str} or {"results": [per test], "peakKb": int}, each
result ok, crash or timeout. An ok result carries "ms", the time of the call, and "output": the
return value, or for an in-place problem the parameter at index "mutates" after the call;
"peakKb" is the memory the solution added to the process at its peak.
"""

import json
import os
import resource
import signal
import sys
import time

# The names LeetCode's Python environment provides, so accepted solutions run unchanged.
PRELUDE = """
from typing import *
from collections import *
from itertools import *
from functools import *
from heapq import *
from bisect import *
from math import *
from operator import *
from string import *
from random import *
from copy import deepcopy
from sortedcontainers import SortedDict, SortedList, SortedSet
import math, heapq, bisect, itertools, functools, collections, string, random, re, operator
import copy, datetime, sys
# math and operator both shadow the built-in pow, whose three-argument form solutions use.
from builtins import pow

class ListNode:
    def __init__(self, val=0, next=None):
        self.val = val
        self.next = next

class TreeNode:
    def __init__(self, val=0, left=None, right=None):
        self.val = val
        self.left = left
        self.right = right
"""


class _Timeout(BaseException):
    pass


def _alarm(signum, frame):
    raise _Timeout


def decode(value, type_, ns):
    """Normalized JSON value to the Python object a solution expects."""
    if type_ == "ListNode":
        head = None
        for v in reversed(value):
            head = ns["ListNode"](v, head)
        return head
    if type_ == "TreeNode":
        if not value:
            return None
        nodes = [None if v is None else ns["TreeNode"](v) for v in value]
        queue = [nodes[0]]
        i = 1
        for node in queue:
            for side in ("left", "right"):
                if i < len(nodes):
                    setattr(node, side, nodes[i])
                    if nodes[i] is not None:
                        queue.append(nodes[i])
                    i += 1
        return nodes[0]
    if type_.startswith("list<"):
        return [decode(v, type_[5:-1], ns) for v in value]
    return value


def encode(value, type_):
    """Python result to the normalized JSON encoding; ValueError if it does not fit `type_`."""
    if type_ == "int":
        if isinstance(value, int) and not isinstance(value, bool):
            return value
    elif type_ == "float":
        if isinstance(value, int | float) and not isinstance(value, bool):
            return float(value)
    elif type_ == "bool":
        if isinstance(value, bool):
            return value
    elif type_ == "string":
        if isinstance(value, str):
            return value
    elif type_ == "ListNode":
        out = []
        while value is not None and len(out) < 10**6:
            out.append(encode(value.val, "int"))
            value = value.next
        return out
    elif type_ == "TreeNode":
        out = []
        queue = [value]
        for node in queue:
            out.append(None if node is None else encode(node.val, "int"))
            if node is not None:
                queue += [node.left, node.right]
            if len(queue) > 10**6:
                raise ValueError("tree too large")
        while out and out[-1] is None:
            out.pop()
        return out
    elif type_.startswith("list<"):
        # LeetCode serializes any ordered iterable as a list: dict views, generators, map,
        # itertools results. Sets, dicts and strings have no list order of their own.
        if not isinstance(value, str | bytes | dict | set | frozenset) and hasattr(
            value, "__iter__"
        ):
            return [encode(v, type_[5:-1]) for v in value]
    raise ValueError(f"result {str(value)[:40]!r} is not a {type_}")


def _peak_kb() -> int:
    """Peak resident memory of this process in kilobytes (macOS reports bytes, Linux kilobytes)."""
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return peak // 1024 if sys.platform == "darwin" else peak


def main() -> None:
    job = json.load(sys.stdin)
    if job.get("kind") == "design":
        design_main(job)
        return
    real_out = sys.stdout
    sys.stdout = open(os.devnull, "w")  # noqa: SIM115
    sys.setrecursionlimit(5000)
    ns: dict = {"__name__": "solution"}
    try:
        exec(PRELUDE, ns)
        baseline = _peak_kb()
        exec(job["code"], ns)
        method = getattr(ns["Solution"](), job["method"])
    except BaseException as error:  # a broken solution must not break the run
        print(json.dumps({"loadError": f"{type(error).__name__}: {error}"[:200]}), file=real_out)
        return
    signal.signal(signal.SIGALRM, _alarm)
    results = []
    for test in job["tests"]:
        try:
            # Positional, as LeetCode calls them: doocs sometimes names a parameter differently.
            args = [decode(test["input"][n], t, ns) for n, t in job["params"]]
            signal.setitimer(signal.ITIMER_REAL, job["limit"])
            started = time.perf_counter()
            try:
                got = method(*args)
            finally:
                elapsed = time.perf_counter() - started
                signal.setitimer(signal.ITIMER_REAL, 0)
            results.append(
                {
                    "status": "ok",
                    "output": encode(
                        got if job.get("mutates") is None else args[job["mutates"]],
                        job["returns"],
                    ),
                    "ms": elapsed * 1000,
                }
            )
        except _Timeout:
            results.append({"status": "timeout"})
        except BaseException as error:
            results.append({"status": "crash", "error": f"{type(error).__name__}: {error}"[:200]})
    peak = max(_peak_kb() - baseline, 0)
    print(json.dumps({"results": results, "peakKb": peak}), file=real_out)


class _Invalid(Exception):
    """The solutions crash, time out or disagree on an operation: the call is not valid."""


def _same(a, b, tolerance) -> bool:
    """Equal outputs, floats within `tolerance` (absolute or relative) when it is set."""
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(_same(x, y, tolerance) for x, y in zip(a, b, strict=True))
    if tolerance is not None and isinstance(a, float) and isinstance(b, float):
        return abs(a - b) <= tolerance * max(1.0, abs(b))
    return type(a) is type(b) and a == b


class _Design:
    """One loaded design solution: its namespace and the class it defines."""

    def __init__(self, code: str, job: dict) -> None:
        self.ns: dict = {"__name__": "solution"}
        exec(PRELUDE, self.ns)
        exec(code, self.ns)
        self.cls = self.ns[job["className"]]
        self.job = job

    def call(self, obj, op: str, args: list, limit: float):
        """Make one call (`obj` is None for the constructor); returns (object, encoded output)."""
        spec = self.job["methods"][op] if obj is not None else self.job["constructor"]
        if len(args) != len(spec["params"]):
            raise _Invalid(f"{op} takes {len(spec['params'])} arguments")
        values = [decode(v, t, self.ns) for v, t in zip(args, spec["params"], strict=True)]
        signal.setitimer(signal.ITIMER_REAL, limit)
        try:
            if obj is None:
                return self.cls(*values), None
            got = getattr(obj, op)(*values)
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)
        return obj, None if spec["returns"] == "void" else encode(got, spec["returns"])

    def play(self, operations: list, arguments: list, limit: float) -> list:
        """Every output of one sequence; raises on the first call that fails."""
        obj, outputs = None, []
        for op, args in zip(operations, arguments, strict=True):
            obj, out = self.call(obj, op, args, limit)
            outputs.append(out)
        return outputs


def _agreed(solutions: list, operations: list, arguments: list, job: dict) -> dict | None:
    """The longest sequence of valid calls taken from a candidate, with its outputs.

    Calls are made one by one on every solution; a call on which one crashes, times out or
    disagrees with the others is left out (the objects are rebuilt from the calls kept), so the
    sequence keeps only calls whose output every solution agrees on. None when the constructor
    itself is not valid or no method call is left.
    """
    limit, tolerance = job["limit"], job.get("tolerance")
    deadline = time.monotonic() + job["candidateSeconds"]
    kept_ops, kept_args, outputs = [operations[0]], [arguments[0]], [None]

    def build():
        objects = []
        for solution in solutions:
            obj = None
            for op, args in zip(kept_ops, kept_args, strict=True):
                obj, _ = solution.call(obj, op, args, limit)
            objects.append(obj)
        return objects

    try:
        objects = build()
    except BaseException:
        return None
    for op, args in zip(operations[1:], arguments[1:], strict=True):
        if time.monotonic() > deadline:
            break
        try:
            results = []
            for solution, obj in zip(solutions, objects, strict=True):
                try:
                    results.append(solution.call(obj, op, args, limit)[1])
                except BaseException as error:
                    raise _Invalid from error
            if any(not _same(r, results[0], tolerance) for r in results[1:]):
                raise _Invalid
        except _Invalid:
            try:
                objects = build()
            except BaseException:
                break
            continue
        kept_ops.append(op)
        kept_args.append(args)
        outputs.append(results[0])
    if len(kept_ops) < 2:
        return None
    return {"operations": kept_ops, "arguments": kept_args, "output": outputs}


def design_main(job: dict) -> None:
    """Run the design solutions of one problem and keep the generated tests they agree on.

    Job: {kind: "design", solutions: [code], className, constructor: {params, returns},
    methods: {name: {params, returns}}, official: [test], candidates: [{operations,
    arguments}], tolerance, limit (seconds per call), candidateSeconds}.
    Writes {loadErrors: {index: reason}, trusted: [index], tests: [generated test kept],
    runs: [{results: [{status, ms}], peakKb}]}: a solution is trusted when it reproduces every
    official example; `runs` times each trusted solution on the official tests, then the kept
    ones.
    """
    real_out = sys.stdout
    sys.stdout = open(os.devnull, "w")  # noqa: SIM115
    sys.setrecursionlimit(5000)
    signal.signal(signal.SIGALRM, _alarm)
    limit, tolerance = job["limit"], job.get("tolerance")
    baseline = _peak_kb()
    loaded, errors = [], {}
    for index, code in enumerate(job["solutions"]):
        try:
            loaded.append((index, _Design(code, job)))
        except BaseException as error:  # a broken solution must not break the run
            errors[index] = f"{type(error).__name__}: {error}"[:200]
    trusted = []
    for index, solution in loaded:
        try:
            if all(
                _same(
                    solution.play(t["input"]["operations"], t["input"]["arguments"], limit),
                    t["output"],
                    tolerance,
                )
                for t in job["official"]
            ):
                trusted.append((index, solution))
        except BaseException as error:
            errors[index] = f"official example: {type(error).__name__}: {error}"[:200]
    kept = []
    if trusted:
        for candidate in job["candidates"]:
            test = _agreed(
                [s for _, s in trusted], candidate["operations"], candidate["arguments"], job
            )
            if test is not None:
                kept.append(test)
    tests = [
        t | {"operations": t["input"]["operations"], "arguments": t["input"]["arguments"]}
        for t in job["official"]
    ] + kept
    runs = []
    for _, solution in trusted:
        results = []
        for test in tests:
            started = time.perf_counter()
            try:
                solution.play(test["operations"], test["arguments"], limit)
                results.append({"status": "ok", "ms": (time.perf_counter() - started) * 1000})
            except _Timeout:
                results.append({"status": "timeout"})
            except BaseException as error:
                results.append({"status": "crash", "error": f"{type(error).__name__}"})
        runs.append({"results": results})
    # All solutions share the process: each gets the whole peak, which can only raise the limit.
    peak = max(_peak_kb() - baseline, 0)
    for run in runs:
        run["peakKb"] = peak
    print(
        json.dumps(
            {
                "loadErrors": errors,
                "trusted": [index for index, _ in trusted],
                "tests": kept,
                "runs": runs,
            }
        ),
        file=real_out,
    )


main()
