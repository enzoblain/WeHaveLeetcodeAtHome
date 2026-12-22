"""Tests whose expected values leave the range the statement promises.

A statement often says the test cases are generated so that the answer, or a value on the way
to it, fits in a 32-bit integer. A test whose expected output does not fit breaks that promise:
a correct answer in a language with fixed-size integers overflows on it and is judged wrong.
The promise is read from the statement, never guessed, and only generated tests are dropped
(an official example keeps its place).
"""

import re

from . import predicates

# One sentence that names the answer (or a product, sum or count on the way to it), says it
# fits, and gives the width: "the answer can fit in a 32-bit integer", "the product of any
# contiguous sequence ... will fit into a single 32-bit integer".
_SENTENCE = re.compile(
    r"\b(?:answer|result|output|return value|product|sum|count|number of)\b[^.\n]*?"
    r"\bfit(?:s)?\b[^.\n]*?\b(32|64)-bit\b",
    re.I,
)

# 1352: "the product of any contiguous sequence of numbers will fit".
_STREAM = re.compile(r"product of any contiguous sequence", re.I)


def answer_bits(statement: str) -> int | None:
    """The integer width (32 or 64) the statement promises its values fit in, or None."""
    widths = {int(found.group(1)) for found in _SENTENCE.finditer(statement)}
    return min(widths) if widths else None


def _stream_fits(test: dict, bits: int) -> bool:
    """A design test whose running product since the last 0 stays inside `bits` bits.

    Meant for 1352, whose promise covers the product of any contiguous run of numbers: the
    numbers added since the last 0 are what a prefix-product answer multiplies.
    """
    ops, args = test["input"].get("operations"), test["input"].get("arguments")
    if not isinstance(ops, list) or not isinstance(args, list):
        return True
    product = 1
    for op, arg in zip(ops, args, strict=False):
        if op == "add" and arg:
            product = 1 if arg[0] == 0 else product * arg[0]
            if not predicates.fits(product, bits):
                return False
    return True


def drop_outside(statement: str, tests: list[dict]) -> tuple[list[dict], list[dict]]:
    """The tests kept and the ones dropped because their output does not fit the promised width.

    Official examples are always kept; nothing is dropped when the statement makes no promise.
    """
    bits = answer_bits(statement)
    if bits is None:
        return tests, []
    product_stream = bool(_STREAM.search(statement))
    kept, dropped = [], []
    for test in tests:
        fits = test.get("official") or (
            predicates.fits(test["output"], bits)
            and (not product_stream or _stream_fits(test, bits))
        )
        (kept if fits else dropped).append(test)
    return kept, dropped
