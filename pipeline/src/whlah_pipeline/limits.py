"""Time and memory limits of a problem, calibrated on the trusted reference solutions.

The reference solutions are the Python ones that passed the differential cleaning. Python is
slower and hungrier than the compiled answers the runner judges, so a limit with some headroom
over a reference leaves room for a correct answer in any language. The time reference is not the
fastest solution but the slowest one of the same idea, so that a correct answer that is not the
best tuned one also passes. Problems without a measurable reference get the defaults.
"""

import math
from dataclasses import dataclass

# What a problem gets without a measurable reference solution; also the floor of calibrated ones.
DEFAULT_TIME_MS = 1000
DEFAULT_MEMORY_MB = 256
MAX_TIME_MS = 10_000
MAX_MEMORY_MB = 1024
# A trusted solution at most this many times slower than the fastest is the same idea written
# less tightly, and sets the time reference; a slower one is another, slower idea, which a
# limit must not let through (the quadratic answers of the large tests).
SAME_IDEA_FACTOR = 2
# Headroom over the reference: timing noise and a slower first compile of the same idea.
TIME_FACTOR = 3
MEMORY_FACTOR = 4
# A compiled program parses tests.json into memory before running, whatever the solution does.
TESTS_FILE_FACTOR = 6
MEMORY_STEP_MB = 64


@dataclass(frozen=True)
class Limits:
    """Limits written to problem.json under `limits`."""

    time_ms: int
    memory_mb: int

    def to_json(self) -> dict:
        """The `limits` object of problem.schema.json."""
        return {"timeMs": self.time_ms, "memoryMb": self.memory_mb}


DEFAULT = Limits(DEFAULT_TIME_MS, DEFAULT_MEMORY_MB)


def calibrate(runs: list[dict], keep: list[int], tests_bytes: int) -> Limits:
    """Limits from the runs of the trusted solutions.

    `runs` are the results of `run_solution` (with `ms` per test and `peakKb`), `keep` the indices
    of the tests that stay in the problem and `tests_bytes` the size of tests.json. Each run is
    measured by its slowest kept test; the time reference is the slowest run within
    `SAME_IDEA_FACTOR` of the fastest, the memory reference the leanest run. Timeouts and
    crashes on a kept test disqualify a run, since they say nothing about what a good answer
    needs.
    """
    slowest, peaks = [], []
    for run in runs:
        results = [run["results"][i] for i in keep]
        if results and all(r["status"] == "ok" and "ms" in r for r in results):
            slowest.append(max(r["ms"] for r in results))
            peaks.append(run.get("peakKb", 0) / 1024)
    if not slowest:
        return DEFAULT
    reference = max(t for t in slowest if t <= SAME_IDEA_FACTOR * min(slowest))
    time_ms = math.ceil(reference * TIME_FACTOR)
    memory_mb = MEMORY_FACTOR * min(peaks) + TESTS_FILE_FACTOR * tests_bytes / 2**20
    memory_mb = math.ceil(memory_mb / MEMORY_STEP_MB) * MEMORY_STEP_MB
    return Limits(
        min(max(time_ms, DEFAULT_TIME_MS), MAX_TIME_MS),
        min(max(memory_mb, DEFAULT_MEMORY_MB), MAX_MEMORY_MB),
    )


def widest(first: Limits, second: Limits) -> Limits:
    """The limits that leave room for both: the small tests' and the large tests' calibration."""
    return Limits(max(first.time_ms, second.time_ms), max(first.memory_mb, second.memory_mb))
