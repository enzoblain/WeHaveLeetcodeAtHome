"""The build runs downloaded code: it must be stopped, harmless, and not end the build."""

import hashlib
import shutil
import socket
import subprocess
import sys
import tarfile
import threading
import time
from io import BytesIO
from pathlib import Path

import pytest

from whlah_pipeline import archive, dataset, differential, doocs, sandbox, walkccc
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
    target = tmp_path / "escape"
    _stopped(f"open({str(target)!r}, 'w').write('x')\n" + OK)
    assert not target.exists()


def test_the_isolation_is_named():
    assert sandbox.isolation() in {"sandbox-exec", "bubblewrap", "landlock"}
    if sys.platform == "darwin":
        assert sandbox.isolation() == "sandbox-exec"


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="Linux isolations")
@pytest.mark.parametrize("kind", ["bubblewrap", "landlock"])
def test_each_linux_isolation_confines_writes(monkeypatch, tmp_path, kind):
    if kind == "bubblewrap":
        if not (shutil.which("bwrap") and sandbox._check_bwrap(shutil.which("bwrap"))):
            pytest.skip("bubblewrap is not usable here")
    elif not sandbox._check_landlock():
        pytest.skip("this kernel has no Landlock")
    monkeypatch.setattr(sandbox, "isolation", lambda: kind)
    target = tmp_path / "escape"
    code = f"open({str(target)!r}, 'w').write('x')"
    outside = sandbox.run([sys.executable, "-I", "-c", code], "", 20)
    assert outside.returncode != 0
    assert not target.exists()
    victim = tmp_path / "victim"
    victim.write_text("keep")
    sandbox.run([sys.executable, "-I", "-c", f"import os;os.truncate({str(victim)!r}, 0)"], "", 20)
    assert victim.read_text() == "keep"
    inside = sandbox.run(
        [sys.executable, "-I", "-c", "open('ok.txt', 'w').write('x');open('/dev/null', 'w')"],
        "",
        20,
    )
    assert inside.returncode == 0, inside.stderr


def test_the_first_run_reports_the_isolation(capsys):
    sandbox._announce.cache_clear()
    sandbox.run([sys.executable, "-c", "pass"], "", 20)
    assert f"with {sandbox.isolation()}" in capsys.readouterr().err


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


def test_the_launcher_applies_memory_and_process_limits():
    probe = (
        "import resource;"
        "print(resource.getrlimit(resource.RLIMIT_CPU)[0],"
        "resource.getrlimit(resource.RLIMIT_FSIZE)[0],"
        "resource.getrlimit(resource.RLIMIT_AS)[0], resource.getrlimit(resource.RLIMIT_NPROC)[0])"
    )
    # macOS refuses a lowered address-space limit, as the sandbox knows: it passes 0 there.
    memory, processes = ("0", "0") if sys.platform == "darwin" else ("1073741824", "99")
    done = subprocess.run(
        [sys.executable, "-S", sandbox._LAUNCHER, "7", "8192", memory, processes, "--"]
        + [sys.executable, "-c", probe],
        capture_output=True,
        text=True,
    )
    cpu, size, got_memory, got_processes = done.stdout.split()
    assert (cpu, size) == ("7", "8192"), done.stderr
    if sys.platform != "darwin":
        assert (got_memory, got_processes) == (memory, processes)


def test_the_launcher_skips_the_limits_set_to_zero():
    probe = "import resource;print(resource.getrlimit(resource.RLIMIT_CPU)[0])"
    done = subprocess.run(
        [sys.executable, "-S", sandbox._LAUNCHER, "5", "4096", "0", "0", "--"]
        + [sys.executable, "-c", probe],
        capture_output=True,
        text=True,
    )
    assert done.stdout.strip() == "5", done.stderr


def _dataset_responses(monkeypatch, bodies: dict[str, bytes]):
    def fake(url, timeout):
        return _Response(bodies[url.rsplit("-", 1)[1].removesuffix(".jsonl")])

    monkeypatch.setattr(dataset.urllib.request, "urlopen", fake)
    monkeypatch.setattr(
        dataset, "SHA256", {k: hashlib.sha256(v).hexdigest() for k, v in bodies.items()}
    )


def test_a_dataset_file_with_a_wrong_checksum_is_refused(monkeypatch, tmp_path: Path):
    _dataset_responses(monkeypatch, {"train": b"{}\n", "test": b"{}\n"})
    monkeypatch.setattr(dataset, "SHA256", {"train": "0" * 64, "test": "0" * 64})
    with pytest.raises(OSError, match="SHA-256"):
        dataset.download(tmp_path)
    assert not list(tmp_path.iterdir())


def test_a_dataset_cache_with_an_old_revision_is_replaced(monkeypatch, tmp_path: Path):
    _dataset_responses(monkeypatch, {"train": b"new\n", "test": b"new\n"})
    for split in dataset.SPLITS:
        dataset.split_path(tmp_path, split).write_bytes(b"old\n")
    (tmp_path / ".revision").write_text("0ld\n", encoding="utf-8")
    dataset.download(tmp_path)
    assert dataset.split_path(tmp_path, "train").read_bytes() == b"new\n"
    assert (tmp_path / ".revision").read_text().strip() == dataset.REVISION
    dataset.split_path(tmp_path, "train").write_bytes(b"kept\n")
    dataset.download(tmp_path)  # same revision: nothing is fetched again
    assert dataset.split_path(tmp_path, "train").read_bytes() == b"kept\n"


def test_an_archive_cache_with_an_old_revision_is_replaced(monkeypatch, tmp_path: Path):
    data = _archive({"leetcode-x/solution/0000-0099/0001.Two-Sum/README_EN.md": b"# new"})
    monkeypatch.setattr(archive.urllib.request, "urlopen", lambda *a, **k: _Response(data))
    monkeypatch.setattr(doocs, "ARCHIVE_SHA256", hashlib.sha256(data).hexdigest())
    (tmp_path / "1.md").write_bytes(b"# old")
    (tmp_path / ".complete").write_text("0ld\n", encoding="utf-8")
    doocs.download(tmp_path)
    assert (tmp_path / "1.md").read_bytes() == b"# new"


def test_the_launcher_command_carries_the_memory_and_process_limits(monkeypatch):
    monkeypatch.setattr(sandbox.sys, "platform", "linux")
    command = sandbox._launcher(["prog", "arg"])
    assert command[3:] == [
        str(sandbox.CPU_LIMIT_SECONDS),
        str(sandbox.FILE_SIZE_LIMIT_MB << 20),
        str(sandbox.MEMORY_LIMIT_MB << 20),
        str(sandbox.MAX_PROCESSES),
        "--",
        "prog",
        "arg",
    ]
