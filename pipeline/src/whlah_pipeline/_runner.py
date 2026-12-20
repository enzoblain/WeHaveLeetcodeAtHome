"""Runs one Python solution on a list of tests. Executed in its own process by differential.py.

Reads one JSON job on stdin ({code, method, params, returns, mutates, tests, limit}) and writes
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
        if isinstance(value, list | tuple):
            return [encode(v, type_[5:-1]) for v in value]
    raise ValueError(f"result {str(value)[:40]!r} is not a {type_}")


def _peak_kb() -> int:
    """Peak resident memory of this process in kilobytes (macOS reports bytes, Linux kilobytes)."""
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return peak // 1024 if sys.platform == "darwin" else peak


def main() -> None:
    job = json.load(sys.stdin)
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


main()
