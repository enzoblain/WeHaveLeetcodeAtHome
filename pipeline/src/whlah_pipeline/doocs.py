"""Download doocs/leetcode and extract the Python solutions of each problem."""

import re
from pathlib import Path

from . import archive

# Pinned so that a build is reproducible and a repository update cannot silently change the data.
REVISION = "3a58f9be78c0a1513a3396c937e6a1a666548891"
# SHA-256 of the archive of that revision: a changed or tampered download is refused.
ARCHIVE_SHA256 = "bd2ab5843b1c3a36935aade7250f4c7452ef1853d2c322067bc8f7fecb10f3e3"
_URL = "https://codeload.github.com/doocs/leetcode/tar.gz/{rev}"
_README = re.compile(r"^[^/]+/solution/\d{4}-\d{4}/(\d{4})\.[^/]+/README_EN\.md$")
_PYTHON_TAB = re.compile(r"^#### Python3\s*$(.*?)(?=^#### |^<!-- tabs:end -->)", re.M | re.S)
_FENCE = re.compile(r"^```python\n(.*?)^```", re.M | re.S)
_MARKER = ".complete"


def download(folder: Path) -> None:
    """Fetch doocs/leetcode and keep each problem's English README as `<id>.md` in `folder`.

    Does nothing when `folder` already holds a complete extraction of the pinned revision;
    a folder recorded at another revision is downloaded again.

    Raises:
        OSError: if the download fails or does not match `ARCHIVE_SHA256`;
            the folder is then not marked complete.
    """
    marker = folder / _MARKER
    if marker.exists() and marker.read_text(encoding="utf-8").strip() == REVISION:
        return
    marker.unlink(missing_ok=True)
    files = archive.fetch(
        _URL.format(rev=REVISION), ARCHIVE_SHA256, lambda name: bool(_README.match(name)), "doocs"
    )
    folder.mkdir(parents=True, exist_ok=True)
    pages = {int(_README.match(name).group(1)): data for name, data in files.items()}
    for number, data in pages.items():
        (folder / f"{number}.md").write_bytes(data)
    marker.write_text(REVISION + "\n", encoding="utf-8")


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
