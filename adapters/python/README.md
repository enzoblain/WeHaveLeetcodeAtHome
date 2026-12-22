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
{"test":0,"output":[0,1],"ns":1200,"kb":3}
```

`ns` is the time of the call alone (`time.perf_counter_ns`), inputs being built before. `kb` is the peak of the memory the answer allocated during that test, from `tracemalloc`: the peak is reset before each test and what was alive before (inputs, leaks of earlier tests) is subtracted, so tests do not add up; it is measured in Docker and with `--local` alike. `tracemalloc` slows allocation-heavy answers a little; the limits still apply to the measured time. The Docker memory limit is still the one that gives Memory Limit Exceeded.

Whatever the answer prints goes to stderr (file descriptor 1 is pointed there before the answer is imported; the results keep a copy of the real standard output), so it never mixes with the results; the CLI shows it only with a Runtime Error. An exception in the answer stops the program with status 1 and its traceback, cut to the answer's own frames; a malformed tests file or an unknown operation exits with status 111 after a last stderr line `whlah-harness-failure` (the CLI reads both as a harness failure; an answer that exits by itself with 111 or any other status gets a Runtime Error with that status). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back. The answer runs in a thread with a 512 MB stack and a recursion limit of 1,000,000, so recursive answers on deep lists and trees work.

## Running in Docker

The image is described by `Dockerfile`: the official `python:3.13-slim-bookworm`, pinned by digest, with nothing added. The CLI builds it on first use and runs the compile and run containers with the same isolation and limits as Odin (see `adapters/odin/README.md`). With `--local`, `python3` from the `PATH` is used (3.9 or newer).

## Tests

`reference/` holds answers to 1 (Two Sum), 21 (lists), 88 (in place), 104 (trees), 146 (LRU Cache) and 2847 (integers above 2^53). `variants/` holds the wrong Two Sum answers (`wrong`, `slow`, `hungry`, `crashing`, `broken`), `printing.py` (prints, still Accepted) and `lru-fifo.py` (Wrong Answer on 146). They are never shown to users.

```
cargo test python -- --ignored   # in cli/: needs python3, Docker running and the data built by `whlah fetch`
```

`python_gives_the_six_verdicts_in_docker` and `..._without_a_container` judge the variants; `python_references_from_the_catalogue_*` open 1 and 146 with `--py` and judge the references against the calibrated limits; `sampled_catalogue_starters_compile` runs the compile step on the starters of 150+ problems of the catalogue (lists, trees, design and every in-place problem included). The `python` CI job runs them all but the two that need data.
