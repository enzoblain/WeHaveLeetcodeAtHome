# Python adapter

How a neutral signature becomes Python. The translation is done by the CLI (`cli/src/python.rs`); this page is the contract the harness, the starter file and the user's answer share. Choose it with `--py` (or `--python`) on `open`, `test` and `close`.

## Files

`whlah open <n> --py` writes one file in the current folder, named after the problem folder: `0001-two-sum.py`. It looks like the LeetCode starter: `from typing import List, Optional`, the node classes it uses, and a class whose methods only `pass`. `whlah test <n>` copies it into the build folder next to the generated harness, `whlah_main.py`.

## Names and types

LeetCode's names are kept as they are (`twoSum`, `LRUCache`, `isValidBST`); a parameter named after a Python keyword, or `self`, gets a trailing `_`. The harness calls methods positionally, so parameter names may be changed.

| Neutral | Python hint |
|---|---|
| `int` | `int` (any size: 2^53 and above stay exact) |
| `float` | `float` |
| `bool` | `bool` |
| `string` | `str` |
| `list<T>` | `List[T]` |
| `ListNode` | `Optional[ListNode]` (`None` for an empty list) |
| `TreeNode` | `Optional[TreeNode]` (`None` for an empty tree) |
| `void` | `None` |

When the signature uses them, the starter defines `ListNode(val=0, next=None)` and `TreeNode(val=0, left=None, right=None)` as LeetCode does; the harness builds the inputs with the answer's own classes, so they must keep these constructors and fields.

## Problems

- **Function**: `class Solution` with one method; the harness makes a `Solution()` per test and calls it.
- **In place** (`mutates` in `problem.json`): the method returns `None` and its docstring names the parameter to modify; the harness reads that argument after the call.
- **Design**: a plain class with `__init__` and one method per operation; the harness makes it for the first operation of a test and calls the methods in order (`null` in the output for the constructor and `None` methods).

## The harness

`harness/runtime.py` is static (`python::RUNTIME`); the CLI appends the problem's description (`WHLAH_SPEC`: method name, neutral parameter and result types, mutated parameter, or design class and methods) and writes it as `whlah_main.py`. It uses the standard library only, so the image installs nothing: `json` reads the tests file (integers stay exact at any size), and its own small writer prints the results (linked lists and trees are turned back into arrays; trees in level order with `null` gaps, trailing ones cut).

- **Compile**: `python3 -I -B whlah_main.py --compile <out>` imports the answer (a syntax error, a name used at import time, a failing top-level statement are a *Compile Error* with the error and its line), checks that the class and methods the harness calls exist with the right number of parameters, then copies the answer and the harness into `out/`. No bytecode is written.
- **Run**: `python3 -I -B whlah_main.py <tests.json>` prints one JSON line per test, as the Odin harness does:

```json
{"test":0,"output":[0,1],"ns":1200,"kb":9856}
```

`ns` is the time of the call alone (`time.perf_counter_ns`), inputs being built before. `kb` is how far the resident size of the process rose during the call above what it was once the inputs were ready, so the interpreter, the tests and the inputs are left out: on Linux from the peak of `/proc/self/status`, reset before each call; on macOS, which cannot reset it, from `ru_maxrss` when the call raised it, else from the size after the call. It is measured in Docker and with `--local` alike, and the history keeps the largest. Nothing traces the answer while it is timed: `tracemalloc`, used before, slowed allocation-heavy answers up to 14 times, while the limits are calibrated on untraced runs. A `kb` above the problem's limit is a Memory Limit Exceeded; the Docker memory limit (or the sampled resident size with `--local`), 160 MB higher, stops an answer that takes far more. The tests file is the one `whlah test` writes, with one test per line: they are read one at a time, and the line `whlah-loaded` comes before each call, once its inputs are ready, to start the CLI's clock (see [What a test is charged for](../../docs/architecture.md#what-a-test-is-charged-for)).

Whatever the answer prints goes to stderr (file descriptor 1 is pointed there before the answer is imported; the results keep a copy of the real standard output), so it never mixes with the results; the CLI shows it only with a Runtime Error. An exception in the answer stops the program with status 1 and its traceback, cut to the answer's own frames; a malformed tests file or an unknown operation exits with status 111 after a last stderr line `whlah-harness-failure` (the CLI reads both as a harness failure; an answer that exits by itself with 111 or any other status gets a Runtime Error with that status). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back. The answer runs in a thread with a 512 MB stack and a recursion limit of 1,000,000, so recursive answers on deep lists and trees work.

## As on LeetCode

- **`sortedcontainers`**: a pinned copy of 2.4.0 (Apache 2.0, license kept) is in `vendor/`; the CLI writes it under `whlah_site/` next to the harness, which adds that folder to `sys.path` after the standard library. It works in Docker and with `--local` alike, and nothing is installed on the user's machine or in the image.
- **Names without an import**: before the answer runs, its module already holds what LeetCode imports: `from typing/math/random/operator/string/collections/itertools/functools/heapq/bisect/sortedcontainers import *` (a built-in such as `pow` stays the built-in), the `ListNode` and `TreeNode` classes, and the modules `math`, `re`, `string`, `random`, `operator`, `copy`, `array` themselves. They are bound before the answer is imported, so anything the answer defines or imports replaces them; `Solution` and design classes the answer does not define are reported missing even if a ready-made name matches.
- **Results read as lists**: a result of type `list<T>` may be a list, a tuple, a dict view (`d.values()`, `d.keys()`), a generator, a `range`, a `deque`, a `SortedList`... any ordered iterable, as the pipeline reads them. Text, mappings and sets are not (no order), and an iterable of more than 10 million items is an error. The result is expanded inside the timed call, so the work a generator does while it is read counts in `ns` and `kb` (`variants/lazy.py`, `python_lazy_result_is_timed_*`).
- **Old `python3`**: when the answer fails with a syntax or name only a later Python has (`match`, `except*`, `type` alias; `pairwise`, `batched`...), the error ends with `whlah: this answer needs Python 3.10 or newer (...), but python3 here is 3.9.6: use Docker or a newer python3`.

## Running in Docker

The image is described by `Dockerfile`: the official `python:3.13-slim-bookworm`, pinned by digest, with nothing added. The CLI builds it on first use and runs the compile and run containers with the same isolation and limits as Odin (see `adapters/odin/README.md`). With `--local`, `python3` from the `PATH` is used (3.9 or newer).

## Tests

`reference/` holds answers to 1 (Two Sum), 21 (lists), 88 (in place), 104 (trees), 146 (LRU Cache) and 2847 (integers above 2^53). `variants/` holds the wrong Two Sum answers (`wrong`, `slow`, `hungry`, `crashing`, `broken`), `printing.py` (prints, still Accepted) and `lru-fifo.py` (Wrong Answer on 146). They are never shown to users. `timing/plain.py` times an answer's calls without the harness, for the test below.

```
cargo test python -- --ignored   # in cli/: needs python3, Docker running and the data built by `whlah fetch`
```

`variants/` also holds `batteries.py` (no import at all), `view.py`, `generator.py`, `shadowing.py` (all Accepted: `python_environment_like_leetcode_*`) and `match.py`, `pairwise.py`, which need Python 3.10 (`python_old_interpreter_is_named_*` runs them when `python3` is older; `python_old_version_is_named` fakes `sys.version_info` for any `python3`).

`python_gives_the_six_verdicts_in_docker` and `..._without_a_container` judge the variants; `python_references_from_the_catalogue_*` open 1 and 146 with `--py` and judge the references against the calibrated limits; `sampled_catalogue_starters_compile` runs the compile step on the starters of 150+ problems of the catalogue (lists, trees, design and every in-place problem included). `python_references_from_the_catalogue_timed_like_a_plain_call_*` judge the doocs solutions of 3317, 1655 and 2528 (from the doocs pages `whlah fetch` keeps) and check the harness times their worst test within 1.5 times of `timing/plain.py` in the same place. The `python` CI job runs them all but the ones that need data.
