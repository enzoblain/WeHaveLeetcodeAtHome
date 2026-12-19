"""Tests of the conversion, on a small hand-written dataset."""

import json
import re
from pathlib import Path

import pytest

from whlah_pipeline.build import build
from whlah_pipeline.cli import main
from whlah_pipeline.signature import Unconvertible, parse_signature

TWO_SUM = (
    "class Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        "
)


def record(qid, slug, starter, test, entry="Solution().f", tags=("Array",)):
    return {
        "task_id": slug,
        "question_id": qid,
        "difficulty": "Easy",
        "tags": list(tags),
        "starter_code": starter,
        "entry_point": entry,
        "test": test,
    }


RECORDS = [
    record(
        1,
        "two-sum",
        TWO_SUM,
        "def check(candidate):\n"
        "    assert candidate(nums = [3, 3],target = 6) == [0, 1]\n"
        "    assert candidate(nums = [1, 2],target = 9) == None\n"
        "    assert candidate(nums = [1, 2],target = 3) == (0, 1)\n",
        "Solution().twoSum",
    ),
    record(
        2,
        "reverse-list",
        "class Solution:\n"
        "    def reverseList(self, head: Optional[ListNode]) -> Optional[ListNode]:\n        ",
        "def check(candidate):\n"
        "    assert is_same_list(candidate(head = list_node([1, 2])), list_node([2, 1]))\n"
        "    assert is_same_list(candidate(head = list_node([])), None)\n",
        "Solution().reverseList",
    ),
    record(
        3,
        "rotate",
        "class Solution:\n    def rotate(self, nums: List[int]) -> None:\n        ",
        "def check(candidate):\n    assert candidate(nums = [1]) == None\n",
        "Solution().rotate",
    ),
    record(
        4,
        "palindrome",
        "class Solution:\n    def isPalindrome(self, s: str) -> bool:\n        ",
        'def check(candidate):\n    assert candidate(s = "abba") == True\n',
        "Solution().isPalindrome",
    ),
]


@pytest.fixture
def source(tmp_path: Path) -> Path:
    folder = tmp_path / "source"
    folder.mkdir()
    (folder / "LeetCodeDataset-train.jsonl").write_text(
        "\n".join(json.dumps(r) for r in RECORDS[:2]) + "\n", encoding="utf-8"
    )
    (folder / "LeetCodeDataset-test.jsonl").write_text(
        "\n".join(json.dumps(r) for r in RECORDS[2:]) + "\n", encoding="utf-8"
    )
    return folder


def test_signature_from_annotations():
    sig = parse_signature(TWO_SUM, "Solution().twoSum").to_json()
    assert sig["params"] == [
        {"name": "nums", "type": "list<int>"},
        {"name": "target", "type": "int"},
    ]
    assert sig["returns"] == "list<int>"


@pytest.mark.parametrize(
    "annotation", ["Dict[str, int]", "List[List[List[List[int]]]]", "Optional[int]"]
)
def test_unsupported_types_are_reported(annotation):
    starter = f"class Solution:\n    def f(self, x: {annotation}) -> int:\n        "
    with pytest.raises(Unconvertible):
        parse_signature(starter, "Solution().f")


def test_build_writes_valid_folders_and_reports(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    report = build(source, out)
    assert report.converted == 3
    assert [u["slug"] for u in report.unconvertible] == ["rotate"]
    folders = sorted(p.name for p in (out / "problems").iterdir())
    assert folders == ["0001-two-sum", "0002-reverse-list", "0004-palindrome"]
    tests = json.loads((out / "problems/0001-two-sum/tests.json").read_text())
    assert tests["tests"] == [{"input": {"nums": [3, 3], "target": 6}, "output": [0, 1]}]
    lists = json.loads((out / "problems/0002-reverse-list/tests.json").read_text())
    assert lists["tests"][1]["output"] == []
    assert [d["slug"] for d in report.dropped_tests] == ["two-sum"]
    assert report.dropped_tests[0]["count"] == 2
    index = json.loads((out / "index.json").read_text())
    assert [p["folder"] for p in index["problems"]] == folders
    assert json.loads((out / "report.json").read_text())["converted"] == 3


def test_limit_counts_converted_problems(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    report = build(source, out, limit=2)
    assert report.converted == 2
    assert len(list((out / "problems").iterdir())) == 2


def test_rebuild_replaces_previous_problems(source: Path, tmp_path: Path):
    out = tmp_path / "out"
    build(source, out)
    build(source, out, limit=1)
    assert len(list((out / "problems").iterdir())) == 1


def test_cli_build_uses_given_folders(source: Path, tmp_path: Path, capsys):
    out = tmp_path / "out"
    assert main(["build", "--source", str(source), "--out", str(out)]) == 0
    assert re.search(r"3 problems written", capsys.readouterr().out)
