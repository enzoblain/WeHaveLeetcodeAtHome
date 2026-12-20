"""The build runs downloaded code: it must be stopped, harmless, and not end the build."""

import hashlib
import socket
import sys
import tarfile
import threading
import time
from io import BytesIO
from pathlib import Path

import pytest

from whlah_pipeline import archive, differential, doocs, sandbox, walkccc
from whlah_pipeline.differential import run_solution
from whlah_pipeline.signature import Signature

SIGNATURE = Signature("f", [("n", "int")], "int")
TESTS = [{"input": {"n": 1}, "output": 1}]
OK = "class Solution:\n    def f(self, n):\n        return n\n"

pytestmark = pytest.mark.skipif(
    sys.platform not in ("darwin", "linux"), reason="the sandbox needs macOS or Linux"
)


def _stopped(code: str) -> dict:
    result = run_solution(code, SIGNATURE, TESTS)
    assert "loadError" in result, result
    return result


def test_a_good_solution_runs_and_may_write_in_its_folder():
    code = OK + "\nopen('scratch.txt', 'w').write('x')\n"
    result = run_solution(code, SIGNATURE, TESTS)
    assert result["results"][0]["output"] == 1


def test_a_memory_hog_is_killed(monkeypatch):
    monkeypatch.setattr(sandbox, "MEMORY_LIMIT_MB", 300)
    code = "chunks = []\nfor _ in range(100):\n    chunks.append(b'x' * 10**8)\n" + OK
    started = time.monotonic()
    result = _stopped(code)
    assert time.monotonic() - started < 30
    if sys.platform == "darwin":
        assert result["loadError"] == "memory limit"


def test_a_fork_loop_is_refused():
    code = "import os\nwhile True:\n    os.fork()\n" + OK
    assert "Error" in _stopped(code)["loadError"]


def test_a_large_file_is_refused(tmp_path):
    target = tmp_path / "big"
    code = f"with open({str(target)!r}, 'wb') as f:\n    f.write(b'x' * 10**8)\n" + OK
    _stopped(code)
    assert not target.exists() or target.stat().st_size <= sandbox.FILE_SIZE_LIMIT_MB << 20


def test_a_file_outside_the_working_folder_cannot_be_written(tmp_path):
    if sys.platform != "darwin":
        pytest.skip("the write profile is macOS only")
    target = tmp_path / "escape"
    _stopped(f"open({str(target)!r}, 'w').write('x')\n" + OK)
    assert not target.exists()


def test_a_socket_cannot_connect():
    server = socket.socket()
    server.bind(("127.0.0.1", 0))
    server.listen()
    server.settimeout(1)
    port = server.getsockname()[1]
    accepted = []

    def accept():
        try:
            accepted.append(server.accept())
        except OSError:
            pass

    thread = threading.Thread(target=accept)
    thread.start()
    code = f"import socket\nsocket.create_connection(('127.0.0.1', {port}), timeout=2)\n" + OK
    _stopped(code)
    thread.join()
    server.close()
    assert not accepted


def test_a_solution_running_past_its_time_is_stopped(monkeypatch):
    monkeypatch.setattr(differential, "RUN_LIMIT_SECONDS", 1.0)
    assert _stopped("while True:\n    pass\n" + OK)["loadError"] == "timed out"


def test_the_environment_is_not_passed_on(monkeypatch):
    monkeypatch.setenv("WHLAH_SECRET_CANARY", "leaked")
    out = sandbox.run(
        [sys.executable, "-I", "-c", "import os;print(os.environ.get('WHLAH_SECRET_CANARY'))"],
        "",
        20,
    )
    assert out.stdout.strip() == "None"


def test_without_isolation_nothing_runs(monkeypatch):
    monkeypatch.setattr(sandbox.shutil, "which", lambda _: None)
    with pytest.raises(sandbox.SandboxUnavailable):
        sandbox.run([sys.executable, "-c", "pass"], "", 5)


def _archive(files: dict[str, bytes]) -> bytes:
    buffer = BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, BytesIO(data))
    return buffer.getvalue()


class _Response(BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False


def test_the_download_must_match_its_checksum(monkeypatch, tmp_path: Path):
    data = _archive({"leetcode-x/solution/0000-0099/0001.Two-Sum/README_EN.md": b"# two sum"})
    monkeypatch.setattr(archive.urllib.request, "urlopen", lambda *a, **k: _Response(data))
    with pytest.raises(OSError, match="checksum"):
        doocs.download(tmp_path / "bad")
    assert not (tmp_path / "bad" / ".complete").exists()
    assert not list((tmp_path / "bad").glob("*.md"))
    monkeypatch.setattr(doocs, "ARCHIVE_SHA256", hashlib.sha256(data).hexdigest())
    doocs.download(tmp_path / "good")
    assert (tmp_path / "good" / "1.md").read_bytes() == b"# two sum"


def test_walkccc_keeps_every_python_solution_and_checks_its_checksum(monkeypatch, tmp_path: Path):
    data = _archive(
        {
            "LeetCode-x/solutions/1. Two Sum/1.py": b"first",
            "LeetCode-x/solutions/1. Two Sum/1-2.py": b"second",
            "LeetCode-x/solutions/1. Two Sum/1.cpp": b"not python",
            "LeetCode-x/solutions/10. Regular Expression Matching/10.py": b"ten",
            "LeetCode-x/README.py": b"not a solution",
        }
    )
    monkeypatch.setattr(archive.urllib.request, "urlopen", lambda *a, **k: _Response(data))
    with pytest.raises(OSError, match="walkccc archive checksum"):
        walkccc.download(tmp_path / "bad")
    assert not (tmp_path / "bad").exists()
    monkeypatch.setattr(walkccc, "ARCHIVE_SHA256", hashlib.sha256(data).hexdigest())
    walkccc.download(tmp_path / "good")
    assert walkccc.load_solutions(tmp_path / "good", 1) == ["first", "second"]
    assert walkccc.load_solutions(tmp_path / "good", 10) == ["ten"]
    assert walkccc.load_solutions(tmp_path / "good", 2) == []
