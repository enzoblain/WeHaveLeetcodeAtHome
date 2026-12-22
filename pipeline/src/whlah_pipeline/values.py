"""Parse the dataset's textual tests and check values against the neutral types."""

import ast
import math
import re

from .signature import Signature

_INT_LIMIT = 2**63
# A float carries every integer below 2^53 exactly.
_EXACT_FLOAT = 2**53
_NUMERIC = re.compile(r"-?[0-9]{1,18}")
_HELPERS = {"list_node", "tree_node"}
_COMPARATORS = {"is_same_list", "is_same_tree"}


def normalize(value: object, type_: str) -> object:
    """Return `value` in the normalized JSON encoding of `type_`.

    Raises:
        ValueError: if the value does not fit the type.
    """
    if value is None and type_ in ("ListNode", "TreeNode"):
        # The dataset writes an empty list or tree as None.
        return []
    if type_ == "int":
        # Some dataset answers are written as a float (32.0) or a numeric string ("16").
        if isinstance(value, float) and value.is_integer() and abs(value) < _EXACT_FLOAT:
            value = int(value)
        elif isinstance(value, str) and _NUMERIC.fullmatch(value):
            value = int(value)
        if isinstance(value, int) and not isinstance(value, bool) and abs(value) < _INT_LIMIT:
            return value
    elif type_ == "float":
        if isinstance(value, int | float) and not isinstance(value, bool):
            if math.isfinite(value):
                return float(value)
    elif type_ == "bool":
        if isinstance(value, bool):
            return value
    elif type_ == "string":
        if isinstance(value, str):
            return value
    elif type_ == "ListNode":
        if isinstance(value, list):
            return [normalize(v, "int") for v in value]
    elif type_ == "TreeNode":
        if isinstance(value, list):
            nodes = [None if v is None else normalize(v, "int") for v in value]
            while nodes and nodes[-1] is None:
                nodes.pop()
            if not nodes or nodes[0] is not None:
                return nodes
    elif type_.startswith("list<"):
        # Some dataset answers hold tuples where the solution returns lists.
        if isinstance(value, list | tuple):
            return [normalize(v, type_[5:-1]) for v in value]
    raise ValueError(f"{value!r} is not a {type_}")


class _Unwrap(ast.NodeTransformer):
    """Replace list_node(x) and tree_node(x) helper calls by their literal argument x."""

    def visit_Call(self, node: ast.Call) -> ast.AST:  # noqa: N802
        if isinstance(node.func, ast.Name) and node.func.id in _HELPERS and len(node.args) == 1:
            return self.visit(node.args[0])
        return self.generic_visit(node)


def _literal(node: ast.expr) -> object:
    return ast.literal_eval(_Unwrap().visit(node))


def parse_assert(statement: ast.stmt, signature: Signature) -> dict:
    """Turn one `assert` of the dataset's `check(candidate)` function into a normalized test.

    An in-place problem's asserts all expect None: its test gets no `output`, which the build
    computes from trusted solutions (see inplace.py).

    Accepted forms: `assert candidate(a=1, b=2) == expected` and
    `assert is_same_list(candidate(...), list_node(expected))` (also `is_same_tree`).

    Raises:
        ValueError: if the statement has another form, is not made of literals, names the wrong
            parameters or holds a mistyped value.
    """
    if not isinstance(statement, ast.Assert):
        raise ValueError("not an assert")
    test = statement.test
    if isinstance(test, ast.Compare) and len(test.ops) == 1 and isinstance(test.ops[0], ast.Eq):
        call, expected = test.left, test.comparators[0]
    elif isinstance(test, ast.Call) and getattr(test.func, "id", "") in _COMPARATORS:
        if len(test.args) != 2:
            raise ValueError("unexpected comparison helper call")
        call, expected = test.args
    else:
        raise ValueError("assert is not an equality check")
    if not (isinstance(call, ast.Call) and getattr(call.func, "id", "") == "candidate"):
        raise ValueError("assert does not call candidate directly")
    try:
        given = {k.arg[0].lower() + k.arg[1:]: _literal(k.value) for k in call.keywords}
        output = _literal(expected)
    except (ValueError, SyntaxError, MemoryError, RecursionError) as error:
        raise ValueError(f"not a Python literal: {error}") from error
    if call.args or list(given) != [n for n, _ in signature.params]:
        raise ValueError("arguments do not match the signature")
    inputs = {n: normalize(given[n], t) for n, t in signature.params}
    if signature.mutates:
        return {"input": inputs}
    return {"input": inputs, "output": normalize(output, signature.returns)}


def parse_tests(source: str, signature: Signature) -> tuple[list[dict], list[str]]:
    """Convert every assert of a dataset `test` string; return (tests, reasons of dropped ones)."""
    try:
        module = ast.parse(source)
    except SyntaxError as error:
        raise ValueError(f"test code does not parse: {error.msg}") from error
    check = next(
        (n for n in module.body if isinstance(n, ast.FunctionDef) and n.name == "check"), None
    )
    if check is None:
        raise ValueError("no check function")
    tests, dropped = [], []
    for statement in check.body:
        try:
            tests.append(parse_assert(statement, signature))
        except ValueError as error:
            dropped.append(str(error))
    return tests, dropped


_WORDS = {"true": True, "false": False, "null": None}


def _io_output(text: str, type_: str) -> object:
    """Read the `output` string of an `input_output` entry as a value of `type_`.

    Strings are sometimes quoted and sometimes not; a text that is no literal is taken as the
    string itself when the type is a string. Anything else is an error of the dataset.
    """
    if not isinstance(text, str):
        raise ValueError("output is not a string")
    text = text.strip()
    try:
        return _literal(ast.parse(text, mode="eval").body)
    except (ValueError, SyntaxError, MemoryError, RecursionError):
        pass
    if text.lower() in _WORDS and type_ != "string":
        return _WORDS[text.lower()]
    if type_ == "string":
        return text
    raise ValueError(f"output {text[:40]!r} is not a literal")


def parse_io_tests(entries: list[dict], signature: Signature) -> tuple[list[dict], list[str]]:
    """Convert the `input_output` entries of a dataset record; return (tests, dropped reasons).

    An input is written `a = 1, b = [2]`, an output is the text of a value. An output that is
    an error message or does not fit the return type drops the entry. Entries are untrusted
    until solutions agree with them (see build.py).
    """
    tests, dropped = [], []
    for entry in entries:
        try:
            if not isinstance(entry.get("input"), str):
                raise ValueError("input is not a string")
            call = ast.parse(f"f({entry['input']})", mode="eval").body
            if not isinstance(call, ast.Call) or call.args:
                raise ValueError("input is not a list of named arguments")
            given = {k.arg[0].lower() + k.arg[1:]: _literal(k.value) for k in call.keywords}
            if list(given) != [n for n, _ in signature.params]:
                raise ValueError("arguments do not match the signature")
            inputs = {n: normalize(given[n], t) for n, t in signature.params}
            if signature.mutates:
                tests.append({"input": inputs})
            else:
                output = _io_output(entry["output"], signature.returns)
                tests.append({"input": inputs, "output": normalize(output, signature.returns)})
        except (
            ValueError,
            SyntaxError,
            MemoryError,
            RecursionError,
            TypeError,
            KeyError,
            AttributeError,
        ) as e:
            dropped.append(str(e))
    return tests, dropped
