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
import contextvars
import copy
import math
import re
import string
from collections.abc import Callable
from dataclasses import dataclass, field

from . import predicates
from .signature import Signature

_SECTION = re.compile(
    r"^\s*Constraints:\s*$(.*?)(?=^\s*(?:Follow[- ]?up|Note)\b|\Z)", re.M | re.S | re.I
)
_INDEX = ("i", "j", "k", "r", "c", "u", "d", "row", "col")
_INVISIBLE = re.compile("[\u200b\u200c\u200d\ufeff]")
# Index variables are renamed with this prefix so that a parameter called `k` stays a parameter.
_INDEX_PREFIX = "__idx_"
_NODE_INDEX = "__n"
_VALUES = "__vals"
# The expected output, for the lines that bound the answer.
_OUTPUT = "__output"
# Per input, the value of each call that no index variable reaches (see _eval).
_CACHE = "__cache"
_OPERATOR = re.compile(r"(<=|>=|==|!=|<|>)")
_NUMBER = re.compile(r"(?<![\w.])(\d+)(?![\w.])")
_NODE_VAL = re.compile(r"\bnode\.val\b", re.I)
_RANGE = re.compile(
    r"^(.+?)\s+(?:is|are|will\s+be)\s+(?:an\s+integer\s+)?(?:in\s+)?the\s+(?:inclusive\s+)?"
    r"range\s+\[(.+),(.+)\]$"
)
_NODE_COUNT = re.compile(
    r"^the\s+(?:total\s+)?number\s+of\s+(?:the\s+)?nodes?\s+in\s+(?:.*?\b(?:list|tree|graph)s?\b|\w+\s+is\b)",
    re.I,
)
_REPRESENTS = re.compile(
    r"^(.+?)\s+(?:is\s+)?represent(?:s|ing)?\s+(?:an?\s+)?(?:\w+\s+)?integers?\s+in\s+the\s+"
    r"(?:inclusive\s+)?range\s+\[(.+),(.+)\]$"
)
_NODE_COUNT_RANGE = re.compile(r"\b(?:is|will be) (?:in )?the range \[(.+),(.+)\]$")
_NODE_COUNT_NAME = re.compile(r"\bis ([A-Za-z_]\w*)$")
_DEFINITION = re.compile(r"^([A-Za-z_]\w*(?:\[[ijk]\])+)\s*==?\s*[\[(](.+)[\])]$")
# `edges[i] = [ai, bi]` or `start = [startrow, startcol]` anywhere in the statement.
_STATEMENT_DEFINITION = re.compile(
    r"\b([A-Za-z_]\w*)(\[[ijk]\])?\s*(?:==?|\s(?:is|denotes|represents)\s)\s*(?:(?:an?|the)\s+)?"
    r"(?:[\w-]+\s+){0,2}?[\[(]\s*([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)+)\s*[\])]"
)
# `each element of edges is a pair [ui, vi]`.
_ELEMENT_DEFINITION = re.compile(
    r"\b(?:element|entry|item)s?\s+(?:of|in)\s+([A-Za-z_]\w*)\s+(?:is|are)\s+(?:(?:an?|the)\s+)?"
    r"(?:[\w-]+\s+){0,2}?[\[(]\s*([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)+)\s*[\])]"
)
# `an integer array nums of length n`: n is nums.length.
_LENGTH_OF = re.compile(r"\b([A-Za-z_]\w*)\s+(?:of|with)\s+(?:length|size)\s+([A-Za-z_]\w*)\b")
# `an m x n integer matrix grid`: m rows and n columns.
_SHAPE = re.compile(
    r"\b([a-z])\s*(?:x|\*|×)\s*([a-z])\s+(?:[\w-]+\s+){0,3}?(?:matrix|grid|board|field)\s+"
    r"([A-Za-z_]\w*)"
)
_PREAMBLE = re.compile(
    r"^(?:it\s+is\s+|it's\s+)?guaranteed\s+that\s+"
    r"|^the\s+(?:input|test\s*cases?|tests?|given\s+input)\s+(?:is|are)\s+generated\s+"
    r"(?:such|so)\s+that\s+",
    re.I,
)
_ASIDE = re.compile(
    r"\s*\((?:i\.?e\.?|e\.?g\.?|0-indexed|1-indexed|excluding|including|without)\b[^)]*\)",
    re.I,
)
_RELATION_WORDS = (
    (re.compile(r"\s+(?:does|do|will|shall)\s+not\s+exceed\s+"), "<="),
    (re.compile(r"\s+(?:is|are)\s+(?:at\s+most|less\s+than\s+or\s+equal\s+to)\s+"), "<="),
    (re.compile(r"\s+(?:is|are)\s+(?:at\s+least|greater\s+than\s+or\s+equal\s+to)\s+"), ">="),
    (re.compile(r"\s+(?:is|are)\s+(?:strictly\s+)?less\s+than\s+"), "<"),
    (re.compile(r"\s+(?:is|are)\s+(?:strictly\s+)?(?:greater|larger)\s+than\s+"), ">"),
    (
        re.compile(
            r"\s+(?:is|are)\s+(?:always\s+)?(?:equal\s+to|exactly)\s+(?:the\s+character\s+)?"
        ),
        "==",
    ),
    (re.compile(r"\s+(?:is|are)\s+(?:not\s+equal\s+to|different\s+from)\s+"), "!="),
)
_SUM_OF = re.compile(
    r"^(?:the\s+)?(?:total\s+)?sum\s+of\s+(?:all\s+)?(?:the\s+)?"
    r"(?:(?:elements|values|integers|numbers)\s+(?:of|in)\s+(?:the\s+)?(?:array\s+)?)?(.+?)"
    r"(?:\s+over\s+all\s+\w+)?$",
    re.I,
)
_LENGTH_SUBJECT = re.compile(
    r"^(?:the\s+)?(?:length|size|number\s+of\s+elements)\s+(?:of|in)\s+(?:the\s+)?(.+)$", re.I
)
_DEPTH = re.compile(r"^(?:the\s+)?(?:depth|height)\s+of\s+the\s+(?:binary\s+)?tree$", re.I)
_LEADING_ZERO = re.compile(
    r"^(?:both\s+)?(.+?)\s+(?:do(?:es)?\s*n[o']?t\s+(?:contain|have)|ha(?:s|ve)\s+no|contains?\s+no"
    r"|will\s+not\s+have)\s+(?:any\s+)?(?:leading\s+(?:zeros?|0'?s)|zeros?\s+at\s+the\s+(?:start|beginning))\b",
    re.I,
)
_TRIMMED = re.compile(
    r"^(?:both\s+)?(.+?)\s+(?:do(?:es)?\s*n[o']?t\s+(?:contain|have)|ha(?:s|ve)\s+no|contains?\s+no"
    r"|will\s+not\s+(?:have|contain))"
    r"\s+(?:any\s+)?(?:leading\s+or\s+trailing|trailing\s+or\s+leading)\s+spaces?$"
    r"|^(.+?)\s+does\s+not\s+(?:begin|start)\s+or\s+end\s+with\s+a\s+space$"
    r"|^there\s+are\s+no\s+leading\s+or\s+trailing\s+spaces(?:\s+in\s+(\w+))?$",
    re.I,
)
_SPACED = re.compile(
    r"^(?:all\s+)?(?:the\s+)?(?:words|tokens)\s+(?:in|of)\s+(\w+(?:\[i\])?)\s+are\s+separated\s+by\s+"
    r"(?:a\s+)?single\s+spaces?$"
    r"|^(\w+)\s+consists?\s+of\s+(?:\w+\s+)?words\s+separated\s+by\s+a\s+single\s+space\b",
    re.I,
)
_UNIQUE_MORE = re.compile(
    r"^(?:all\s+)?(?:the\s+)?(?:(?:values|integers|elements|numbers|strings|words|"
    r"characters)\s+(?:in|of)\s+(?:the\s+)?)?(.+?)\s+(consists?\s+of|contains?|ha(?:s|ve)|are|is|"
    r"will\s+be)\s+(?:only\s+)?(?:pairwise\s+)?(?:a\s+)?(?:unique|distinct)(?:\s+\w+)?$",
    re.I,
)
_NODE_UNIQUE = re.compile(
    r"^(?:each|every)\s+(?:node|tree)\s+(?:has|have|will\s+have)\s+(?:a\s+)?(?:unique|distinct)\s+"
    r"(?:node\s+)?values?\b"
    r"|^(?:the\s+)?values?\s+of\s+(?:each|every)\s+node\s+(?:in\s+the\s+(?:tree|list)\s+)?is\s+"
    r"(?:unique|distinct)$"
    r"|^(?:all\s+)?(?:the\s+)?values?\s+of\s+(?:all\s+)?(?:the\s+)?nodes(?:\s+in\s+the\s+"
    r"(?:tree|list))?\s+are\s+(?:unique|distinct)$",
    re.I,
)
_SORTED_MORE = re.compile(
    r"^(.+?)\s+(?:is|are|forms?)\s+(?:sorted\s+)?(?:in\s+)?(?:an?\s+)?(strictly\s+increasing|"
    r"strictly\s+decreasing|non-decreasing|non-increasing|increasing|decreasing|ascending|"
    r"descending)(?:\s+(?:order|sequence|array))?$",
    re.I,
)
_PERMUTATION_RANGE = re.compile(
    r"^(.+?)\s+is\s+a\s+permutation\s+of\s+(?:all\s+)?(?:the\s+)?(?:integers|numbers)\s+in\s+the\s+"
    r"range\s+\[(.+),(.+)\]$"
)
_NOT_INSIDE = re.compile(
    r"^(.+?)\s+(?:does|will)\s+not\s+(?:be\s+in|exist\s+in|appear\s+in)\s+(?:the\s+)?"
    r"(?:array\s+|string\s+|list\s+)?([A-Za-z_]\w*(?:\[[a-z]\])?)$"
    r"|^(.+?)\s+does\s+not\s+contain\s+([A-Za-z_]\w*(?:\[[a-z]\])?)$"
)
_NO_DUPLICATE = re.compile(
    r"^(?:each\s+)?(.+?)\s+(?:does\s+not\s+contain|contains\s+no|has\s+no|will\s+not\s+contain)\s+"
    r"(?:any\s+)?(?:repeated|duplicated?)s?\b",
    re.I,
)
_SYMMETRIC = re.compile(
    r"^if\s+(\w+)\[(\w)\]\s+contains\s+(\w),?\s+then\s+\1\[\3\]\s+(?:also\s+)?contains\s+\2$", re.I
)
_BALANCED = re.compile(
    r"^(?:all\s+(?:the\s+)?parentheses\s+(?:in\s+(\w+)\s+)?are\s+balanced"
    r"|(\w+)\s+is\s+a\s+(?:valid|balanced)\s+parenthes[ie]s\s+string)$",
    re.I,
)
# `The answer fits in a 32-bit integer`: a bound on the expected output.
_ANSWER_FITS = re.compile(
    r"^(?:the\s+)?(?:final\s+)?(?:answer|result|output|return\s+value)\b.*?\b(?:fits?|be\s+stored|"
    r"within)\b.*?\b(32|64)-bit\s+(signed\s+)?(?:integer|int)\b",
    re.I,
)
_DIVISIBLE = re.compile(r"^(.+?)\s+is\s+(?:divisible\s+by|a\s+multiple\s+of)\s+(.+)$")
_PRIME = re.compile(r"^(.+?)\s+(?:is|are)\s+(?:an?\s+)?prime(?:\s+numbers?)?$")
_PERMUTATION = re.compile(
    r"^(.+?)\s+is\s+a\s+permutation\s+of\s+(?:the\s+(?:integers|numbers)\s+"
    r"(?:from\s+|in\s+the\s+range\s+\[)1\s*(?:to|,)\s*)?(.+?)\]?$"
)
_ANAGRAM = re.compile(r"^(.+?)\s+is\s+an\s+anagram\s+of\s+(.+)$")
_MOUNTAIN = re.compile(r"^(.+?)\s+is\s+a\s+(?:valid\s+)?mountain\s+array$")
_INSIDE = re.compile(
    r"^(.+?)\s+(?:occurs?|appears?|exists?|is|are)\s+(?:at\s+least\s+once\s+)?(?:present\s+)?"
    r"(?:in|an?\s+(?:integer|element|value|character|word|letter)\s+(?:from|of|in))\s+"
    r"(?:the\s+)?(?:array\s+|string\s+|list\s+)?([A-Za-z_]\w*)$"
)
_EDGE_REPEATS = re.compile(
    r"\bno\s+(?:repeated|duplicated?|multiple|parallel)\b|\bat\s+most\s+one\s+(?:edge|road)"
    r"|\bpairs?\b.*\b(?:unique|distinct)\b|\bno\s+two\s+(?:edges|roads)\b",
    re.I,
)
_SELF_LOOPS = re.compile(
    r"\bno\s+self[- ]?(?:loops?|edges?)\b|\bnot\s+contain\s+(?:any\s+)?self[- ]?loops?", re.I
)
_ACYCLIC = re.compile(r"\bacyclic\b|\bno\s+cycles?\b|\bnot\s+contain\s+(?:any\s+)?cycles?", re.I)
_CHARSET = re.compile(
    r"^(.+?)\s+(?:only\s+)?(?:consists?|contains?|has|is\s+consisting|(?:is|are)\s+composed|will\s+contain)"
    r"\s+(?:only\s+)?(?:of\s+)?(?:only\s+)?(?:of\s+)?(.+?)"
    r"(?:\s+only)?$"
)
_IS_CHAR = re.compile(
    r"^(.+?)\s+(?:is|are)\s+(?:either\s+)?(?:an?\s+)?((?:(?!\brange\b).)*\b(?:letters?|digits?|symbols?)\b"
    r"(?:(?!\brange\b).)*)$",
    re.I,
)
_MEMBER = re.compile(
    r"^(.+?)\s+(?:is|are|will\s+be|equals?\s+to)\s+(?:(?:always\s+)?equal\s+to\s+)?(?:either\s*|one\s+of\s+)?"
    r"(.+?,?\s+(?:and/)?or,?\s+.+)$"
    r"|^(.+?)\s+consists?\s+(?:only\s+)?of\s+(?:only\s+)?((?:\"[^\"]*\"|\d)(?:'s)?(?:,?\s+(?:and/or|and|or)?\s*"
    r"(?:\"[^\"]*\"|\d)(?:'s)?)+)(?:\s+in\s+some\s+order)?$"
)
_SORTED = re.compile(
    r"^(.+?)\s+is\s+(?:sorted\s+in\s+(?:an?\s+)?(.+?)\s+order|(?:an?\s+)?(strictly increasing|"
    r"strictly decreasing|non-decreasing|non-increasing)(?:\s+array)?)$"
)
_PARITY = re.compile(
    r"^(.+?)\s+(?:is|are)\s+(?:both\s+)?(?:an?\s+)?(even|odd)(?:\s+(?:integers?|numbers?))?$"
)
_HAS_PARITY = re.compile(r"^(.+?)\s+has\s+an?\s+(even|odd)\s+length$")
_POWER_OF_TWO = re.compile(r"^(.+?)\s+is\s+a\s+power\s+of\s+(?:2|two)$")
_PALINDROME = re.compile(r"^(.+?)\s+is\s+a\s+palindrome$")
_COPRIME = re.compile(r"^(\w+)\s+and\s+(\w+)\s+are\s+coprime(?:\s+integers)?$")
_SUBSEQUENCE = re.compile(r"^(.+?)\s+is\s+a\s+subsequence\s+of\s+(\w+)$")
_SUBSET = re.compile(
    r"^(?:all\s+(?:of\s+)?(?:the\s+)?|each\s+|every\s+)?(?:integers|values?|elements?|numbers?|skill)\s+"
    r"(?:of|in)\s+(\S+)\s+(?:also\s+)?(?:appears?\s+in|is\s+(?:a\s+\w+\s+)?in)\s+(\S+)$",
    re.I,
)
_BETWEEN = re.compile(
    r"^(.+?)\s+(?:is|are|will\s+be)\s+(?:an?\s+integer\s+)?between\s+(\S+)\s+and\s+(\S+?)"
    r"(?:,?\s+inclusive)?$"
)
_AT_LEAST = re.compile(
    r"^(?:there\s+(?:is|are|will\s+be)\s+(at\s+least|at\s+most|exactly)\s+(\w+|'.'|\"[^\"]*\")\s+"
    r"(words?|digits?|tokens?)?\s*in\s+(?:the\s+)?(\w+)"
    r"|(\w+)\s+(?:contains|has)\s+(at\s+least|at\s+most|exactly)\s+(\w+|'.'|\"[^\"]*\")\s*"
    r"(words?|digits?|tokens?)?)$",
    re.I,
)
_ALL_SAME = re.compile(
    r"^all\s+(?:the\s+)?(.+?)\s+(?:are\s+(?:equal|the\s+same)|have\s+the\s+same\s+length)$", re.I
)
_DIFFERENT = re.compile(
    r"^(.+?)\s+(?:have\s+different\s+values|are\s+(?:pairwise\s+)?(?:not\s+equal|different))$"
)
_FREQUENCY = re.compile(
    r"^each\s+(?:element|number|integer|value)\s+in\s+(\w+)\s+appears\s+(?:either\s+)?"
    r"((?:once|twice|thrice)(?:\s+or\s+(?:once|twice|thrice))*)$",
    re.I,
)
_NOT_EMPTY = re.compile(r"^(.+?)\s+(?:is|are)\s+(?:not\s+empty|non-empty)$")
_UNNESTED = re.compile(
    r"^there\s+(?:are\s+no|will\s+not\s+be\s+any)\s+nested\s+(?:curly\s+)?bracket(?:s|\s+pairs)"
    r"(?:\s+in\s+(\w+))?$",
    re.I,
)
_NUMBERS = {"one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "a": 1, "an": 1}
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
_CHARACTERS.update(
    {
        "lower": string.ascii_lowercase,
        "upper": string.ascii_uppercase,
        "round brackets": "()",
        "parentheses": "()",
        "brackets": "()[]{}",
        "square brackets": "[]",
        "commas": ",",
        "periods": ".",
        "dots": ".",
        "hyphens": "-",
        "dashes": "-",
        "underscores": "_",
        "slashes": "/",
        "asterisks": "*",
        "symbols": string.punctuation,
        "printable ascii": "".join(chr(c) for c in range(32, 127)),
        "ascii": "".join(chr(c) for c in range(32, 127)),
        "whitespaces": " ",
        "whitespace": " ",
    }
)
_FILLER = re.compile(
    r"\b(?:english|only|the|characters?|small|case|from|alphabets?|both|any|valid|set|of|"
    r"either|following|one|inclusive|in|which|are)\b",
    re.I,
)
# `'a' to 'j'`, `'0' through '9'`, `0-9`: a range of characters.
_CHAR_RANGE = re.compile(
    r"(?:\b(?:digits?|letters?)\s+)?(?:from\s+)?(?<!\w)(['\"]?)(\w)\1\s*(?:to|through|-)\s*"
    r"(['\"]?)(\w)\3(?!\w)"
)
_DIGIT_PAIR = re.compile(r"\bdigits?\s+'?(\d)'?\s+(?:and|or)\s+'?(\d)'?")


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

    def rejection(self, inputs: dict, output: object = None) -> str | None:
        """The text of the first clause that `inputs` breaks, or None when every clause holds.

        `output` is the expected output, which the lines bounding the answer check. A clause
        that fails to evaluate on these inputs does not reject them: only a definite violation
        does.
        """
        values = _values(inputs, self.node_params, output)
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
    unread: list[str] = field(default_factory=list)
    discarded: list[str] = field(default_factory=list)


def _values(inputs: dict, node_params: list[str], output: object = None) -> dict:
    values = dict(inputs)
    values[_OUTPUT] = output
    values[_CACHE] = {}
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
    "__unique": predicates.unique,
    "__unique_edges": predicates.unique_edges,
    "__unique_pairs": predicates.unique_pairs,
    "__no_self_loop": predicates.no_self_loop,
    "__tree": predicates.tree,
    "__parent_tree": predicates.parent_tree,
    "__acyclic": predicates.acyclic,
    "__no_leading_zero": predicates.no_leading_zero,
    "__trimmed": predicates.trimmed,
    "__single_spaced": predicates.single_spaced,
    "__permutation": predicates.permutation,
    "__mountain": predicates.mountain,
    "__prime": predicates.prime,
    "__bst": predicates.search_tree,
    "__depth": predicates.depth,
    "__fits": predicates.fits,
    "__balanced": predicates.balanced,
    "__symmetric": predicates.symmetric,
    "__permutation_range": predicates.permutation_range,
    "__among": predicates.among,
    "__subset": predicates.subset,
    "__subsequence": predicates.subsequence,
    "__power_of_two": predicates.power_of_two,
    "__palindrome": predicates.palindrome,
    "__coprime": predicates.coprime,
    "__same": predicates.same,
    "__frequencies": predicates.frequencies,
    "__unnested": predicates.unnested,
    "__count_of": predicates.count_of,
    "__connected": predicates.connected,
    "__permutation_any": predicates.permutation_any,
    "__clock": predicates.clock,
    "__all": list,
    "int": int,
    "floor": math.floor,
    "ceil": math.ceil,
    "log10": math.log10,
    "__words": lambda text: len(text.split()),
    "__occurrences": lambda text, char: text.count(char),
    "list": list,
}
# `__all(points[i][0])` is the list of every points[i][0], as `sum(...)` is their total.
_AGGREGATES = ("sum", "max", "min", "__all")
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
    ast.NotIn: lambda a, b: a not in b,
}


def _eval(node: ast.expr, values: dict, env: dict) -> object:
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.Name):
        return env[node.id] if node.id in env else values[node.id]
    if isinstance(node, ast.Attribute) and node.attr == "length":
        return len(_eval(node.value, values, env))
    if isinstance(node, ast.Subscript):
        position = _eval(node.slice, values, env)
        if isinstance(position, int) and position < 0 and isinstance(node.slice, ast.BinOp):
            # `arr[i - 1]` at i = 0 is outside the array, not its last item.
            raise _Outside
        return _eval(node.value, values, env)[position]
    if isinstance(node, ast.BinOp) and type(node.op) in _BINARY:
        return _BINARY[type(node.op)](_eval(node.left, values, env), _eval(node.right, values, env))
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -_eval(node.operand, values, env)
    if isinstance(node, ast.Tuple | ast.List):
        return [_eval(e, values, env) for e in node.elts]
    if _is_aggregate(node):
        return _FUNCTIONS[node.func.id](_collect(node.args[0], values, env))
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
        if _indexed(node) or _CACHE not in values:
            return _FUNCTIONS[node.func.id](*(_eval(a, values, env) for a in node.args))
        # `count(root)` in `Node.val <= count(root)` is the same for every node: computed once
        # per input, not once per item, which was quadratic.
        cache = values[_CACHE]
        if id(node) not in cache:
            cache[id(node)] = _FUNCTIONS[node.func.id](*(_eval(a, values, {}) for a in node.args))
        return cache[id(node)]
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
    if isinstance(node, ast.IfExp):
        if _eval(node.test, values, env):
            return _eval(node.body, values, env)
        return _eval(node.orelse, values, env)
    raise ValueError(f"unsupported expression {ast.unparse(node)}")


def _indexed(node: ast.AST) -> bool:
    """Whether an index variable appears in `node`, bound or not."""
    if "_whlah_indexed" not in node.__dict__:
        node._whlah_indexed = any(
            isinstance(n, ast.Name) and n.id.startswith(_INDEX_PREFIX) for n in ast.walk(node)
        )
    return node._whlah_indexed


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
    # The answer depends only on which variables are bound, and a clause asks it once per
    # item of a list of 10^5: walking the tree each time made the large inputs take minutes.
    cache = node.__dict__.setdefault("_whlah_free", {})
    key = (frozenset(env), inside)
    if key not in cache:
        cache[key] = _find_free(node, env, inside)
    return cache[key]


def _find_free(node: ast.AST, env: dict, inside: bool) -> tuple[ast.expr, str] | None:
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


class _Outside(IndexError):
    """A shifted index, `arr[i + 1]`, that leaves the array for one binding."""


def _shifted(node: ast.AST) -> bool:
    return any(
        isinstance(n, ast.Subscript) and isinstance(n.slice, ast.BinOp) for n in ast.walk(node)
    )


def _holds(node: ast.expr, values: dict, env: dict) -> bool:
    if (split := _equal_to_anchor(node, env)) is not None:
        anchor, terms = split
        # `a[i].length == b[j].length == 2` is a[i].length == 2 and b[j].length == 2 for
        # every i and j: linear instead of a loop over every pair, the same verdict.
        found = [_collect(term, values, env) for term in terms]
        if any(not items for items in found):
            return True
        # Only now: over an empty list the loop would never evaluate the anchor.
        expected = _eval(anchor, values, env)
        return all(item == expected for items in found for item in items)
    found = _free(node, env)
    if found is None:
        try:
            return bool(_eval(node, values, env))
        except IndexError:
            # `arr[i] < arr[i + 1]` says nothing about the last i.
            if env and _shifted(node):
                return True
            raise
    sequence, variable = found
    return all(
        _holds(node, values, env | {variable: position})
        for position in range(len(_eval(sequence, values, env)))
    )


def _equal_to_anchor(node: ast.expr, env: dict) -> tuple[ast.expr, list[ast.expr]] | None:
    """For a chain of equalities whose terms share no index variable, the term free of them (the
    anchor) and the others; None for any other clause."""
    cache = node.__dict__.setdefault("_whlah_split", {})
    key = frozenset(env)
    if key not in cache:
        cache[key] = _find_anchor(node, env)
    return cache[key]


def _find_anchor(node: ast.expr, env: dict) -> tuple[ast.expr, list[ast.expr]] | None:
    if not (
        isinstance(node, ast.Compare)
        and len(node.ops) > 1
        and all(isinstance(op, ast.Eq) for op in node.ops)
        and not _shifted(node)
    ):
        return None
    terms = [node.left, *node.comparators]
    anchors = [t for t in terms if _free(t, env, inside=True) is None]
    # Two terms with a common variable (`a[i].length == b[i].length`) are read in step, up to
    # the length of the first list: apart, they would be read to the end of each.
    variables = [
        name
        for t in terms
        if t not in anchors
        for name in {
            n.id
            for n in ast.walk(t)
            if isinstance(n, ast.Name) and n.id.startswith(_INDEX_PREFIX) and n.id not in env
        }
    ]
    if not anchors or len(set(variables)) < 2 or len(set(variables)) < len(variables):
        return None
    return anchors[0], [t for t in terms if t is not anchors[0]]


# Whether a number that looks like a power which lost its superscript is read as one. Off for a
# statement whose superscripts were restored from doocs: what is left is a real number.
_GUESS_POWERS: contextvars.ContextVar[bool] = contextvars.ContextVar("guess_powers", default=True)


def _number(match: re.Match) -> str:
    """Restore the exponents that the statement's superscripts lost (`104` is 10^4)."""
    digits = match.group(1)
    if not _GUESS_POWERS.get():
        return digits
    if digits == "10100":
        return "10**100"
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
    text = _ASIDE.sub("", _INVISIBLE.sub("", line)).strip().strip("`").rstrip(".").strip()
    # `5 x 10^4` is a product, `|x|` an absolute value. `2n` stays unread: it is 2 * n as
    # often as a 2^n that lost its superscript.
    text = re.sub(r"(?<=\d)\s*x\s*(?=\d)", " * ", text)
    if "'" not in text and '"' not in text:
        text = re.sub(r"\|([^|]+)\|", r"abs(\1)", text)
    for old, new in (("≤", "<="), ("≥", ">="), ("≠", "!="), ("×", "*"), ("−", "-"), ("`", "")):
        text = text.replace(old, new)
    text = text.replace("&lt;", "<").replace("&gt;", ">")
    text = _NODE_VAL.sub(f"{_VALUES}[{_NODE_INDEX}]", text)
    text = text.replace("^", "**")
    # `nums1.length = nums2.length` is an equality, as `==`.
    text = re.sub(r"(?<![<>=!])=(?!=)", "==", text)
    # `n2` is n squared once its superscript is lost.
    if _GUESS_POWERS.get():
        text = re.sub(r"\b([mnk])2\b", r"(\1**2)", text)
    return _NUMBER.sub(_number, text)


def _expression(text: str, index: tuple[str, ...], indexing: frozenset = frozenset()) -> ast.expr:
    """Parse `text` as an expression, renaming index variables; raises ValueError.

    `indexing` names the index variables other terms of the same line use in a subscript.
    """
    try:
        tree = ast.parse(text.strip(), mode="eval").body
    except SyntaxError as error:
        raise ValueError(f"cannot parse {text!r}") from error
    used = set(indexing) | {
        name.id
        for node in ast.walk(tree)
        if isinstance(node, ast.Subscript)
        for name in ast.walk(node.slice)
        if isinstance(name, ast.Name) and name.id in index
    }
    for node in ast.walk(tree):
        # `graph[i][j] != i`: once i indexes, it is the position everywhere in the line.
        if isinstance(node, ast.Name) and node.id in used:
            node.id = _INDEX_PREFIX + node.id
    for node in ast.walk(tree):
        # Only a subscript makes `k` an index: elsewhere it is a parameter or a defined name.
        # `arr[i + 1]` uses the index i too.
        if not isinstance(node, ast.Subscript):
            continue
        for name in ast.walk(node.slice):
            if isinstance(name, ast.Name) and (name.id in index or name.id == _NODE_INDEX):
                name.id = _INDEX_PREFIX + name.id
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
        # `edges[i] != i`: i indexes in one term, so it is the position in the other too.
        indexing = frozenset(re.findall(r"\[\s*([a-z]+)\s*[\]+-]", text)) & set(index)
        chain: list = [_expression(variant[0], index, indexing)]
        for op, term in zip(ops, variant[1:], strict=True):
            chain += [op, _expression(term, index, indexing)]
        chains.append(chain)
    return chains


# `0 <= parent[i] < n for all i >= 1`: a chain that holds only where its condition does.
_CONDITION = re.compile(
    r"^(.+?)[,\s]+(?:for\s+(?:all\s+|each\s+|every\s+|any\s+)?|where\s+)(?:valid\s+)?(.+)$"
)


def _conditional(text: str, index: tuple[str, ...]) -> list[list] | None:
    """Chains of `text` guarded by a trailing `for all i >= 1`; None when there is no such tail."""
    found = _CONDITION.match(text)
    if not found:
        return None
    body, condition = found.groups()
    chains = _chains(body, index)
    if re.fullmatch(r"(?:valid\s+)?(?:[ijk]|[A-Za-z_]\w*\[[ijk]\])", condition.strip()):
        return chains
    test = _expression(condition, index)
    if not isinstance(test, ast.Compare):
        raise ValueError("not a condition")
    for name in ast.walk(test):
        if isinstance(name, ast.Name) and name.id in index:
            name.id = _INDEX_PREFIX + name.id
    return [[_Guarded(test, chain)] for chain in chains]


@dataclass
class _Guarded:
    """A chain that only applies where `test` holds; `_compare` turns it into an IfExp."""

    test: ast.expr
    chain: list


def _compare(chain: list) -> ast.expr:
    if len(chain) == 1 and isinstance(chain[0], _Guarded):
        guarded = chain[0]
        return ast.IfExp(test=guarded.test, body=_compare(guarded.chain), orelse=ast.Constant(True))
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
    """The characters a `consists of` description allows; raises ValueError when unknown.

    Quoted characters (`'+'`, `"!@#"`) are taken as they are and the words around them
    (`plus`, `period`) only name them; ranges (`'a' to 'j'`, `0-9`) are expanded.
    """
    if re.search(r"\b(?:number|exactly|at\s+(?:least|most)|even|odd|once|twice)\b", description):
        raise ValueError("a count of characters, not an alphabet")
    allowed = ""
    description = _DIGIT_PAIR.sub(r"'\1' and '\2'", description)
    description = re.sub(r"\b(lower|upper)[\s-]+case\b", r"\1case", description, flags=re.I)

    def expand(found: re.Match) -> str:
        nonlocal allowed
        first, last = found.group(2), found.group(4)
        if first.isalnum() and last.isalnum() and first <= last:
            allowed += "".join(chr(c) for c in range(ord(first), ord(last) + 1))
            return ""
        return found.group(0)

    description = _CHAR_RANGE.sub(expand, description)
    quoted: list[str] = []

    def hold(found: re.Match) -> str:
        quoted.append(found.group(1) if found.group(1) is not None else found.group(2))
        return f" \x00{len(quoted) - 1}\x00 "

    description = re.sub(r"'([^']+)'|\"([^\"]+)\"", hold, description)
    # Brackets left outside quotes only group words: `letters (lower-case and upper-case)`.
    description = re.sub(r"[()\[\]{}]", ",", description)
    for raw in re.split(r",|\band\b|\bor\b|/", description):
        held = [quoted[int(n)] for n in re.findall(r"\x00(\d+)\x00", raw)]
        raw = re.sub(r"\b(?:a|an)\s+(?=[A-Za-z]{2})", "", raw)
        raw = re.sub(r"\x00\d+\x00", " ", raw)
        part = " ".join(_FILLER.sub(" ", " ".join(raw.split())).split()).lower().replace("-", "")
        for text in held:
            if len(text) == 1 or not re.search(r"\w", text):
                allowed += text
            else:
                raise ValueError(f"a quoted word {text!r}")
        if re.fullmatch(r"[a-z0-9]", part):
            allowed += part
        elif part in _CHARACTERS or part.rstrip("s") + "s" in _CHARACTERS:
            allowed += _CHARACTERS.get(part) or _CHARACTERS[part.rstrip("s") + "s"]
        elif part.endswith(" letters") and part[: -len(" letters")] in _CHARACTERS:
            allowed += _CHARACTERS[part[: -len(" letters")]]
        elif part and not held:
            raise ValueError(f"unknown characters {part!r}")
    if not allowed:
        raise ValueError("no characters")
    return allowed


def _call(function: str, argument: ast.expr) -> ast.expr:
    return ast.Call(func=ast.Name(function), args=[argument], keywords=[])


def _subjects(text: str) -> list[str]:
    text = re.sub(r"^(?:both|all\s+of|each\s+of)\s+|\s+both$", "", text.strip(), flags=re.I)
    return [s for s in re.split(r",\s*(?:and\s+)?|\s+and\s+", text) if s]


class _Reader:
    """Turns the lines of one Constraints section into clause expressions."""

    def __init__(self, signature: Signature, statement: str = ""):
        self.params = {n for n, _ in signature.params}
        self.types = dict(signature.params)
        self.node_params = [n for n, t in signature.params if t in ("ListNode", "TreeNode")]
        self.index = tuple(v for v in _INDEX if v not in self.params)
        self.aliases: dict[str, ast.expr] = {}
        self.statement = statement
        self.directed = bool(re.search(r"\bdirected\b", statement)) and not re.search(
            r"\bundirected\b|\bbidirectional\b", statement
        )

    def scan(self) -> None:
        """Learn the names the statement defines outside the Constraints section.

        `edges[i] = [ai, bi]` makes `ai` the first item of each edge, `nums of length n` makes
        `n` the length of nums and `an m x n matrix grid` gives its rows and columns. Names
        the constraints already define keep their meaning.
        """
        text = _INVISIBLE.sub("", self.statement.replace("`", ""))
        found_all = [m.groups() for m in _STATEMENT_DEFINITION.finditer(text)]
        found_all += [(b, "[i]", n) for b, n in _ELEMENT_DEFINITION.findall(text)]
        for base, indexed, names in found_all:
            if base not in self.params:
                continue
            base += indexed or ""
            for position, name in enumerate(n.strip() for n in names.split(",")):
                if name not in self.params:
                    self.aliases.setdefault(name, _expression(f"{base}[{position}]", self.index))
        for found in _LENGTH_OF.finditer(text):
            base, name = found.groups()
            if base in self.params and name not in self.params and len(name) <= 2:
                self.aliases.setdefault(name, _expression(f"len({base})", self.index))
        for found in _SHAPE.finditer(text):
            rows, columns, base = found.groups()
            if base not in self.params:
                continue
            for name, length in ((rows, f"len({base})"), (columns, f"len({base}[0])")):
                if name not in self.params:
                    self.aliases.setdefault(name, _expression(length, self.index))

    def fallback(self) -> None:
        """Statements often name sizes `n` and `m` without defining them: with a single array
        (or a single matrix) parameter they are its length (or rows and columns). A wrong
        guess is caught by the official examples, which drop the clause."""
        lists = [n for n, t in self.types.items() if t.startswith("list<") or t == "string"]
        if len(lists) != 1:
            return
        base = lists[0]
        if self.types[base].startswith("list<list<"):
            pairs = (("m", f"len({base})"), ("n", f"len({base}[0])"))
        else:
            pairs = (("n", f"len({base})"),)
        for name, length in pairs:
            # `row.length == 2n` (left unread) says n is not the length itself.
            if re.search(rf"\d{name}\b|\b{name}\s*[*+]|[*+]\s*{name}\b", self.statement):
                continue
            if name not in self.params:
                self.aliases.setdefault(name, _expression(length, self.index))

    def edge_lists(self, text: str) -> list[str]:
        """The edge-list parameters a sentence speaks of: those it names, else the only one."""
        lists = [n for n, t in self.types.items() if t.startswith("list<list<int")]
        named = [n for n in lists if re.search(rf"\b{re.escape(n)}\b", text)]
        if named:
            return named
        if len(lists) == 1:
            return lists
        edges = [n for n in lists if "edge" in n.lower()]
        if edges:
            return edges
        raise ValueError("no edge list")

    def strings(self, text: str) -> list[str]:
        """The subjects of a sentence; `all strings` or `both strings` mean every text parameter."""
        text = re.sub(
            r"^(?:each|all|every)\s+(?:the\s+)?(?:characters?|letters?)\s+(?:in|of)\s+|^(?:all\s+)?(?:the\s+)?string\s+",
            "",
            text.strip(),
            flags=re.I,
        )
        text = re.sub(r"\s+except\s+.*$", "", text)
        if re.fullmatch(
            r"(?:all|both|each|every)\s+(?:the\s+)?(?:input\s+|given\s+)?(?:strings?|words?)",
            text.strip(),
            re.I,
        ):
            texts = [n for n, t in self.types.items() if t in ("string", "list<string>")]
            if texts:
                return texts
        return _subjects(text)

    def collection(self, text: str) -> ast.expr:
        """`subject` as a whole list: `xi` (points[i][0]) means the list of every points[i][0].

        A subject written with its own index, `nums[i]`, speaks of each item instead. Aliases
        are only substituted later, so the choice is left to `_Collect`.
        """
        if re.search(r"\[[a-z]\]$", text.strip()):
            return self.subject(text)
        return _call(_COLLECT, self.subject(text))

    def quantity(self, text: str) -> ast.expr:
        """A described number: `the sum of nums`, `the length of s`, `the depth of the tree`."""
        text = text.strip()
        if _DEPTH.match(text) and self.node_params:
            return _expression(f"__depth({self.node_params[0]})", self.index)
        found = _SUM_OF.match(text)
        if found:
            subject = self.subject(found.group(1))
            return ast.Call(func=ast.Name("sum"), args=[subject], keywords=[])
        found = re.fullmatch(
            r"(?:the\s+)?number\s+of\s+(?:edges|roads|connections)(?:\s+in\s+the\s+graph)?",
            text,
            re.I,
        )
        if found:
            lists = self.edge_lists(text)
            return ast.Call(func=ast.Name("len"), args=[self.subject(lists[0])], keywords=[])
        found = re.fullmatch(r"(?:the\s+)?number\s+of\s+words\s+in\s+(\w+)", text, re.I)
        if found:
            return _call("__words", self.subject(found.group(1)))
        found = _LENGTH_SUBJECT.match(text)
        if found:
            return ast.Call(func=ast.Name("len"), args=[self.subject(found.group(1))], keywords=[])
        quoted = re.fullmatch(r"'(.*)'|\"(.*)\"", text)
        if quoted:
            return ast.Constant(quoted.group(1) if quoted.group(1) is not None else quoted.group(2))
        return self.subject(text)

    def properties(self, text: str) -> list[ast.expr] | None:
        """Clauses about numbers, counts and sets: parity, powers of two, palindromes, subsets,
        `between a and b`, `at least one word in s`; None when the sentence is none of these."""
        found = re.fullmatch(
            r"(.+?)\s+(?:is|are)\s+(?:in\s+(?:the\s+)?(?:24-hour\s+time\s+)?format(?:\s+\"?hh:mm\"?)?"
            r"|in\s+24-hour\s+time\s+format)|(?:all\s+)?(?:the\s+)?(.+?)\s+follow\s+the\s+hh:mm\s+format",
            text,
            re.I,
        )
        if found and (found.group(1) or found.group(2)):
            subject = found.group(1) or found.group(2)
            return [_call("__clock", self.subject(s)) for s in self.strings(subject)]
        found = re.fullmatch(r"(\w+)\s+divides\s+(.+)", text)
        if found:
            divisor, subject = (_normalize(g) for g in found.groups())
            return [_expression(f"({subject}) % ({divisor}) == 0", self.index)]
        found = re.fullmatch(
            r"no\s+letter\s+occurs\s+more\s+than\s+once\s+in\s+(?:any\s+string\s+of\s+)?(.+)",
            text,
            re.I,
        )
        if found:
            subjects = [
                re.sub(r"(?:\[[a-z]\])+$", "", s)
                for s in re.split(r"\s+or\s+|\s+and\s+", found.group(1))
            ]
            return [
                _call("__unique", _expression(f"{_normalize(s)}[i]", self.index)) for s in subjects
            ]
        found = re.fullmatch(
            r"each\s+(?:value|element|number|integer|key)\s+(?:in\s+(?:the\s+)?)?(.+?)\s+is\s+(?:unique|distinct)",
            text,
            re.I,
        )
        if found:
            return [_call("__unique", _call(_COLLECT, self.subject(found.group(1))))]
        found = re.fullmatch(
            r"(.+?)\s+is\s+sorted\s+by\s+(\w+)\s+in\s+(?:an?\s+)?([\w-]+)\s+order", text
        )
        if found:
            order = _ORDERS[found.group(3).lower()]
            return [
                ast.Call(
                    func=ast.Name("__ordered"),
                    args=[_call(_COLLECT, self.subject(found.group(2))), ast.Constant(order)],
                    keywords=[],
                )
            ]
        found = re.fullmatch(r"(.+?)\s+(?:is|are)\s+(?:both\s+)?sorted", text)
        if found:
            return [
                ast.Call(
                    func=ast.Name("__ordered"),
                    args=[self.subject(s), ast.Constant("<=")],
                    keywords=[],
                )
                for s in _subjects(found.group(1))
            ]
        found = re.fullmatch(
            r"(.+?)\s+(?:is|are)\s+(?:a\s+)?permutations?(?:\s+of\s+(?:all\s+)?(?:the\s+)?(?:numbers|integers)?\s*"
            r"(?:from|between|in\s+the\s+range)?\s*\[?\s*(-?\w+)\s*(?:,|to|and)\s*(?:-?\w+,\s*)*(?:\.\.\.,\s*)?"
            r"(.+?)\]?)?",
            text,
        )
        if found:
            subjects = _subjects(found.group(1))
            if not found.group(2):
                return [_call("__permutation_any", self.subject(s)) for s in subjects]
            low, high = (_expression(_normalize(g), self.index) for g in found.group(2, 3))
            return [
                ast.Call(
                    func=ast.Name("__permutation_range"),
                    args=[self.subject(s), low, high],
                    keywords=[],
                )
                for s in subjects
            ]
        found = _HAS_PARITY.match(text)
        if found:
            remainder = 0 if found.group(2) == "even" else 1
            return [
                _expression(f"len({_normalize(found.group(1))}) % 2 == {remainder}", self.index)
            ]
        for pattern, function in (
            (_POWER_OF_TWO, "__power_of_two"),
            (_PALINDROME, "__palindrome"),
            (_NOT_EMPTY, None),
        ):
            found = pattern.match(text)
            if found:
                subjects = _subjects(found.group(1))
                if function is None:
                    return [
                        _compare([_call("len", self.quantity(s)), ">=", ast.Constant(1)])
                        for s in subjects
                    ]
                return [_call(function, self.subject(s)) for s in subjects]
        for pattern, function in (
            (_COPRIME, "__coprime"),
            (_SUBSEQUENCE, "__subsequence"),
            (_SUBSET, "__subset"),
        ):
            found = pattern.match(text)
            if found:
                args = [self.subject(found.group(1)), self.subject(found.group(2))]
                return [ast.Call(func=ast.Name(function), args=args, keywords=[])]
        found = _BETWEEN.match(text)
        if found:
            low, high = (
                _expression(_normalize(g.replace(",", "")), self.index) for g in found.groups()[1:]
            )
            return [_compare([low, "<=", self.quantity(found.group(1)), "<=", high])]
        found = _AT_LEAST.match(text)
        if found:
            if found.group(1):
                bound, amount, what, subject = found.group(1, 2, 3, 4)
            else:
                subject, bound, amount, what = found.group(5, 6, 7, 8)
            op = {"at least": ">=", "at most": "<=", "exactly": "=="}[
                " ".join(bound.lower().split())
            ]
            quoted = re.fullmatch(r"'(.)'|\"([^\"]*)\"", amount)
            if quoted and not what:
                what, amount = quoted.group(1) or quoted.group(2), "one"
            elif what:
                what = what.lower().rstrip("s") + "s"
                if what == "tokens":
                    what = "words"
            elif amount.isdigit():
                what, amount = amount, "one"
            else:
                raise ValueError("what is counted")
            times = _NUMBERS.get(amount.lower()) or int(amount)
            count = ast.Call(
                func=ast.Name("__count_of"),
                args=[self.subject(subject), ast.Constant(what)],
                keywords=[],
            )
            return [_compare([count, op, ast.Constant(times)])]
        found = _ALL_SAME.match(text)
        if found:
            subject = found.group(1)
            if text.lower().endswith("same length"):
                subject = f"{subject}[i].length"
            return [_call("__same", self.collection(re.sub(r"\bthe\s+", "", subject)))]
        found = _DIFFERENT.match(text)
        if found:
            subjects = [self.subject(s) for s in _subjects(found.group(1))]
            return [_call("__unique", ast.List(subjects))]
        found = _FREQUENCY.match(text)
        if found:
            times = [
                {"once": 1, "twice": 2, "thrice": 3}[w]
                for w in re.findall(r"once|twice|thrice", found.group(2))
            ]
            return [
                ast.Call(
                    func=ast.Name("__frequencies"),
                    args=[self.subject(found.group(1)), ast.List([ast.Constant(t) for t in times])],
                    keywords=[],
                )
            ]
        found = _UNNESTED.match(text)
        if found:
            name = found.group(1)
            if not name:
                strings = [n for n, t in self.types.items() if t == "string"]
                if len(strings) != 1:
                    raise ValueError("which string has no nesting")
                name = strings[0]
            return [_call("__unnested", self.subject(name))]
        return None

    def graph(self, text: str) -> list[ast.expr] | None:
        """Clauses of a sentence about edges or trees, or None when it is about neither."""
        lowered = text.lower()
        if re.search(r"\b(?:valid\s+)?binary\s+search\s+trees?\b", lowered) and self.node_params:
            return [_expression(f"__bst({p})", self.index) for p in self.node_params]
        if re.search(
            r"\b(?:valid|form|forms|represents?)\s+(?:an?\s+)?(?:valid\s+)?(?:undirected\s+)?trees?\b",
            lowered,
        ):
            parents = [
                n for n, t in self.types.items() if t == "list<int>" and "parent" in n.lower()
            ]
            if parents:
                return [_expression(f"__parent_tree({p})", self.index) for p in parents]
            lists = self.edge_lists(text)
            nodes = ", n" if "n" in self.params and len(lists) == 1 else ""
            return [_expression(f"__tree({e}{nodes})", self.index) for e in lists]
        clauses = []
        if re.search(r"\bmay\b|\bcan\b", lowered):
            return None
        if re.fullmatch(
            r"(?:the\s+)?(?:given\s+)?graph\s+is\s+connected|there\s+is\s+at\s+least\s+one\s+path\s+between"
            r"\s+any\s+two\s+nodes|each\s+vertex\s+can\s+be\s+reached\s+directly\s+or\s+indirectly\s+from"
            r"\s+every\s+other\s+vertex",
            lowered,
        ):
            lists = self.edge_lists(text)
            nodes = ", n" if "n" in self.params and len(lists) == 1 else ""
            return [_expression(f"__connected({e}{nodes})", self.index) for e in lists]
        if re.fullmatch(r"(?:the\s+)?(?:given\s+)?graph\s+is\s+a\s+tree", lowered):
            lists = self.edge_lists(text)
            nodes = ", n" if "n" in self.params and len(lists) == 1 else ""
            return [_expression(f"__tree({e}{nodes})", self.index) for e in lists]
        if _EDGE_REPEATS.search(text) and re.search(
            r"edge|road|connection|pair|highway|flight|path|bridge|link|street", lowered
        ):
            ordered = self.directed or re.search(r"\bpairs?\b", lowered)
            function = "__unique_pairs" if ordered else "__unique_edges"
            clauses += [_expression(f"{function}({e})", self.index) for e in self.edge_lists(text)]
        if _SELF_LOOPS.search(text):
            clauses += [
                _expression(f"__no_self_loop({e})", self.index) for e in self.edge_lists(text)
            ]
        if _ACYCLIC.search(text) and re.search(r"graph|edge|prerequisite|cycle", lowered):
            clauses += [_expression(f"__acyclic({e})", self.index) for e in self.edge_lists(text)]
        return clauses or None

    def words(self, text: str) -> list[ast.expr] | None:
        """Clauses of the other sentence forms this parser reads, or None for none of them."""
        clauses = self.properties(text)
        if clauses is not None:
            return clauses
        found = re.fullmatch(
            r"(.+?)\s+(?:has|contains|will\s+have|consists\s+of)\s+exactly\s+(one|two|\d+)\s+'(.)'"
            r"(?:\s+(?:character|symbol))?",
            text,
        )
        if found:
            times = {"one": 1, "two": 2}.get(found.group(2)) or int(found.group(2))
            count = ast.Call(
                func=ast.Name("__occurrences"),
                args=[self.subject(found.group(1)), ast.Constant(found.group(3))],
                keywords=[],
            )
            return [_compare([count, "==", ast.Constant(times)])]
        found = re.fullmatch(
            r"each\s+character\s+(?:occurs|appears)\s+at\s+most\s+once\s+in\s+(\w+)", text, re.I
        )
        if found:
            return [_call("__unique", self.subject(found.group(1)))]
        found = _ANSWER_FITS.match(text)
        if found:
            return [_expression(f"__fits({_OUTPUT}, {found.group(1)})", self.index)]
        found = _BALANCED.match(text)
        if found:
            name = found.group(1) or found.group(2)
            if not name:
                strings = [n for n, t in self.types.items() if t == "string"]
                if len(strings) != 1:
                    raise ValueError("which string is balanced")
                name = strings[0]
            return [_call("__balanced", self.subject(name))]
        found = _SYMMETRIC.match(text)
        if found:
            return [_call("__symmetric", self.subject(found.group(1)))]
        found = _NO_DUPLICATE.match(text)
        if found:
            return [_call("__unique", self.subject(s)) for s in _subjects(found.group(1))]
        found = _NOT_INSIDE.match(text)
        if found:
            item, container = (
                (found.group(1), found.group(2))
                if found.group(1)
                else (
                    found.group(4),
                    found.group(3),
                )
            )
            # One expression, so that `graph[u] does not contain u` binds u in both places.
            return [_expression(_normalize(f"{item} not in {container}"), self.index)]
        found = re.fullmatch(r"(.+?)\s+is\s+(?:always\s+)?('[^']*'|\"[^\"]*\")", text)
        if found:
            return [_compare([self.subject(found.group(1)), "==", self.quantity(found.group(2))])]
        found = _PERMUTATION_RANGE.match(text)
        if found:
            low, high = (_expression(_normalize(g), self.index) for g in found.groups()[1:])
            return [
                ast.Call(
                    func=ast.Name("__permutation_range"),
                    args=[self.subject(found.group(1)), low, high],
                    keywords=[],
                )
            ]
        found = _LEADING_ZERO.match(text)
        if found:
            subjects = self.strings(re.sub(r"\bboth\s+", "", found.group(1), flags=re.I))
            return [_call("__no_leading_zero", self.subject(s)) for s in subjects]
        found = _TRIMMED.match(text)
        if found:
            subject = found.group(1) or found.group(2) or found.group(3) or "all strings"
            return [_call("__trimmed", self.subject(s)) for s in self.strings(subject)]
        found = _SPACED.match(text)
        if found:
            return [_call("__single_spaced", self.subject(found.group(1) or found.group(2)))]
        if _NODE_UNIQUE.match(text):
            if not self.node_params:
                raise ValueError("node values without a node parameter")
            return [_call("__unique", _expression(_VALUES, self.index))]
        found = _SORTED_MORE.match(text)
        if found:
            order = _ORDERS[" ".join(found.group(2).lower().split())]
            return [
                ast.Call(
                    func=ast.Name("__ordered"),
                    args=[self.collection(s), ast.Constant(order)],
                    keywords=[],
                )
                for s in _subjects(found.group(1))
            ]
        found = _DIVISIBLE.match(text)
        if found:
            subject, divisor = (_normalize(g) for g in found.groups())
            return [_expression(f"({subject}) % ({divisor}) == 0", self.index)]
        found = _PRIME.match(text)
        if found:
            return [_call("__prime", self.subject(s)) for s in _subjects(found.group(1))]
        found = _PERMUTATION.match(text)
        if found:
            return [
                ast.Call(
                    func=ast.Name("__permutation"),
                    args=[self.subject(found.group(1)), self.subject(found.group(2))],
                    keywords=[],
                )
            ]
        found = _ANAGRAM.match(text)
        if found:
            return [
                ast.Call(
                    func=ast.Name("__permutation"),
                    args=[
                        _call("list", self.subject(found.group(1))),
                        _call("list", self.subject(found.group(2))),
                    ],
                    keywords=[],
                )
            ]
        found = _MOUNTAIN.match(text)
        if found:
            return [_call("__mountain", self.subject(found.group(1)))]
        found = _INSIDE.match(text)
        if found and found.group(2) in self.params | set(self.aliases):
            container = self.subject(found.group(2))
            return [
                ast.Compare(left=self.subject(s), ops=[ast.In()], comparators=[container])
                for s in _subjects(found.group(1))
            ]
        found = None if _UNIQUE.match(text) else _UNIQUE_MORE.match(text)
        if found:
            subject, verb = found.group(1), found.group(2).lower()
            # `graph[i] is unique` speaks of each graph[i], like `contains unique values`.
            per_item = verb.startswith(("consist", "contain", "ha")) or (
                verb == "is" and re.search(r"\[[a-z]\]$", subject.strip()) is not None
            )
            if subject.startswith(("(", "[")):
                return [_call("__unique", self.collection(subject))]
            # `points[i] are unique` speaks of the points, `words[i] has unique letters` of
            # the letters of each word.
            return [
                _call(
                    "__unique",
                    self.subject(s)
                    if per_item
                    else self.collection(re.sub(r"(?:\[[a-z]\])+$", "", s)),
                )
                for s in _subjects(subject)
            ]
        for pattern, op in _RELATION_WORDS:
            parts = pattern.split(text, maxsplit=1)
            if len(parts) == 2:
                left, right = self.quantity(parts[0]), self.quantity(_normalize(parts[1]))
                return [_compare([left, op, right])]
        return None

    def known(self, tree: ast.AST) -> bool:
        names = _names(tree) - {_VALUES, _OUTPUT}
        return names <= self.params | set(self.aliases)

    def subject(self, text: str) -> ast.expr:
        lowered = text.lower()
        if self.node_params and re.fullmatch(
            r"(?:the\s+)?(?:values?\s+(?:of|in)\s+)?(?:the\s+)?(?:tree|list|linked list|nodes?)"
            r"|(?:each\s+)?node'?s?\s+values?"
            r"|(?:the\s+)?(?:values\s+)?node\.val",
            lowered,
        ):
            return _expression(_VALUES, self.index)
        # `the given points` or `all the intervals` name the parameter itself.
        bare = re.sub(
            r"^(?:all\s+)?(?:of\s+)?(?:the\s+)?(?:given\s+)?(?:(?:values|integers|elements|numbers)\s+"
            r"(?:of|in)\s+(?:the\s+)?)?(?:string\s+|array\s+|integer\s+)?",
            "",
            text.strip(),
            flags=re.I,
        )
        bare = re.sub(r"\s+array$", "", bare)
        if bare in self.params:
            text = bare
        return _expression(_normalize(text), self.index)

    def phrase(self, line: str) -> list[ast.expr]:
        """Clauses of a sentence-like line; raises ValueError when it is not understood."""
        text = _ASIDE.sub("", line.strip()).strip().rstrip(".").strip()
        text = _PREAMBLE.sub("", text)
        text = re.sub(r"\s+(?:is|are)\s+guaranteed\s+to\s+be\s+", " is ", text)
        text = re.sub(r"\s+(?:is|are)\s+guaranteed\s+to\s+", " ", text)
        text = re.sub(r"^each\s+(?=[A-Za-z_]\w*\[)", "", text, flags=re.I)
        if text[:1].islower() is False and text.split(" ")[0] not in self.params:
            text = text[:1].lower() + text[1:] if text[:1].isalpha() else text
        if re.search(r"\bmay\b(?!\s+not)", text) and not re.search(r"\bmay\s+not\b", text):
            # `The graph may contain self-loops` allows something: it rules nothing out.
            return []
        # A newer form that matches but cannot read its subject leaves the line to the others.
        for reader in (self.graph, self.words):
            try:
                clauses = reader(text)
            except (ValueError, SyntaxError, KeyError):
                continue
            if clauses is not None:
                return clauses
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
            if name:
                return [_expression(f"{counts[0]} == {name.group(1)}", self.index)]
            raise ValueError("unread node count")
        found = _REPRESENTS.match(text)
        if found:
            low, high = (_expression(_normalize(g), self.index) for g in found.groups()[1:])
            return [
                _compare([low, "<=", _call("int", self.subject(s)), "<=", high])
                for s in _subjects(found.group(1))
            ]
        found = _RANGE.match(text)
        if found:
            subject, low, high = (_normalize(g) for g in found.groups())
            try:
                return [_compare(c) for c in _chains(f"{low} <= {subject} <= {high}", self.index)]
            except ValueError:
                bounds = [_expression(low, self.index), _expression(high, self.index)]
                quantity = self.quantity(found.group(1))
                return [_compare([bounds[0], "<=", quantity, "<=", bounds[1]])]
        found = _IS_CHAR.match(text) or _CHARSET.match(text)
        if found:
            description = re.sub(r"\s+if\s+it\s+is\s+non-empty$", "", found.group(2))
            extra = []
            counted = re.search(
                r",?\s+and\s+exactly\s+(one|two|\d+)\s+'(.)'(?:\s+symbol)?", description
            )
            if counted:
                description = description.replace(counted.group(0), f", '{counted.group(2)}'")
                times = {"one": 1, "two": 2}.get(counted.group(1)) or int(counted.group(1))
                extra.append((counted.group(2), times))
            distinct = re.search(r"\b(?:distinct|unique)\s+", description)
            description = re.sub(r"\b(?:distinct|unique)\s+", "", description)
            allowed = _characters(description)
            clauses: list[ast.expr] = []
            for s in self.strings(found.group(1)):
                subject = self.subject(s)
                clauses.append(
                    ast.Call(
                        func=ast.Name("__within"),
                        args=[subject, ast.Constant(allowed)],
                        keywords=[],
                    )
                )
                if distinct:
                    clauses.append(_call("__unique", subject))
                for char, times in extra:
                    clauses.append(
                        _compare(
                            [
                                ast.Call(
                                    func=ast.Name("__occurrences"),
                                    args=[subject, ast.Constant(char)],
                                    keywords=[],
                                ),
                                "==",
                                ast.Constant(times),
                            ]
                        )
                    )
            return clauses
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
            return [
                _expression(f"({_normalize(s)}) % 2 == {remainder}", self.index)
                for s in _subjects(found.group(1))
            ]
        found = _MEMBER.match(text)
        if found:
            subject = found.group(1) or found.group(3)
            listed = found.group(2) or found.group(4)
            listed = re.sub(r"(?<=\d)'s\b", "", listed).replace("and/or", ",")
            options = [
                o.strip() for o in re.split(r",?\s*\bor\b,?\s*|,|\s+and\s+", listed) if o.strip()
            ]
            members = [ast.literal_eval(o) for o in options]
            return [
                ast.Call(
                    func=ast.Name("__among"),
                    args=[self.subject(s), ast.List([ast.Constant(m) for m in members])],
                    keywords=[],
                )
                for s in _subjects(subject)
            ]
        return self.compound(text)

    def compound(self, text: str) -> list[ast.expr]:
        """`X are unique and sorted in ascending order`: each half read on its own."""
        parts = re.split(r",\s+and\s+", text, maxsplit=1)
        if len(parts) == 2:
            return self.phrase(parts[0]) + self.phrase(parts[1])
        # `num consists of digits and does not contain leading zeros`: one subject, two verbs.
        found = re.fullmatch(
            r"(\S+)\s+(.+?)\s+and\s+((?:does|do|is|are|has|have|contains?|consists?|will)\b.+)",
            text,
        )
        if found:
            subject, first, second = found.groups()
            return self.phrase(f"{subject} {first}") + self.phrase(f"{subject} {second}")
        found = re.fullmatch(r"(.+?)\s+(are|is)\s+(.+?)\s+and\s+(?:are\s+|is\s+)?(.+)", text)
        if not found:
            raise ValueError("unknown sentence")
        subject, verb, first, second = found.groups()
        return self.phrase(f"{subject} {verb} {first}") + self.phrase(f"{subject} {verb} {second}")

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
                    name_side, other = _solve(name_side, other)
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


_COLLECT = "__collect"


class _Collect(ast.NodeTransformer):
    """Resolve `__collect(x)`: `__all(x)` when x has a free index variable, else x itself."""

    def visit_Call(self, node: ast.Call) -> ast.expr:  # noqa: N802
        self.generic_visit(node)
        if isinstance(node.func, ast.Name) and node.func.id == _COLLECT:
            inner = node.args[0]
            if _free(inner, {}) is not None:
                return _call("__all", inner)
            return inner
        return node


def _solve(side: ast.expr, other: ast.expr) -> tuple[ast.expr, ast.expr]:
    """Turn `n + 1 == x` into `n == x - 1` (also `-`, `*`), so that n can become an alias."""
    if not isinstance(side, ast.BinOp) or type(side.op) not in (ast.Add, ast.Sub, ast.Mult):
        return side, other
    left, right = side.left, side.right
    if isinstance(left, ast.Constant) and isinstance(right, ast.Name):
        if isinstance(side.op, ast.Sub):
            return side, other
        left, right = right, left
    if not (isinstance(left, ast.Name) and isinstance(right, ast.Constant)):
        return side, other
    inverse = {ast.Add: ast.Sub(), ast.Sub: ast.Add(), ast.Mult: ast.FloorDiv()}[type(side.op)]
    return left, ast.BinOp(left=other, op=inverse, right=right)


# A semantic guarantee: a promise about validity, existence or the answer that no generic
# parser can check. These lines are reported apart and left out of the unread rate.
GUARANTEE = "guarantee"
_KINDS = (
    (
        GUARANTEE,
        re.compile(
            r"\b(?:valid|guaranteed|generated|possible|exists?|assume|answer|result|output|"
            r"consistent|reachable|solvable|always|can\s+be\s+(?:shown|proven)|fits?|32-bit|"
            r"64-bit|overlap|rules)\b",
            re.I,
        ),
    ),
    ("relation", re.compile(r"<=|>=|<|>|==|!=|≤|≥")),
    ("graph", re.compile(r"\b(?:tree|node|edge|graph|connected|cycle|road|vert(?:ex|ices))", re.I)),
    ("count", re.compile(r"\b(?:at least|at most|exactly|number of|only one)\b", re.I)),
    ("text", re.compile(r"\b(?:letter|digit|character|word|space|format|string|case)", re.I)),
    (
        "order",
        re.compile(r"\b(?:sorted|increasing|decreasing|unique|distinct|permutation)\b", re.I),
    ),
)


def kind(line: str) -> str:
    """What an unread constraint line is about, for the report: the first matching kind."""
    return next((name for name, pattern in _KINDS if pattern.search(line)), "other")


def section(statement: str) -> list[str] | None:
    """The non-empty lines of the Constraints section, or None when there is none."""
    found = _SECTION.search(statement)
    if not found:
        return None
    text = _INVISIBLE.sub("", found.group(1)).replace("\xa0", " ")
    return [line.strip() for line in text.splitlines() if line.strip()]


def _read(
    lines: list[str], signature: Signature, statement: str = ""
) -> tuple[list[ast.expr], list[str], _Reader]:
    """Parse every line; return (clause trees, unread lines, reader)."""
    reader = _Reader(signature, statement)
    chains_of: dict[int, list[list]] = {}
    phrases: dict[int, list[ast.expr]] = {}
    unread: list[str] = []
    node_val = re.compile(rf"\b(?:{'|'.join(reader.node_params) or '(?!)'})\.val\b")
    for n, line in enumerate(lines):
        line = node_val.sub("Node.val", line)
        if reader.define(line):
            continue
        try:
            chains_of[n] = _chains(_normalize(_PREAMBLE.sub("", line)), reader.index)
            continue
        except ValueError:
            pass
        try:
            guarded = _conditional(_normalize(line), reader.index)
            if guarded is not None:
                chains_of[n] = guarded
                continue
        except ValueError:
            pass
        try:
            phrases[n] = reader.phrase(line)
        except (ValueError, SyntaxError, KeyError):
            unread.append(line)
    # What the constraints define comes first, then what the statement says around them.
    while any(reader.learn(chains) for chains in chains_of.values()):
        pass
    reader.scan()
    while any(reader.learn(chains) for chains in chains_of.values()):
        pass
    reader.fallback()
    while any(reader.learn(chains) for chains in chains_of.values()):
        pass
    trees = []
    substitute = _Substitute(reader.aliases)
    for n in sorted(chains_of.keys() | phrases.keys()):
        candidates = [_compare(c) for c in chains_of.get(n, [])] + phrases.get(n, [])
        readable = False
        for tree in candidates:
            tree = _Collect().visit(substitute.visit(tree))
            if not reader.known(tree):
                continue
            if _is_definition(tree):
                readable = True
                continue
            trees.append(ast.fix_missing_locations(tree))
            readable = True
        # A line whose every clause names something unknown is not read, chain or sentence.
        if not readable and (n in chains_of or phrases.get(n)):
            unread.append(lines[n])
    return trees, unread, reader


def _is_definition(tree: ast.expr) -> bool:
    """A chain left as `x == x` once its alias is substituted checks nothing."""
    return (
        isinstance(tree, ast.Compare)
        and len(tree.ops) == 1
        and isinstance(tree.ops[0], ast.Eq)
        and ast.dump(tree.left) == ast.dump(tree.comparators[0])
    )


def build_validator(
    statement: str, signature: Signature, examples: list[dict], guess_powers: bool = True
) -> Parsed:
    """Read the Constraints section of `statement` into a validator checked on `examples`.

    `guess_powers` reads `104` as 10^4 when the superscript is lost; turn it off for a statement
    whose powers are written with `^` (see exponents.py), where `104` is the number itself.

    `examples` are the official tests; a clause that rejects one of them, or cannot be
    evaluated on one, is discarded. Without official examples nothing can be checked, so no
    validator is built.
    """
    lines = section(statement)
    if lines is None:
        return Parsed(None, "no Constraints section")
    token = _GUESS_POWERS.set(guess_powers)
    try:
        trees, unread, reader = _read(lines, signature, statement)
    finally:
        _GUESS_POWERS.reset(token)
    parsed = Parsed(None, lines=len(lines), unread_lines=len(unread), unread=unread)
    if not examples:
        parsed.unreadable = "no official example to check the constraints against"
        return parsed
    inputs = [_values(e["input"], reader.node_params, e.get("output")) for e in examples]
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
        reason = (
            None if test.get("official") else validator.rejection(test["input"], test.get("output"))
        )
        if reason is None:
            kept.append(test)
        else:
            rejected.append(reason)
    return kept, rejected
