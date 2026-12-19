"""Technique categories, derived from the dataset's LeetCode topic tags.

Tags mix data structures (Array, String) with techniques; only techniques are categories. A
problem keeps the categories of its technique tags. When it has none, broader tags give a
fallback category, and the last resort is `ad-hoc`, so that no problem is left uncategorized.
"""

# Tags that name a technique (or a technique-defining structure), with their category.
TECHNIQUES = {
    "Dynamic Programming": "dynamic-programming",
    "Memoization": "dynamic-programming",
    "Two Pointers": "two-pointers",
    "Sliding Window": "sliding-window",
    "Binary Search": "binary-search",
    "Depth-First Search": "dfs",
    "Breadth-First Search": "bfs",
    "Greedy": "greedy",
    "Heap (Priority Queue)": "heap",
    "Backtracking": "backtracking",
    "Union Find": "union-find",
    "Stack": "stack",
    "Monotonic Stack": "monotonic-stack",
    "Monotonic Queue": "monotonic-queue",
    "Queue": "queue",
    "Trie": "trie",
    "Prefix Sum": "prefix-sum",
    "Bit Manipulation": "bit-manipulation",
    "Bitmask": "bit-manipulation",
    "Divide and Conquer": "divide-and-conquer",
    "Sorting": "sorting",
    "Merge Sort": "sorting",
    "Counting Sort": "sorting",
    "Bucket Sort": "sorting",
    "Radix Sort": "sorting",
    "Quickselect": "sorting",
    "Topological Sort": "topological-sort",
    "Shortest Path": "shortest-path",
    "Minimum Spanning Tree": "graph",
    "Eulerian Circuit": "graph",
    "Strongly Connected Component": "graph",
    "Biconnected Component": "graph",
    "Segment Tree": "segment-tree",
    "Binary Indexed Tree": "segment-tree",
    "Line Sweep": "line-sweep",
    "Rolling Hash": "hashing",
    "Hash Function": "hashing",
    "String Matching": "string-matching",
    "Suffix Array": "string-matching",
    "Game Theory": "game-theory",
    "Number Theory": "math",
    "Combinatorics": "math",
    "Geometry": "math",
    "Probability and Statistics": "math",
    "Simulation": "simulation",
    "Hash Table": "hashing",
    "Counting": "counting",
    "Enumeration": "enumeration",
}

# Used only when no technique tag matched: the structure the problem works on.
FALLBACKS = {
    "Math": "math",
    "Graph": "graph",
    "Tree": "tree",
    "Binary Tree": "tree",
    "Binary Search Tree": "tree",
    "Linked List": "linked-list",
    "Ordered Set": "ordered-set",
    "Recursion": "recursion",
}

LAST_RESORT = "ad-hoc"

# Tags that describe a data structure or a mere helper, not the main idea, so they only count
# when nothing stronger is present.
WEAK = {"hashing", "counting", "enumeration", "simulation", "queue", "stack"}


def categorize(tags: list[str]) -> list[str]:
    """Technique categories of a problem from its dataset tags, never empty.

    Weak categories (hashing, counting...) are dropped when a stronger one is present.
    """
    found = list(dict.fromkeys(TECHNIQUES[t] for t in tags if t in TECHNIQUES))
    strong = [c for c in found if c not in WEAK]
    if strong:
        return strong
    if found:
        return found
    fallback = [FALLBACKS[t] for t in tags if t in FALLBACKS]
    return list(dict.fromkeys(fallback)) or [LAST_RESORT]
