"""Download and read LeetCodeDataset (https://huggingface.co/datasets/newfacade/LeetCodeDataset)."""

import json
import re
import urllib.request
from collections.abc import Iterator
from pathlib import Path

# Pinned so that a build is reproducible and a dataset update cannot silently change the data.
REVISION = "215604aeed660029df7de2fea5a4d7b6ed476a08"
SPLITS = ("train", "test")
_STRAY_RETURN = re.compile(r"\\r(?=\n|$)")
_URL = "https://huggingface.co/datasets/newfacade/LeetCodeDataset/resolve/{rev}/LeetCodeDataset-{split}.jsonl"


def split_path(source: Path, split: str) -> Path:
    """Path of one split's JSON Lines file inside `source`."""
    return source / f"LeetCodeDataset-{split}.jsonl"


def download(source: Path) -> None:
    """Fetch the splits missing from `source`, writing each file atomically.

    Raises:
        OSError: if a download fails; nothing partial is left behind.
    """
    source.mkdir(parents=True, exist_ok=True)
    for split in SPLITS:
        target = split_path(source, split)
        if target.exists():
            continue
        part = target.with_suffix(".part")
        url = _URL.format(rev=REVISION, split=split)
        with urllib.request.urlopen(url, timeout=60) as response, part.open("wb") as out:
            while chunk := response.read(1 << 20):
                out.write(chunk)
        part.replace(target)


def records(source: Path) -> Iterator[dict]:
    """Yield every dataset record found in `source`, splits one after the other.

    Some statements carry the two characters `\\r` before each line break, an escape left
    over by the dataset's scraper; they are removed so that the line-based readers of the
    examples and constraints see ordinary lines.
    """
    for split in SPLITS:
        with split_path(source, split).open(encoding="utf-8") as lines:
            for line in lines:
                if line.strip():
                    record = json.loads(line)
                    if "problem_description" in record:
                        record["problem_description"] = _STRAY_RETURN.sub(
                            "", record["problem_description"]
                        )
                    yield record
