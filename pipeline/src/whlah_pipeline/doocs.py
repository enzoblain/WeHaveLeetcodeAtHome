"""Download doocs/leetcode and extract the Python solutions of each problem."""

import re
import tarfile
import urllib.request
from pathlib import Path

# Pinned so that a build is reproducible and a repository update cannot silently change the data.
REVISION = "3a58f9be78c0a1513a3396c937e6a1a666548891"
_URL = "https://codeload.github.com/doocs/leetcode/tar.gz/{rev}"
_README = re.compile(r"^[^/]+/solution/\d{4}-\d{4}/(\d{4})\.[^/]+/README_EN\.md$")
_PYTHON_TAB = re.compile(r"^#### Python3\s*$(.*?)(?=^#### |^<!-- tabs:end -->)", re.M | re.S)
_FENCE = re.compile(r"^```python\n(.*?)^```", re.M | re.S)
_MARKER = ".complete"


def download(folder: Path) -> None:
    """Fetch doocs/leetcode and keep each problem's English README as `<id>.md` in `folder`.

    Does nothing when `folder` already holds a complete extraction.

    Raises:
        OSError: if the download fails; the folder is then not marked complete.
    """
    if (folder / _MARKER).exists():
        return
    folder.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(_URL.format(rev=REVISION))
    with urllib.request.urlopen(request, timeout=120) as response:
        with tarfile.open(fileobj=response, mode="r|gz") as archive:
            for member in archive:
                found = _README.match(member.name) if member.isfile() else None
                if found and (data := archive.extractfile(member)):
                    (folder / f"{int(found.group(1))}.md").write_bytes(data.read())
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
