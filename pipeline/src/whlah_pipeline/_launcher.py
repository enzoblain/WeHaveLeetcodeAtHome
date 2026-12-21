"""Sets resource limits, then replaces itself with the command.

Usage: `_launcher.py CPU FSIZE AS NPROC [--landlock DIR] -- argv`.

With `--landlock DIR`, the process may also write only below DIR (and to `/dev/null`) from then
on: the Linux fallback when bubblewrap is missing. Exits with 125 if the kernel has no Landlock.

Run as a script by the sandbox instead of a `preexec_fn`, which is unsafe in a process that has
threads. A zero `AS` or `NPROC` means no such limit (macOS refuses `RLIMIT_AS`).
"""

import ctypes
import os
import resource
import sys

_SYS_CREATE, _SYS_ADD_RULE, _SYS_RESTRICT = 444, 445, 446  # the same on x86-64 and arm64
_RULE_PATH_BENEATH = 1
_ABI1_FS = (1 << 13) - 1  # every filesystem right of Landlock ABI 1
_REFER, _TRUNCATE = 1 << 13, 1 << 14  # ABI 2 and ABI 3 (kernel 6.2)
_CREATE_VERSION = 1
_MIN_ABI = 3  # an older kernel would leave truncating any file you own unchecked
_EXECUTE, _WRITE_FILE, _READ_FILE, _READ_DIR = 1 << 0, 1 << 1, 1 << 2, 1 << 3
_NO_NEW_PRIVS = 38


class _PathBeneath(ctypes.Structure):
    _pack_ = 1
    _fields_ = [("allowed_access", ctypes.c_uint64), ("parent_fd", ctypes.c_int32)]


def _allow(libc, ruleset: int, path: str, access: int) -> None:
    fd = os.open(path, os.O_PATH | os.O_CLOEXEC)
    try:
        rule = _PathBeneath(access, fd)
        if libc.syscall(_SYS_ADD_RULE, ruleset, _RULE_PATH_BENEATH, ctypes.byref(rule), 0):
            raise OSError(ctypes.get_errno(), f"landlock rule for {path}")
    finally:
        os.close(fd)


def restrict_writes(work: str) -> None:
    """Allow reads everywhere but writes only below `work` and to `/dev/null` (Landlock)."""
    libc = ctypes.CDLL(None, use_errno=True)
    abi = libc.syscall(_SYS_CREATE, None, 0, _CREATE_VERSION)
    if abi < _MIN_ABI:
        raise OSError(
            ctypes.get_errno(), f"landlock ABI {abi} is older than {_MIN_ABI} (kernel 6.2)"
        )
    everything = _ABI1_FS | _REFER | _TRUNCATE
    handled = ctypes.c_uint64(everything)
    ruleset = libc.syscall(_SYS_CREATE, ctypes.byref(handled), ctypes.sizeof(handled), 0)
    if ruleset < 0:
        raise OSError(ctypes.get_errno(), "landlock is not available")
    _allow(libc, ruleset, "/", _EXECUTE | _READ_FILE | _READ_DIR)
    _allow(libc, ruleset, work, everything)
    _allow(libc, ruleset, "/dev/null", _READ_FILE | _WRITE_FILE | _TRUNCATE)
    if libc.prctl(_NO_NEW_PRIVS, 1, 0, 0, 0) or libc.syscall(_SYS_RESTRICT, ruleset, 0):
        raise OSError(ctypes.get_errno(), "landlock_restrict_self")
    os.close(ruleset)


def main(args: list[str]) -> None:
    """Apply the four limits of `args`, then exec the command after `--`."""
    cpu, size, memory, processes = (int(value) for value in args[:4])
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu))
    resource.setrlimit(resource.RLIMIT_FSIZE, (size, size))
    if memory:
        resource.setrlimit(resource.RLIMIT_AS, (memory, memory))
    if processes:
        resource.setrlimit(resource.RLIMIT_NPROC, (processes, processes))
    if args[4] == "--landlock":
        try:
            restrict_writes(args[5])
        except OSError as error:
            print(f"landlock: {error}", file=sys.stderr)
            sys.exit(125)
    command = args[args.index("--") + 1 :]
    os.execvp(command[0], command)


if __name__ == "__main__":
    main(sys.argv[1:])
