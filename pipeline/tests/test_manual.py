"""Tests of the hand-written constraint validators and of the fallback on them."""

import json
from pathlib import Path

import pytest

from whlah_pipeline.build import build
from whlah_pipeline.dataset import records
from whlah_pipeline.manual import MANUAL, PROMISES, manual_validator, promise_validator
from whlah_pipeline.outputs import checker_outputs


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


@pytest.mark.parametrize(
    ("problem_id", "valid", "invalid"),
    [
        (888, {"aliceSizes": [1, 2, 5], "bobSizes": [2, 4]}, {"aliceSizes": [2], "bobSizes": [1]}),
        (922, {"nums": [4, 2, 5, 7]}, {"nums": [2, 4, 6, 1]}),
        (969, {"arr": [3, 2, 4, 1]}, {"arr": [3, 1, 1]}),
        (984, {"a": 4, "b": 1}, {"a": 0, "b": 5}),
        (
            1042,
            {"n": 3, "paths": [[1, 2], [2, 3]]},
            {"n": 5, "paths": [[1, 2], [1, 3], [1, 4], [1, 5]]},
        ),
        (1054, {"barcodes": [1, 1, 2]}, {"barcodes": [1, 1, 1, 2]}),
        (1282, {"groupSizes": [2, 1, 2]}, {"groupSizes": [1, 2, 3]}),
        (1576, {"s": "?zs"}, {"s": "zz?z"}),
        (1968, {"nums": [1, 2, 3]}, {"nums": [7, 7, 7]}),
        (701, {"root": [4, 2, 7, 1, 3], "val": 5}, {"root": [4, 2, 7, 1, 3], "val": 3}),
        (701, {"root": [], "val": 5}, {"root": [4, 5, 7], "val": 1}),
        (
            889,
            {"preorder": [1, 2, 4, 5, 3, 6, 7], "postorder": [4, 5, 2, 6, 7, 3, 1]},
            {"preorder": [1, 3, 2, 5, 4, 6], "postorder": [3, 4, 5, 2, 6, 1]},
        ),
        (1382, {"root": [1, None, 2, None, 3, None, 4]}, {"root": [2, 3, 1]}),
        (1382, {"root": [2, 1, 3]}, {"root": [5, 3, 6, 2, 4, None, None, 1, None, None, None, 8]}),
        (1982, {"n": 3, "sums": [-3, -2, -1, 0, 0, 1, 2, 3]}, {"n": 5, "sums": [0] * 20}),
        (1982, {"n": 2, "sums": [0, 0, 0, 0]}, {"n": 2, "sums": [0, 1, 2, 4]}),
        (2097, {"pairs": [[5, 1], [4, 5], [11, 9], [9, 4]]}, {"pairs": [[1, 2], [2, 1], [3, 4]]}),
        (2097, {"pairs": [[1, 2], [2, 1]]}, {"pairs": [[1, 2], [1, 3]]}),
        (2122, {"nums": [2, 10, 6, 4, 8, 12]}, {"nums": [1, 2, 3, 4, 5, 6]}),
        (
            3311,
            {"n": 4, "edges": [[0, 1], [0, 2], [1, 3], [2, 3]]},
            {"n": 4, "edges": [[0, 1], [1, 2], [2, 3], [3, 0], [0, 2]]},
        ),
        (3311, {"n": 3, "edges": [[0, 1], [1, 2]]}, {"n": 4, "edges": [[0, 1], [0, 2], [0, 3]]}),
        (
            3311,
            {"n": 6, "edges": [[0, 1], [1, 2], [3, 4], [4, 5], [0, 3], [1, 4], [2, 5]]},
            {"n": 6, "edges": [[0, 1], [1, 2], [2, 3], [3, 4], [4, 5], [5, 0]]},
        ),
        (324, {"nums": [1, 5, 1, 1, 6, 4]}, {"nums": [6, 6, 6, 6, 6, 6]}),
        (324, {"nums": [1, 3, 2, 2, 3, 1]}, {"nums": [1, 2, 2]}),
        (151, {"s": "  hello world  "}, {"s": " \u00a0hello world"}),
        (151, {"s": "a good   example"}, {"s": "   "}),
        (222, {"root": [1, 2, 3, 4, 5, 6]}, {"root": [1, 2, 3, 4, 5, None, 7]}),
        (222, {"root": []}, {"root": [1, None, 2]}),
        (645, {"nums": [1, 2, 2, 4]}, {"nums": [1, 2, 4, 6, 6]}),
        (645, {"nums": [1, 1]}, {"nums": [1, 2]}),
        (742, {"root": [1, 3, 2], "k": 1}, {"root": [1, 3, 2], "k": 4}),
        (742, {"root": [1, 2, 3, 4], "k": 4}, {"root": [1, None, None, 2], "k": 1}),
        (779, {"n": 2, "k": 2}, {"n": 5, "k": 26}),
        (961, {"nums": [2, 1, 2, 5, 3, 2]}, {"nums": [1, 1, 2, 2, 3, 3, 3, 3]}),
        (1190, {"s": "(u(love)i)"}, {"s": "(ab"}),
        (1190, {"s": "abc"}, {"s": "(A)"}),
        (1228, {"arr": [15, 13, 12]}, {"arr": [2, 4, 8, 16]}),
        (1228, {"arr": [5, 5, 5]}, {"arr": [1, 2, 3, 4]}),
        (1678, {"command": "G()(al)"}, {"command": "G(a)"}),
        (50, {"x": 2.0, "n": 10}, {"x": 0.1, "n": -10}),
        (50, {"x": 0.5, "n": -2}, {"x": 10.0, "n": 100}),
        (1844, {"s": "a1b2c3d4"}, {"s": "z1"}),
        (1844, {"s": "x2"}, {"s": "a1y9"}),
    ],
)
def test_promises_reject_inputs_without_a_valid_answer(problem_id, valid, invalid):
    validator, dropped = promise_validator(problem_id, [])
    assert validator is not None and dropped == []
    assert validator.rejection(valid) is None
    assert validator.rejection(invalid) is not None


def test_every_promise_is_tested():
    tested = {324, 888, 922, 969, 984, 1042, 1054, 1282, 1576, 1968}
    tested |= {701, 889, 1382, 1982, 2097, 2122, 3311}
    tested |= {151, 222, 645, 742, 779, 961, 1190, 1228, 1678, 1844, 50}
    assert set(PROMISES) == tested


def test_checker_outputs_run_the_solutions_of_checker_problems(tmp_path):
    for name, mode in (
        ("0001-a", {"mode": "exact"}),
        ("0002-b", {"mode": "checker", "checker": "b"}),
    ):
        folder = tmp_path / "problems" / name
        folder.mkdir(parents=True)
        signature = {
            "kind": "function",
            "name": "f",
            "params": [{"name": "n", "type": "int"}],
            "returns": "int",
        }
        problem = {"id": int(name[:4]), "signature": signature, "comparison": mode}
        (folder / "problem.json").write_text(json.dumps(problem))
        (folder / "tests.json").write_text(
            json.dumps({"tests": [{"input": {"n": 2}, "output": 4}]})
        )
    code = "class Solution:\n    def f(self, n: int) -> int:\n        return n * 3\n"
    result = checker_outputs(tmp_path, lambda problem_id: [code])
    [problem] = result["problems"]
    assert problem["folder"] == "0002-b" and problem["checker"] == "b"
    assert problem["solutions"][0]["results"][0]["output"] == 6


def test_checker_outputs_list_a_design_problem_without_running_it(tmp_path):
    folder = tmp_path / "problems" / "0379-design-phone-directory"
    folder.mkdir(parents=True)
    problem = {
        "id": 379,
        "signature": {"kind": "design"},
        "comparison": {"mode": "checker", "checker": "design-phone-directory"},
    }
    (folder / "problem.json").write_text(json.dumps(problem))
    (folder / "tests.json").write_text(json.dumps({"tests": []}))
    result = checker_outputs(tmp_path, lambda problem_id: ["class PhoneDirectory: ..."])
    assert result["problems"] == [
        {"folder": folder.name, "checker": "design-phone-directory", "solutions": []}
    ]
