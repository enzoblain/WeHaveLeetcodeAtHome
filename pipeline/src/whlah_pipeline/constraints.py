"""Constraint validators: parse a statement's Constraints section into checks of test inputs.

Everything is read from the statement at build time, without any network call. Each line that
the parser understands becomes a clause, a boolean Python expression over the parameters:

- comparison chains: `1 <= nums.length <= 10^4`, `-10^9 <= nums[i] <= 10^9`, `1 <= m, n <= 300`;
- definitions: `m == grid.length`, `edges[i] = [ai, bi]`, `The number of nodes in the list is n`;
- phrases: `... is in the range [a, b]`, `s consists of lowercase English letters`,
  `grid[i][j] is either 0 or 1`, `nums is sorted in ascending order`, `All the values of nums
  are unique`.

Index variables (`i`, `j`, `k`) range over every position, so a clause holds when it holds for
every element. A clause that rejects an official example, or cannot be evaluated on one, is
discarded: what is left always accepts every official example.
"""

import ast
import copy
import json
import re
import string
from collections.abc import Callable
from dataclasses import dataclass, field

from .signature import Signature

_SECTION = re.compile(
    r"^\s*Constraints:\s*$(.*?)(?=^\s*(?:Follow[- ]?up|Note)\b|\Z)", re.M | re.S | re.I
)
_INDEX = ("i", "j", "k")
# Index variables are renamed with this prefix so that a parameter called `k` stays a parameter.
_INDEX_PREFIX = "__idx_"
_NODE_INDEX = "__n"
_VALUES = "__vals"
_OPERATOR = re.compile(r"(<=|>=|==|!=|<|>)")
_NUMBER = re.compile(r"(?<![\w.])(\d+)(?![\w.])")
_NODE_VAL = re.compile(r"\bnode\.val\b", re.I)
_RANGE = re.compile(
    r"^(.+?)\s+(?:is|are|will\s+be)\s+(?:an\s+integer\s+)?(?:in\s+)?the\s+(?:inclusive\s+)?"
    r"range\s+\[(.+),(.+)\]$"
)
_NODE_COUNT = re.compile(r"^the number of nodes in .*?\b(?:list|tree|graph)s?\b", re.I)
_NODE_COUNT_RANGE = re.compile(r"\b(?:is|will be) (?:in )?the range \[(.+),(.+)\]$")
_NODE_COUNT_NAME = re.compile(r"\bis ([A-Za-z_]\w*)$")
_DEFINITION = re.compile(r"^([A-Za-z_]\w*(?:\[[ijk]\])+)\s*=\s*[\[(](.+)[\])]$")
_CHARSET = re.compile(
    r"^(.+?)\s+(?:only\s+)?(?:consists?|contains?)\s+(?:only\s+)?(?:of\s+)?(?:only\s+)?(.+?)"
    r"(?:\s+only)?$"
)
_IS_CHAR = re.compile(r"^(.+?)\s+is\s+an?\s+((?:lowercase|uppercase)\s+(?:English\s+)?letter)$")
_MEMBER = re.compile(r"^(.+?)\s+is\s+(?:either\s+)?(.+?,?\s+or\s+.+)$")
_SORTED = re.compile(
    r"^(.+?)\s+is\s+(?:sorted\s+in\s+(?:an?\s+)?(.+?)\s+order|(?:an?\s+)?(strictly increasing|"
    r"strictly decreasing|non-decreasing|non-increasing)(?:\s+array)?)$"
)
_PARITY = re.compile(r"^(.+?)\s+is\s+(even|odd)$")
_UNIQUE = re.compile(
    r"^(?:all\s+)?(?:the\s+)?(?:\w+\s+)?(?:(of|in)\s+(?:the\s+)?)?(\S+)\s+(are|is)\s+"
    r"(?:unique|distinct)$|^(\S+)\s+contains\s+distinct\s+\w+$",
    re.I,
)
_ORDERS = {
    "non-decreasing": "<=",
    "nondecreasing": "<=",
    "ascending": "<=",
    "increasing": "<=",
    "strictly increasing": "<",
    "non-increasing": ">=",
    "descending": ">=",
    "decreasing": ">=",
    "strictly decreasing": ">",
}
_CHARACTERS = {
    "lowercase letters": string.ascii_lowercase,
    "lowercase letter": string.ascii_lowercase,
    "uppercase letter": string.ascii_uppercase,
    "lowercase": string.ascii_lowercase,
    "uppercase letters": string.ascii_uppercase,
    "uppercase": string.ascii_uppercase,
    "letters": string.ascii_letters,
    "digits": string.digits,
    "spaces": " ",
    "space": " ",
}
_FILLER = re.compile(r"\b(?:english|only|the|characters?|small)\b", re.I)


@dataclass
class Clause:
    """One readable constraint: `text` is its normalized expression, `tree` its parsed form."""

    text: str
    tree: ast.expr

    def holds(self, values: dict) -> bool:
        """Whether the clause holds for every binding of its index variables.

        Raises:
            Exception: whatever evaluating the expression raises (a malformed input, or a
                clause the parser misread).
        """
        return _holds(self.tree, values, {})


@dataclass
class Validator:
    """The clauses of a problem, built by `build_validator`."""

    clauses: list[Clause]
    node_params: list[str] = field(default_factory=list)

    def rejection(self, inputs: dict) -> str | None:
        """The text of the first clause that `inputs` breaks, or None when every clause holds.

        A clause that fails to evaluate on these inputs does not reject them: only a definite
        violation does.
        """
        values = _values(inputs, self.node_params)
        for clause in self.clauses:
            try:
                if not clause.holds(values):
                    return clause.text
            except Exception:  # noqa: BLE001 - malformed inputs must not stop the build
                continue
        return None


@dataclass
class Parsed:
    """What `build_validator` read from a statement.

    `validator` is None when nothing usable was read, with the reason in `unreadable`.
    `discarded` holds the clauses dropped because an official example breaks them.
    """

    validator: Validator | None
    unreadable: str | None = None
    lines: int = 0
    unread_lines: int = 0
    discarded: list[str] = field(default_factory=list)


def _values(inputs: dict, node_params: list[str]) -> dict:
    values = dict(inputs)
    values[_VALUES] = [v for name in node_params for v in inputs.get(name) or [] if v is not None]
    return values


def _count(nodes: list) -> int:
    return sum(v is not None for v in nodes)


def _within(text: object, allowed: str) -> bool:
    if isinstance(text, list):
        return all(_within(item, allowed) for item in text)
    return isinstance(text, str) and all(c in allowed for c in text)


def _ordered(items: list, op: str) -> bool:
    compare = _COMPARE[op]
    return all(compare(a, b) for a, b in zip(items, items[1:], strict=False))


def _unique(items: list) -> bool:
    keys = [json.dumps(x) for x in items if x is not None]
    return len(keys) == len(set(keys))


_COMPARE: dict[str, Callable[[object, object], bool]] = {
    "<=": lambda a, b: a <= b,
    "<": lambda a, b: a < b,
    ">=": lambda a, b: a >= b,
    ">": lambda a, b: a > b,
}
_FUNCTIONS: dict[str, Callable] = {
    "len": len,
    "sum": sum,
    "min": min,
    "max": max,
    "abs": abs,
    "__count": _count,
    "__within": _within,
    "__ordered": _ordered,
    "__unique": _unique,
}
_AGGREGATES = ("sum", "max", "min")
_BINARY = {
    ast.Add: lambda a, b: a + b,
    ast.Sub: lambda a, b: a - b,
    ast.Mult: lambda a, b: a * b,
    ast.Div: lambda a, b: a / b,
    ast.FloorDiv: lambda a, b: a // b,
    ast.Mod: lambda a, b: a % b,
    ast.Pow: lambda a, b: a**b,
}
_RELATION = {
    ast.Lt: lambda a, b: a < b,
    ast.LtE: lambda a, b: a <= b,
    ast.Gt: lambda a, b: a > b,
    ast.GtE: lambda a, b: a >= b,
    ast.Eq: lambda a, b: a == b,
    ast.NotEq: lambda a, b: a != b,
    ast.In: lambda a, b: a in b,
}


def _eval(node: ast.expr, values: dict, env: dict) -> object:
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.Name):
        return env[node.id] if node.id in env else values[node.id]
    if isinstance(node, ast.Attribute) and node.attr == "length":
        return len(_eval(node.value, values, env))
    if isinstance(node, ast.Subscript):
        return _eval(node.value, values, env)[_eval(node.slice, values, env)]
    if isinstance(node, ast.BinOp) and type(node.op) in _BINARY:
        return _BINARY[type(node.op)](_eval(node.left, values, env), _eval(node.right, values, env))
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -_eval(node.operand, values, env)
    if isinstance(node, ast.Tuple | ast.List):
        return [_eval(e, values, env) for e in node.elts]
    if _is_aggregate(node):
        return _FUNCTIONS[node.func.id](_collect(node.args[0], values, env))
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
        return _FUNCTIONS[node.func.id](*(_eval(a, values, env) for a in node.args))
    if isinstance(node, ast.Compare):
        left = _eval(node.left, values, env)
        for op, right_node in zip(node.ops, node.comparators, strict=True):
            right = _eval(right_node, values, env)
            if not _RELATION[type(op)](left, right):
                return False
            left = right
        return True
    if isinstance(node, ast.BoolOp) and isinstance(node.op, ast.And):
        return all(_eval(v, values, env) for v in node.values)
    raise ValueError(f"unsupported expression {ast.unparse(node)}")


def _is_aggregate(node: ast.AST) -> bool:
    """`sum(nums[i].length)`: an aggregate over every binding of the index variables inside."""
    return (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id in _AGGREGATES
        and len(node.args) == 1
        and _free(node.args[0], {}, inside=True) is not None
    )


def _collect(node: ast.expr, values: dict, env: dict) -> list:
    found = _free(node, env)
    if found is None:
        return [_eval(node, values, env)]
    sequence, variable = found
    return [
        item
        for position in range(len(_eval(sequence, values, env)))
        for item in _collect(node, values, env | {variable: position})
    ]


def _free(node: ast.AST, env: dict, inside: bool = False) -> tuple[ast.expr, str] | None:
    """The first subscript indexed by an unbound index variable, as (sequence, variable).

    Aggregates bind their own variables, so they are not searched unless `inside` is set.
    """
    if not inside and _is_aggregate(node):
        return None
    if isinstance(node, ast.Subscript):
        found = _free(node.value, env, inside)
        if found:
            return found
        index = node.slice
        if (
            isinstance(index, ast.Name)
            and index.id.startswith(_INDEX_PREFIX)
            and index.id not in env
        ):
            return node.value, index.id
    for child in ast.iter_child_nodes(node):
        found = _free(child, env, inside)
        if found:
            return found
    return None


def _holds(node: ast.expr, values: dict, env: dict) -> bool:
    found = _free(node, env)
    if found is None:
        return bool(_eval(node, values, env))
    sequence, variable = found
    return all(
        _holds(node, values, env | {variable: position})
        for position in range(len(_eval(sequence, values, env)))
    )


def _number(match: re.Match) -> str:
    """Restore the exponents that the statement's superscripts lost (`104` is 10^4)."""
    digits = match.group(1)
    if len(digits) == 3 and digits.startswith("10") and digits[2] in "3456789":
        return f"10**{digits[2]}"
    if len(digits) == 4 and digits.startswith("10") and 10 <= int(digits[2:]) <= 30:
        return f"10**{digits[2:]}"
    if (
        len(digits) == 3
        and digits[0] == "2"
        and (10 <= int(digits[1:]) <= 32 or digits in ("263", "264"))
    ):
        return f"2**{digits[1:]}"
    return digits


def _normalize(line: str) -> str:
    text = line.strip().strip("`").rstrip(".").strip()
    for old, new in (("≤", "<="), ("≥", ">="), ("≠", "!="), ("×", "*"), ("−", "-"), ("`", "")):
        text = text.replace(old, new)
    text = text.replace("&lt;", "<").replace("&gt;", ">")
    text = _NODE_VAL.sub(f"{_VALUES}[{_NODE_INDEX}]", text)
    text = text.replace("^", "**")
    return _NUMBER.sub(_number, text)


def _expression(text: str, index: tuple[str, ...]) -> ast.expr:
    """Parse `text` as an expression, renaming index variables; raises ValueError."""
    try:
        tree = ast.parse(text.strip(), mode="eval").body
    except SyntaxError as error:
        raise ValueError(f"cannot parse {text!r}") from error
    for node in ast.walk(tree):
        # Only a subscript makes `k` an index: elsewhere it is a parameter or a defined name.
        if isinstance(node, ast.Subscript) and isinstance(node.slice, ast.Name):
            if node.slice.id in index or node.slice.id == _NODE_INDEX:
                node.slice.id = _INDEX_PREFIX + node.slice.id
    return tree


def _top_level_split(text: str) -> list[str]:
    """Split `text` on the commas outside brackets and parentheses."""
    pieces, depth, start = [], 0, 0
    for position, char in enumerate(text):
        if char in "[(":
            depth += 1
        elif char in "])":
            depth -= 1
        elif char == "," and depth == 0:
            pieces.append(text[start:position])
            start = position + 1
    return [p for p in (*pieces, text[start:]) if p.strip()]


def _chains(text: str, index: tuple[str, ...]) -> list[list]:
    """Split `a <= x, y < b` into chains [term, op, term, ...], one per comma-separated term."""
    if re.search(r"\b(?:or|and|if|where|for)\b", text):
        raise ValueError("a sentence, not a chain")
    parts = _OPERATOR.split(text)
    if len(parts) < 3:
        raise ValueError("no comparison")
    terms = [p.strip() for p in parts[0::2]]
    ops = parts[1::2]
    pieces = [_top_level_split(t) for t in terms]
    with_commas = [n for n, p in enumerate(pieces) if len(p) > 1]
    if len(with_commas) > 1:
        raise ValueError("several comma-separated terms")
    variants = [terms]
    if with_commas:
        n = with_commas[0]
        variants = [terms[:n] + [piece] + terms[n + 1 :] for piece in pieces[n]]
    chains = []
    for variant in variants:
        chain: list = [_expression(variant[0], index)]
        for op, term in zip(ops, variant[1:], strict=True):
            chain += [op, _expression(term, index)]
        chains.append(chain)
    return chains


def _compare(chain: list) -> ast.expr:
    ops = {"<=": ast.LtE, ">=": ast.GtE, "==": ast.Eq, "!=": ast.NotEq, "<": ast.Lt, ">": ast.Gt}
    return ast.Compare(left=chain[0], ops=[ops[o]() for o in chain[1::2]], comparators=chain[2::2])


def _names(tree: ast.AST) -> set[str]:
    return {
        n.id
        for n in ast.walk(tree)
        if isinstance(n, ast.Name) and not n.id.startswith(_INDEX_PREFIX)
    } - set(_FUNCTIONS)


class _Substitute(ast.NodeTransformer):
    def __init__(self, aliases: dict[str, ast.expr]):
        self.aliases = aliases

    def visit_Name(self, node: ast.Name) -> ast.expr:  # noqa: N802
        if node.id in self.aliases:
            return self.visit(copy.deepcopy(self.aliases[node.id]))
        return node


def _characters(description: str) -> str:
    """The characters a `consists of` description allows; raises ValueError when unknown."""
    allowed = ""
    for raw in re.split(r",|\band\b|\bor\b|/", description):
        part = " ".join(raw.split())
        part = " ".join(_FILLER.sub(" ", part).split())
        if not re.fullmatch(r"'.'|\".\"", part):
            part = part.lower().replace("-", "")
        if not part:
            continue
        quoted = re.fullmatch(r"'(.)'|\"(.)\"", part)
        if quoted:
            allowed += quoted.group(1) or quoted.group(2)
        elif part in _CHARACTERS or part.rstrip("s") + "s" in _CHARACTERS:
            allowed += _CHARACTERS.get(part) or _CHARACTERS[part.rstrip("s") + "s"]
        elif part.endswith(" letters") and part[: -len(" letters")] in _CHARACTERS:
            allowed += _CHARACTERS[part[: -len(" letters")]]
        else:
            raise ValueError(f"unknown characters {part!r}")
    if not allowed:
        raise ValueError("no characters")
    return allowed


def _subjects(text: str) -> list[str]:
    return [s for s in re.split(r",\s*(?:and\s+)?|\s+and\s+", text.strip()) if s]


class _Reader:
    """Turns the lines of one Constraints section into clause expressions."""

    def __init__(self, signature: Signature):
        self.params = {n for n, _ in signature.params}
        self.node_params = [n for n, t in signature.params if t in ("ListNode", "TreeNode")]
        self.index = tuple(v for v in _INDEX if v not in self.params)
        self.aliases: dict[str, ast.expr] = {}

    def known(self, tree: ast.AST) -> bool:
        names = _names(tree) - {_VALUES}
        return names <= self.params | set(self.aliases)

    def subject(self, text: str) -> ast.expr:
        lowered = text.lower()
        if self.node_params and re.fullmatch(
            r"(?:the\s+)?(?:values?\s+(?:of|in)\s+)?(?:the\s+)?(?:tree|list|linked list|nodes?)"
            r"|(?:the\s+)?(?:values\s+)?node\.val",
            lowered,
        ):
            return _expression(_VALUES, self.index)
        return _expression(_normalize(text), self.index)

    def phrase(self, line: str) -> list[ast.expr]:
        """Clauses of a sentence-like line; raises ValueError when it is not understood."""
        text = line.strip().rstrip(".").strip()
        if _NODE_COUNT.match(text):
            counts = [f"__count({p})" for p in self.node_params]
            if not counts:
                raise ValueError("node count without a node parameter")
            bounds = _NODE_COUNT_RANGE.search(text)
            if bounds:
                low, high = (_normalize(b) for b in bounds.groups())
                return [_expression(f"{low} <= {c} <= {high}", self.index) for c in counts]
            name = _NODE_COUNT_NAME.search(text)
            if name and name.group(1) not in self.params:
                self.aliases.setdefault(name.group(1), _expression(counts[0], self.index))
                return []
            raise ValueError("unread node count")
        found = _RANGE.match(text)
        if found:
            subject, low, high = (_normalize(g) for g in found.groups())
            return [_compare(c) for c in _chains(f"{low} <= {subject} <= {high}", self.index)]
        found = _IS_CHAR.match(text) or _CHARSET.match(text)
        if found:
            allowed = _characters(found.group(2))
            return [
                ast.Call(
                    func=ast.Name("__within"),
                    args=[self.subject(s), ast.Constant(allowed)],
                    keywords=[],
                )
                for s in _subjects(found.group(1))
            ]
        found = _SORTED.match(text)
        if found:
            order = _ORDERS[(found.group(2) or found.group(3)).lower()]
            return [
                ast.Call(
                    func=ast.Name("__ordered"),
                    args=[self.subject(found.group(1)), ast.Constant(order)],
                    keywords=[],
                )
            ]
        found = _UNIQUE.match(text)
        if found:
            subject = found.group(2) or found.group(4)
            if found.group(2) and not found.group(1) and found.group(3).lower() == "are":
                # `points[i] are unique` speaks of the points, not of the coordinates of one;
                # `the values of nums[i] are unique` and `graph[i] is unique` speak of the
                # values inside each nums[i] or graph[i].
                subject = re.sub(r"(?:\[[ijk]\])+$", "", subject)
            subject = self.subject(subject)
            return [ast.Call(func=ast.Name("__unique"), args=[subject], keywords=[])]
        found = _PARITY.match(text)
        if found:
            remainder = 0 if found.group(2) == "even" else 1
            return [_expression(f"({_normalize(found.group(1))}) % 2 == {remainder}", self.index)]
        found = _MEMBER.match(text)
        if found:
            options = [o.strip() for o in re.split(r",\s*or\s+|,|\s+or\s+", found.group(2))]
            members = [ast.literal_eval(o) for o in options if o]
            return [
                ast.Compare(
                    left=self.subject(s),
                    ops=[ast.In()],
                    comparators=[ast.Tuple([ast.Constant(m) for m in members])],
                )
                for s in _subjects(found.group(1))
            ]
        raise ValueError("unknown sentence")

    def define(self, line: str) -> bool:
        """Record `edges[i] = [ai, bi]`; True when the line is such a definition."""
        found = _DEFINITION.match(_normalize(line))
        if not found:
            return False
        base = found.group(1)
        for position, name in enumerate(n.strip() for n in found.group(2).split(",")):
            if re.fullmatch(r"[A-Za-z_]\w*", name) and name not in self.params:
                self.aliases.setdefault(name, _expression(f"{base}[{position}]", self.index))
        return True

    def learn(self, chains: list[list]) -> bool:
        """Turn `m == grid.length` into an alias; True when a new alias was learned."""
        learned = False
        for chain in chains:
            for n in range(1, len(chain), 2):
                if chain[n] != "==":
                    continue
                for name_side, other in (
                    (chain[n - 1], chain[n + 1]),
                    (chain[n + 1], chain[n - 1]),
                ):
                    if (
                        isinstance(name_side, ast.Name)
                        and name_side.id not in self.params
                        and name_side.id not in self.aliases
                        and not name_side.id.startswith(_INDEX_PREFIX)
                        and self.known(other)
                    ):
                        self.aliases[name_side.id] = other
                        learned = True
        return learned


def section(statement: str) -> list[str] | None:
    """The non-empty lines of the Constraints section, or None when there is none."""
    found = _SECTION.search(statement)
    if not found:
        return None
    return [line.strip() for line in found.group(1).splitlines() if line.strip()]


def _read(lines: list[str], signature: Signature) -> tuple[list[ast.expr], int, _Reader]:
    """Parse every line; return (clause trees, number of unread lines, reader)."""
    reader = _Reader(signature)
    chains_of: dict[int, list[list]] = {}
    phrases: dict[int, list[ast.expr]] = {}
    unread = 0
    node_val = re.compile(rf"\b(?:{'|'.join(reader.node_params) or '(?!)'})\.val\b")
    for n, line in enumerate(lines):
        line = node_val.sub("Node.val", line)
        if reader.define(line):
            continue
        try:
            chains_of[n] = _chains(_normalize(line), reader.index)
            continue
        except ValueError:
            pass
        try:
            phrases[n] = reader.phrase(line)
        except (ValueError, SyntaxError, KeyError):
            unread += 1
    while any(reader.learn(chains) for chains in chains_of.values()):
        pass
    trees = []
    substitute = _Substitute(reader.aliases)
    for n in sorted(chains_of.keys() | phrases.keys()):
        candidates = [_compare(c) for c in chains_of.get(n, [])] + phrases.get(n, [])
        readable = False
        for tree in candidates:
            tree = substitute.visit(tree)
            if not reader.known(tree):
                continue
            if _is_definition(tree):
                readable = True
                continue
            trees.append(ast.fix_missing_locations(tree))
            readable = True
        if not readable and n in chains_of:
            unread += 1
    return trees, unread, reader


def _is_definition(tree: ast.expr) -> bool:
    """A chain left as `x == x` once its alias is substituted checks nothing."""
    return (
        isinstance(tree, ast.Compare)
        and len(tree.ops) == 1
        and isinstance(tree.ops[0], ast.Eq)
        and ast.dump(tree.left) == ast.dump(tree.comparators[0])
    )


def build_validator(statement: str, signature: Signature, examples: list[dict]) -> Parsed:
    """Read the Constraints section of `statement` into a validator checked on `examples`.

    `examples` are the official tests; a clause that rejects one of them, or cannot be
    evaluated on one, is discarded. Without official examples nothing can be checked, so no
    validator is built.
    """
    lines = section(statement)
    if lines is None:
        return Parsed(None, "no Constraints section")
    trees, unread, reader = _read(lines, signature)
    parsed = Parsed(None, lines=len(lines), unread_lines=unread)
    if not examples:
        parsed.unreadable = "no official example to check the constraints against"
        return parsed
    inputs = [_values(e["input"], reader.node_params) for e in examples]
    clauses = []
    for tree in trees:
        text = ast.unparse(tree).replace(_INDEX_PREFIX, "")
        text = text.replace(f"{_VALUES}[{_NODE_INDEX}]", "Node.val").replace("__", "")
        clause = Clause(text, tree)
        try:
            accepted = all(clause.holds(values) for values in inputs)
        except Exception:  # noqa: BLE001 - a misread clause can fail in any way
            accepted = False
        if accepted:
            clauses.append(clause)
        else:
            parsed.discarded.append(clause.text)
    if not clauses:
        parsed.unreadable = "no constraint line could be read"
        return parsed
    parsed.validator = Validator(clauses, reader.node_params)
    return parsed


def apply(validator: Validator, tests: list[dict]) -> tuple[list[dict], list[str]]:
    """Split `tests` into (kept, broken clause of each rejected test); official ones are kept."""
    kept, rejected = [], []
    for test in tests:
        reason = None if test.get("official") else validator.rejection(test["input"])
        if reason is None:
            kept.append(test)
        else:
            rejected.append(reason)
    return kept, rejected
