"""Parse the official examples of a problem statement into reference tests."""

import ast
import json
import re
import warnings

from .signature import Signature
from .values import normalize

_EXAMPLE = re.compile(r"^Example\s*\d*\s*:\s*$", re.MULTILINE)
_OUTPUT = re.compile(
    r"^Output:\s*(.*?)(?=^\s*(?:Explanation:|Example\s*\d*\s*:)|\n\s*\n|\Z)", re.M | re.S
)
_INPUT = re.compile(r"^Input:\s*(.*?)(?=^Output:)", re.M | re.S)


def _value(text: str) -> object:
    text = text.strip()
    try:
        return json.loads(text)
    except ValueError:
        pass
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", SyntaxWarning)
            return ast.literal_eval(text)
    except (ValueError, SyntaxError, MemoryError, RecursionError) as error:
        raise ValueError(f"cannot read value {text!r}") from error


def _split_inputs(text: str, names: list[str]) -> dict[str, str]:
    """Cut `a = 1, b = [2]` at each ` name = ` marker of the signature, in order."""
    marks = []
    position = 0
    for name in names:
        found = re.compile(rf"(?:^|(?<=[\s,])){re.escape(name)}\s*=\s*").search(text, position)
        if not found:
            raise ValueError(f"parameter {name} not found in the example")
        marks.append(found)
        position = found.end()
    values = {}
    for i, found in enumerate(marks):
        end = marks[i + 1].start() if i + 1 < len(marks) else len(text)
        values[names[i]] = text[found.end() : end].strip().rstrip(",").strip()
    return values


def parse_example(block: str, signature: Signature) -> dict:
    """Turn one example block ("Input: ... Output: ...") into a normalized test.

    Raises:
        ValueError: if the block does not hold an input and an output matching the signature.
    """
    given, expected = _INPUT.search(block), _OUTPUT.search(block)
    if not given or not expected:
        raise ValueError("no Input/Output lines")
    raw = _split_inputs(given.group(1).strip(), [n for n, _ in signature.params])
    return {
        "input": {n: normalize(_value(raw[n]), t) for n, t in signature.params},
        "output": normalize(_value(expected.group(1)), signature.returns),
        "official": True,
    }


def parse_examples(statement: str, signature: Signature) -> list[dict]:
    """Return the official examples of `statement` that convert; the others are skipped."""
    blocks = _EXAMPLE.split(statement)[1:]
    tests = []
    for block in blocks:
        try:
            tests.append(parse_example(block, signature))
        except ValueError:
            continue
    return tests


def merge_examples(tests: list[dict], examples: list[dict]) -> list[dict]:
    """Put the official examples first; a dataset test equal to one is absorbed, not repeated."""
    keys = {json.dumps([e["input"], e["output"]]) for e in examples}
    rest = [t for t in tests if json.dumps([t["input"], t["output"]]) not in keys]
    return examples + rest
