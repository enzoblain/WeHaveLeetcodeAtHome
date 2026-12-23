"""Harness of the Python adapter: loads the answer, runs it on the tests, prints the results.

The CLI writes this file as `whlah_main.py` next to the answer, followed by the
problem's `WHLAH_SPEC` (see `adapters/python/README.md`). Everything it declares starts
with `whlah_` or `_whlah` so it never clashes with the answer.

    python3 -I -B whlah_main.py --compile OUT   checks the answer, copies both files to OUT
    python3 -I -B whlah_main.py TESTS           runs the answer on the tests file TESTS
"""

import builtins
import collections.abc
import ctypes
import importlib
import importlib.util
import itertools
import json
import math
import os
import re
import resource
import shutil
import sys
import threading
import time
import traceback

# Longest linked list read back from an answer: a cycle must not hang the harness.
_WHLAH_MAX_NODES = 10_000_000


# Names LeetCode makes usable without an import, as `from <module> import *` does for the
# first group, plus `ListNode` and `TreeNode`. Modules are bound under
# their own name too. Whatever the answer defines or imports itself replaces them, since
# they are in place before it runs. `typing` comes first so that `collections.Counter`
# and `collections.deque` win over the `typing` aliases of the same name. A built-in name
# (`pow`, which `math` also has) stays the built-in, as LeetCode's last `from builtins
# import *` keeps it.
_WHLAH_STAR_MODULES = (
    "typing",
    "math",
    "random",
    "operator",
    "string",
    "collections",
    "itertools",
    "functools",
    "heapq",
    "bisect",
    "sortedcontainers",
)
_WHLAH_PLAIN_MODULES = (
    "array",
    "bisect",
    "collections",
    "copy",
    "functools",
    "heapq",
    "itertools",
    "math",
    "operator",
    "random",
    "re",
    "string",
)

# Folder next to the harness holding the pinned copy of `sortedcontainers`.
WHLAH_SITE = "whlah_site"

# What the answer was given before it ran, by name: a name still bound to its object
# afterwards was not defined by the answer.
_WHLAH_PRELUDE = {}

# First Python that has each name, for the message when `python3` is older.
_WHLAH_SINCE = {
    "pairwise": (3, 10),
    "aiter": (3, 10),
    "anext": (3, 10),
    "ExceptionGroup": (3, 11),
    "BaseExceptionGroup": (3, 11),
    "cbrt": (3, 11),
    "exp2": (3, 11),
    "batched": (3, 12),
    "sumprod": (3, 12),
}

# Syntax first available in a later Python: (version, what it is, pattern in the source).
_WHLAH_SYNTAX = (
    ((3, 10), "a `match` statement", re.compile(r"^[ \t]*match[ \t]+[^\n]*:[ \t]*(#[^\n]*)?\n\s*case\b", re.M)),
    ((3, 11), "`except*`", re.compile(r"^[ \t]*except[ \t]*\*", re.M)),
    ((3, 12), "a `type` statement", re.compile(r"^[ \t]*type[ \t]+\w+[ \t]*(\[[^\n]*\])?[ \t]*=", re.M)),
)


class WhlahBadTests(Exception):
    """A tests file or an operation the harness cannot use: exit status 111."""


class _WhlahListNode:
    def __init__(self, val=0, next=None):
        self.val = val
        self.next = next


class _WhlahTreeNode:
    def __init__(self, val=0, left=None, right=None):
        self.val = val
        self.left = left
        self.right = right


def whlah_answer_path():
    """The answer file: the only other `.py` file in this file's folder."""
    here = os.path.dirname(os.path.abspath(__file__))
    mine = os.path.basename(__file__)
    found = sorted(f for f in os.listdir(here) if f.endswith(".py") and f != mine)
    if len(found) != 1:
        raise WhlahBadTests(f"expected one answer file next to the harness, found {found}")
    return os.path.join(here, found[0])


def whlah_prepare_module(module):
    """Binds in `module` the names LeetCode imports for every answer, and `sortedcontainers`.

    A module this Python does not have (an old `python3`) is skipped, so the name is
    simply missing and `whlah_version_hint` explains it.
    """
    site = os.path.join(os.path.dirname(os.path.abspath(__file__)), WHLAH_SITE)
    if os.path.isdir(site) and site not in sys.path:
        # Last, so that nothing in it can hide a standard module.
        sys.path.append(site)
    names = {}

    def load(name):
        try:
            return importlib.import_module(name)
        except ImportError:
            return None

    for name in _WHLAH_STAR_MODULES:
        found = load(name)
        if found is not None:
            exported = getattr(found, "__all__", None) or [n for n in vars(found) if not n.startswith("_")]
            names.update(
                (n, getattr(found, n)) for n in exported if hasattr(found, n) and not hasattr(builtins, n)
            )
    for name in _WHLAH_PLAIN_MODULES:
        found = load(name)
        if found is not None:
            names[name] = found
    # LeetCode defines the node classes before the answer, whose annotations name them.
    names["ListNode"] = _WhlahListNode
    names["TreeNode"] = _WhlahTreeNode
    _WHLAH_PRELUDE.update(names)
    vars(module).update(names)


def whlah_defined(module, name):
    """What the answer defines under `name`, or `None` when it is only the prelude's."""
    found = getattr(module, name, None)
    return None if found is not None and _WHLAH_PRELUDE.get(name) is found else found


def whlah_load_answer(path):
    """Imports the answer file as the module `solution`."""
    spec = importlib.util.spec_from_file_location("solution", path)
    module = importlib.util.module_from_spec(spec)
    whlah_prepare_module(module)
    sys.modules["solution"] = module
    spec.loader.exec_module(module)
    return module


def whlah_version_hint(error, path):
    """A line saying the answer needs a newer Python than this one, or an empty string.

    Told apart from a mistake of the answer by what only a later Python has: a syntax
    (`match`...) when the error is a syntax error, a name (`pairwise`...) when it is a
    missing name or attribute.
    """
    here = sys.version_info[:2]
    needs = []
    if isinstance(error, SyntaxError):
        try:
            with open(path, encoding="utf-8") as f:
                source = f.read()
        except (OSError, ValueError):
            source = ""
        needs = [(v, what) for v, what, pattern in _WHLAH_SYNTAX if v > here and pattern.search(source)]
    elif isinstance(error, (NameError, AttributeError)):
        found = re.search(r"(?:name|attribute) '(\w+)'", str(error))
        since = _WHLAH_SINCE.get(found.group(1)) if found else None
        if since and since > here:
            needs = [(since, f"`{found.group(1)}`")]
    if not needs:
        return ""
    version, what = max(needs)
    return (
        f"whlah: this answer needs Python {version[0]}.{version[1]} or newer ({what}), "
        f"but python3 here is {'.'.join(map(str, sys.version_info[:3]))}: use Docker or a newer python3\n"
    )


def whlah_error_text(error, path):
    """The error and the frames of the answer file only, with its bare name."""
    name = os.path.basename(path)
    lines = []
    frames = [f for f in traceback.extract_tb(error.__traceback__) if f.filename == path]
    if frames:
        lines.append("Traceback (most recent call last):\n")
        for frame in frames[-10:]:
            lines.append(f'  File "{name}", line {frame.lineno}, in {frame.name}\n')
            if frame.line:
                lines.append(f"    {frame.line}\n")
    lines.extend(traceback.format_exception_only(type(error), error))
    return "".join(lines).replace(path, name) + whlah_version_hint(error, path)


# JSON to Python, following the neutral type.


def whlah_from_json(value, ty, module):
    if value is None:
        return None
    if ty.startswith("list<") and ty.endswith(">"):
        inner = ty[5:-1]
        if not isinstance(value, list):
            raise WhlahBadTests(f"expected a list for {ty}, got {value!r}")
        return [whlah_from_json(v, inner, module) for v in value]
    if ty == "ListNode":
        node_type = getattr(module, "ListNode", _WhlahListNode)
        head = None
        for v in reversed(value):
            node = node_type(v)
            node.next = head
            head = node
        return head
    if ty == "TreeNode":
        return whlah_tree(value, getattr(module, "TreeNode", _WhlahTreeNode))
    if ty == "float":
        return float(value)
    return value


def whlah_tree(values, node_type):
    """A tree from its level-order array, `null` marking missing children."""
    if not values or values[0] is None:
        return None
    root = node_type(values[0])
    parents = [root]
    head = 0
    i = 1
    while i < len(values) and head < len(parents):
        parent = parents[head]
        head += 1
        for side in ("left", "right"):
            if i < len(values) and values[i] is not None:
                child = node_type(values[i])
                setattr(parent, side, child)
                parents.append(child)
            i += 1
    return root


# Python to JSON text: a small writer, exact for integers of any size.


def whlah_items(value):
    """The items of a list result as a list, or `None` when it is not an ordered iterable.

    Lists and tuples, but also what the pipeline reads as lists: dict views, generators,
    `range`, `deque`, `SortedList`... Not text, mappings or sets, which have no order.
    """
    if isinstance(value, (list, tuple)):
        return value
    if isinstance(value, (str, bytes, bytearray, set, frozenset, collections.abc.Mapping)):
        return None
    if not isinstance(value, collections.abc.Iterable):
        return None
    items = list(itertools.islice(value, _WHLAH_MAX_NODES + 1))
    if len(items) > _WHLAH_MAX_NODES:
        raise ValueError("the returned iterable does not end")
    return items


def whlah_materialize(value, ty):
    """The result with its lazy lists (generators, `map`, views...) expanded into lists.

    Called inside the timed section: the work a generator does while it is read is the
    answer's own, so it must count in the time and the memory of the call.
    """
    if ty.startswith("list<") and ty.endswith(">"):
        items = whlah_items(value)
        if items is None:
            return value
        inner = ty[5:-1]
        if isinstance(value, (list, tuple)) and not inner.startswith("list<"):
            return value
        return [whlah_materialize(v, inner) for v in items]
    return value


def whlah_to_json(value, ty):
    if value is None:
        # An empty linked list or tree is an empty array, as in the tests.
        return "[]" if ty in ("ListNode", "TreeNode") else "null"
    if ty.startswith("list<") and ty.endswith(">"):
        items = whlah_items(value)
        if items is not None:
            inner = ty[5:-1]
            return "[" + ",".join(whlah_to_json(v, inner) for v in items) + "]"
    if ty == "ListNode" and hasattr(value, "next"):
        out = []
        node = value
        while node is not None:
            if len(out) >= _WHLAH_MAX_NODES:
                raise ValueError("the returned linked list does not end (a cycle?)")
            out.append(whlah_to_json(node.val, "int"))
            node = node.next
        return "[" + ",".join(out) + "]"
    if ty == "TreeNode" and hasattr(value, "left"):
        out = []
        level = [value]
        while level:
            following = []
            for node in level:
                if node is None:
                    out.append("null")
                else:
                    out.append(whlah_to_json(node.val, "int"))
                    following.append(node.left)
                    following.append(node.right)
            level = following if any(n is not None for n in following) else []
        while out and out[-1] == "null":
            out.pop()
        return "[" + ",".join(out) + "]"
    return whlah_plain_json(value)


def whlah_plain_json(value):
    if value is None:
        return "null"
    if value is True:
        return "true"
    if value is False:
        return "false"
    if isinstance(value, int):
        return str(int(value))
    if isinstance(value, float):
        if math.isfinite(value):
            return repr(value)
        # Not valid JSON: named in a string, which no float expected output equals.
        return '"NaN"' if math.isnan(value) else ('"Infinity"' if value > 0 else '"-Infinity"')
    if isinstance(value, str):
        # A lone surrogate has no UTF-8 form: it becomes U+FFFD, which is never expected.
        return json.dumps(value.encode("utf-8", "surrogatepass").decode("utf-8", "replace"))
    items = whlah_items(value)
    if items is not None:
        return "[" + ",".join(whlah_plain_json(v) for v in items) + "]"
    raise ValueError(f"cannot turn a {type(value).__name__} into JSON: {value!r}")


# One test.


def whlah_case_function(spec, module, case, loaded):
    """Arguments of a function test, and the call that gives its output text.

    `loaded` is called once the inputs are ready, before any code of the answer runs.
    """
    solution_type = getattr(module, "Solution")
    params = spec["params"]
    raw = case.get("input")
    if not isinstance(raw, dict):
        raise WhlahBadTests("a test has no `input` object")
    try:
        args = [whlah_from_json(raw[p["name"]], p["type"], module) for p in params]
    except KeyError as e:
        raise WhlahBadTests(f"a test has no input {e}") from None
    loaded()
    method = getattr(solution_type(), spec["method"])
    mutates = spec["mutates"]

    def call():
        result = method(*args)
        if mutates >= 0:
            return args[mutates], params[mutates]["type"]
        return whlah_materialize(result, spec["returns"]), spec["returns"]

    return call


# Type of a design result already written as JSON when its operation returned.
_WHLAH_READ = "_whlah_read"


def whlah_case_design(spec, module, case, loaded):
    raw = case.get("input")
    if not isinstance(raw, dict):
        raise WhlahBadTests("a test has no `input` object")
    operations = raw.get("operations")
    arguments = raw.get("arguments")
    if not isinstance(operations, list) or not isinstance(arguments, list):
        raise WhlahBadTests("a design test needs `operations` and `arguments`")
    if len(operations) != len(arguments) or not operations:
        raise WhlahBadTests("`operations` and `arguments` differ in length")
    if operations[0] != spec["class"]:
        raise WhlahBadTests(f"the first operation is {operations[0]!r}, not {spec['class']!r}")
    calls = []
    for op, args in zip(operations, arguments):
        if op == spec["class"]:
            types, returns, name = spec["constructor"], "void", None
        elif op in spec["methods"]:
            method = spec["methods"][op]
            types, returns, name = method["params"], method["returns"], method["name"]
        else:
            raise WhlahBadTests(f"unknown operation {op!r}")
        if len(args) != len(types):
            raise WhlahBadTests(f"{op} takes {len(types)} arguments, got {len(args)}")
        calls.append((name, [whlah_from_json(a, t, module) for a, t in zip(args, types)], returns))
    design_type = getattr(module, spec["class"])
    loaded()

    def call():
        results = []
        obj = None
        for name, args, returns in calls:
            if name is None:
                obj = design_type(*args)
                results.append((None, "void"))
            else:
                result = getattr(obj, name)(*args)
                if returns == "void":
                    results.append((None, returns))
                elif "list<" in returns or "Node" in returns:
                    # Later operations may change the list or the nodes: they are read as
                    # they are now.
                    results.append((whlah_to_json(whlah_materialize(result, returns), returns), _WHLAH_READ))
                else:
                    results.append((whlah_materialize(result, returns), returns))
        return results, None

    return call


def whlah_output_text(output, ty):
    if ty is None:
        return "[" + ",".join(v if t == _WHLAH_READ else whlah_to_json(v, t) for v, t in output) + "]"
    if ty == "void":
        return "null"
    return whlah_to_json(output, ty)


# Checks done before the run: what a compiler would refuse.


def whlah_check(spec, module):
    """The names and arities the harness calls exist, or the reason they do not."""
    import inspect

    def arity(owner, name, count, label):
        found = getattr(owner, name, None)
        if not callable(found):
            return f"{label} is missing"
        try:
            params = list(inspect.signature(found).parameters.values())
        except (TypeError, ValueError):
            return None
        if any(p.kind in (p.VAR_POSITIONAL,) for p in params):
            return None
        needed = [p for p in params if p.default is p.empty and p.kind == p.POSITIONAL_OR_KEYWORD]
        if len(needed) > count + 1 or len(params) < count + 1:
            return f"{label} must take self and {count} parameters"
        return None

    if spec["kind"] == "function":
        owner = whlah_defined(module, "Solution")
        if not isinstance(owner, type):
            return "the answer has no class Solution"
        return arity(owner, spec["method"], len(spec["params"]), f"Solution.{spec['method']}")
    owner = whlah_defined(module, spec["class"])
    if not isinstance(owner, type):
        return f"the answer has no class {spec['class']}"
    problem = arity(owner, "__init__", len(spec["constructor"]), f"{spec['class']}.__init__")
    if problem:
        return problem
    for method in spec["methods"].values():
        label = f"{spec['class']}.{method['name']}"
        problem = arity(owner, method["name"], len(method["params"]), label)
        if problem:
            return problem
    return None


def whlah_compile(spec, out):
    """Imports the answer (a syntax or name error is a compile error) and copies the files."""
    path = whlah_answer_path()
    try:
        module = whlah_load_answer(path)
    except BaseException as e:  # noqa: BLE001 - every failure of the answer is its own
        sys.stderr.write(whlah_error_text(e, path))
        return 1
    problem = whlah_check(spec, module)
    if problem:
        sys.stderr.write(f"{os.path.basename(path)}: {problem}\n")
        return 1
    for f in (path, os.path.abspath(__file__)):
        shutil.copy(f, os.path.join(out, os.path.basename(f)))
    site = os.path.join(os.path.dirname(os.path.abspath(__file__)), WHLAH_SITE)
    if os.path.isdir(site):
        shutil.copytree(site, os.path.join(out, WHLAH_SITE), dirs_exist_ok=True)
    return 0


def whlah_resident_kb():
    """Resident memory of this process and its peak so far, in kilobytes.

    Read from the kernel around a call, so measuring costs the answer nothing: tracing its
    allocations (`tracemalloc`) slowed allocation-heavy answers up to 14 times, while the
    limits are calibrated on untraced runs.
    """
    if sys.platform == "darwin":
        # `struct proc_taskinfo`: 96 bytes, the resident size second.
        info = (ctypes.c_uint64 * 12)()
        ctypes.CDLL(None).proc_pidinfo(os.getpid(), 4, ctypes.c_uint64(0), info, ctypes.sizeof(info))
        return info[1] // 1024, resource.getrusage(resource.RUSAGE_SELF).ru_maxrss // 1024
    sizes = {}
    with open("/proc/self/status", encoding="ascii", errors="replace") as f:
        for line in f:
            if line.startswith(("VmRSS:", "VmHWM:")):
                key, value = line.split()[:2]
                sizes[key] = int(value)
    return sizes["VmRSS:"], sizes["VmHWM:"]


def whlah_memory_before():
    """What `whlah_memory_kb` compares with, read once the inputs of a test are ready.

    On Linux the kernel's peak is reset first, so it is the peak of this test alone.
    """
    try:
        with open("/proc/self/clear_refs", "w", encoding="ascii") as f:
            f.write("5")
    except OSError:
        pass
    return whlah_resident_kb()


def whlah_memory_kb(before):
    """Memory the call took: how far the resident size went above what it was `before`.

    A peak that did not move (macOS cannot reset it) is an older one, higher than anything
    this call reached: the size after the call stands in for it.
    """
    resident, peak = whlah_resident_kb()
    high = peak if peak > before[1] else resident
    return max(high - before[0], 1)


def whlah_tests(tests_path):
    """The tests of the file, read one at a time so that only the running one is in memory.

    The CLI writes `{"tests":[`, each test on a line of its own (all but the last end with
    a comma), then `]}`.
    """
    try:
        with open(tests_path, "rb") as f:
            if f.readline() != b'{"tests":[\n':
                raise WhlahBadTests("the tests file does not start with `tests`")
            while (line := f.readline()).rstrip(b"\n") != b"]}":
                yield json.loads(line.rstrip(b",\n"))
    except (OSError, ValueError) as e:
        raise WhlahBadTests(f"cannot read {tests_path}: {e}") from None


def whlah_run(spec, tests_path, results):
    """Runs every test, printing one result line per test on `results`."""

    def loaded():
        # The CLI's clock starts here: reading the inputs is never part of the answer's time.
        nonlocal before
        results.write("whlah-loaded\n")
        results.flush()
        before = whlah_memory_before()

    path = whlah_answer_path()
    try:
        module = whlah_load_answer(path)
    except BaseException as e:  # noqa: BLE001
        sys.stderr.write(whlah_error_text(e, path))
        return 1
    prepare = whlah_case_function if spec["kind"] == "function" else whlah_case_design
    before = (0, 0)
    for i, case in enumerate(whlah_tests(tests_path)):
        if not isinstance(case, dict):
            raise WhlahBadTests(f"test {i} is not an object")
        try:
            call = prepare(spec, module, case, loaded)
            started = time.perf_counter_ns()
            output, ty = call()
            ns = time.perf_counter_ns() - started
            kb = whlah_memory_kb(before)
            text = whlah_output_text(output, ty)
        except WhlahBadTests:
            raise
        except SystemExit as e:
            # `exit(3)` ends the program with its own status, as in the other languages; the
            # CLI names it in the Runtime Error.
            return e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
        except BaseException as e:  # noqa: BLE001 - a crash of the answer is a Runtime Error
            sys.stderr.write(whlah_error_text(e, path))
            return 1
        results.write(f'{{"test":{i},"output":{text},"ns":{ns},"kb":{kb}}}\n')
        results.flush()
        # Freed before the next test is read, so two tests are never in memory.
        del case, call, output, text
    return 0


def whlah_main(spec):
    """Entry point: `--compile OUT` or the path of the tests file."""
    if hasattr(sys, "set_int_max_str_digits"):
        sys.set_int_max_str_digits(0)
    # The results keep the real standard output; whatever the answer prints goes to stderr.
    results = os.fdopen(os.dup(1), "w", encoding="utf-8")
    os.dup2(2, 1)
    sys.stdout = sys.stderr
    args = sys.argv[1:]
    status = [2]

    def body():
        try:
            if len(args) == 2 and args[0] == "--compile":
                status[0] = whlah_compile(spec, args[1])
            elif len(args) == 1:
                status[0] = whlah_run(spec, args[0], results)
            else:
                raise WhlahBadTests("usage: whlah_main.py (--compile OUT | TESTS)")
        except WhlahBadTests as e:
            sys.stderr.write(f"whlah: {e}\nwhlah-harness-failure\n")
            status[0] = 111

    # Recursive answers on deep lists and trees need more than the default stack.
    sys.setrecursionlimit(1_000_000)
    threading.stack_size(512 * 1024 * 1024)
    worker = threading.Thread(target=body)
    worker.start()
    worker.join()
    results.flush()
    sys.stderr.flush()
    os._exit(status[0])
