"""Sets resource limits, then replaces itself with the command.

Usage: `_launcher.py CPU FSIZE AS NPROC -- argv`.

Run as a script by the sandbox instead of a `preexec_fn`, which is unsafe in a process that has
threads. A zero `AS` or `NPROC` means no such limit (macOS refuses `RLIMIT_AS`).
"""

import os
import resource
import sys


def main(args: list[str]) -> None:
    """Apply the four limits of `args`, then exec the command after `--`."""
    cpu, size, memory, processes = (int(value) for value in args[:4])
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu))
    resource.setrlimit(resource.RLIMIT_FSIZE, (size, size))
    if memory:
        resource.setrlimit(resource.RLIMIT_AS, (memory, memory))
    if processes:
        resource.setrlimit(resource.RLIMIT_NPROC, (processes, processes))
    command = args[args.index("--") + 1 :]
    os.execvp(command[0], command)


if __name__ == "__main__":
    main(sys.argv[1:])
