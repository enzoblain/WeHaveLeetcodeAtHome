"""Restore the powers the dataset statements lost (`105` for 10^5) from the doocs statement.

LeetCodeDataset flattened `10<sup>5</sup>` to `105`. The doocs README keeps the `<sup>`, so each
superscript is located in the dataset statement by its surrounding text and a `^` is inserted
there. A power is never guessed: a statement whose superscripts cannot all be located stays as it
is, and one that still looks like it lost a power is reported as doubtful.
"""

import html
import re
from dataclasses import dataclass, field

_DESCRIPTION = re.compile(r"<!-- description:start -->(.*?)<!-- description:end -->", re.S)
_TOKEN = re.compile(r"(<sup>.*?</sup>|<[^>]*>)", re.S)
_SUP = re.compile(r"<sup>(.*?)</sup>", re.S)
_TAG = re.compile(r"<[^>]*>")
_CONTEXT = 14
# A number that reads as a power whose superscript was lost: 10^3..10^30, 10^100, 2^10..2^32,
# 2^63, 2^64. Only reported for a statement doocs could not confirm.
_SUSPECT = re.compile(
    r"(?<![\w.^])-?(?:10(?:[3-9]|[12]\d|30|100)|2(?:1\d|2\d|3[012]|63|64))(?![\w.])"
)


@dataclass
class Restored:
    """The outcome for one statement."""

    statement: str
    # Powers inserted into the statement.
    restored: int = 0
    # Doocs gave the whole statement: every number left without `^` is a real number.
    confirmed: bool = False
    # Suspicious numbers no source confirms, for a statement that is not `confirmed`.
    doubtful: list[str] = field(default_factory=list)


def _flatten(text: str) -> tuple[str, list[int]]:
    """`text` without whitespace, backticks and carets, and the original index of each character."""
    kept, where = [], []
    for index, char in enumerate(text):
        if not char.isspace() and char not in "`^​‌‍﻿":
            kept.append(char)
            where.append(index)
    return "".join(kept), where


def _powers(readme: str) -> tuple[str, list[tuple[int, int]]] | None:
    """The doocs statement as plain text, and the (start, end) of each superscript in it."""
    found = _DESCRIPTION.search(readme)
    if not found:
        return None
    parts, spans, size = [], [], 0
    for piece in _TOKEN.split(found.group(1)):
        if not piece:
            continue
        sup = _SUP.fullmatch(piece)
        if sup:
            text = html.unescape(_TAG.sub("", sup.group(1)))
            flat = _flatten(text)[0]
            if flat:
                spans.append((size, size + len(flat)))
                parts.append(flat)
                size += len(flat)
        elif not piece.startswith("<"):
            flat = _flatten(html.unescape(piece))[0]
            parts.append(flat)
            size += len(flat)
    return "".join(parts), spans


def _exponent(text: str) -> str:
    return "^" + (text if re.fullmatch(r"-?\w+", text) else f"({text})")


def restore(statement: str, readme: str | None) -> Restored:
    """Put back the `^` of the superscripts that `readme` (the doocs README) keeps.

    The statement is returned unchanged, and not `confirmed`, when there is no README or when a
    superscript of it cannot be located in the statement.
    """
    result = Restored(statement)
    plain = _powers(readme) if readme else None
    if plain is not None:
        text, spans = plain
        flat, where = _flatten(statement)
        cursor, inserts, complete = 0, [], True
        for start, end in spans:
            left, exponent = text[max(0, start - _CONTEXT) : start], text[start:end]
            right = text[end : end + _CONTEXT]
            pattern = left + exponent + right
            at = flat.find(pattern, max(0, cursor - len(left)))
            if at >= 0:
                first = at + len(left)
                begin = where[first]
                if statement[begin - 1 : begin] != "^":
                    inserts.append((begin, where[first + len(exponent) - 1] + 1, exponent))
                cursor = at + len(pattern) - len(right)
                continue
            complete = False
        for first, last, exponent in sorted(inserts, reverse=True):
            result.statement = (
                result.statement[:first] + _exponent(exponent) + result.statement[last:]
            )
        result.restored = len(inserts)
        result.confirmed = complete
    if not result.confirmed:
        result.doubtful = [m.group(0) for m in _SUSPECT.finditer(result.statement)]
    return result
