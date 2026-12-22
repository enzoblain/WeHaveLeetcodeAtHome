"""Hand-written constraint validators for the problems whose Constraints section the parser of
constraints.py cannot read.

Each entry maps a problem id to its clauses: a short label and a check of the test inputs.
Labels state the constraint as a bound or a rule, never in the statement's words, so no
statement text is kept in the repository. The checks come from the Constraints section and
from the definitions the statement gives before the examples (a date format, a value range).
"""

import datetime
import math
import re
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass

from .constraints import Validator

Check = Callable[[dict], object]
Clause = tuple[str, Check]

_MONTHS = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
_COMPLEX = re.compile(r"(-?\d+)\+(-?\d+)i")
_FRACTION = re.compile(r"([+-]?)(\d+)/(\d+)")
_DOMAIN = re.compile(r"(\d+) [a-z]+\.[a-z]+(?:\.[a-z]+)?")
_RATIONAL = re.compile(r"(0|[1-9]\d{0,3})(?:\.(\d{0,4})(?:\((\d{1,4})\))?)?")
_DAY = re.compile(r"(\d{1,2})(st|nd|rd|th) (\w{3}) (\d{4})")
_CLOCK = re.compile(r"[\d?]{2}:[\d?]{2}")


def _between(value: object, low: float, high: float) -> bool:
    return isinstance(value, int | float) and not isinstance(value, bool) and low <= value <= high


def _ints(items: list, low: int, high: int) -> bool:
    return all(_between(x, low, high) for x in items)


def _size(items: object, low: int, high: int) -> bool:
    return items is not None and low <= len(items) <= high


def _nodes(level_order: list | None) -> list:
    return [v for v in level_order or [] if v is not None]


def _sorted(items: list) -> bool:
    return all(a <= b for a, b in zip(items, items[1:], strict=False))


def _rectangle(grid: list, rows: tuple[int, int], cols: tuple[int, int]) -> bool:
    return (
        _size(grid, *rows)
        and _size(grid[0], *cols)
        and all(len(row) == len(grid[0]) for row in grid)
    )


def _cells(grid: list, allowed: Callable[[object], bool]) -> bool:
    return all(allowed(cell) for row in grid for cell in row)


def _depth(level_order: list) -> int:
    """Depth of a tree given in LeetCode's level order, where null children are not expanded."""
    depth, level, position = 0, 1 if level_order and level_order[0] is not None else 0, 1
    while level:
        depth += 1
        children = level_order[position : position + 2 * level]
        position += 2 * level
        level = sum(v is not None for v in children)
    return depth


def _is_tree(count: int, edges: list) -> bool:
    """Whether `edges` over nodes 0..count-1 form one tree: count - 1 edges, no cycle."""
    if len(edges) != count - 1:
        return False
    parent = list(range(count))

    def root(x: int) -> int:
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b in edges:
        ra, rb = root(a), root(b)
        if ra == rb:
            return False
        parent[ra] = rb
    return True


def _acyclic(count: int, edges: list) -> bool:
    following = [[] for _ in range(count)]
    incoming = [0] * count
    for a, b in edges:
        following[a].append(b)
        incoming[b] += 1
    ready = [v for v in range(count) if incoming[v] == 0]
    seen = 0
    while ready:
        node = ready.pop()
        seen += 1
        for nxt in following[node]:
            incoming[nxt] -= 1
            if incoming[nxt] == 0:
                ready.append(nxt)
    return seen == count


def _edges(edges: list, count: int) -> bool:
    return all(len(e) == 2 and _ints(e, 0, count - 1) for e in edges)


def _iso_date(text: str, low: int, high: int) -> bool:
    try:
        day = datetime.date.fromisoformat(text)
    except (TypeError, ValueError):
        return False
    return len(text) == 10 and low <= day.year <= high


def _month_day(text: str) -> bool:
    """`MM-DD` of a non-leap year (2023 is one)."""
    try:
        datetime.date.fromisoformat(f"2023-{text}")
    except (TypeError, ValueError):
        return False
    return len(text) == 5


def _clock(text: str) -> bool:
    return (
        isinstance(text, str)
        and re.fullmatch(r"\d\d:\d\d", text) is not None
        and int(text[:2]) <= 23
        and int(text[3:]) <= 59
    )


def _hidden_clock(text: str) -> bool:
    """`hh:mm` with some digits hidden by `?`, where some valid time fits."""
    if not isinstance(text, str) or not _CLOCK.fullmatch(text):
        return False
    return any(
        all(p in ("?", c) for p, c in zip(text, f"{h:02d}:{m:02d}", strict=True))
        for h in range(24)
        for m in range(60)
    )


def _balanced(text: str) -> bool:
    depth = 0
    for char in text:
        depth += {"(": 1, ")": -1}.get(char, 0)
        if depth < 0:
            return False
    return depth == 0


def _fractions(text: str) -> bool:
    """`±a/b±c/d...` with 1 to 10 fractions, each part in [1, 10] and irreducible."""
    if not isinstance(text, str) or text[:1] == "+":
        return False
    parts = re.findall(r"[+-]?\d+/\d+", text)
    if "".join(parts) != text or not 1 <= len(parts) <= 10:
        return False
    for part in parts:
        _, top, bottom = _FRACTION.fullmatch(part).groups()
        a, b = int(top), int(bottom)
        if not (1 <= a <= 10 and 1 <= b <= 10) or math.gcd(a, b) != 1:
            return False
    return True


def _baseball(operations: list) -> bool:
    """Each operation is C, D, + or an integer in range, with enough scores before it."""
    scores = 0
    for op in operations:
        if op == "+":
            if scores < 2:
                return False
            scores += 1
        elif op in ("C", "D"):
            if scores < 1:
                return False
            scores += -1 if op == "C" else 1
        elif re.fullmatch(r"-?\d+", op) and -3 * 10**4 <= int(op) <= 3 * 10**4:
            scores += 1
        else:
            return False
    return True


def _ipv4(text: str) -> bool:
    parts = text.split(".") if isinstance(text, str) else []
    return len(parts) == 4 and all(
        re.fullmatch(r"0|[1-9]\d{0,2}", p) and int(p) <= 255 for p in parts
    )


def _reformat_date(text: str) -> bool:
    found = _DAY.fullmatch(text) if isinstance(text, str) else None
    if not found or found.group(3) not in _MONTHS:
        return False
    day, suffix, month, year = found.groups()
    expected = {1: "st", 2: "nd", 3: "rd", 21: "st", 22: "nd", 23: "rd", 31: "st"}
    if suffix != expected.get(int(day), "th") or day.startswith("0"):
        return False
    try:
        datetime.date(int(year), _MONTHS.index(month) + 1, int(day))
    except ValueError:
        return False
    return 1900 <= int(year) <= 2100


def _complex(text: str) -> bool:
    found = _COMPLEX.fullmatch(text) if isinstance(text, str) else None
    return found is not None and all(-100 <= int(g) <= 100 for g in found.groups())


def _rational(text: str) -> bool:
    return isinstance(text, str) and _RATIONAL.fullmatch(text) is not None


def _rings(text: str) -> bool:
    return all(c in "RGB" for c in text[0::2]) and all(c in "0123456789" for c in text[1::2])


def _one_duplicate(nums: list) -> bool:
    """One value appears two or more times, every other value at most once."""
    return sum(1 for c in Counter(nums).values() if c >= 2) == 1


def _two_duplicates(nums: list) -> bool:
    counts = Counter(nums).values()
    return sum(c == 2 for c in counts) == 2 and all(c <= 2 for c in counts)


def _subdomains(entries: list) -> bool:
    for entry in entries:
        found = _DOMAIN.fullmatch(entry) if isinstance(entry, str) else None
        if not found or not 1 <= int(found.group(1)) <= 10**4:
            return False
    return True


def _probabilities(i: dict) -> bool:
    pairs = [tuple(sorted(e)) for e in i["edges"]]
    return all(a != b for a, b in pairs) and len(pairs) == len(set(pairs))


def _two_trees(low: int) -> list[Clause]:
    return [
        (f"{low} <= n <= 10**5", lambda i: _between(len(i["edges1"]) + 1, low, 10**5)),
        (f"{low} <= m <= 10**5", lambda i: _between(len(i["edges2"]) + 1, low, 10**5)),
        ("edges1 is a tree on 0..n-1", lambda i: _tree_edges(i["edges1"])),
        ("edges2 is a tree on 0..m-1", lambda i: _tree_edges(i["edges2"])),
    ]


def _tree_edges(edges: list) -> bool:
    count = len(edges) + 1
    return _edges(edges, count) and _is_tree(count, edges)


def _ancestors(i: dict) -> bool:
    n, edges = i["n"], i["edges"]
    pairs = [tuple(e) for e in edges]
    return (
        _edges(edges, n)
        and all(a != b for a, b in pairs)
        and len(pairs) == len(set(pairs))
        and _acyclic(n, edges)
    )


MANUAL: dict[int, list[Clause]] = {
    9: [("-2**31 <= x <= 2**31 - 1", lambda i: _between(i["x"], -(2**31), 2**31 - 1))],
    26: [
        ("1 <= nums.length <= 3 * 10**4", lambda i: _size(i["nums"], 1, 3 * 10**4)),
        ("-100 <= nums[i] <= 100", lambda i: _ints(i["nums"], -100, 100)),
        ("nums is non-decreasing", lambda i: _sorted(i["nums"])),
    ],
    27: [
        ("0 <= nums.length <= 100", lambda i: _size(i["nums"], 0, 100)),
        ("0 <= nums[i] <= 50", lambda i: _ints(i["nums"], 0, 50)),
        ("0 <= val <= 100", lambda i: _between(i["val"], 0, 100)),
    ],
    68: [
        ("1 <= words.length <= 300", lambda i: _size(i["words"], 1, 300)),
        ("1 <= words[i].length <= 20", lambda i: all(_size(w, 1, 20) for w in i["words"])),
        ("words[i] has no space", lambda i: all(" " not in w for w in i["words"])),
        ("1 <= maxWidth <= 100", lambda i: _between(i["maxWidth"], 1, 100)),
        ("words[i].length <= maxWidth", lambda i: all(len(w) <= i["maxWidth"] for w in i["words"])),
    ],
    80: [
        ("1 <= nums.length <= 3 * 10**4", lambda i: _size(i["nums"], 1, 3 * 10**4)),
        ("-10**4 <= nums[i] <= 10**4", lambda i: _ints(i["nums"], -(10**4), 10**4)),
        ("nums is non-decreasing", lambda i: _sorted(i["nums"])),
    ],
    141: [
        ("0 <= nodes <= 10**4", lambda i: _size(_nodes(i["head"]), 0, 10**4)),
        ("-10**5 <= Node.val <= 10**5", lambda i: _ints(_nodes(i["head"]), -(10**5), 10**5)),
    ],
    160: [
        ("1 <= m <= 3 * 10**4", lambda i: _size(_nodes(i["headA"]), 1, 3 * 10**4)),
        ("1 <= n <= 3 * 10**4", lambda i: _size(_nodes(i["headB"]), 1, 3 * 10**4)),
        (
            "1 <= Node.val <= 10**5",
            lambda i: _ints(_nodes(i["headA"]) + _nodes(i["headB"]), 1, 10**5),
        ),
    ],
    190: [("0 <= n < 2**32", lambda i: _between(i["n"], 0, 2**32 - 1))],
    278: [("1 <= n <= 2**31 - 1", lambda i: _between(i["n"], 1, 2**31 - 1))],
    287: [
        ("1 <= n <= 10**5", lambda i: _between(len(i["nums"]) - 1, 1, 10**5)),
        ("1 <= nums[i] <= n", lambda i: _ints(i["nums"], 1, len(i["nums"]) - 1)),
        ("exactly one value is repeated", lambda i: _one_duplicate(i["nums"])),
    ],
    306: [
        ("1 <= num.length <= 35", lambda i: _size(i["num"], 1, 35)),
        ("num has only digits", lambda i: i["num"].isdigit() and i["num"].isascii()),
    ],
    443: [
        ("1 <= chars.length <= 2000", lambda i: _size(i["chars"], 1, 2000)),
        (
            "chars[i] is one printable character",
            lambda i: all(len(c) == 1 and c.isprintable() for c in i["chars"]),
        ),
    ],
    483: [
        (
            "n is an integer in [3, 10**18] without leading zeros",
            lambda i: re.fullmatch(r"[1-9]\d*", i["n"]) is not None and 3 <= int(i["n"]) <= 10**18,
        ),
    ],
    537: [
        ("num1 is a+bi with a, b in [-100, 100]", lambda i: _complex(i["num1"])),
        ("num2 is a+bi with a, b in [-100, 100]", lambda i: _complex(i["num2"])),
    ],
    544: [("n == 2**x with 1 <= x <= 12", lambda i: i["n"] in {2**x for x in range(1, 13)})],
    592: [
        (
            "1 to 10 irreducible fractions with parts in [1, 10]",
            lambda i: _fractions(i["expression"]),
        )
    ],
    655: [
        ("1 <= nodes <= 2**10", lambda i: _size(_nodes(i["root"]), 1, 2**10)),
        ("-99 <= Node.val <= 99", lambda i: _ints(_nodes(i["root"]), -99, 99)),
        ("1 <= depth <= 10", lambda i: 1 <= _depth(i["root"]) <= 10),
    ],
    682: [
        ("1 <= operations.length <= 1000", lambda i: _size(i["operations"], 1, 1000)),
        ("operations are valid in order", lambda i: _baseball(i["operations"])),
    ],
    697: [
        ("1 <= nums.length <= 50000", lambda i: _size(i["nums"], 1, 50000)),
        ("0 <= nums[i] <= 49999", lambda i: _ints(i["nums"], 0, 49999)),
    ],
    772: [
        ("1 <= s.length <= 10**4", lambda i: _size(i["s"], 1, 10**4)),
        ("s has only digits and +-*/()", lambda i: re.fullmatch(r"[\d+\-*/()]+", i["s"])),
        ("s has balanced parentheses", lambda i: _balanced(i["s"])),
    ],
    811: [
        ("1 <= cpdomains.length <= 100", lambda i: _size(i["cpdomains"], 1, 100)),
        (
            "1 <= cpdomains[i].length <= 100",
            lambda i: all(_size(d, 1, 100) for d in i["cpdomains"]),
        ),
        ("cpdomains[i] is 'count d1.d2[.d3]'", lambda i: _subdomains(i["cpdomains"])),
    ],
    972: [
        ("s is a valid rational", lambda i: _rational(i["s"])),
        ("t is a valid rational", lambda i: _rational(i["t"])),
    ],
    1017: [("0 <= n <= 10**9", lambda i: _between(i["n"], 0, 10**9))],
    1108: [("address is a valid IPv4 address", lambda i: _ipv4(i["address"]))],
    1111: [
        ("1 <= seq.length <= 10000", lambda i: _size(i["seq"], 1, 10000)),
        (
            "seq is a valid parentheses string",
            lambda i: set(i["seq"]) <= set("()") and _balanced(i["seq"]),
        ),
    ],
    1171: [
        ("1 <= nodes <= 1000", lambda i: _size(_nodes(i["head"]), 1, 1000)),
        ("-1000 <= Node.val <= 1000", lambda i: _ints(_nodes(i["head"]), -1000, 1000)),
    ],
    1185: [
        (
            "valid date between 1971 and 2100",
            lambda i: _iso_date(f"{i['year']:04d}-{i['month']:02d}-{i['day']:02d}", 1971, 2100),
        )
    ],
    1202: [
        ("1 <= s.length <= 10**5", lambda i: _size(i["s"], 1, 10**5)),
        ("0 <= pairs.length <= 10**5", lambda i: _size(i["pairs"], 0, 10**5)),
        ("0 <= pairs[i][j] < s.length", lambda i: _edges(i["pairs"], len(i["s"]))),
        ("s has only lowercase letters", lambda i: re.fullmatch(r"[a-z]+", i["s"])),
    ],
    1210: [
        ("2 <= n <= 100, grid is n x n", lambda i: _rectangle(i["grid"], (2, 100), (2, 100))),
        ("grid is square", lambda i: len(i["grid"]) == len(i["grid"][0])),
        ("0 <= grid[i][j] <= 1", lambda i: _cells(i["grid"], lambda c: c in (0, 1))),
        ("the snake starts on empty cells", lambda i: i["grid"][0][0] == i["grid"][0][1] == 0),
    ],
    1276: [
        ("0 <= tomatoSlices <= 10**7", lambda i: _between(i["tomatoSlices"], 0, 10**7)),
        ("0 <= cheeseSlices <= 10**7", lambda i: _between(i["cheeseSlices"], 0, 10**7)),
    ],
    1277: [
        ("1 <= m, n <= 300", lambda i: _rectangle(i["matrix"], (1, 300), (1, 300))),
        ("0 <= matrix[i][j] <= 1", lambda i: _cells(i["matrix"], lambda c: c in (0, 1))),
    ],
    1290: [
        ("1 <= nodes <= 30", lambda i: _size(_nodes(i["head"]), 1, 30)),
        ("Node.val is 0 or 1", lambda i: _ints(_nodes(i["head"]), 0, 1)),
    ],
    1349: [
        ("1 <= m, n <= 8", lambda i: _rectangle(i["seats"], (1, 8), (1, 8))),
        ("seats[i][j] is '.' or '#'", lambda i: _cells(i["seats"], lambda c: c in (".", "#"))),
    ],
    1356: [
        ("1 <= arr.length <= 500", lambda i: _size(i["arr"], 1, 500)),
        ("0 <= arr[i] <= 10**4", lambda i: _ints(i["arr"], 0, 10**4)),
    ],
    1358: [
        ("3 <= s.length <= 5 * 10**4", lambda i: _size(i["s"], 3, 5 * 10**4)),
        ("s has only a, b, c", lambda i: re.fullmatch(r"[abc]+", i["s"])),
    ],
    1360: [
        ("date1 is a valid date in 1971..2100", lambda i: _iso_date(i["date1"], 1971, 2100)),
        ("date2 is a valid date in 1971..2100", lambda i: _iso_date(i["date2"], 1971, 2100)),
    ],
    1448: [
        ("1 <= nodes <= 10**5", lambda i: _size(_nodes(i["root"]), 1, 10**5)),
        ("-10**4 <= Node.val <= 10**4", lambda i: _ints(_nodes(i["root"]), -(10**4), 10**4)),
    ],
    1507: [("date is a valid 'Day Mon Year' in 1900..2100", lambda i: _reformat_date(i["date"]))],
    1514: [
        ("2 <= n <= 10**4", lambda i: _between(i["n"], 2, 10**4)),
        (
            "0 <= start, end < n and start != end",
            lambda i: (
                _between(i["start_node"], 0, i["n"] - 1)
                and _between(i["end_node"], 0, i["n"] - 1)
                and i["start_node"] != i["end_node"]
            ),
        ),
        ("0 <= edges[i][j] < n", lambda i: _edges(i["edges"], i["n"])),
        ("edges.length == succProb.length", lambda i: len(i["edges"]) == len(i["succProb"])),
        ("0 <= edges.length <= 2 * 10**4", lambda i: _size(i["edges"], 0, 2 * 10**4)),
        ("0 <= succProb[i] <= 1", lambda i: _ints(i["succProb"], 0, 1)),
        ("no self-loop and at most one edge per pair", _probabilities),
    ],
    1734: [
        ("3 <= n < 10**5", lambda i: _between(len(i["encoded"]) + 1, 3, 10**5 - 1)),
        ("n is odd", lambda i: len(i["encoded"]) % 2 == 0),
    ],
    1736: [("time is hh:mm with a valid completion", lambda i: _hidden_clock(i["time"]))],
    1861: [
        ("1 <= m, n <= 500", lambda i: _rectangle(i["boxGrid"], (1, 500), (1, 500))),
        (
            "boxGrid[i][j] is '#', '*' or '.'",
            lambda i: _cells(i["boxGrid"], lambda c: c in ("#", "*", ".")),
        ),
    ],
    1904: [
        ("loginTime is a valid hh:mm", lambda i: _clock(i["loginTime"])),
        ("logoutTime is a valid hh:mm", lambda i: _clock(i["logoutTime"])),
        ("loginTime != logoutTime", lambda i: i["loginTime"] != i["logoutTime"]),
    ],
    1952: [("1 <= n <= 10**4", lambda i: _between(i["n"], 1, 10**4))],
    2103: [
        ("rings.length == 2 * n, 1 <= n <= 100", lambda i: len(i["rings"]) in range(2, 201, 2)),
        ("rings alternates a colour RGB and a digit", lambda i: _rings(i["rings"])),
    ],
    2192: [
        ("1 <= n <= 1000", lambda i: _between(i["n"], 1, 1000)),
        (
            "0 <= edges.length <= min(2000, n * (n - 1) / 2)",
            lambda i: len(i["edges"]) <= min(2000, i["n"] * (i["n"] - 1) // 2),
        ),
        ("edges form a DAG on 0..n-1 without duplicates", _ancestors),
    ],
    2409: [
        (
            "dates are valid MM-DD of a non-leap year",
            lambda i: all(
                _month_day(i[k]) for k in ("arriveAlice", "leaveAlice", "arriveBob", "leaveBob")
            ),
        ),
        (
            "arrivals are not after leavings",
            lambda i: i["arriveAlice"] <= i["leaveAlice"] and i["arriveBob"] <= i["leaveBob"],
        ),
    ],
    2437: [("time is hh:mm with a valid completion", lambda i: _hidden_clock(i["time"]))],
    2711: [
        ("1 <= m, n <= 50", lambda i: _rectangle(i["grid"], (1, 50), (1, 50))),
        ("1 <= grid[i][j] <= 50", lambda i: _cells(i["grid"], lambda c: _between(c, 1, 50))),
    ],
    2773: [
        ("2 <= n <= 10**4", lambda i: _size(_nodes(i["root"]), 2, 10**4)),
        (
            "1 <= Node.val <= n",
            lambda i: _ints(_nodes(i["root"]), 1, len(_nodes(i["root"]))),
        ),
        ("Node.val are unique", lambda i: len(set(_nodes(i["root"]))) == len(_nodes(i["root"]))),
    ],
    2852: [
        ("1 <= n <= 300, grid is n x n", lambda i: _rectangle(i["grid"], (1, 300), (1, 300))),
        ("grid is square", lambda i: len(i["grid"]) == len(i["grid"][0])),
        (
            "1 <= grid[i][j] <= 10**6 or grid[i][j] == -1",
            lambda i: _cells(i["grid"], lambda c: c == -1 or _between(c, 1, 10**6)),
        ),
    ],
    3203: _two_trees(1),
    3289: [
        ("2 <= n <= 100", lambda i: _between(len(i["nums"]) - 2, 2, 100)),
        ("0 <= nums[i] < n", lambda i: _ints(i["nums"], 0, len(i["nums"]) - 3)),
        ("exactly two values appear twice", lambda i: _two_duplicates(i["nums"])),
    ],
    3373: _two_trees(2),
}


def _fair_swap_exists(alice: list, bob: list) -> bool:
    gap = sum(alice) - sum(bob)
    owned = set(bob)
    return gap % 2 == 0 and any(x - gap // 2 in owned for x in alice)


def _spread_possible(items: list) -> bool:
    return not items or max(Counter(items).values()) <= (len(items) + 1) // 2


def _wiggle_possible(nums: list) -> bool:
    # Sorting, then interleaving the reversed lower and upper halves, gives a strict wiggle
    # order whenever one exists.
    ordered = sorted(nums)
    half = (len(ordered) + 1) // 2
    wiggle = [0] * len(ordered)
    wiggle[::2], wiggle[1::2] = ordered[:half][::-1], ordered[half:][::-1]
    return all(
        (a < b) if k % 2 == 0 else (a > b)
        for k, (a, b) in enumerate(zip(wiggle, wiggle[1:], strict=False))
    )


def _groups_possible(sizes: list) -> bool:
    return all(n % size == 0 for size, n in Counter(sizes).items())


def _gardens(n: int, paths: list) -> bool:
    degree = Counter(g for path in paths for g in path)
    return all(a != b for a, b in paths) and all(d <= 3 for d in degree.values())


def _letters_apart(text: str) -> bool:
    return all(a != b or a == "?" for a, b in zip(text, text[1:], strict=False))


def _tree(level_order: list | None) -> tuple[list, list, list] | None:
    """Values and children (index or None) of a level-order tree; children follow parents.

    None when values are left over once every node has its two child slots.
    """
    values, left, right = [], [], []
    slots = iter(level_order or [])
    root = next(slots, None)
    if root is None:
        return values, left, right
    values.append(root)
    left.append(None)
    right.append(None)
    parent = 0
    while parent < len(values):
        for side in (left, right):
            value = next(slots, None)
            if value is not None:
                values.append(value)
                left.append(None)
                right.append(None)
                side[parent] = len(values) - 1
        parent += 1
    return (values, left, right) if all(v is None for v in slots) else None


def _inorder(level_order: list | None) -> list | None:
    tree = _tree(level_order)
    if tree is None:
        return None
    values, left, right = tree
    out, stack, node = [], [], 0 if values else None
    while node is not None or stack:
        while node is not None:
            stack.append(node)
            node = left[node]
        node = stack.pop()
        out.append(values[node])
        node = right[node]
    return out


def _bst(level_order: list | None) -> bool:
    values = _inorder(level_order)
    return values is not None and all(a < b for a, b in zip(values, values[1:], strict=False))


def _pre_post(preorder: list, postorder: list) -> bool:
    """Whether some binary tree of distinct values has these preorder and postorder."""
    if sorted(preorder) != sorted(postorder) or len(set(preorder)) != len(preorder):
        return False
    if not preorder:
        return True
    if preorder[0] != postorder[-1]:
        return False
    if len(preorder) == 1:
        return True
    size = postorder.index(preorder[1]) + 1
    return _pre_post(preorder[1 : size + 1], postorder[:size]) and _pre_post(
        preorder[size + 1 :], postorder[size:-1]
    )


def _subset_sums(items: list) -> list:
    sums = [0]
    for x in items:
        sums += [s + x for s in sums]
    return sorted(sums)


def _recover_from_sums(n: int, sums: list) -> bool:
    """Whether `sums` are the subset sums of some n integers (the usual peeling algorithm)."""
    if len(sums) != 2**n:
        return False
    rest, found = sorted(sums), []
    while len(rest) > 1:
        gap = rest[1] - rest[0]
        left = Counter(rest)
        without, shifted = [], []
        for x in rest:
            if not left[x]:
                continue
            left[x] -= 1
            if not left[x + gap]:
                return False
            left[x + gap] -= 1
            without.append(x)
            shifted.append(x + gap)
        if 0 in without:
            found.append(gap)
            rest = without
        else:
            found.append(-gap)
            rest = shifted
    return _subset_sums(found) == sorted(sums)


def _euler_path(pairs: list) -> bool:
    """Whether the directed pairs chain into one path using each pair once."""
    balance: Counter = Counter()
    links: dict = {}
    for a, b in pairs:
        balance[a] += 1
        balance[b] -= 1
        links.setdefault(a, set()).add(b)
        links.setdefault(b, set()).add(a)
    if sorted(v for v in balance.values() if v) not in ([], [-1, 1]):
        return False
    start = next(iter(links), None)
    seen, stack = {start}, [start]
    while stack:
        for nxt in links.get(stack.pop(), ()):
            if nxt not in seen:
                seen.add(nxt)
                stack.append(nxt)
    return start is None or len(seen) == len(links)


def _recoverable(nums: list) -> bool:
    """Whether nums splits into pairs (x - k, x + k) for one k > 0."""
    nums = sorted(nums)
    for gap in sorted({high - nums[0] for high in nums[1:]}):
        if gap <= 0 or gap % 2:
            continue
        left = Counter(nums)
        for x in nums:
            if left[x] and left[x + gap]:
                left[x] -= 1
                left[x + gap] -= 1
            elif left[x]:
                break
        else:
            return True
    return False


def _grid_layout(n: int, edges: list) -> bool:
    """Whether the graph is a grid: from a corner and its nearest corner, the BFS distances give
    each node's cell, which must then match the edges exactly."""
    links = [set() for _ in range(n)]
    for a, b in edges:
        links[a].add(b)
        links[b].add(a)

    def distances(start: int) -> list:
        far, queue = [-1] * n, [start]
        far[start] = 0
        for node in queue:
            for nxt in links[node]:
                if far[nxt] < 0:
                    far[nxt] = far[node] + 1
                    queue.append(nxt)
        return far

    corner = min(range(n), key=lambda v: len(links[v]))
    from_corner = distances(corner)
    if len(links[corner]) <= 1:
        cells = {v: (0, d) for v, d in enumerate(from_corner)}
    else:
        others = [v for v in range(n) if len(links[v]) == 2 and v != corner]
        if not others:
            return False
        other = min(others, key=lambda v: from_corner[v])
        width = from_corner[other] + 1
        from_other = distances(other)
        cells = {}
        for v in range(n):
            row2, col2 = (
                from_corner[v] + from_other[v] - (width - 1),
                from_corner[v] - from_other[v],
            )
            cells[v] = (row2 // 2, (col2 + width - 1) // 2) if row2 % 2 == 0 else None
    if -1 in from_corner or None in cells.values() or len(set(cells.values())) != n:
        return False
    at = {cell: v for v, cell in cells.items()}
    touching = {
        frozenset((v, at[(row + dr, col + dc)]))
        for v, (row, col) in cells.items()
        for dr, dc in ((0, 1), (1, 0))
        if (row + dr, col + dc) in at
    }
    return touching == {frozenset(e) for e in edges}


def _complete(level_order: list | None) -> bool:
    """Whether a level-order tree is complete: every level full but the last, filled from the
    left, so no node follows a missing one in breadth-first order."""
    tree = _tree(level_order)
    if tree is None:
        return False
    _, left, right = tree
    slots = [child is not None for pair in zip(left, right, strict=True) for child in pair]
    while slots and not slots[-1]:
        slots.pop()
    return all(slots)


def _set_mismatch(nums: list) -> bool:
    """1..n with one value repeated in place of one missing value."""
    counts = Counter(nums)
    return _ints(nums, 1, len(nums)) and sorted(counts.values()) == [1] * (len(nums) - 2) + [2]


def _n_repeated(nums: list) -> bool:
    """2n values: n + 1 distinct ones, one of them n times."""
    counts = Counter(nums)
    half = len(nums) // 2
    return len(nums) % 2 == 0 and len(counts) == half + 1 and max(counts.values()) == half


def _progression_minus_one(arr: list) -> bool:
    """An arithmetic progression with one value, neither the first nor the last, removed."""
    total = arr[-1] - arr[0] if len(arr) >= 3 else None
    if total is None or total % len(arr):
        return False
    step = total // len(arr)
    gaps = [b - a for a, b in zip(arr, arr[1:], strict=False)]
    if step == 0:
        return not any(gaps)
    return sorted(gaps) == sorted([step] * (len(gaps) - 1) + [2 * step])


def _goal_command(text: str) -> bool:
    return re.fullmatch(r"(?:G|\(\)|\(al\))+", text) is not None


def _nested_parentheses(text: str) -> bool:
    return re.fullmatch(r"[a-z()]*", text) is not None and _balanced(text)


# Guarantees a statement gives on top of its bounds, often that a valid answer exists. A
# checker relies on them, so they apply whether or not the Constraints section was parsed.
PROMISES: dict[int, list[Clause]] = {
    888: [
        ("a fair swap exists", lambda i: _fair_swap_exists(i["aliceSizes"], i["bobSizes"])),
    ],
    50: [
        (
            "x^n stays within 10^4",
            lambda i: i["x"] == 0 or i["n"] * math.log10(abs(i["x"])) <= 4 + 1e-9,
        ),
    ],
    1844: [
        (
            "no shift goes past z",
            lambda i: all(
                ord(i["s"][k - 1]) + int(i["s"][k]) <= ord("z") for k in range(1, len(i["s"]), 2)
            ),
        ),
    ],
    922: [
        (
            "half of nums is even",
            lambda i: 2 * sum(x % 2 == 0 for x in i["nums"]) == len(i["nums"]),
        ),
    ],
    969: [
        (
            "arr is a permutation of 1..n",
            lambda i: sorted(i["arr"]) == list(range(1, len(i["arr"]) + 1)),
        ),
    ],
    984: [
        (
            "max(a, b) <= 2 * (min(a, b) + 1)",
            lambda i: max(i["a"], i["b"]) <= 2 * min(i["a"], i["b"]) + 2,
        )
    ],
    1042: [("no self path, at most 3 paths per garden", lambda i: _gardens(i["n"], i["paths"]))],
    1054: [
        (
            "an arrangement without equal neighbours exists",
            lambda i: _spread_possible(i["barcodes"]),
        )
    ],
    324: [("a strict wiggle order exists", lambda i: _wiggle_possible(i["nums"]))],
    1282: [("a valid grouping exists", lambda i: _groups_possible(i["groupSizes"]))],
    1576: [("no two equal letters are adjacent", lambda i: _letters_apart(i["s"]))],
    1968: [("nums are distinct", lambda i: len(set(i["nums"])) == len(i["nums"]))],
    701: [
        (
            "root is a binary search tree without val",
            lambda i: _bst(i["root"]) and i["val"] not in _nodes(i["root"]),
        )
    ],
    889: [
        (
            "preorder and postorder are traversals of one tree",
            lambda i: _pre_post(i["preorder"], i["postorder"]),
        )
    ],
    1382: [
        (
            "root is a binary search tree",
            lambda i: (values := _inorder(i["root"])) is not None and _sorted(values),
        )
    ],
    1982: [
        ("sums are the subset sums of n integers", lambda i: _recover_from_sums(i["n"], i["sums"]))
    ],
    2097: [("a valid arrangement exists", lambda i: _euler_path(i["pairs"]))],
    2122: [("a valid original array exists", lambda i: _recoverable(i["nums"]))],
    3311: [("the edges form a grid", lambda i: _grid_layout(i["n"], i["edges"]))],
    # Promises that make the answer unique: tests breaking them split the doocs solutions.
    151: [
        ("s has letters, digits and spaces", lambda i: re.fullmatch(r"[A-Za-z0-9 ]+", i["s"])),
        ("s has at least one word", lambda i: i["s"].strip()),
    ],
    222: [("the tree is complete", lambda i: _complete(i["root"]))],
    742: [
        (
            "root is a tree of unique values holding k",
            lambda i: (
                _tree(i["root"]) is not None
                and len(set(_nodes(i["root"]))) == len(_nodes(i["root"]))
                and i["k"] in _nodes(i["root"])
            ),
        )
    ],
    645: [("nums is 1..n with one value repeated", lambda i: _set_mismatch(i["nums"]))],
    779: [
        ("1 <= n <= 30", lambda i: _between(i["n"], 1, 30)),
        ("1 <= k <= 2**(n - 1)", lambda i: _between(i["k"], 1, 2 ** (i["n"] - 1))),
    ],
    961: [("n + 1 values, one of them n times", lambda i: _n_repeated(i["nums"]))],
    1190: [
        ("s has lowercase letters and balanced parentheses", lambda i: _nested_parentheses(i["s"]))
    ],
    1228: [
        ("arr is a progression missing one inner value", lambda i: _progression_minus_one(i["arr"]))
    ],
    1678: [("command is made of G, () and (al)", lambda i: _goal_command(i["command"]))],
}


@dataclass
class HandClause:
    """A hand-written clause, with the interface of `constraints.Clause`."""

    text: str
    check: Check

    def holds(self, values: dict) -> bool:
        """Whether the inputs `values` satisfy the clause; may raise on malformed inputs."""
        return bool(self.check(values))


def manual_validator(problem_id: int, examples: list[dict]) -> tuple[Validator | None, list[str]]:
    """The hand-written validator of `problem_id` and the clauses dropped from it.

    A clause that rejects an official example in `examples`, or fails on one, is dropped, as
    in `constraints.build_validator`. Returns (None, dropped) when the problem has no
    hand-written clause left.
    """
    return _validator(MANUAL.get(problem_id, []), examples)


def _validator(clauses: list[Clause], examples: list[dict]) -> tuple[Validator | None, list[str]]:
    kept, dropped = [], []
    for text, check in clauses:
        clause = HandClause(text, check)
        try:
            accepted = all(clause.holds(e["input"]) for e in examples)
        except Exception:  # noqa: BLE001 - a wrong clause can fail in any way
            accepted = False
        (kept if accepted else dropped).append(clause)
    validator = Validator(kept) if kept else None
    return validator, [c.text for c in dropped]


def promise_validator(problem_id: int, examples: list[dict]) -> tuple[Validator | None, list[str]]:
    """The validator of the promises of `problem_id` (see PROMISES) and the clauses dropped.

    Clauses are dropped as in `manual_validator`; (None, dropped) when none is left.
    """
    return _validator(PROMISES.get(problem_id, []), examples)
