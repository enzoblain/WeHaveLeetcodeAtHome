"""Download and read LeetCodeDataset (https://huggingface.co/datasets/newfacade/LeetCodeDataset)."""

import json
import urllib.request
from collections.abc import Iterator
from pathlib import Path

# Pinned so that a build is reproducible and a dataset update cannot silently change the data.
REVISION = "215604aeed660029df7de2fea5a4d7b6ed476a08"
SPLITS = ("train", "test")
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
    """Yield every raw dataset record found in `source`, splits one after the other."""
    for split in SPLITS:
        with split_path(source, split).open(encoding="utf-8") as lines:
            for line in lines:
                if line.strip():
                    yield json.loads(line)
