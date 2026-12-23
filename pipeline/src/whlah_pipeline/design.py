"""Design problems (a class driven by a sequence of calls), built from doocs alone.

LeetCodeDataset holds no design problem, so their statement, metadata and Python solutions come
from the doocs README. The tests are the official examples plus sequences of calls generated
within the ranges the statement's constraints give; every doocs solution that reproduces the
examples runs them, and only the calls whose output they all agree on are kept (see
`design_main` in _runner.py). A call that breaks a precondition of the statement ("pop is only
called on a non-empty stack") makes a solution crash or the solutions disagree, so it is left out.
"""

import ast
import html
import json
import random
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

from . import sandbox
from .categories import categorize
from .comparison import FLOAT_TOLERANCE, REVIEWED
from .limits import calibrate
from .signature import Unconvertible, _convert, _identifier

TEST_LIMIT_SECONDS = 2.0
RUN_LIMIT_SECONDS = 140.0
# A generated sequence whose filtering takes longer is cut where it stands.
CANDIDATE_SECONDS = 8.0
# Sizes of the generated sequences (calls after the constructor), capped by the statement's
# "At most N calls"; the longest tests the speed of a solution, the short ones its edge cases.
SIZES = (1, 2, 3, 5, 8, 10, 15, 20, 30, 50, 80, 120, 200, 300, 500)
_RUNNER = Path(__file__).with_name("_runner.py")
_USAGE = re.compile(r"#[#\s]*Your (\w+) object will be instantiated and called as such:")
_CALL = re.compile(r"^#[#\s]*(?:\w+\s*=\s*)?obj\.(\w+)\(", re.M)
_FRONT = re.compile(r"\A---\n(.*?)\n---\n", re.S)
# doocs marks premium problems with a trailing lock that is not part of the LeetCode title.
TITLE = re.compile(
    r"^# \[(\d+)\. (.+?)(?: 🔒)?\]\(https://leetcode\.com/problems/([a-z0-9-]+)/?\)", re.M
)
_DESCRIPTION = re.compile(r"<!-- description:start -->(.*?)<!-- description:end -->", re.S)
# Methods that usually add to the structure: drawn more often so it is not mostly empty.
_GROWING = re.compile(
    r"^(add|push|put|insert|set|append|book|enqueue|record|offer|update|inc|write|store|hit|"
    r"visit|deposit|register|track|reserve|ping|post|follow|addNum|plant|rent|upload|change)",
    re.I,
)
# Within one line: a bullet's dash is no minus sign, and a range never spans two lines.
_NUMBER = r"-?\d+(?:\.\d+)?(?:[ \t]*[\^*+\-][ \t]*\d+)*"
_RANGE = re.compile(
    rf"({_NUMBER})[ \t]*(<=?)[ \t]*([A-Za-z_][\w.\[\]]*(?:[ \t]*,[ \t]*[A-Za-z_][\w.\[\]]*)*)"
    rf"[ \t]*(<=?)[ \t]*({_NUMBER})"
)
# "Returns a random element": no fixed expected output is right.
_RANDOM = re.compile(r"\brandom(?:ly)?\b", re.I)
_AT_MOST = re.compile(rf"[Aa]t most\s+({_NUMBER})\s+(?:total\s+)?calls")


@dataclass
class Design:
    """A design problem read from a doocs README."""

    id: int
    slug: str
    title: str
    difficulty: str
    tags: list[str]
    statement: str
    signature: dict
    examples: list[dict] = field(default_factory=list)


def is_design(readme: str) -> bool:
    """True when the README's Python solution is a class LeetCode drives by calls."""
    return bool(_USAGE.search(readme))


def _text(fragment: str) -> str:
    """Plain text of an HTML fragment of a statement, powers kept as `10^4`."""
    fragment = re.sub(r"<sup>\s*(.*?)\s*</sup>", r"^\1", fragment, flags=re.S)
    fragment = re.sub(r"<li>\s*", "- ", fragment)
    fragment = re.sub(r"<[^>]+>", "", fragment)
    lines = [line.rstrip() for line in html.unescape(fragment).replace("\xa0", " ").splitlines()]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def _number(text: str) -> float:
    tree = ast.parse(text.replace("^", "**").replace(" ", ""), mode="eval")
    allowed = (ast.Expression, ast.BinOp, ast.UnaryOp, ast.Constant, ast.operator, ast.unaryop)
    if not all(isinstance(n, allowed) for n in ast.walk(tree)):
        raise ValueError(text)
    return eval(compile(tree, "<constraint>", "eval"))  # only numbers and operators


def ranges(statement: str) -> dict[str, tuple[float, float]]:
    """The `lo <= name <= hi` ranges of the statement, by name (`key`, `word.length`, `nums[i]`)."""
    found = {}
    for lo, op_lo, names, op_hi, hi in _RANGE.findall(statement):
        try:
            low, high = _number(lo), _number(hi)
        except (ValueError, SyntaxError):
            continue
        low += op_lo == "<"
        high -= op_hi == "<"
        for name in names.split(","):
            found.setdefault(name.strip(), (low, high))
    return found


def max_calls(statement: str) -> int | None:
    """The statement's "At most N calls" bound, if it gives one."""
    bounds = []
    for text in _AT_MOST.findall(statement):
        try:
            bounds.append(int(_number(text)))
        except (ValueError, SyntaxError):
            continue
    return min(bounds) if bounds else None


def _method(func: ast.FunctionDef, constructor: bool) -> dict:
    args = func.args
    if args.vararg or args.kwarg or args.kwonlyargs:
        raise Unconvertible(f"{func.name} has variadic parameters")
    params = []
    for arg in args.args[1:]:
        if arg.annotation is None:
            raise Unconvertible(f"parameter {arg.arg} of {func.name} has no annotation")
        params.append({"name": _identifier(arg.arg), "type": _convert(arg.annotation)})
    if constructor:
        return {"params": params}
    if func.returns is None:
        if any(isinstance(n, ast.Return) and n.value is not None for n in ast.walk(func)):
            raise Unconvertible(f"method {func.name} has no return annotation")
        returns = "void"
    elif isinstance(func.returns, ast.Constant) and func.returns.value is None:
        returns = "void"
    else:
        returns = _convert(func.returns)
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", func.name):
        raise Unconvertible(f"method name {func.name} is not a valid identifier")
    return {"name": func.name, "params": params, "returns": returns}


def signature(readme: str, solutions: list[str]) -> dict:
    """The design signature: class and public methods from the usage comment, types from the
    annotations of the first solution that has them all.

    Raises:
        Unconvertible: when no solution gives every type, or a type is not in the schema.
    """
    usage = _USAGE.search(readme)
    if not usage:
        raise Unconvertible("not a design problem")
    class_name = usage.group(1)
    names = list(dict.fromkeys(_CALL.findall(readme[usage.end() :].split("```", 1)[0])))
    if not names:
        raise Unconvertible("the usage comment names no method")
    reason = "no doocs Python solution"
    for code in solutions:
        try:
            tree = ast.parse(code)
        except SyntaxError:
            continue
        cls = next(
            (n for n in tree.body if isinstance(n, ast.ClassDef) and n.name == class_name), None
        )
        if cls is None:
            reason = f"no class {class_name} in the solution"
            continue
        funcs = {n.name: n for n in cls.body if isinstance(n, ast.FunctionDef)}
        try:
            init = funcs.get("__init__")
            constructor = _method(init, True) if init else {"params": []}
            missing = [n for n in names if n not in funcs]
            if missing:
                raise Unconvertible(f"method {missing[0]} not found in the solution")
            methods = [_method(funcs[n], False) for n in names]
        except Unconvertible as error:
            reason = str(error)
            continue
        return {
            "kind": "design",
            "className": class_name,
            "constructor": constructor,
            "methods": methods,
        }
    raise Unconvertible(reason)


def _fits(value: object, type_: str) -> bool:
    if type_ == "int":
        return isinstance(value, int) and not isinstance(value, bool)
    if type_ == "float":
        return isinstance(value, int | float) and not isinstance(value, bool)
    if type_ == "bool":
        return isinstance(value, bool)
    if type_ == "string":
        return isinstance(value, str)
    if type_ in ("ListNode", "TreeNode"):
        return isinstance(value, list) and all(v is None or _fits(v, "int") for v in value)
    if type_.startswith("list<"):
        return isinstance(value, list) and all(_fits(v, type_[5:-1]) for v in value)
    return False


def _float_outputs(output: object, type_: str) -> object:
    """An expected output with the integers a float-returning call shows as `2` made floats."""
    if type_ == "float" and isinstance(output, int) and not isinstance(output, bool):
        return float(output)
    if type_.startswith("list<") and isinstance(output, list):
        return [_float_outputs(v, type_[5:-1]) for v in output]
    return output


def examples(statement: str, sig: dict) -> list[dict]:
    """The official examples of the statement written as operations, arguments and output."""
    specs = {m["name"]: m for m in sig["methods"]}
    decoder = json.JSONDecoder()
    found = []
    for start in re.finditer(r"\bInput\b:?", statement):
        try:
            rest = statement[start.end() :]
            ops, end = decoder.raw_decode(rest.lstrip())
            rest = rest.lstrip()[end:]
            args, end = decoder.raw_decode(rest.lstrip())
            rest = rest.lstrip()[end:]
            output_at = re.match(r"\s*Output\b:?", rest)
            if not output_at:
                continue
            output, _ = decoder.raw_decode(rest[output_at.end() :].lstrip())
        except ValueError:
            continue
        if not (
            isinstance(ops, list)
            and isinstance(args, list)
            and isinstance(output, list)
            and len(ops) == len(args) == len(output) >= 2
            and ops[0] == sig["className"]
            and all(op in specs for op in ops[1:])
        ):
            continue
        # LeetCode writes the arguments of a call without parameters as [null] at times.
        args = [
            [] if a == [None] and not specs.get(op, sig["constructor"])["params"] else a
            for op, a in zip(ops, args, strict=True)
        ]
        calls = [sig["constructor"], *(specs[op] for op in ops[1:])]
        if not all(
            isinstance(a, list)
            and len(a) == len(spec["params"])
            and all(_fits(v, p["type"]) for v, p in zip(a, spec["params"], strict=True))
            for a, spec in zip(args, calls, strict=True)
        ):
            continue
        output = [None] + [
            None if spec["returns"] == "void" else _float_outputs(out, spec["returns"])
            for out, spec in zip(output[1:], calls[1:], strict=True)
        ]
        found.append(
            {"input": {"operations": ops, "arguments": args}, "output": output, "official": True}
        )
    return found


class _Generator:
    """Draws calls whose arguments respect the statement's ranges, or the examples' ones."""

    def __init__(self, sig: dict, statement: str, official: list[dict], rng: random.Random):
        self.sig, self.rng = sig, rng
        self.ranges = ranges(statement)
        self.lower = "lowercase" in statement
        self.upper = "uppercase" in statement and not self.lower
        self.seen: dict[str, list] = {}
        specs = {m["name"]: m for m in sig["methods"]} | {sig["className"]: sig["constructor"]}
        for test in official:
            calls = zip(test["input"]["operations"], test["input"]["arguments"], strict=True)
            for op, args in calls:
                for value, param in zip(args, specs[op]["params"], strict=True):
                    self.seen.setdefault(param["name"], []).append(value)
        self.pools: dict[str, list] = {}

    def _values(self, name: str) -> list:
        """Flattened scalar values the examples give for a parameter."""
        out, stack = [], list(self.seen.get(name, []))
        while stack:
            v = stack.pop()
            if isinstance(v, list):
                stack.extend(v)
            elif v is not None:
                out.append(v)
        return out

    def _int_range(self, name: str, element: str) -> tuple[int, int]:
        for key in (element, name):
            if key in self.ranges:
                lo, hi = self.ranges[key]
                return int(lo), int(hi)
        values = [v for v in self._values(name) if isinstance(v, int | float)]
        if values:
            lo, hi = int(min(values)), int(max(values))
            return (min(lo, 0), max(hi * 2, hi + 5)) if lo >= 0 else (lo * 2, hi * 2 + 5)
        return 0, 20

    def _length(self, key: str, name: str, at_least: int = 0) -> int:
        if key in self.ranges:
            lo, hi = (int(v) for v in self.ranges[key])
        else:
            lengths = [len(v) for v in self.seen.get(name, []) if isinstance(v, list | str)]
            lo, hi = (min(lengths), max(lengths) * 2 + 2) if lengths else (1, 8)
        lo = max(lo, min(at_least, hi))
        cap = min(hi, self.rng.choice((lo + 3, lo + 10, lo + 40)))
        return self.rng.randint(lo, max(lo, cap))

    def _scalar(self, type_: str, name: str, element: str) -> object:
        if type_ == "bool":
            return self.rng.random() < 0.5
        if type_ == "string":
            if self.lower:
                alphabet = "abcdefghijklmnopqrstuvwxyz"
            elif self.upper:
                alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
            else:
                alphabet = "".join(sorted({c for v in self._values(name) for c in str(v)}))
                alphabet = alphabet or "abc"
            alphabet = alphabet[: self.rng.choice((2, 3, 5, len(alphabet)))]
            length = self._length(f"{name}.length", name)
            return "".join(self.rng.choice(alphabet) for _ in range(length))
        lo, hi = self._int_range(name, element)
        if hi < lo:
            lo, hi = hi, lo
        span = self.rng.choice((10, 100, hi - lo))
        value = self.rng.uniform(lo, min(hi, lo + span)) if type_ == "float" else None
        if value is not None:
            return round(value, 2)
        return self.rng.randint(lo, max(lo, min(hi, lo + span)))

    def value(self, type_: str, name: str, element: str = "", depth: int = 0) -> object:
        """One argument of type `type_` for the parameter `name`."""
        if type_.startswith("list<"):
            key = f"{name}.length" if depth == 0 else f"{name}[i].length"
            examples = [len(v) for v in self.seen.get(name, []) if isinstance(v, list)]
            length = self._length(key, name, max(examples, default=0) if depth == 0 else 0)
            inner = f"{name}[i]" if depth == 0 else f"{name}[i][j]"
            return [self.value(type_[5:-1], name, inner, depth + 1) for _ in range(length)]
        if type_ in ("ListNode", "TreeNode"):
            size = self._length(f"{name}.length", name)
            values = [self._scalar("int", name, "Node.val") for _ in range(size)]
            if type_ == "ListNode":
                return values
            return _bst(sorted(set(values))) if values else []
        # Reusing values (a key already put, a word of the constructor's dictionary, a node id
        # of its edges) is what makes most calls meaningful.
        pool = self.pools.setdefault(name, [])
        shared = self.pools.setdefault(f" {type_}", [])
        draw = self.rng.random()
        if type_ != "bool" and pool and draw < 0.5:
            return self.rng.choice(pool)
        if type_ != "bool" and shared and draw < 0.8:
            return self.rng.choice(shared)
        value = self._scalar(type_, name, element or f"{name}[i]")
        pool.append(value)
        shared.append(value)
        return value

    def sequence(self, calls: int) -> dict:
        """A constructor then `calls` method calls."""
        self.pools = {}
        methods = self.sig["methods"]
        weights = [2 if _GROWING.match(m["name"]) else 1 for m in methods]
        ops = [self.sig["className"]]
        args = [[self.value(p["type"], p["name"]) for p in self.sig["constructor"]["params"]]]
        for method in self.rng.choices(methods, weights, k=calls):
            ops.append(method["name"])
            args.append([self.value(p["type"], p["name"]) for p in method["params"]])
        return {"operations": ops, "arguments": args}


def _bst(values: list[int]) -> list:
    """Level-order encoding of the balanced search tree of sorted distinct `values`."""
    out, queue = [], [(0, len(values))]
    for lo, hi in queue:
        if lo >= hi:
            out.append(None)
            continue
        mid = (lo + hi) // 2
        out.append(values[mid])
        queue += [(lo, mid), (mid + 1, hi)]
    while out and out[-1] is None:
        out.pop()
    return out


def candidates(sig: dict, statement: str, official: list[dict], seed: int) -> list[dict]:
    """Generated call sequences, from one call to the statement's bound on calls."""
    rng = random.Random(seed)
    generator = _Generator(sig, statement, official, rng)
    bound = max_calls(statement)
    sizes = [s for s in SIZES if bound is None or s < bound] or [1]
    return [generator.sequence(size) for size in sizes for _ in range(2 if size <= 20 else 1)]


def parse(readme: str) -> Design:
    """Metadata, statement and signature-free parts of a design README.

    Raises:
        Unconvertible: when the README has no title line or description.
    """
    title = TITLE.search(readme)
    description = _DESCRIPTION.search(readme)
    if not title or not description:
        raise Unconvertible("the doocs README has no title or description")
    front = _FRONT.match(readme)
    meta = front.group(1) if front else ""
    difficulty = re.search(r"^difficulty:\s*(\w+)", meta, re.M)
    tags = re.findall(
        r"^\s+-\s+(.+?)\s*$", meta.split("tags:", 1)[1] if "tags:" in meta else "", re.M
    )
    return Design(
        id=int(title.group(1)),
        slug=title.group(3),
        title=title.group(2).strip(),
        difficulty=(difficulty.group(1) if difficulty else "medium").lower(),
        tags=list(dict.fromkeys(tags)),
        statement=_text(description.group(1)),
        signature={},
    )


@dataclass
class Outcome:
    """A converted design problem, or why it was left out."""

    problem: dict | None = None
    tests: dict | None = None
    statement: str = ""
    reason: str | None = None
    found: int = 0
    trusted: int = 0
    generated: int = 0


def convert(readme: str, solutions: list[str], format_version: int) -> Outcome:
    """problem.json and tests.json of one design problem from its doocs README and solutions."""
    try:
        design = parse(readme)
        sig = signature(readme, solutions)
    except Unconvertible as error:
        return Outcome(reason=f"design problem: {error}")
    if _RANDOM.search(design.statement):
        # A solution that draws the example's values by luck would be trusted, and its draws
        # would then be the only answers accepted.
        return Outcome(reason="design problem: the answers are random")
    official = examples(design.statement, sig)
    if not official:
        return Outcome(reason="design problem: no example in the operations format")
    returns = {m["returns"] for m in sig["methods"]}
    floats = any("float" in r for r in returns)
    job = {
        "kind": "design",
        "solutions": solutions,
        "className": sig["className"],
        "constructor": {
            "params": [p["type"] for p in sig["constructor"]["params"]],
            "returns": "void",
        },
        "methods": {
            m["name"]: {"params": [p["type"] for p in m["params"]], "returns": m["returns"]}
            for m in sig["methods"]
        },
        "official": official,
        "candidates": candidates(sig, design.statement, official, design.id),
        "tolerance": FLOAT_TOLERANCE if floats else None,
        "limit": TEST_LIMIT_SECONDS,
        "candidateSeconds": CANDIDATE_SECONDS,
    }
    outcome = sandbox.run([sys.executable, "-I", str(_RUNNER)], json.dumps(job), RUN_LIMIT_SECONDS)
    try:
        result = json.JSONDecoder().raw_decode(outcome.stdout.lstrip())[0]
    except ValueError:
        return Outcome(reason=f"design problem: {outcome.stopped or 'the run died'}")
    found, trusted = len(solutions), len(result["trusted"])
    if not trusted:
        return Outcome(
            reason="design problem: no doocs solution reproduces the official examples "
            "(unspecified outputs)",
            found=found,
        )
    generated = [
        {
            "input": {"operations": t["operations"], "arguments": t["arguments"]},
            "output": t["output"],
        }
        for t in result["tests"]
    ]
    tests = official + generated
    size = len(json.dumps(tests))
    # A reviewed design problem (379: get() hands out any free number) keeps its decided mode.
    comparison = (
        REVIEWED[design.slug][0]
        if design.slug in REVIEWED
        else {"mode": "float", "tolerance": FLOAT_TOLERANCE}
        if floats
        else {"mode": "exact"}
    )
    problem = {
        "formatVersion": format_version,
        "id": design.id,
        "slug": design.slug,
        "title": design.title,
        "difficulty": design.difficulty,
        "tags": design.tags,
        "categories": categorize(design.tags),
        "signature": sig,
        "comparison": comparison,
        "limits": calibrate(result["runs"], list(range(len(tests))), size).to_json(),
    }
    return Outcome(
        problem=problem,
        tests={
            "formatVersion": format_version,
            "problemId": design.id,
            "kind": "design",
            "tests": tests,
        },
        statement=design.statement,
        found=found,
        trusted=trusted,
        generated=len(generated),
    )
