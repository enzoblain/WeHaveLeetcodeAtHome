"""Times an answer without the harness, to check the harness adds nothing to the time.

    python3 -I -B plain.py ANSWER METHOD TESTS...

Imports ANSWER, calls `Solution().METHOD` on the inputs of every test of the TESTS files
(`tests.json`, or `large.json.gz`), in order, and prints the longest call in nanoseconds.
Inputs are passed as plain lists and numbers, so it only suits function problems without
lists or trees.
"""

import gzip
import importlib.util
import json
import sys
import time


def main():
    answer, method, *files = sys.argv[1:]
    if hasattr(sys, "set_int_max_str_digits"):
        sys.set_int_max_str_digits(0)
    spec = importlib.util.spec_from_file_location("solution", answer)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    worst = 0
    for path in files:
        opener = gzip.open if path.endswith(".gz") else open
        with opener(path, "rt", encoding="utf-8") as f:
            tests = json.load(f)["tests"]
        for case in tests:
            call = getattr(module.Solution(), method)
            args = list(case["input"].values())
            started = time.perf_counter_ns()
            call(*args)
            worst = max(worst, time.perf_counter_ns() - started)
    print(worst)


main()
