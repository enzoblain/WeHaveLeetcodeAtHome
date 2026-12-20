"""Problems whose input or answer the JSON format cannot carry, and constant answers.

The dataset gives their tests as plain values, but the real input is a structure the values do
not describe (a cycle, nodes shared by two lists, a hidden API). Converting them would yield
tests whose expected output is constant, which any wrong solution can pass.

Every converted problem whose tests all expect the same output is listed in the report with
`constant_output`, so a lost input structure cannot slip through unnoticed; the problems whose
answer really is constant carry the reason in `KNOWN_CONSTANT`.
"""

import json

_NODE_REFERENCE = (
    "a parameter or the answer is a node of an input tree: the tests give it as a value and "
    "every expected output as None, and the format has no type for a node reference"
)

UNENCODABLE: dict[int, str] = {
    141: "the input list has a cycle (the `pos` link is lost), so every expected output is false",
    160: "the two lists share nodes (the `intersectVal` link is lost), so every expected output "
    "is an empty list",
    278: "the input needs a hidden `isBadVersion` API whose `bad` value is not in the tests",
    # A parameter or the answer is a node of another parameter's tree: the dataset writes it
    # as a value and every expected output as None, and the format has no node reference.
    236: _NODE_REFERENCE,
    1379: _NODE_REFERENCE,
    1602: _NODE_REFERENCE,
    1644: _NODE_REFERENCE,
    1242: "the input needs a hidden `HtmlParser` API and the answer needs threads",
    1485: "the `random` links of the tree have no encoding in the tests, whose single case is "
    "an empty tree",
    2782: "the input needs a hidden `CategoryHandler` API whose categories are not in the tests",
}


def reason(problem_id: int) -> str | None:
    """Why this problem cannot be converted, or None when it can."""
    return UNENCODABLE.get(problem_id)


KNOWN_CONSTANT: dict[int, str] = {
    877: "the first player always wins: with an even number of piles she can take all the "
    "even-indexed or all the odd-indexed piles, and the total is odd, so one set is larger",
    2396: "no n >= 4 is strictly palindromic: in base n - 2 it is written 12",
}


def constant_output(problem: dict, tests: list[dict]) -> dict | None:
    """The report entry of a problem whose tests (two or more) all expect one output, or None.

    The reason comes from `KNOWN_CONSTANT`; an unknown problem gets a reason saying it is not
    explained, so that its tests are checked by hand.
    """
    if len(tests) < 2:
        return None
    outputs = {json.dumps(t["output"], sort_keys=True) for t in tests}
    if len(outputs) != 1:
        return None
    return {
        "id": problem["id"],
        "slug": problem["slug"],
        "count": len(tests),
        "output": tests[0]["output"],
        "reason": KNOWN_CONSTANT.get(
            problem["id"], "not explained: every test expects the same output, check the tests"
        ),
    }
