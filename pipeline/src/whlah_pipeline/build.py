"""Convert dataset records into problem folders, validate them and write the report."""

import json
import shutil
from dataclasses import dataclass, field
from pathlib import Path

from jsonschema import Draft202012Validator

from .dataset import records
from .examples import merge_examples, parse_examples
from .signature import Unconvertible, parse_signature
from .values import parse_tests

FORMAT_VERSION = 1
SCHEMA_DIR = Path(__file__).resolve().parents[3] / "schema"


@dataclass
class Report:
    """What a build did: problems written, problems left out and why, tests dropped."""

    converted: int = 0
    unconvertible: list[dict] = field(default_factory=list)
    with_examples: int = 0
    dropped_tests: list[dict] = field(default_factory=list)

    def to_json(self) -> dict:
        """The report as written to report.json."""
        return {
            "formatVersion": FORMAT_VERSION,
            "converted": self.converted,
            "withOfficialExamples": self.with_examples,
            "unconvertible": self.unconvertible,
            "droppedTests": self.dropped_tests,
        }


def _validators() -> tuple[Draft202012Validator, Draft202012Validator]:
    def load(name: str) -> Draft202012Validator:
        return Draft202012Validator(json.loads((SCHEMA_DIR / name).read_text(encoding="utf-8")))

    return load("problem.schema.json"), load("tests.schema.json")


def convert(record: dict) -> tuple[dict, dict, list[str]]:
    """Convert one record into (problem.json, tests.json, reasons of the dropped tests).

    Raises:
        Unconvertible: if the problem or all of its tests cannot be converted.
    """
    signature = parse_signature(record["starter_code"], record["entry_point"])
    try:
        tests, dropped = parse_tests(record["test"], signature)
    except ValueError as error:
        raise Unconvertible(str(error)) from error
    if not tests:
        raise Unconvertible(f"no test converts, first reason: {dropped[0] if dropped else 'none'}")
    examples = parse_examples(record.get("problem_description", ""), signature)
    tests = merge_examples(tests, examples)
    slug = record["task_id"]
    problem = {
        "formatVersion": FORMAT_VERSION,
        "id": record["question_id"],
        "slug": slug,
        "title": slug.replace("-", " ").title(),
        "difficulty": record["difficulty"].lower(),
        "tags": list(dict.fromkeys(record["tags"])),
        "categories": [],
        "signature": signature.to_json(),
        "comparison": {"mode": "exact"},
    }
    return (
        problem,
        {
            "formatVersion": FORMAT_VERSION,
            "problemId": problem["id"],
            "kind": "function",
            "tests": tests,
        },
        dropped,
    )


def build(source: Path, out: Path, limit: int | None = None) -> Report:
    """Write the first `limit` convertible problems (all when None), by id, into `out`.

    Previous problems/, index.json and report.json in `out` are replaced.

    Raises:
        AssertionError: if a converted file does not validate against the schemas, a bug of
            the pipeline rather than of the data.
    """
    problem_validator, tests_validator = _validators()
    report = Report()
    index = []
    shutil.rmtree(out / "problems", ignore_errors=True)
    (out / "problems").mkdir(parents=True)
    for record in sorted(records(source), key=lambda r: r["question_id"]):
        if limit is not None and report.converted >= limit:
            break
        try:
            problem, tests, dropped = convert(record)
        except Unconvertible as error:
            report.unconvertible.append(
                {"id": record["question_id"], "slug": record["task_id"], "reason": str(error)}
            )
            continue
        problem_validator.validate(problem)
        tests_validator.validate(tests)
        folder = f"{problem['id']:04d}-{problem['slug']}"
        target = out / "problems" / folder
        target.mkdir()
        (target / "problem.json").write_text(json.dumps(problem, indent=2) + "\n", encoding="utf-8")
        (target / "tests.json").write_text(json.dumps(tests) + "\n", encoding="utf-8")
        index.append(
            {k: problem[k] for k in ("id", "slug", "title", "difficulty", "tags", "categories")}
            | {"folder": folder}
        )
        report.converted += 1
        if any(t.get("official") for t in tests["tests"]):
            report.with_examples += 1
        if dropped:
            report.dropped_tests.append(
                {
                    "id": problem["id"],
                    "slug": problem["slug"],
                    "count": len(dropped),
                    "first": dropped[0],
                }
            )
    (out / "index.json").write_text(
        json.dumps({"formatVersion": FORMAT_VERSION, "problems": index}, indent=2) + "\n",
        encoding="utf-8",
    )
    (out / "report.json").write_text(
        json.dumps(report.to_json(), indent=2) + "\n", encoding="utf-8"
    )
    return report
