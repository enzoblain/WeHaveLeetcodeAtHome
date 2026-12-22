"""Large tests near the stated maximum size, generated from the constraints of the statement.

The dataset's tests are small, so a solution far too slow for the stated sizes is still
accepted. For each function problem whose constraint validator gives a size and a range to every
parameter, a few inputs are generated near the maximum (a random one and adversarial ones:
sorted, all equal, alternating, all distinct), each from a seed derived from the problem id and
the pattern so a build is reproducible. An input is kept only when the validator accepts it,
every trusted solution returns on it in the sandbox and they all agree; their common output is
the expected one. The tests are written gzip-compressed to `large.json.gz`, apart from
`tests.json`, in the same format. A problem left without one is reported with the reason.
"""

import ast
import gzip
import json
import random
import signal
import threading
from contextlib import contextmanager
from dataclasses import dataclass, field

from . import bounds, uniqueness
from .comparison import matches
from .constraints import _INDEX_PREFIX, _VALUES, Validator, _eval
from .limits import Limits, calibrate
from .signature import Signature

FILE = "large.json.gz"
# A problem is eligible when one of its stated lengths reaches this size.
MIN_SIZE = 10**4
PATTERNS = ("random", "sorted", "equal", "alternating", "distinct")
# Tried only when no pattern above fits, for strictly increasing lists ("ordered(nums, '<')").
FALLBACK_PATTERNS = ("increasing",)
# Each pattern tries these shares of the maximum, the next one when the validator rejects.
FRACTIONS = (0.9, 0.7, 0.55)
# Elements of one input past this count are not generated: the catalogue must stay small.
MAX_CELLS = 120_000
# A string costs a byte per character, not a number: it may come closer to its stated maximum.
MAX_CHARS = 600_000
# Wall time a trusted solution may take on one large test before the test is given up.
LIMIT_SECONDS = 10.0
RUN_LIMIT_SECONDS = 180.0
_LENGTH_TYPES = ("list<", "string", "ListNode", "TreeNode")


class Unfit(Exception):
    """Raised when no generator fits a problem; carries the reason reported."""


class _Skip(Exception):
    """Raised when a pattern cannot be drawn at this size (fewer distinct values than items)."""


@dataclass
class _Bounds:
    """What the clauses say about one parameter at each depth: ranges and alphabets."""

    length: dict[int, list[tuple[str, ast.expr]]] = field(default_factory=dict)
    value: dict[int, list[tuple[str, ast.expr]]] = field(default_factory=dict)
    alphabet: dict[int, str] = field(default_factory=dict)


@dataclass
class Job:
    """Everything a worker needs to generate the large tests of one problem."""

    problem_id: int
    slug: str
    signature: Signature
    validator: Validator
    comparison: dict
    solutions: list[str]
    statement: str = ""
    # The official examples: they give the width of rows no clause bounds (`points[i]`).
    examples: list[dict] = field(default_factory=list)


@dataclass
class Outcome:
    """The large tests of one problem, or why it has none; `size` is its stated maximum."""

    problem_id: int
    slug: str
    size: int | None
    tests: list[dict] = field(default_factory=list)
    reason: str | None = None
    largest: int = 0
    # Calibrated on the trusted solutions' runs of the kept tests (see limits.calibrate).
    limits: Limits | None = None


def _subject(node: ast.expr, params: set[str]) -> tuple[str, str, int] | None:
    """(parameter, "length" or "value", depth) of an expression a clause bounds, or None."""
    if _function(node) == "count":
        inner = node.args[0] if node.args else None
        if isinstance(inner, ast.Name) and inner.id in params:
            return inner.id, "length", 0
        return None
    kind = "value"
    if isinstance(node, ast.Attribute) and node.attr == "length":
        kind, node = "length", node.value
    depth = 0
    while isinstance(node, ast.Subscript):
        depth, node = depth + 1, node.value
    if isinstance(node, ast.Name):
        if node.id == _VALUES and kind == "value":
            return _VALUES, "value", 0
        if node.id in params:
            return node.id, kind, depth
    return None


def _function(node: ast.expr) -> str | None:
    """The name of the predicate a clause calls (`__within` reads `within`), or None."""
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
        return node.func.id.removeprefix("__")
    return None


def _free_of_index(node: ast.expr) -> bool:
    return not any(
        isinstance(n, ast.Name) and n.id.startswith(_INDEX_PREFIX) for n in ast.walk(node)
    )


_FLIP = {ast.Lt: ast.Gt, ast.LtE: ast.GtE, ast.Gt: ast.Lt, ast.GtE: ast.LtE, ast.Eq: ast.Eq}
_OPS = {ast.Lt: "<", ast.LtE: "<=", ast.Gt: ">", ast.GtE: ">=", ast.Eq: "=="}


def read_bounds(validator: Validator, params: list[str]) -> dict[str, _Bounds]:
    """The ranges, lengths and alphabets the clauses give each parameter (`__vals` for nodes)."""
    names = set(params)
    found: dict[str, _Bounds] = {}

    def add(subject: tuple[str, str, int], op: type, other: ast.expr) -> None:
        if op not in _OPS or not _free_of_index(other):
            return
        bucket = found.setdefault(subject[0], _Bounds())
        table = bucket.length if subject[1] == "length" else bucket.value
        table.setdefault(subject[2], []).append((_OPS[op], other))

    for clause in validator.clauses:
        # Hand-written clauses (manual.py) are functions with no tree to read bounds from.
        tree = getattr(clause, "tree", None)
        if isinstance(tree, ast.Compare):
            operands = [tree.left, *tree.comparators]
            for left, op, right in zip(operands, tree.ops, operands[1:], strict=False):
                if subject := _subject(left, names):
                    add(subject, type(op), right)
                if subject := _subject(right, names):
                    add(subject, _FLIP.get(type(op), type(op)), left)
        elif _function(tree) in ("within", "among") and len(tree.args) == 2:
            subject = _subject(tree.args[0], names)
            try:
                allowed = ast.literal_eval(tree.args[1])
            except ValueError:
                continue
            if subject and subject[1] == "value":
                letters = list(allowed)
                bucket = found.setdefault(subject[0], _Bounds())
                if letters and all(isinstance(c, str) and len(c) == 1 for c in letters):
                    bucket.alphabet[subject[2]] = "".join(sorted(set(letters)))
                elif letters and all(type(c) is int for c in letters):
                    # `among(nums[i], [0, 1])`: the validator drops what falls in a gap.
                    rules = bucket.value.setdefault(subject[2], [])
                    rules += [
                        (">=", ast.Constant(min(letters))),
                        ("<=", ast.Constant(max(letters))),
                    ]
    return found


def _range(
    rules: list[tuple[str, ast.expr]], values: dict, partial: int = 0
) -> tuple[int, int] | None:
    """The tightest integer range the rules allow, or None when a side is missing.

    With `partial`, rules naming a parameter not generated yet are left out and a missing
    lower side becomes 0 (or the upper side when below); at level 2, a missing upper side
    becomes the lower one too. This breaks the cycles of `1 <= k <= nums.length`,
    `a.length == b.length <= n` or `low <= high`, at the cost of some range.

    Raises:
        KeyError: when a side is missing and a rule refers to a parameter not generated yet.
    """
    low = high = None
    missing = None
    for op, node in rules:
        try:
            bound = _eval(node, values, {})
        except KeyError as error:
            # `k <= nums.length` bounds nums by k too: a side another rule gives needs no k.
            missing = error
            continue
        if isinstance(bound, bool) or not isinstance(bound, int):
            continue
        if op in ("<", "<="):
            bound -= op == "<"
            high = bound if high is None else min(high, bound)
        if op in (">", ">="):
            bound += op == ">"
            low = bound if low is None else max(low, bound)
        if op == "==":
            low = bound if low is None else max(low, bound)
            high = bound if high is None else min(high, bound)
    if missing is not None and (low is None or high is None):
        if low is None and high is not None and partial >= 1:
            low = min(0, high)
        elif high is None and low is not None and partial >= 2:
            high = low
        else:
            raise missing
    if low is None or high is None or low > high:
        return None
    return low, high


def stated_size(found: dict[str, _Bounds]) -> int | None:
    """The largest constant length upper bound of any parameter at depth 0, or None."""
    sizes = []
    for bucket in found.values():
        for op, node in bucket.length.get(0, []):
            if op in ("<", "<=", "==") and not any(isinstance(n, ast.Name) for n in ast.walk(node)):
                try:
                    sizes.append(_eval(node, {}, {}) - (op == "<"))
                except Exception:  # noqa: BLE001 - an odd bound gives no size
                    continue
    sizes = [s for s in sizes if isinstance(s, int)]
    return max(sizes) if sizes else None


def _length(
    found: _Bounds, depth: int, values: dict, fraction: float, cap: int, partial: int = 0
) -> int:
    span = _range(found.length.get(depth, []), values, partial)
    if span is None:
        raise Unfit("no stated length")
    low, high = span
    return max(low, min(high, cap, int(high * fraction)))


def _items(rng: random.Random, pattern: str, count: int, low: int, high: int) -> list[int]:
    if pattern in ("distinct", "increasing"):
        # A duplicate lets a double loop stop early (Contains Duplicate): none here.
        if high - low + 1 < count:
            raise _Skip
        items = rng.sample(range(low, high + 1), count)
        return sorted(items) if pattern == "increasing" else items
    if pattern == "equal":
        return [rng.randint(low, high)] * count
    if pattern == "alternating":
        return [low if k % 2 == 0 else high for k in range(count)]
    items = [rng.randint(low, high) for _ in range(count)]
    return sorted(items) if pattern == "sorted" else items


def _text(rng: random.Random, pattern: str, count: int, alphabet: str) -> str:
    codes = _items(rng, pattern, count, 0, len(alphabet) - 1)
    return "".join(alphabet[c] for c in codes)


class _Maker:
    """Generates one input for a pattern and a share of the maximum sizes."""

    def __init__(
        self,
        signature: Signature,
        found: dict[str, _Bounds],
        seed: str,
        examples: list[dict] | None = None,
    ):
        self.signature, self.found, self.rng = signature, found, random.Random(seed)
        self.examples = examples or []
        self.partial = 0
        self.sized = {
            name
            for bucket in found.values()
            for table in (bucket.length, bucket.value)
            for rules in table.values()
            for _, node in rules
            for name in (n.id for n in ast.walk(node) if isinstance(n, ast.Name))
        }

    def make(self, pattern: str, fraction: float) -> dict:
        """One input, every parameter generated once the ones its bounds name exist."""
        values: dict = {}
        pending = list(self.signature.params)
        self.partial = 0
        while pending:
            progress = False
            # In a cycle, a list takes its range first: `k <= nums.length` keeps k in nums.
            order = (
                sorted(pending, key=lambda p: p[1] in ("int", "bool")) if self.partial else pending
            )
            for name, kind in order:
                try:
                    values[name] = self.one(name, kind, values, pattern, fraction)
                except KeyError:
                    continue
                pending.remove((name, kind))
                progress = True
                if self.partial:
                    break
            if not progress and self.partial == 2:
                raise Unfit("the bounds of the parameters refer to each other")
            # A cycle: the next round leaves out the bounds naming missing parameters, a
            # missing lower side first, then a missing upper side too.
            self.partial = self.partial + 1 if not progress else 0
        return {name: values[name] for name, _ in self.signature.params}

    def value_range(self, name: str, depth: int, values: dict) -> tuple[int, int]:
        rules = self.found.get(name, _Bounds()).value.get(depth, [])
        span = _range(rules, values, self.partial)
        if span is None:
            raise Unfit(f"no stated range for the values of {name}")
        return span

    def one(self, name: str, kind: str, values: dict, pattern: str, fraction: float) -> object:
        bucket = self.found.get(name, _Bounds())
        rng = self.rng
        if kind == "int":
            low, high = self.value_range(name, 0, values)
            if name in self.sized:
                return max(low, min(high, int(high * fraction)))
            present = [
                x
                for v in values.values()
                if isinstance(v, list)
                for x in v[:1000]
                if isinstance(x, int) and low <= x <= high
            ]
            # A target taken from the input makes searches find something, not only miss.
            if present and pattern in ("sorted", "equal"):
                return rng.choice(present)
            return rng.randint(low, high)
        if kind == "bool":
            return rng.random() < 0.5
        if kind == "string":
            count = _length(bucket, 0, values, fraction, MAX_CHARS, self.partial)
            return _text(rng, pattern, count, self.alphabet(bucket, 0))
        if kind in ("list<int>", "ListNode", "TreeNode"):
            count = _length(bucket, 0, values, fraction, MAX_CELLS, self.partial)
            source, depth = (name, 1) if kind == "list<int>" else (_VALUES, 0)
            low, high = self.value_range(source, depth, values | {name: [0] * count})
            return _items(rng, pattern, count, low, high)
        if kind in ("list<string>", "list<list<int>>", "list<list<string>>"):
            return self.nested(name, kind, bucket, values, pattern, fraction)
        raise Unfit(f"no generator for the type {kind}")

    def example_width(self, name: str) -> int:
        """The width every row of the examples shares (`points[i] = [x, y]`).

        Raises:
            Unfit: when the examples give no width or several.
        """
        widths = {
            len(row)
            for example in self.examples
            for row in example["input"].get(name) or []
            if isinstance(row, list)
        }
        if len(widths) != 1:
            raise Unfit("no stated length")
        return widths.pop()

    def alphabet(self, bucket: _Bounds, depth: int) -> str:
        # `within(words, ...)` reads the whole list: any depth of the clause names the letters.
        letters = bucket.alphabet.get(depth) or next(iter(bucket.alphabet.values()), None)
        if not letters:
            raise Unfit("no stated alphabet")
        return letters

    def nested(
        self, name: str, kind: str, bucket: _Bounds, values: dict, pattern: str, fraction: float
    ) -> list:
        rows = _length(bucket, 0, values, fraction, MAX_CELLS, self.partial)
        cap = max(1, MAX_CELLS // rows)
        placeholder = values | {name: [[0]] * rows}
        if bucket.length.get(1) or kind == "list<list<string>>":
            width = _length(bucket, 1, placeholder, fraction, cap, self.partial)
        elif kind == "list<string>":
            # A list of strings with no stated length is a list of characters (`s[i]`).
            width = 1
        else:
            width = self.example_width(name)
        rng = self.rng
        if kind == "list<string>":
            letters = self.alphabet(bucket, 1)
            return [_text(rng, pattern, width, letters) for _ in range(rows)]
        if kind == "list<list<string>>":
            letters = self.alphabet(bucket, 2)
            return [list(_text(rng, pattern, width, letters)) for _ in range(rows)]
        placeholder = values | {name: [[0] * width] * rows}
        low, high = self.value_range(name, 2, placeholder)
        flat = _items(rng, pattern, rows * width, low, high)
        return [flat[r * width : (r + 1) * width] for r in range(rows)]


def _one_pair(names: tuple[str, str]):
    """A shape for Two Sum: distinct values, exactly one pair summing to the target, last.

    Every value but the last two is a multiple of 3 and those two are 1 more than one: only
    their sum is 2 more than a multiple of 3, so no other pair reaches the target, and a double
    loop has to try nearly every pair before it finds them.
    """
    items_name, target_name = names

    def shape(rng: random.Random, pattern: str, inputs: dict) -> dict:
        count = len(inputs[items_name])
        # Half of the range of the values keeps the target inside it too.
        span = max(abs(x) for x in inputs[items_name]) // 2 if count else 0
        multiples = range(-span // 3, span // 3 + 1)
        if count < 2 or len(multiples) < count:
            return inputs
        threes = [3 * m for m in rng.sample(multiples, count)]
        values = threes[:-2] + [threes[-2] + 1, threes[-1] + 1]
        if pattern in ("sorted", "increasing"):
            values.sort()
        return inputs | {items_name: values, target_name: values[-2] + values[-1]}

    return shape


def _half_window(names: tuple[str, str]):
    """A shape for a sliding window: the window covers half of the list.

    That size makes the most work for an answer that scans every window again (about n^2/4
    steps), where the share of the maximum the patterns give `k` leaves few windows to scan.
    """
    items_name, window_name = names

    def shape(rng: random.Random, pattern: str, inputs: dict) -> dict:
        return inputs | {window_name: max(1, len(inputs[items_name]) // 2)}

    return shape


# Problems whose promise no pattern meets by chance, or whose generated inputs would let a
# slow answer through: their generated inputs are reshaped.
SHAPES = {1: _one_pair(("nums", "target")), 239: _half_window(("nums", "k"))}


def _largest(inputs: dict) -> int:
    return max((len(v) for v in inputs.values() if isinstance(v, list | str)), default=0)


def candidates(job: Job) -> tuple[int | None, list[dict]]:
    """The stated size and the generated inputs the validator accepts, one per pattern at most.

    Raises:
        Unfit: when a parameter has no generator, size, range or alphabet.
    """
    found = read_bounds(job.validator, [n for n, _ in job.signature.params])
    size = stated_size(found)
    if size is None or size < MIN_SIZE:
        return size, []
    inputs, seen = [], set()
    rejected = None
    for pattern in PATTERNS + FALLBACK_PATTERNS:
        if pattern in FALLBACK_PATTERNS and inputs:
            break
        maker = _Maker(job.signature, found, f"{job.problem_id}-{pattern}", job.examples)
        for fraction in FRACTIONS:
            try:
                candidate = maker.make(pattern, fraction)
            except _Skip:
                continue
            if shape := SHAPES.get(job.problem_id):
                candidate = shape(maker.rng, pattern, candidate)
            rejected = job.validator.rejection(candidate)
            if rejected is None:
                key = json.dumps(candidate, sort_keys=True)
                if key not in seen:
                    seen.add(key)
                    inputs.append(candidate)
                break
    if not inputs:
        if rejected is None:
            raise Unfit("too few distinct values for the stated size")
        raise Unfit(f"every generated input breaks `{rejected}`")
    return size, inputs


def _agreed(job: Job, inputs: list[dict]) -> tuple[list[dict], str | None, Limits | None]:
    """The tests every trusted solution answers alike, why the others were left out, and the
    limits the trusted solutions need on them."""
    from .differential import run_solution

    if not job.solutions:
        return [], "no trusted solution", None
    tests = [{"input": i, "output": None} for i in inputs]
    runs = [
        run_solution(code, job.signature, tests, LIMIT_SECONDS, RUN_LIMIT_SECONDS)
        for code in job.solutions
    ]
    exact = {"mode": "exact"}
    # A checker accepts several answers: only identical ones show the solutions agree.
    comparison = exact if job.comparison.get("mode") == "checker" else job.comparison
    kept, reason, indices = [], None, []
    for k, test in enumerate(tests):
        results = [run["results"][k] if "results" in run else None for run in runs]
        if any(r is None or r["status"] != "ok" for r in results):
            failed = next((r for r in results if r is None or r["status"] != "ok"), None)
            reason = (
                "a trusted solution is too slow"
                if failed and failed["status"] == "timeout"
                else "a trusted solution fails on the generated input"
            )
            continue
        first = results[0]["output"]
        if not all(matches(r["output"], first, comparison) for r in results[1:]):
            reason = "the trusted solutions disagree"
            continue
        if job.validator.rejection(test["input"], first) is not None:
            reason = "the expected output breaks the constraints"
            continue
        kept.append({"input": test["input"], "output": first})
        indices.append(k)
    kept, dropped = bounds.drop_outside(job.statement, kept)
    if dropped:
        reason = "the expected output leaves the promised integer width"
    if kept and uniqueness.promises_unique(job.statement):
        outcome = uniqueness.check(job.problem_id, job.slug, job.statement, kept)
        if len(outcome.tests) < len(kept):
            reason = "the generated input breaks the uniqueness promise"
        kept = outcome.tests
    # Measured on every agreed test, a superset of the kept ones: the limit errs on the safe side.
    size = len(json.dumps(kept, separators=(",", ":")))
    return kept, reason, calibrate(runs, indices, size) if kept else None


# The jobs of a build, set before its workers are forked (see build._add_large).
PENDING: list[Job] = []


def generate_pending(index: int) -> Outcome:
    """`generate` on the job at `index` of PENDING, for a forked worker."""
    return generate(PENDING[index])


# The longest one problem may spend generating and validating its inputs. Every eligible
# problem takes seconds; a validator slower than linear took hours and held the whole build.
CANDIDATES_SECONDS = 120.0


class _Overtime(BaseException):
    """Raised by the timer of `_budget`; a BaseException, so that the validator's
    `except Exception` (a clause that fails to evaluate) does not swallow it."""


@contextmanager
def _budget(seconds: float):
    """Raise _Overtime once `seconds` have passed, in the main thread of a process only (a
    build's forked workers); elsewhere no timer can interrupt the work, so none is set."""
    if threading.current_thread() is not threading.main_thread():
        yield
        return

    def expire(*_: object) -> None:
        raise _Overtime

    previous = signal.signal(signal.SIGALRM, expire)
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        yield
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)


def generate(job: Job) -> Outcome:
    """The large tests of one problem (see the module docstring)."""
    found = read_bounds(job.validator, [n for n, _ in job.signature.params])
    try:
        with _budget(CANDIDATES_SECONDS):
            size, inputs = candidates(job)
    except Unfit as error:
        return Outcome(job.problem_id, job.slug, stated_size(found), reason=str(error))
    except _Overtime:
        reason = f"generating and validating the inputs takes over {CANDIDATES_SECONDS:g} s"
        return Outcome(job.problem_id, job.slug, stated_size(found), reason=reason)
    if not inputs:
        return Outcome(job.problem_id, job.slug, size, reason="stated size below 10^4")
    tests, reason, limits = _agreed(job, inputs)
    outcome = Outcome(
        job.problem_id, job.slug, size, tests, None if tests else reason, limits=limits
    )
    outcome.largest = max((_largest(t["input"]) for t in tests), default=0)
    return outcome


def encode(problem_id: int, tests: list[dict]) -> bytes:
    """The gzip-compressed `large.json.gz` content: a tests.json document of the large tests."""
    document = {"formatVersion": 1, "problemId": problem_id, "kind": "function", "tests": tests}
    text = json.dumps(document, separators=(",", ":")) + "\n"
    return gzip.compress(text.encode("utf-8"), compresslevel=9, mtime=0)


def decode(data: bytes) -> str:
    """The JSON text of a `large.json.gz` content."""
    return gzip.decompress(data).decode("utf-8")


def untrusted(problem: dict, validator: Validator, starter: str, entry: str) -> Outcome:
    """The outcome of a problem no trusted solution can give expected outputs for."""
    from .signature import parse_signature

    params = [name for name, _ in parse_signature(starter, entry).params]
    size = stated_size(read_bounds(validator, params))
    return Outcome(problem["id"], problem["slug"], size, reason="no trusted solution")
