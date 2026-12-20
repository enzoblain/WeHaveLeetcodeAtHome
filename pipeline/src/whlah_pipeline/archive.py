"""Download a pinned GitHub archive and keep the files a source needs, checked against a SHA-256."""

import hashlib
import tarfile
import urllib.request
from collections.abc import Callable


class _Hashing:
    """File-like wrapper that feeds everything read from `source` to `digest`."""

    def __init__(self, source, digest) -> None:
        self._source = source
        self._digest = digest

    def read(self, size: int = -1) -> bytes:
        chunk = self._source.read(size)
        self._digest.update(chunk)
        return chunk


def fetch(url: str, sha256: str, wanted: Callable[[str], bool], name: str) -> dict[str, bytes]:
    """Stream the `.tar.gz` at `url` and return the regular files whose member name is `wanted`.

    Nothing is returned before the whole archive is hashed, so a caller writes nothing from a
    changed or tampered download.

    Raises:
        OSError: if the download fails or its SHA-256 is not `sha256` (`name` says which source).
    """
    digest = hashlib.sha256()
    files: dict[str, bytes] = {}
    with urllib.request.urlopen(urllib.request.Request(url), timeout=120) as response:
        # Hash every byte read, then the rest of the stream the tar reader leaves unread.
        stream = _Hashing(response, digest)
        with tarfile.open(fileobj=stream, mode="r|gz") as archive:
            for member in archive:
                if member.isfile() and wanted(member.name):
                    if data := archive.extractfile(member):
                        files[member.name] = data.read()
        while stream.read(1 << 20):
            pass
    if digest.hexdigest() != sha256:
        raise OSError(f"{name} archive checksum mismatch: got {digest.hexdigest()}")
    return files
