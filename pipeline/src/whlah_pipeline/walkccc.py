"""Download walkccc/LeetCode (MIT) and keep the Python solutions of each problem.

The second source of trusted solutions for the differential cleaning, beside doocs: a problem
with one doocs solution or none can still be checked by two.
"""

import re
from pathlib import Path

from . import archive

# Pinned so that a build is reproducible and a repository update cannot silently change the data.
REVISION = "9b85aa15e086d0b5dc1ead7184bca547942e6ff6"
# SHA-256 of the archive of that revision: a changed or tampered download is refused.
ARCHIVE_SHA256 = "6fec19ba684bbe9aea7ab12ce0d722ea1fe76be9e8044e070678fc8ae38838c1"
_URL = "https://codeload.github.com/walkccc/LeetCode/tar.gz/{rev}"
# `solutions/<id>. <title>/<id>.py`, then `<id>-2.py`... for the other approaches.
_SOLUTION = re.compile(r"^[^/]+/solutions/[^/]+/(\d+)(?:-(\d+))?\.py$")
_MARKER = ".complete"


def _order(name: str) -> tuple[int, int, str]:
    found = _SOLUTION.match(name)
    assert found
    return int(found.group(1)), int(found.group(2) or 1), name


def download(folder: Path) -> None:
    """Fetch walkccc/LeetCode and keep each problem's Python solutions as `<id>/<n>.py` in `folder`.

    `n` counts from 1 in the repository's order (`<id>.py`, `<id>-2.py`...). Does nothing when
    `folder` already holds a complete extraction of the pinned revision; a folder recorded at
    another revision is downloaded again.

    Raises:
        OSError: if the download fails or does not match `ARCHIVE_SHA256`;
            the folder is then not marked complete.
    """
    marker = folder / _MARKER
    if marker.exists() and marker.read_text(encoding="utf-8").strip() == REVISION:
        return
    marker.unlink(missing_ok=True)
    files = archive.fetch(
        _URL.format(rev=REVISION),
        ARCHIVE_SHA256,
        lambda name: bool(_SOLUTION.match(name)),
        "walkccc",
    )
    counts: dict[int, int] = {}
    for name in sorted(files, key=_order):
        number = _order(name)[0]
        counts[number] = counts.get(number, 0) + 1
        target = folder / str(number) / f"{counts[number]}.py"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(files[name])
    folder.mkdir(parents=True, exist_ok=True)
    marker.write_text(REVISION + "\n", encoding="utf-8")


def load_solutions(folder: Path, problem_id: int) -> list[str]:
    """Python solutions of one problem, in order, empty when walkccc has none."""
    files = (folder / str(problem_id)).glob("*.py")
    return [
        path.read_text(encoding="utf-8")
        for path in sorted(files, key=lambda path: int(path.stem))
        if path.read_text(encoding="utf-8").strip()
    ]
