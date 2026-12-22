"""Convert dataset records into problem folders, validate them and write the report."""

import json
import multiprocessing
import os
import re
import shutil
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

from jsonschema import Draft202012Validator

from . import large
from .bounds import drop_outside
from .categories import categorize
from .comparison import detect, with_tolerance_kind
from .constraints import GUARANTEE, Validator, build_validator
from .constraints import apply as apply_constraints
from .constraints import kind as constraint_kind
from .dataset import records
from .design import TITLE, is_design
from .design import convert as convert_design
from .differential import ENOUGH_SOLUTIONS, Cleaning, clean
from .doocs import python_solutions
from .examples import merge_examples, parse_examples
from .exponents import restore
from .inplace import fill_outputs
from .limits import DEFAULT, Limits, widest
from .manual import manual_validator, promise_validator
from .sheet import render_sheet
from .signature import Unconvertible, parse_signature
from .unencodable import constant_output
from .unencodable import reason as unencodable_reason
from .uniqueness import check as check_uniqueness
from .values import parse_io_tests, parse_tests

FORMAT_VERSION = 1
SCHEMA_DIR = Path(__file__).resolve().parents[3] / "schema"


@dataclass
class Report:
    """What a build did: problems written, problems left out and why, tests dropped."""

    converted: int = 0
    unconvertible: list[dict] = field(default_factory=list)
    with_examples: int = 0
    dropped_tests: list[dict] = field(default_factory=list)
    differential_removed: list[dict] = field(default_factory=list)
    few_solutions: list[dict] = field(default_factory=list)
    modes: dict[str, int] = field(default_factory=dict)
    needs_checker: list[dict] = field(default_factory=list)
    failing_solutions: list[dict] = field(default_factory=list)
    walkccc_excluded: list[dict] = field(default_factory=list)
    with_validator: int = 0
    with_manual_validator: int = 0
    constraints_rejected: list[dict] = field(default_factory=list)
    constraints_unread: list[dict] = field(default_factory=list)
    constraints_discarded: list[dict] = field(default_factory=list)
    constraint_lines: int = 0
    constraint_lines_unread: int = 0
    constraint_lines_by_kind: dict[str, list[dict]] = field(default_factory=dict)
    large_outcomes: list[large.Outcome] = field(default_factory=list)
    large_bytes: int = 0

    @property
    def constraint_guarantees(self) -> int:
        """Unread lines that state a semantic guarantee no generic parser can check."""
        return len(self.constraint_lines_by_kind.get(GUARANTEE, []))

    def unread_rate(self, with_guarantees: bool) -> float:
        """Share of constraint lines left unread; without guarantees, those leave both counts."""
        skipped = 0 if with_guarantees else self.constraint_guarantees
        lines = self.constraint_lines - skipped
        return round((self.constraint_lines_unread - skipped) / lines, 4) if lines else 0.0

    outside_promises: list[dict] = field(default_factory=list)
    uniqueness_dropped: list[dict] = field(default_factory=list)
    uniqueness_unchecked: list[dict] = field(default_factory=list)
    constant_output: list[dict] = field(default_factory=list)
    design: list[dict] = field(default_factory=list)
    titles_from_doocs: int = 0
    titles_from_slug: list[dict] = field(default_factory=list)
    exponents_restored: int = 0
    exponents_powers: int = 0
    exponents_confirmed: int = 0
    exponents_doubtful: list[dict] = field(default_factory=list)
    few_tests: list[dict] = field(default_factory=list)
    extra_tests: dict[str, int] = field(default_factory=dict)

    def to_json(self) -> dict:
        """The report as written to report.json."""
        return {
            "formatVersion": FORMAT_VERSION,
            "converted": self.converted,
            "withOfficialExamples": self.with_examples,
            "unconvertible": self.unconvertible,
            "droppedTests": self.dropped_tests,
            "extraTests": self.extra_tests,
            "fewTests": self.few_tests,
            "differentialRemoved": self.differential_removed,
            "fewSolutions": self.few_solutions,
            "comparisonModes": self.modes,
            "needsChecker": self.needs_checker,
            "failingSolutions": self.failing_solutions,
            "walkcccExcluded": self.walkccc_excluded,
            "withValidator": self.with_validator,
            "withManualValidator": self.with_manual_validator,
            "constraintsRejected": self.constraints_rejected,
            "constraintsUnread": self.constraints_unread,
            "constraintsDiscarded": self.constraints_discarded,
            "constraintLines": {
                "total": self.constraint_lines,
                "unread": self.constraint_lines_unread,
                "guarantees": self.constraint_guarantees,
                "unreadRate": self.unread_rate(with_guarantees=True),
                "unreadRateWithoutGuarantees": self.unread_rate(with_guarantees=False),
                "unreadByKind": {
                    kind: {"count": len(lines), "lines": lines}
                    for kind, lines in sorted(self.constraint_lines_by_kind.items())
                },
            },
            "outsidePromises": {
                "dropped": self.outside_promises,
                "total": sum(p["count"] for p in self.outside_promises),
            },
            "uniqueness": {
                "dropped": self.uniqueness_dropped,
                "total": sum(p["count"] for p in self.uniqueness_dropped),
                "unchecked": self.uniqueness_unchecked,
            },
            "constantOutput": self.constant_output,
            "titles": {
                "fromDoocs": self.titles_from_doocs,
                "fromSlug": len(self.titles_from_slug),
                "rebuiltFromSlug": self.titles_from_slug,
            },
            "exponents": {
                "statementsRestored": self.exponents_restored,
                "powersRestored": self.exponents_powers,
                "statementsConfirmed": self.exponents_confirmed,
                "statementsDoubtful": len(self.exponents_doubtful),
                "doubtful": self.exponents_doubtful,
            },
            "design": {
                "converted": len(self.design),
                "generatedTests": sum(p["generated"] for p in self.design),
                "problems": self.design,
            },
            "largeTests": self.large_json(),
        }

    def large_json(self) -> dict:
        """The `largeTests` section: coverage of the problems of stated size 10^4 or more."""
        eligible = [
            o for o in self.large_outcomes if o.size is not None and o.size >= large.MIN_SIZE
        ]
        covered = [o for o in eligible if 2 * o.largest > o.size]
        others = [o for o in eligible if 2 * o.largest <= o.size]
        return {
            "eligible": len(eligible),
            "covered": len(covered),
            "share": round(len(covered) / len(eligible), 4) if eligible else 0,
            "problems": sum(bool(o.tests) for o in self.large_outcomes),
            "tests": sum(len(o.tests) for o in self.large_outcomes),
            "compressedBytes": self.large_bytes,
            "uncovered": [
                {
                    "id": o.problem_id,
                    "slug": o.slug,
                    "size": o.size,
                    "reason": o.reason or f"largest test {o.largest} is not above half the size",
                }
                for o in others
            ],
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
    why = unencodable_reason(record["question_id"])
    if why:
        raise Unconvertible(why)
    signature = parse_signature(record["starter_code"], record["entry_point"])
    try:
        tests, dropped = parse_tests(record["test"], signature)
    except ValueError as error:
        raise Unconvertible(str(error)) from error
    if not tests:
        raise Unconvertible(f"no test converts, first reason: {dropped[0] if dropped else 'none'}")
    examples = parse_examples(
        record.get("problem_description", ""), signature, record["question_id"]
    )
    tests = merge_examples(tests, examples)
    slug = record["task_id"]
    problem = {
        "formatVersion": FORMAT_VERSION,
        "id": record["question_id"],
        "slug": slug,
        "title": slug.replace("-", " ").title(),
        "difficulty": record["difficulty"].lower(),
        "tags": list(dict.fromkeys(record["tags"])),
        "categories": categorize(record["tags"]),
        "signature": signature.to_json(),
        "comparison": detect(
            slug, signature.returns, record.get("problem_description", ""), tests, []
        ).comparison,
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


def doocs_titles(readmes: list[tuple[int, str]]) -> dict[int, str]:
    """The title of each problem as its doocs README heading writes it, by id."""
    titles = {}
    for number, text in readmes:
        heading = TITLE.search(text)
        if heading and int(heading.group(1)) == number:
            titles[number] = heading.group(2).strip()
    return titles


def _set_title(report: Report, problem: dict, titles: dict[int, str]) -> None:
    """Prefer the doocs title; keep the one rebuilt from the slug and report it otherwise."""
    if problem["id"] in titles:
        problem["title"] = titles[problem["id"]]
        report.titles_from_doocs += 1
    else:
        report.titles_from_slug.append({"id": problem["id"], "slug": problem["slug"]})


def _record_cleaning(report: Report, problem: dict, cleaning: Cleaning) -> None:
    entry = {"id": problem["id"], "slug": problem["slug"]}
    if cleaning.usable < ENOUGH_SOLUTIONS:
        report.few_solutions.append(
            entry | {"solutions": cleaning.found, "usable": cleaning.usable}
        )
    if cleaning.excluded:
        report.walkccc_excluded.append(
            entry | {"count": len(cleaning.excluded), "solutions": cleaning.excluded}
        )
    if cleaning.failing:
        report.failing_solutions.append(
            entry
            | {
                "mode": cleaning.comparison["mode"],
                "count": len(cleaning.failing),
                "solutions": cleaning.failing,
            }
        )
    if cleaning.removed:
        report.differential_removed.append(
            entry
            | {
                "count": len(cleaning.removed),
                "first": cleaning.removed[0],
                "solutions": cleaning.usable,
            }
        )


def _restore_exponents(report: Report, record: dict, pages: dict[int, str]) -> dict:
    """The record with its statement's powers restored from doocs (see exponents.py)."""
    found = restore(record.get("problem_description", ""), pages.get(record["question_id"]))
    if found.restored:
        report.exponents_restored += 1
        report.exponents_powers += found.restored
    if found.confirmed:
        report.exponents_confirmed += 1
    elif found.doubtful:
        report.exponents_doubtful.append(
            {"id": record["question_id"], "slug": record["task_id"], "numbers": found.doubtful}
        )
    return record | {"problem_description": found.statement, "powers_confirmed": found.confirmed}


def _check_constraints(
    report: Report, record: dict, problem: dict, tests: dict
) -> Validator | None:
    """Drop the tests that break the statement's constraints and record what happened.

    Returns the validator used, None when the statement gave none.
    """
    entry = {"id": problem["id"], "slug": problem["slug"]}
    examples = [t for t in tests["tests"] if t.get("official")]
    parsed = build_validator(
        record.get("problem_description", ""),
        parse_signature(record["starter_code"], record["entry_point"]),
        examples,
        guess_powers=not record.get("powers_confirmed"),
    )
    report.constraint_lines += parsed.lines
    report.constraint_lines_unread += parsed.unread_lines
    for line in parsed.unread:
        report.constraint_lines_by_kind.setdefault(constraint_kind(line), []).append(
            entry | {"line": line}
        )
    if parsed.discarded:
        report.constraints_discarded.append(entry | {"clauses": parsed.discarded})
    validator = parsed.validator
    if validator is None:
        # The parser could not read the section: fall back on the hand-written clauses.
        validator, dropped = manual_validator(problem["id"], examples)
        if dropped:
            report.constraints_discarded.append(entry | {"clauses": dropped, "manual": True})
        if validator is None:
            report.constraints_unread.append(entry | {"reason": parsed.unreadable})
        else:
            report.with_manual_validator += 1
    promises, dropped = promise_validator(problem["id"], examples)
    if dropped:
        report.constraints_discarded.append(entry | {"clauses": dropped, "promise": True})
    if promises is not None:
        validator = (
            Validator(validator.clauses + promises.clauses, validator.node_params)
            if validator
            else promises
        )
    if validator is None:
        return None
    report.with_validator += 1
    kept, rejected = apply_constraints(validator, tests["tests"])
    if rejected:
        tests["tests"] = kept
        report.constraints_rejected.append(
            entry | {"count": len(rejected), "of": len(kept) + len(rejected), "first": rejected[0]}
        )
    return validator


def _drop_outside_promises(report: Report, problem: dict, tests: dict, statement: str) -> None:
    """Drop the generated tests whose expected output leaves the width the statement promises."""
    kept, dropped = drop_outside(statement, tests["tests"])
    if dropped:
        tests["tests"] = kept
        report.outside_promises.append(
            {
                "id": problem["id"],
                "slug": problem["slug"],
                "count": len(dropped),
                "of": len(kept) + len(dropped),
            }
        )


def _check_uniqueness(report: Report, record: dict, problem: dict, tests: dict) -> dict | None:
    """Drop the tests that break the statement's uniqueness promise (see uniqueness.py).

    Returns the comparison the problem must use instead of the detected one, if any.
    """
    entry = {"id": problem["id"], "slug": problem["slug"]}
    outcome = check_uniqueness(
        problem["id"], problem["slug"], record.get("problem_description", ""), tests["tests"]
    )
    if outcome.unchecked_reason:
        report.uniqueness_unchecked.append(entry | {"reason": outcome.unchecked_reason})
    if outcome.dropped or outcome.official_broken:
        report.uniqueness_dropped.append(
            entry
            | {
                "count": outcome.dropped,
                "of": len(tests["tests"]),
                "officialBroken": outcome.official_broken,
                "first": outcome.first,
            }
        )
    tests["tests"] = outcome.tests
    if outcome.comparison is not None:
        problem["comparison"] = outcome.comparison
        return {"comparison": outcome.comparison, "reason": outcome.reason}
    return None


def _fill_in_place(
    record: dict,
    problem: dict,
    tests: dict,
    dropped: list[str],
    solutions: Callable[[int], list[str]] | None,
) -> str | None:
    """Compute the expected outputs of an in-place problem (see inplace.py).

    Adds the reasons of the tests left without an output to `dropped`; returns why the problem
    cannot be converted when no test is left.
    """
    if solutions is None:
        return "in-place problem: its expected outputs come from the doocs solutions, not run"
    filled = fill_outputs(
        parse_signature(record["starter_code"], record["entry_point"]),
        tests["tests"],
        solutions(problem["id"]),
        problem["slug"],
    )
    tests["tests"] = filled.tests
    dropped.extend(filled.dropped)
    if not filled.tests:
        return "in-place problem: no trusted solution gives the mutated parameter"
    return None


# A problem with fewer tests than this is listed in `fewTests` with the reason.
FEW_TESTS = 10


def _add_extra_tests(record: dict, problem: dict, tests: dict) -> tuple[set[str], int]:
    """Append the tests of the record's `input_output` that the `test` field lacks.

    Returns the inputs (as JSON) of the appended tests and how many entries the record has.
    They are untrusted until trusted solutions agree with them: the build removes them when no
    solution can say (see `_drop_unverified`).
    """
    entries = record.get("input_output") or []
    signature = parse_signature(record["starter_code"], record["entry_point"])
    parsed, _ = parse_io_tests(entries, signature)
    seen = {json.dumps(t["input"]) for t in tests["tests"]}
    added = []
    for test in parsed:
        key = json.dumps(test["input"])
        if key not in seen:
            seen.add(key)
            added.append(test)
    tests["tests"] = tests["tests"] + added
    return {json.dumps(t["input"]) for t in added}, len(entries)


def _drop_unverified(tests: dict, extra: set[str]) -> None:
    """Remove the extra tests no trusted solution checked."""
    tests["tests"] = [
        t for t in tests["tests"] if t.get("official") or json.dumps(t["input"]) not in extra
    ]


def _few_tests_reason(entries: int, extra: int, trusted: bool, solutions: bool) -> str:
    """Why a problem has few tests, from what the `input_output` field gave."""
    if not solutions:
        return "built without solutions: the extra tests of input_output are unverified"
    if not entries:
        return "the dataset gives no input_output entry"
    if not trusted:
        return f"no trusted solution to check the {entries} input_output entries"
    return (
        f"{extra} of the {entries} input_output entries pass the checks "
        "(parsing, constraints, uniqueness, trusted solutions)"
    )


def _checker_reason(cleaning: Cleaning | None) -> str:
    if cleaning is None or cleaning.reason is None:
        return "the statement accepts any answer"
    return cleaning.reason


def _write(out: Path, problem: dict, tests: dict, statement: str) -> str:
    """Write one problem folder; returns its name."""
    folder = f"{problem['id']:04d}-{problem['slug']}"
    target = out / "problems" / folder
    target.mkdir()
    (target / "problem.json").write_text(json.dumps(problem, indent=2) + "\n", encoding="utf-8")
    (target / "tests.json").write_text(json.dumps(tests) + "\n", encoding="utf-8")
    (target / "README.md").write_text(render_sheet(problem, statement), encoding="utf-8")
    return folder


def _add_designs(
    report: Report,
    out: Path,
    index: list[dict],
    readmes: list[tuple[int, str]],
    limit: int | None,
) -> None:
    """Convert the design problems of doocs the dataset does not hold (see design.py)."""
    problem_validator, tests_validator = _validators()
    known = {entry["id"] for entry in index} | {entry["id"] for entry in report.unconvertible}
    pages = [(n, text) for n, text in readmes if n not in known and is_design(text)]
    if limit is not None:
        pages = pages[: max(limit - report.converted, 0)]

    def one(page: tuple[int, str]):
        return convert_design(page[1], python_solutions(page[1]), FORMAT_VERSION)

    with ThreadPoolExecutor() as pool:
        outcomes = list(pool.map(one, pages))
    for (number, text), outcome in zip(pages, outcomes, strict=True):
        if outcome.problem is None:
            slug = re.search(r"leetcode\.com/problems/([a-z0-9-]+)", text)
            report.unconvertible.append(
                {"id": number, "slug": slug.group(1) if slug else "", "reason": outcome.reason}
            )
            continue
        problem, tests = outcome.problem, outcome.tests
        _drop_outside_promises(report, problem, tests, outcome.statement)
        problem["comparison"] = with_tolerance_kind(problem["comparison"], outcome.statement)
        report.titles_from_doocs += 1
        problem_validator.validate(problem)
        tests_validator.validate(tests)
        entry = {"id": problem["id"], "slug": problem["slug"]}
        if outcome.trusted < ENOUGH_SOLUTIONS:
            report.few_solutions.append(
                entry | {"solutions": outcome.found, "usable": outcome.trusted}
            )
        report.design.append(entry | {"generated": outcome.generated, "tests": len(tests["tests"])})
        if len(tests["tests"]) < FEW_TESTS:
            report.few_tests.append(
                {
                    "id": problem["id"],
                    "slug": problem["slug"],
                    "tests": len(tests["tests"]),
                    "reason": "design problem: its tests are generated from the statement",
                }
            )
        folder = _write(out, problem, tests, outcome.statement)
        index.append(
            {k: problem[k] for k in ("id", "slug", "title", "difficulty", "tags", "categories")}
            | {"folder": folder}
        )
        mode = problem["comparison"]["mode"]
        report.modes[mode] = report.modes.get(mode, 0) + 1
        report.converted += 1
        report.with_examples += 1


def _widen_limits(path: Path, found: Limits) -> None:
    """Raise the limits of a written problem.json to what the large tests need."""
    problem = json.loads(path.read_text(encoding="utf-8"))
    current = problem.get("limits", DEFAULT.to_json())
    wide = widest(Limits(current["timeMs"], current["memoryMb"]), found)
    problem["limits"] = wide.to_json()
    path.write_text(json.dumps(problem, indent=2) + "\n", encoding="utf-8")


def _add_large(report: Report, out: Path, jobs: list[tuple[str, large.Job]]) -> None:
    """Generate the large tests of every job in parallel and write each `large.json.gz`.

    Workers are processes since generating and validating an input is Python work; each runs
    its solutions in the sandbox one after the other, so the machine is busy without being
    oversubscribed.
    """
    if not jobs:
        return
    _, tests_validator = _validators()
    folders = dict((job.problem_id, folder) for folder, job in jobs)
    # Hand-written validators hold lambdas, which cannot be pickled: forked workers inherit
    # the jobs instead and receive only their index.
    large.PENDING[:] = [job for _, job in jobs]
    context = multiprocessing.get_context("fork")
    with ProcessPoolExecutor(max_workers=os.cpu_count(), mp_context=context) as pool:
        for outcome in pool.map(large.generate_pending, range(len(jobs))):
            report.large_outcomes.append(outcome)
            if not outcome.tests:
                continue
            data = large.encode(outcome.problem_id, outcome.tests)
            tests_validator.validate(json.loads(large.decode(data)))
            folder = out / "problems" / folders[outcome.problem_id]
            (folder / large.FILE).write_bytes(data)
            report.large_bytes += len(data)
            if outcome.limits is not None:
                _widen_limits(folder / "problem.json", outcome.limits)
    large.PENDING.clear()


def build(
    source: Path,
    out: Path,
    limit: int | None = None,
    solutions: Callable[[int], list[str]] | None = None,
    readmes: list[tuple[int, str]] | None = None,
    second: Callable[[int], list[str]] | None = None,
    statements: list[tuple[int, str]] | None = None,
) -> Report:
    """Write the first `limit` convertible problems (all when None), by id, into `out`.

    Tests that break the constraints of the statement are dropped first (see constraints.py),
    then those that break its uniqueness promise (see uniqueness.py); official examples are
    always kept.

    `solutions` gives the Python solutions of a problem id; when set, tests on which they crash
    or disagree are removed (see differential.py). `second` gives the solutions of the second
    source (walkccc), used as `clean` says.

    `readmes` are the doocs READMEs (id, text); when set, the design problems among them that
    the dataset lacks are added (see design.py).

    `statements` are the doocs READMEs the powers of the statements are restored from (see
    exponents.py); they default to `readmes`.

    Previous problems/, index.json and report.json in `out` are replaced.

    Raises:
        AssertionError: if a converted file does not validate against the schemas, a bug of
            the pipeline rather than of the data.
    """
    problem_validator, tests_validator = _validators()
    report = Report()
    titles = doocs_titles(readmes or [])
    pages = dict(statements if statements is not None else readmes or [])
    index = []
    jobs: list[tuple[str, large.Job]] = []
    shutil.rmtree(out / "problems", ignore_errors=True)
    (out / "problems").mkdir(parents=True)
    for record in sorted(records(source), key=lambda r: r["question_id"]):
        if limit is not None and report.converted >= limit:
            break
        record = _restore_exponents(report, record, pages)
        try:
            problem, tests, dropped = convert(record)
        except Unconvertible as error:
            report.unconvertible.append(
                {"id": record["question_id"], "slug": record["task_id"], "reason": str(error)}
            )
            continue
        extra, entries = _add_extra_tests(record, problem, tests)
        if problem["signature"].get("mutates"):
            reason = _fill_in_place(record, problem, tests, dropped, solutions)
            if reason:
                report.unconvertible.append(
                    {"id": problem["id"], "slug": problem["slug"], "reason": reason}
                )
                continue
        validator = _check_constraints(report, record, problem, tests)
        _drop_outside_promises(report, problem, tests, record.get("problem_description", ""))
        forced = _check_uniqueness(report, record, problem, tests)
        if not tests["tests"]:
            report.unconvertible.append(
                {
                    "id": problem["id"],
                    "slug": problem["slug"],
                    "reason": "every test breaks the uniqueness the statement promises",
                }
            )
            continue
        cleaning = None
        if solutions is not None:
            cleaning = clean(
                parse_signature(record["starter_code"], record["entry_point"]),
                tests["tests"],
                solutions(problem["id"]),
                problem["slug"],
                record.get("problem_description", ""),
                forced,
                second(problem["id"]) if second else None,
                extra,
            )
            if not cleaning.tests:
                report.unconvertible.append(
                    {
                        "id": problem["id"],
                        "slug": problem["slug"],
                        "reason": "every test was removed by the differential cleaning",
                    }
                )
                continue
            tests["tests"] = cleaning.tests
            problem["comparison"] = cleaning.comparison
            problem["limits"] = cleaning.limits.to_json()
            _record_cleaning(report, problem, cleaning)
        if cleaning is None or not cleaning.trusted:
            _drop_unverified(tests, extra)
        problem.setdefault("limits", DEFAULT.to_json())
        problem["comparison"] = with_tolerance_kind(
            problem["comparison"], record.get("problem_description", "")
        )
        mode = problem["comparison"]["mode"]
        report.modes[mode] = report.modes.get(mode, 0) + 1
        if mode == "checker":
            reason = forced["reason"] if forced and forced["reason"] else _checker_reason(cleaning)
            report.needs_checker.append(
                {"id": problem["id"], "slug": problem["slug"], "reason": reason}
            )
        if constant := constant_output(problem, tests["tests"]):
            report.constant_output.append(constant)
        _set_title(report, problem, titles)
        problem_validator.validate(problem)
        tests_validator.validate(tests)
        folder = _write(out, problem, tests, record.get("problem_description", ""))
        index.append(
            {k: problem[k] for k in ("id", "slug", "title", "difficulty", "tags", "categories")}
            | {"folder": folder}
        )
        report.converted += 1
        kept_extra = sum(json.dumps(t["input"]) in extra for t in tests["tests"])
        report.extra_tests[str(problem["id"])] = kept_extra
        if len(tests["tests"]) < FEW_TESTS:
            report.few_tests.append(
                {
                    "id": problem["id"],
                    "slug": problem["slug"],
                    "tests": len(tests["tests"]),
                    "reason": _few_tests_reason(
                        entries,
                        kept_extra,
                        bool(cleaning and cleaning.trusted),
                        solutions is not None,
                    ),
                }
            )
        if validator is not None and (cleaning is None or not cleaning.trusted):
            report.large_outcomes.append(
                large.untrusted(problem, validator, record["starter_code"], record["entry_point"])
            )
        elif validator is not None:
            jobs.append(
                (
                    folder,
                    large.Job(
                        problem["id"],
                        problem["slug"],
                        parse_signature(record["starter_code"], record["entry_point"]),
                        validator,
                        problem["comparison"],
                        cleaning.trusted,
                        record.get("problem_description", ""),
                        [t for t in tests["tests"] if t.get("official")],
                    ),
                )
            )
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
    _add_large(report, out, jobs)
    if readmes is not None:
        _add_designs(report, out, index, readmes, limit)
        index.sort(key=lambda entry: entry["id"])
        report.unconvertible.sort(key=lambda entry: entry["id"])
    (out / "index.json").write_text(
        json.dumps({"formatVersion": FORMAT_VERSION, "problems": index}, indent=2) + "\n",
        encoding="utf-8",
    )
    (out / "report.json").write_text(
        json.dumps(report.to_json(), indent=2) + "\n", encoding="utf-8"
    )
    return report
