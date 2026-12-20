"""Problems whose input or answer the JSON format cannot carry.

The dataset gives their tests as plain values, but the real input is a structure the values do
not describe (a cycle, nodes shared by two lists, a hidden API). Converting them would yield
tests whose expected output is constant, which any wrong solution can pass.
"""

UNENCODABLE: dict[int, str] = {
    141: "the input list has a cycle (the `pos` link is lost), so every expected output is false",
    160: "the two lists share nodes (the `intersectVal` link is lost), so every expected output "
    "is an empty list",
    278: "the input needs a hidden `isBadVersion` API whose `bad` value is not in the tests",
}


def reason(problem_id: int) -> str | None:
    """Why this problem cannot be converted, or None when it can."""
    return UNENCODABLE.get(problem_id)
