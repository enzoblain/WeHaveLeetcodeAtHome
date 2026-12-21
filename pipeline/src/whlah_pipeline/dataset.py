"""Download and read LeetCodeDataset (https://huggingface.co/datasets/newfacade/LeetCodeDataset)."""

import hashlib
import json
import re
import urllib.request
from collections.abc import Iterator
from pathlib import Path

# Pinned so that a build is reproducible and a dataset update cannot silently change the data.
REVISION = "215604aeed660029df7de2fea5a4d7b6ed476a08"
# SHA-256 of each split at that revision: a changed or tampered download is refused.
SHA256 = {
    "train": "ef7d64d34b092859607c1010bdd23540860a8cfff2ed7aeb0fe82e0ad524919b",
    "test": "aec951945feb555b4c72783519452a7a0437ca8c6e5624a83d0ae888718fa4ed",
}
SPLITS = ("train", "test")
_MARKER = ".revision"
_STRAY_RETURN = re.compile(r"\\r(?=\n|$)")
_URL = "https://huggingface.co/datasets/newfacade/LeetCodeDataset/resolve/{rev}/LeetCodeDataset-{split}.jsonl"


def split_path(source: Path, split: str) -> Path:
    """Path of one split's JSON Lines file inside `source`."""
    return source / f"LeetCodeDataset-{split}.jsonl"


def download(source: Path) -> None:
    """Fetch both splits into `source`, checking each against its pinned SHA-256.

    Does nothing when `source` already holds the pinned revision. Files of another revision
    (or of an unknown one) are replaced, each one atomically.

    Raises:
        OSError: if a download fails or does not match `SHA256`; nothing partial is left
            behind and the folder is not marked as holding the pinned revision.
    """
    source.mkdir(parents=True, exist_ok=True)
    marker = source / _MARKER
    if marker.exists() and marker.read_text(encoding="utf-8").strip() == REVISION:
        if all(split_path(source, split).exists() for split in SPLITS):
            return
    marker.unlink(missing_ok=True)
    for split in SPLITS:
        target = split_path(source, split)
        part = target.with_suffix(".part")
        digest = hashlib.sha256()
        url = _URL.format(rev=REVISION, split=split)
        try:
            with urllib.request.urlopen(url, timeout=60) as response, part.open("wb") as out:
                while chunk := response.read(1 << 20):
                    digest.update(chunk)
                    out.write(chunk)
            if digest.hexdigest() != SHA256[split]:
                raise OSError(f"LeetCodeDataset {split} does not match its pinned SHA-256")
        except BaseException:
            part.unlink(missing_ok=True)
            raise
        part.replace(target)
    marker.write_text(REVISION + "\n", encoding="utf-8")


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
