"""Tests of the hand-written constraint validators and of the fallback on them."""

import json
from pathlib import Path

import pytest

from whlah_pipeline.build import build
from whlah_pipeline.dataset import records
from whlah_pipeline.manual import MANUAL, manual_validator


def rejects(problem_id: int, **inputs) -> bool:
    validator, dropped = manual_validator(problem_id, [])
    assert validator is not None and dropped == []
    return validator.rejection(inputs) is not None


@pytest.mark.parametrize(
    ("problem_id", "valid", "invalid"),
    [
        (9, {"x": -(2**31)}, {"x": 2**31}),
        (26, {"nums": [-1, 0, 0, 3]}, {"nums": [2, 1]}),
        (141, {"head": []}, {"head": [10**6]}),
        (287, {"nums": [3, 1, 3, 3]}, {"nums": [1, 2, 2, 3, 3]}),
        (544, {"n": 4096}, {"n": 6}),
        (592, {"expression": "-1/2+1/3-10/7"}, {"expression": "2/4+1/3"}),
        (655, {"root": [1, 2, None, 3]}, {"root": [1, *([None, 1] * 10)]}),
        (682, {"operations": ["5", "-2", "+", "D", "C"]}, {"operations": ["5", "+"]}),
        (811, {"cpdomains": ["9001 a.b.c", "1 x.y"]}, {"cpdomains": ["3 z"]}),
        (972, {"s": "0.(52)", "t": "1."}, {"s": "0.123456", "t": "1"}),
        (1108, {"address": "255.100.50.0"}, {"address": "256.1.1.1"}),
        (1185, {"day": 29, "month": 2, "year": 2096}, {"day": 29, "month": 2, "year": 2100}),
        (1360, {"date1": "1971-01-01", "date2": "2100-12-31"}, {"date1": "1970-12-31"}),
        (1507, {"date": "21st Feb 1900"}, {"date": "21th Feb 1900"}),
        (1734, {"encoded": [6, 5, 4, 6]}, {"encoded": [6, 5, 4]}),
        (1736, {"time": "2?:?0"}, {"time": "3?:00"}),
        (1904, {"loginTime": "21:30", "logoutTime": "03:00"}, {"loginTime": "24:00"}),
        (2103, {"rings": "B0R9"}, {"rings": "0B"}),
        (2192, {"n": 3, "edges": [[0, 1], [1, 2]]}, {"n": 3, "edges": [[0, 1], [1, 0]]}),
        (
            2409,
            {
                "arriveAlice": "02-28",
                "leaveAlice": "03-01",
                "arriveBob": "01-01",
                "leaveBob": "12-31",
            },
            {
                "arriveAlice": "02-29",
                "leaveAlice": "03-01",
                "arriveBob": "01-01",
                "leaveBob": "12-31",
            },
        ),
        (2773, {"root": [1, 2, 3, None, None, 4, 5]}, {"root": [1, 1]}),
        (
            3203,
            {"edges1": [[0, 1], [0, 2]], "edges2": []},
            {"edges1": [[0, 1], [1, 0]], "edges2": []},
        ),
        (3289, {"nums": [0, 1, 1, 0]}, {"nums": [2, 2, 0, 1]}),
    ],
)
def test_hand_written_clauses(problem_id: int, valid: dict, invalid: dict):
    assert not rejects(problem_id, **valid)
    assert rejects(problem_id, **invalid)


def test_clause_labels_are_short_rules():
    # Labels are written by hand, never copied from a statement.
    for clauses in MANUAL.values():
        assert clauses
        for text, _ in clauses:
            assert len(text) <= 60


def test_a_clause_rejecting_an_official_example_is_dropped():
    validator, dropped = manual_validator(9, [{"input": {"x": 2**40}, "official": True}])
    assert validator is None
    assert dropped == ["-2**31 <= x <= 2**31 - 1"]


def write_source(tmp_path: Path, record: dict) -> Path:
    source = tmp_path / "source"
    source.mkdir()
    (source / "LeetCodeDataset-train.jsonl").write_text(json.dumps(record) + "\n")
    (source / "LeetCodeDataset-test.jsonl").write_text("")
    return source


def palindrome(description: str) -> dict:
    return {
        "task_id": "palindrome-number",
        "question_id": 9,
        "difficulty": "Easy",
        "tags": ["Math"],
        "starter_code": "class Solution:\n    def isPalindrome(self, x: int) -> bool:\n        ",
        "entry_point": "Solution().isPalindrome",
        "test": "def check(candidate):\n"
        "    assert candidate(x = 7) == True\n"
        "    assert candidate(x = 12345678987654321) == True\n",
        "problem_description": description,
    }


def test_build_falls_back_on_the_hand_written_validator(tmp_path: Path):
    description = (
        "Tell.\n\nExample 1:\n\nInput: x = 121\nOutput: true\n\n"
        "Constraints:\n\nx fits in a signed 32-bit integer.\n"
    )
    out = tmp_path / "out"
    report = build(write_source(tmp_path, palindrome(description)), out)
    tests = json.loads((out / "problems/0009-palindrome-number/tests.json").read_text())["tests"]
    assert [t["input"]["x"] for t in tests] == [121, 7]
    assert report.with_validator == report.with_manual_validator == 1
    assert report.constraints_unread == []


def test_stray_escaped_returns_are_removed(tmp_path: Path):
    description = "Tell.\\r\n\\r\nExample 1:\\r\n\\r\nInput: x = 121\\r\nOutput: true\\r\n"
    out = tmp_path / "out"
    source = write_source(tmp_path, palindrome(description))
    [record] = list(records(source))
    assert "\\r" not in record["problem_description"]
    report = build(source, out)
    assert report.with_examples == 1
