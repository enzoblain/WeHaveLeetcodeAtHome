"""Predicates that constraint clauses call on test inputs (see constraints.py).

Each one checks a property a Constraints line states in words: a valid tree, edges without
repeats, numbers without leading zeros, a binary search tree. They raise on inputs of the wrong
shape; the validator then treats the clause as not applicable rather than broken.
"""

import json
import math


def _key(item: object) -> str:
    return json.dumps(item)


def unique(items: list) -> bool:
    """No two items are equal (None, an empty tree slot, is ignored)."""
    keys = [_key(x) for x in items if x is not None]
    return len(keys) == len(set(keys))


def unique_edges(edges: list) -> bool:
    """No two edges join the same two endpoints, in either direction."""
    keys = [_key(sorted(edge[:2])) for edge in edges]
    return len(keys) == len(set(keys))


def no_self_loop(edges: list) -> bool:
    """No edge joins a node to itself."""
    return all(edge[0] != edge[1] for edge in edges)


def _labels(edges: list, nodes: int) -> range:
    """The labels the nodes use: 0..nodes-1, or 1..nodes when no edge touches 0."""
    ends = [end for edge in edges for end in edge[:2]]
    return range(0, nodes) if 0 in ends or not ends else range(1, nodes + 1)


def tree(edges: list, nodes: int | None = None) -> bool:
    """The undirected edges form one tree over `nodes` nodes (len(edges) + 1 by default)."""
    count = len(edges) + 1 if nodes is None else nodes
    if len(edges) != count - 1:
        return False
    labels = _labels(edges, count)
    parent = {label: label for label in labels}

    def root(x: int) -> int:
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for edge in edges:
        a, b = root(edge[0]), root(edge[1])
        if a == b:
            return False
        parent[a] = b
    return True


def parent_tree(parent: list) -> bool:
    """`parent[i]` is the parent of node i and the root, node 0, has parent -1."""
    if not parent or parent[0] != -1:
        return False
    # Each node is walked once: a chain of 10^5 nodes walked from every node was quadratic.
    reaches = [False] * len(parent)
    reaches[0] = True
    for node in range(1, len(parent)):
        path, seen, current = [], set(), node
        while not reaches[current]:
            if current in seen or not 0 <= parent[current] < len(parent):
                return False
            seen.add(current)
            path.append(current)
            current = parent[current]
        for walked in path:
            reaches[walked] = True
    return True


def acyclic(edges: list) -> bool:
    """The directed edges [from, to, ...] have no cycle."""
    following: dict[int, list[int]] = {}
    indegree: dict[int, int] = {}
    for edge in edges:
        following.setdefault(edge[0], []).append(edge[1])
        indegree[edge[1]] = indegree.get(edge[1], 0) + 1
        indegree.setdefault(edge[0], 0)
    ready = [node for node, degree in indegree.items() if not degree]
    for node in ready:
        for after in following.get(node, []):
            indegree[after] -= 1
            if not indegree[after]:
                ready.append(after)
    return len(ready) == len(indegree)


def no_leading_zero(value: object) -> bool:
    """A number written without leading zeros ("0" itself is fine); lists are checked item-wise."""
    if isinstance(value, list):
        return all(no_leading_zero(v) for v in value)
    text = str(value)
    return not (len(text) > 1 and text[0] == "0")


def trimmed(value: object) -> bool:
    """No leading or trailing space; lists are checked item-wise."""
    if isinstance(value, list):
        return all(trimmed(v) for v in value)
    return isinstance(value, str) and value == value.strip(" ")


def single_spaced(value: object) -> bool:
    """Words separated by exactly one space, none at either end; lists item-wise."""
    if isinstance(value, list):
        return all(single_spaced(v) for v in value)
    return isinstance(value, str) and value.split(" ") == value.split() and value != ""


def permutation(items: list, other: object) -> bool:
    """`items` is a permutation of `other`, a sequence or a count n meaning 1..n."""
    if isinstance(other, int):
        return sorted(items) == list(range(1, other + 1))
    return sorted(items) == sorted(other)


def mountain(items: list) -> bool:
    """Strictly increasing then strictly decreasing, with both parts non-empty."""
    top = items.index(max(items))
    if top == 0 or top == len(items) - 1:
        return False
    return all(a < b for a, b in zip(items[:top], items[1 : top + 1], strict=True)) and all(
        a > b for a, b in zip(items[top:], items[top + 1 :], strict=False)
    )


def prime(value: int) -> bool:
    """Whether `value` is a prime number."""
    return value > 1 and all(value % d for d in range(2, math.isqrt(value) + 1))


def search_tree(level_order: list) -> bool:
    """A level-order tree whose in-order values strictly increase."""
    values = iter(level_order)
    first = next(values, None)
    if first is None:
        return True
    nodes = [[first, None, None]]
    for parent in nodes:
        for side in (1, 2):
            value = next(values, None)
            if value is not None:
                nodes.append([value, None, None])
                parent[side] = len(nodes) - 1
    stack = [(0, -math.inf, math.inf)]
    while stack:
        index, low, high = stack.pop()
        value, left, right = nodes[index]
        if not low < value < high:
            return False
        if left is not None:
            stack.append((left, low, value))
        if right is not None:
            stack.append((right, value, high))
    return True


def depth(level_order: list) -> int:
    """The number of levels of a level-order tree."""
    values = iter(level_order)
    if next(values, None) is None:
        return 0
    levels, width = 1, 1
    while True:
        children = [next(values, None) for _ in range(2 * width)]
        present = sum(c is not None for c in children)
        if not present:
            return levels
        levels, width = levels + 1, present


def fits(value: object, bits: int) -> bool:
    """Every integer inside `value` fits in a signed integer of `bits` bits."""
    if isinstance(value, list):
        return all(fits(v, bits) for v in value)
    if isinstance(value, bool) or not isinstance(value, int):
        return True
    return -(2 ** (bits - 1)) <= value < 2 ** (bits - 1)


def balanced(text: str) -> bool:
    """Every bracket of `text` is closed by the matching one, in order."""
    closing = {")": "(", "]": "[", "}": "{"}
    stack: list[str] = []
    for char in text:
        if char in "([{":
            stack.append(char)
        elif char in closing:
            if not stack or stack.pop() != closing[char]:
                return False
    return not stack


def symmetric(adjacency: list) -> bool:
    """`adjacency[a]` contains b exactly when `adjacency[b]` contains a."""
    # Sets: a search through each row was quadratic on a dense graph.
    rows = [set(row) for row in adjacency]
    return all(a in rows[b] for a, row in enumerate(adjacency) for b in row)


def permutation_range(items: list, low: int, high: int) -> bool:
    """`items` holds each integer from low to high exactly once."""
    return sorted(items) == list(range(low, high + 1))


def among(value: object, options: list) -> bool:
    """`value` is one of `options`; a list (that is not itself an option) item-wise."""
    if isinstance(value, list) and value not in options:
        return all(among(v, options) for v in value)
    return value in options


def flat(value: object) -> list:
    """Every scalar inside nested lists, in order."""
    if isinstance(value, list):
        return [x for v in value for x in flat(v)]
    return [value]


def subset(items: object, other: object) -> bool:
    """Every value of `items` also appears in `other`."""
    pool = {json.dumps(x) for x in flat(other)}
    return all(json.dumps(x) in pool for x in flat(items))


def subsequence(items: object, other: object) -> bool:
    """`items` can be read in `other` in order, skipping some of its items."""
    rest = iter(other)
    return all(any(x == y for y in rest) for x in items)


def power_of_two(value: int) -> bool:
    """Whether `value` is 1, 2, 4, 8, ..."""
    return value > 0 and value & (value - 1) == 0


def palindrome(value: object) -> bool:
    """Whether `value` reads the same both ways."""
    text = value if isinstance(value, list | str) else str(value)
    return text == text[::-1]


def coprime(a: int, b: int) -> bool:
    """Whether a and b have no common divisor but 1."""
    return math.gcd(a, b) == 1


def same(items: list) -> bool:
    """All items are equal."""
    return len({json.dumps(x) for x in items}) <= 1


def frequencies(items: list, allowed: list) -> bool:
    """Each distinct value of `items` appears a number of times listed in `allowed`."""
    counts: dict[str, int] = {}
    for x in items:
        counts[json.dumps(x)] = counts.get(json.dumps(x), 0) + 1
    return all(c in allowed for c in counts.values())


def unnested(text: str) -> bool:
    """No bracket pair inside another."""
    depth = 0
    for char in text:
        if char in "([{":
            depth += 1
            if depth > 1:
                return False
        elif char in ")]}":
            depth -= 1
    return True


def count_of(value: object, what: str) -> int:
    """How many words, digits or given values `value` holds."""
    if what == "words":
        return len(str(value).split())
    if what == "digits":
        return sum(c.isdigit() for c in str(value))
    if isinstance(value, str):
        return value.count(what)
    return sum(x == what or json.dumps(x) == what for x in flat(value))


def connected(edges: list, nodes: int | None = None) -> bool:
    """The undirected edges join every node: labels 0..nodes-1 (or 1..nodes) by default."""
    count = nodes if nodes is not None else len({e for edge in edges for e in edge[:2]})
    labels = _labels(edges, count) if nodes is not None else {e for edge in edges for e in edge[:2]}
    parent = {label: label for label in labels}

    def root(x: int) -> int:
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for edge in edges:
        parent[root(edge[0])] = root(edge[1])
    return len({root(label) for label in parent}) <= 1


def permutation_any(items: list) -> bool:
    """`items` is a permutation of 0..n-1 or of 1..n, n being its length."""
    ordered = sorted(items)
    return ordered in (list(range(len(items))), list(range(1, len(items) + 1)))


def clock(value: object) -> bool:
    """A 24-hour time written HH:MM; lists are checked item-wise."""
    if isinstance(value, list):
        return all(clock(v) for v in value)
    text = str(value)
    if len(text) != 5 or text[2] != ":" or not (text[:2] + text[3:]).isdigit():
        return False
    return int(text[:2]) < 24 and int(text[3:]) < 60


def unique_pairs(edges: list) -> bool:
    """No two directed edges share the same [from, to]."""
    return unique([edge[:2] for edge in edges])
