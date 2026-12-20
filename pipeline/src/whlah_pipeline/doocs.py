"""Download doocs/leetcode and extract the Python solutions of each problem."""

import hashlib
import re
import tarfile
import urllib.request
from pathlib import Path

# Pinned so that a build is reproducible and a repository update cannot silently change the data.
REVISION = "3a58f9be78c0a1513a3396c937e6a1a666548891"
# SHA-256 of the archive of that revision: a changed or tampered download is refused.
ARCHIVE_SHA256 = "bd2ab5843b1c3a36935aade7250f4c7452ef1853d2c322067bc8f7fecb10f3e3"
_URL = "https://codeload.github.com/doocs/leetcode/tar.gz/{rev}"
_README = re.compile(r"^[^/]+/solution/\d{4}-\d{4}/(\d{4})\.[^/]+/README_EN\.md$")
_PYTHON_TAB = re.compile(r"^#### Python3\s*$(.*?)(?=^#### |^<!-- tabs:end -->)", re.M | re.S)
_FENCE = re.compile(r"^```python\n(.*?)^```", re.M | re.S)
_MARKER = ".complete"


class _Hashing:
    """File-like wrapper that feeds everything read from `source` to `digest`."""

    def __init__(self, source, digest) -> None:
        self._source = source
        self._digest = digest

    def read(self, size: int = -1) -> bytes:
        chunk = self._source.read(size)
        self._digest.update(chunk)
        return chunk


def download(folder: Path) -> None:
    """Fetch doocs/leetcode and keep each problem's English README as `<id>.md` in `folder`.

    Does nothing when `folder` already holds a complete extraction.

    Raises:
        OSError: if the download fails or does not match `ARCHIVE_SHA256`;
            the folder is then not marked complete.
    """
    if (folder / _MARKER).exists():
        return
    folder.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(_URL.format(rev=REVISION))
    digest = hashlib.sha256()
    pages: dict[int, bytes] = {}
    with urllib.request.urlopen(request, timeout=120) as response:
        # Hash every byte read, then the rest of the stream the tar reader leaves unread.
        stream = _Hashing(response, digest)
        with tarfile.open(fileobj=stream, mode="r|gz") as archive:
            for member in archive:
                found = _README.match(member.name) if member.isfile() else None
                if found and (data := archive.extractfile(member)):
                    pages[int(found.group(1))] = data.read()
        while stream.read(1 << 20):
            pass
    if digest.hexdigest() != ARCHIVE_SHA256:
        raise OSError(f"doocs archive checksum mismatch: got {digest.hexdigest()}")
    for number, data in pages.items():
        (folder / f"{number}.md").write_bytes(data)
    (folder / _MARKER).write_text(REVISION + "\n", encoding="utf-8")


def python_solutions(readme: str) -> list[str]:
    """Return the code of every non-empty Python3 block of a problem README.

    Premium problems can have an empty block, which is no solution.
    """
    return [
        block.group(1)
        for tab in _PYTHON_TAB.finditer(readme)
        for block in _FENCE.finditer(tab.group(1))
        if block.group(1).strip()
    ]


def load_solutions(folder: Path, problem_id: int) -> list[str]:
    """Python solutions of one problem, empty when doocs has none."""
    path = folder / f"{problem_id}.md"
    if not path.exists():
        return []
    return python_solutions(path.read_text(encoding="utf-8"))


def readmes(folder: Path) -> list[tuple[int, str]]:
    """Every (problem id, README) of an extracted folder, by id."""
    pages = []
    for path in folder.glob("*.md"):
        if path.stem.isdigit():
            pages.append((int(path.stem), path.read_text(encoding="utf-8")))
    return sorted(pages)
