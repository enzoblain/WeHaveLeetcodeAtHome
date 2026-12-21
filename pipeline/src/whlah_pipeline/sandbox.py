"""Runs untrusted code (downloaded solutions) with no network and bounded resources.

The build executes code it did not write, so each run gets, as far as the platform allows:
- no network: a `sandbox-exec` deny-network profile on macOS, `unshare --net` on Linux;
- no new process on macOS (the profile denies fork), `RLIMIT_NPROC` on Linux;
- writes only inside a temporary working folder, deleted afterwards (macOS profile; on Linux the
  folder is the working directory and `RLIMIT_FSIZE` caps what one file can hold);
- CPU time (`RLIMIT_CPU`), file size (`RLIMIT_FSIZE`) and wall-clock limits, set by a small
  launcher that execs the code (`preexec_fn` is unsafe while threads run);
- memory: `RLIMIT_AS` on Linux; macOS refuses it, so the parent polls the resident size and
  kills the process past the limit.
If no isolation is available the run is refused, never done unprotected.
"""

import functools
import os
import shutil
import subprocess
import sys
import tempfile
import threading
from dataclasses import dataclass

MEMORY_LIMIT_MB = 4096
CPU_LIMIT_SECONDS = 150
FILE_SIZE_LIMIT_MB = 16
MAX_PROCESSES = 256
_POLL_SECONDS = 0.05
_LAUNCHER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "_launcher.py")

_PROFILE = """(version 1)
(allow default)
(deny network*)
(deny process-fork)
(deny file-write* (require-not (require-any (subpath "{work}") (literal "/dev/null"))))
"""


class SandboxUnavailable(RuntimeError):
    """No way to isolate the code on this machine; nothing was run."""


@dataclass
class Outcome:
    """What a sandboxed run produced; `stopped` says why the sandbox killed it, if it did."""

    stdout: str
    stderr: str
    returncode: int
    stopped: str | None = None


@functools.cache
def _check_unshare(unshare: str) -> None:
    """Fail with the reason where namespaces are forbidden (containers, hardened kernels)."""
    probe = subprocess.run(
        [unshare, "--net", "--map-root-user", "true"], capture_output=True, text=True
    )
    if probe.returncode != 0:
        raise SandboxUnavailable(
            f"unshare cannot create a network namespace: {probe.stderr.strip()}"
        )


def _launcher(argv: list[str]) -> list[str]:
    """Wrap `argv` in the launcher, which sets the limits and then execs it."""
    limits = [CPU_LIMIT_SECONDS, FILE_SIZE_LIMIT_MB << 20]
    # Linux only: macOS refuses RLIMIT_AS (the parent polls instead) and the profile denies fork.
    limits += [MEMORY_LIMIT_MB << 20, MAX_PROCESSES] if sys.platform != "darwin" else [0, 0]
    return [sys.executable, "-S", _LAUNCHER, *map(str, limits), "--", *argv]


def _command(argv: list[str], work: str) -> list[str]:
    argv = _launcher(argv)
    if sys.platform == "darwin":
        if not shutil.which("sandbox-exec"):
            raise SandboxUnavailable("sandbox-exec is missing")
        return ["sandbox-exec", "-p", _PROFILE.format(work=work), *argv]
    if sys.platform.startswith("linux") and (unshare := shutil.which("unshare")):
        _check_unshare(unshare)
        return [unshare, "--net", "--map-root-user", *argv]
    raise SandboxUnavailable("needs sandbox-exec (macOS) or unshare (Linux)")


def _resident_kb(pid: int) -> int:
    done = subprocess.run(["ps", "-o", "rss=", "-p", str(pid)], capture_output=True, text=True)
    return int(done.stdout.strip() or 0)


def run(argv: list[str], stdin: str, timeout: float) -> Outcome:
    """Run `argv` in the sandbox, feed it `stdin`, and stop it past `timeout` seconds.

    Raises:
        SandboxUnavailable: if the platform has no isolation to offer.
    """
    work = os.path.realpath(tempfile.mkdtemp(prefix="whlah-sandbox-"))
    try:
        process = subprocess.Popen(
            _command(argv, work),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            cwd=work,
            env={"PATH": os.environ.get("PATH", ""), "HOME": work, "TMPDIR": work},
            start_new_session=True,
        )
        stopped: list[str] = []
        done = threading.Event()

        def kill(reason: str) -> None:
            stopped.append(reason)
            try:
                os.killpg(process.pid, 9)
            except ProcessLookupError:
                pass

        def watch() -> None:
            while not done.wait(_POLL_SECONDS):
                if _resident_kb(process.pid) > MEMORY_LIMIT_MB * 1024:
                    return kill("memory limit")

        watchdog = threading.Thread(target=watch, daemon=True)
        watchdog.start()
        timer = threading.Timer(timeout, kill, ["timed out"])
        timer.start()
        try:
            out, err = process.communicate(stdin)
        finally:
            timer.cancel()
            done.set()
            watchdog.join()
        try:
            os.killpg(process.pid, 9)  # whatever the solution left running dies with it
        except ProcessLookupError:
            pass
        return Outcome(out, err, process.returncode, stopped[0] if stopped else None)
    finally:
        shutil.rmtree(work, ignore_errors=True)
