"""Command line of the pipeline: `pipeline build` and `pipeline outputs`."""

import argparse
import json
import os
import sys
from functools import partial
from pathlib import Path

from . import doocs, walkccc
from .build import build
from .dataset import download
from .outputs import checker_outputs


def _home() -> Path:
    return Path(os.environ.get("WHLAH_HOME") or Path.home() / ".whlah")


def main(argv: list[str] | None = None) -> int:
    """Entry point. Returns the process exit code."""
    parser = argparse.ArgumentParser(prog="pipeline")
    sub = parser.add_subparsers(dest="command", required=True)
    cmd = sub.add_parser("build", help="download LeetCodeDataset and write the normalized data")
    cmd.add_argument("--limit", type=int, help="stop after this many converted problems")
    cmd.add_argument("--out", type=Path, help="output folder (default: $WHLAH_HOME/data)")
    cmd.add_argument(
        "--source", type=Path, help="folder of the dataset files (default: $WHLAH_HOME/cache)"
    )
    cmd.add_argument(
        "--doocs", type=Path, help="folder of the doocs solutions (default: <source>/doocs)"
    )
    cmd.add_argument(
        "--walkccc",
        type=Path,
        help="folder of the walkccc solutions (default: <source>/walkccc)",
    )
    cmd.add_argument(
        "--no-differential",
        action="store_true",
        help="skip the cleaning with the doocs and walkccc solutions",
    )
    out_cmd = sub.add_parser(
        "outputs",
        help="run the doocs solutions of the checker problems and save their outputs",
    )
    out_cmd.add_argument("--data", type=Path, help="data folder (default: $WHLAH_HOME/data)")
    out_cmd.add_argument(
        "--doocs",
        type=Path,
        help="folder of the doocs solutions (default: $WHLAH_HOME/cache/doocs)",
    )
    out_cmd.add_argument(
        "--out", type=Path, help="output file (default: <data>/checker-outputs.json)"
    )
    args = parser.parse_args(argv)
    if args.command == "outputs":
        return _outputs(args)

    source = args.source or _home() / "cache"
    out = args.out or _home() / "data"
    download(source)
    solutions = second = None
    doocs_folder = args.doocs or source / "doocs"
    # The doocs READMEs restore the powers of the statements, so the differential cleaning is not
    # the only reason to fetch them.
    doocs.download(doocs_folder)
    pages = doocs.readmes(doocs_folder)
    if not args.no_differential:
        walkccc_folder = args.walkccc or source / "walkccc"
        walkccc.download(walkccc_folder)
        solutions = partial(doocs.load_solutions, doocs_folder)
        second = partial(walkccc.load_solutions, walkccc_folder)
    report = build(
        source,
        out,
        args.limit,
        solutions,
        None if args.no_differential else pages,
        second,
        statements=pages,
    )
    print(f"{report.converted} problems written to {out}")
    share = 100 * report.with_examples / report.converted if report.converted else 0
    print(
        f"{report.with_examples} of {report.converted} problems ({share:.1f}%) "
        "have parsed official examples"
    )
    print(
        f"{len(report.unconvertible)} unconvertible problems, "
        f"{len(report.dropped_tests)} problems with dropped tests"
    )
    removed = sum(p["count"] for p in report.differential_removed)
    print(
        f"{removed} tests removed by the differential cleaning in "
        f"{len(report.differential_removed)} problems; "
        f"{len(report.few_solutions)} problems without enough solutions"
    )
    rejected = sum(p["count"] for p in report.constraints_rejected)
    print(
        f"{report.with_validator} problems have a constraint validator "
        f"({report.with_manual_validator} hand-written); {rejected} tests broke "
        f"the constraints in {len(report.constraints_rejected)} problems; "
        f"{len(report.constraints_unread)} problems have constraints the parser could not read; "
        f"{report.constraint_lines_unread} of {report.constraint_lines} constraint lines unread "
        f"({report.unread_rate(True):.1%}; {report.unread_rate(False):.1%} without the "
        f"{report.constraint_guarantees} guarantees)"
    )
    print(
        f"{sum(p['count'] for p in report.uniqueness_dropped)} tests broke the uniqueness "
        f"their statement promises in {len(report.uniqueness_dropped)} problems; "
        f"{len(report.uniqueness_unchecked)} promises are not checked"
    )
    print(
        f"{len(report.design)} design problems from doocs, "
        f"{sum(p['generated'] for p in report.design)} generated tests"
    )
    modes = ", ".join(f"{count} {mode}" for mode, count in sorted(report.modes.items()))
    print(f"comparison modes: {modes or 'none'}")
    print(
        f"{len(report.needs_checker)} problems need a custom checker; "
        f"{len(report.failing_solutions)} problems keep failing solutions"
    )
    excluded = sum(p["count"] for p in report.walkccc_excluded)
    print(f"{excluded} walkccc solutions excluded in {len(report.walkccc_excluded)} problems")
    big = report.large_json()
    print(
        f"{big['tests']} large tests in {big['problems']} problems "
        f"({big['compressedBytes'] / 1e6:.1f} MB compressed); {big['covered']} of the "
        f"{big['eligible']} problems of stated size 10^4 or more have one above half that size"
    )
    print(f"details in {out / 'report.json'}")
    return 0


def _outputs(args: argparse.Namespace) -> int:
    data = args.data or _home() / "data"
    folder = args.doocs or _home() / "cache" / "doocs"
    doocs.download(folder)
    out = args.out or data / "checker-outputs.json"
    result = checker_outputs(data, partial(doocs.load_solutions, folder))
    out.write_text(json.dumps(result))
    runs = sum(len(p["solutions"]) for p in result["problems"])
    print(f"{runs} doocs solutions of {len(result['problems'])} checker problems run; see {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
