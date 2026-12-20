"""Neutral signature of a problem, derived from the Python annotations of its starter code."""

import ast
from dataclasses import dataclass

_SCALARS = {"int": "int", "float": "float", "bool": "bool", "str": "string"}
_NODES = {"ListNode", "TreeNode"}
_MAX_DEPTH = 3


class Unconvertible(Exception):
    """Raised when a problem cannot be expressed in the normalized format; carries the reason."""


@dataclass(frozen=True)
class Signature:
    """A function signature: name, ordered (name, neutral type) parameters, return type.

    An in-place problem names the parameter it `mutates`; `returns` is then the type of that
    parameter, the type of the expected output, and problem.json says `void`.
    """

    name: str
    params: list[tuple[str, str]]
    returns: str
    mutates: str | None = None

    def to_json(self) -> dict:
        """The `signature` object of problem.json."""
        out = {
            "kind": "function",
            "name": self.name,
            "params": [{"name": n, "type": t} for n, t in self.params],
            "returns": "void" if self.mutates else self.returns,
        }
        if self.mutates:
            out["mutates"] = self.mutates
        return out

    @classmethod
    def from_json(cls, sig: dict) -> "Signature":
        """The signature of a problem.json `signature` object of kind function."""
        params = [(p["name"], p["type"]) for p in sig["params"]]
        mutates = sig.get("mutates")
        returns = dict(params)[mutates] if mutates else sig["returns"]
        return cls(sig["name"], params, returns, mutates)


def _identifier(name: str) -> str:
    """`name` with a lowercase first letter, as the schema requires (`A` becomes `a`)."""
    return name[0].lower() + name[1:]


def _convert(node: ast.expr) -> str:
    if isinstance(node, ast.Name):
        if node.id in _SCALARS:
            return _SCALARS[node.id]
        if node.id in _NODES:
            return node.id
        raise Unconvertible(f"unsupported type {node.id}")
    if isinstance(node, ast.Subscript) and isinstance(node.value, ast.Name):
        outer = node.value.id
        if outer == "Optional" and isinstance(node.slice, ast.Name) and node.slice.id in _NODES:
            return node.slice.id
        # Solutions written for recent Python spell it `list[int]`.
        if outer in ("List", "list"):
            result = f"list<{_convert(node.slice)}>"
            if result.count("list<") > _MAX_DEPTH:
                raise Unconvertible("lists nested deeper than three levels")
            return result
    raise Unconvertible(f"unsupported type {ast.unparse(node)}")


def parse_signature(starter_code: str, entry_point: str) -> Signature:
    """Read the method named by `entry_point` ("Solution().twoSum") from the starter code.

    A parameter name starting with an uppercase letter gets a lowercase one (see `_identifier`);
    a method returning None is an in-place problem (see `Signature`).

    Raises:
        Unconvertible: for unsupported types, extra classes or names the schema rejects.
    """
    method = entry_point.rsplit(".", 1)[-1]
    # Starter code ends on a signature with no body: add one so that it parses.
    try:
        tree = ast.parse(starter_code.rstrip() + "\n        pass\n")
    except SyntaxError as error:
        raise Unconvertible(f"starter code does not parse: {error.msg}") from error
    classes = [n.name for n in tree.body if isinstance(n, ast.ClassDef)]
    if classes != ["Solution"]:
        raise Unconvertible("design problem (class-based), not supported yet")
    func = next(
        (n for n in tree.body[-1].body if isinstance(n, ast.FunctionDef) and n.name == method),
        None,
    )
    if func is None:
        raise Unconvertible(f"method {method} not found in the starter code")
    args = func.args
    if args.vararg or args.kwarg or args.kwonlyargs:
        raise Unconvertible("variadic parameters")
    params = []
    for arg in args.args[1:]:
        if arg.annotation is None:
            raise Unconvertible(f"parameter {arg.arg} has no annotation")
        params.append((_identifier(arg.arg), _convert(arg.annotation)))
    if func.returns is None:
        raise Unconvertible("no return annotation")
    if not method[0].islower():
        raise Unconvertible(f"identifier {method} must start with a lowercase letter")
    if isinstance(func.returns, ast.Constant) and func.returns.value is None:
        # In place: the answer is the first parameter a call can modify (every in-place
        # problem of the dataset modifies its first list, tree or linked list).
        mutated = next(((n, t) for n, t in params if t not in _SCALARS.values()), None)
        if mutated is None:
            raise Unconvertible("returns nothing and has no parameter it could modify")
        return Signature(method, params, mutated[1], mutated[0])
    return Signature(method, params, _convert(func.returns))
