# C++ adapter

How a neutral signature becomes C++. The translation is done by the CLI (`cli/src/cpp.rs`); this page is the contract the harness, the starter file and the user's answer share. Choose it with `--cpp` on `open`, `test` and `close`.

## Files

`whlah open <n> --cpp` writes one file in the current folder, named after the problem folder: `0001-two-sum.cpp`. It looks like the LeetCode starter: the node definitions it uses, commented out, and `class Solution` (or the design class) whose methods have empty bodies, so the file compiles as written. `whlah test <n>` copies it into the build folder next to the harness: `whlah_runtime.hpp` (static) and `main.cpp` (generated for the problem), which `#include`s the runtime, then the answer.

## Names and types

Method, parameter and class names are LeetCode's (`twoSum`, `LRUCache`); a C++ keyword gets a trailing `_` (`delete_`). The harness calls by position, so parameter names may be changed.

| Neutral | C++ |
|---|---|
| `int` | `long long` (LeetCode uses `int` for most problems; the neutral format does not tell `int` from `long`, and values above 2^53 must stay exact) |
| `float` | `double` |
| `bool` | `bool` |
| `string` | `string` |
| `list<T>` | `vector<T>`, passed by reference (`vector<long long>& nums`) as on LeetCode |
| `ListNode` | `ListNode*` (`nullptr` for an empty list) |
| `TreeNode` | `TreeNode*` (`nullptr` for an empty tree) |
| `void` | `void` |

As on LeetCode, the answer sees the standard headers, `using namespace std;`, and `ListNode` and `TreeNode` (with `long long val` and LeetCode's three constructors); the starter shows the node definitions in comments, and defining them again in the answer is an error. Returning another integer type (`int`) still works; parameter types must stay as written, or the harness's call no longer fits.

## Problems

- **Function**: `class Solution` with one public method; the harness makes a `Solution` per test (outside the measure) and calls the method once.
- **In place** (`mutates` in `problem.json`): the parameter to modify is passed by reference (`vector<long long>& nums1`), and the method returns `void`; the harness reads that argument after the call.
- **Design**: `class Name` with a constructor and one public method per operation. The harness makes the object with `new` for the first operation of a test and calls the methods in order (`null` in the output for the constructor and the methods that return `void`). The object is never deleted, as on LeetCode.

## The harness

`harness/runtime.hpp` is static (`cpp::RUNTIME`): the includes, the node types, a small JSON reader (numbers keep their text, so integers stay exact) and writer, the counting `operator new` and the test loop. The generated `main.cpp` adds `whlah_case`, which reads one test's arguments into the C++ types and calls the answer through `whlah::measure`; the harness's own names live in `namespace whlah` or start with `whlah`. Only the standard library is used.

- **Compile**: `g++ -std=c++20 -w -fdiagnostics-color=never <src>/main.cpp -O2 -fsanitize=return -fsanitize-undefined-trap-on-error -pthread -o <out>/harness` in Docker, the same with `c++` for `--local`. Warnings are silenced, as LeetCode shows none (an empty non-`void` method compiles). One that ends without its `return` is stopped there, a *Runtime Error*: optimized code would otherwise run on into whatever follows it. A type error in the answer, or a signature changed so that the harness's call no longer fits, is a *Compile Error*.
- **Run**: `<out>/harness <tests.json>` prints one JSON line per test, as the Odin harness does:

```json
{"test":0,"output":[0,1],"ns":1200,"kb":3}
```

`ns` is the time of the call alone (`steady_clock`), inputs being built before and the result written after. `kb` is the peak of the memory the answer allocated during that test, from the program's own global `operator new` and `operator delete` (every form: arrays, aligned, `nothrow`), which keep each block's size in a 16-byte header in front of it: the peak is reset before each test and what was alive before (inputs, leaks of earlier tests) is subtracted, so tests do not add up; it is measured in Docker and with `--local` alike. Memory taken with `malloc` directly is not counted. A `kb` above the problem's limit is a Memory Limit Exceeded; the Docker memory limit (or the resident-size check of `--local`), 160 MB higher, stops an answer that takes far more. The tests file is the one `whlah test` writes, with one test per line: they are read one at a time, and the line `whlah-loaded` comes before each call, once its inputs are ready, to start the CLI's clock (see [What a test is charged for](../../docs/architecture.md#what-a-test-is-charged-for)).

Whatever the answer prints (`cout`, `printf`) goes to stderr (file descriptor 1 is pointed there before the tests start; the results keep a copy of the real standard output), so it never mixes with the results; the CLI shows it only with a Runtime Error. An uncaught exception stops the program with status 1 and its type and message (`uncaught exception std::out_of_range: vector::_M_range_check: ...`); a crash (`nullptr` read, stack overflow) is reported by the signal that killed it; a malformed tests file or an unknown operation exits with status 111 after a last stderr line `whlah-harness-failure` (the CLI reads both as a harness failure; an answer that exits by itself with 111 or any other status gets a Runtime Error with that status). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back. The answer runs in a thread with a 512 MB stack, so recursive answers on deep lists and trees work.

## Running in Docker

The image is described by `Dockerfile`: the official `gcc:14.3.0-bookworm`, pinned by digest, with nothing added. The CLI builds it on first use and runs the compile and run containers with the same isolation and limits as Odin (see `adapters/odin/README.md`). With `--local`, `c++` from the `PATH` is used (GCC 11 or Clang 14 and later: C++20 and `requires` are needed); Apple Clang works.

## Tests

`reference/` holds answers to 1 (Two Sum), 21 (lists), 88 (in place), 104 (trees), 146 (LRU Cache) and 2847 (integers above 2^53). `variants/` holds the wrong Two Sum answers (`wrong`, `slow`, `hungry`, `crashing`, `broken`), `printing.cpp` (prints, still Accepted) and `lru-fifo.cpp` (Wrong Answer on 146). They are never shown to users.

```
cargo test cpp -- --ignored   # in cli/: needs c++, Docker running and the data built by `whlah fetch`
```

`cpp_gives_the_six_verdicts_in_docker` and `..._without_a_container` judge the variants; `cpp_references_from_the_catalogue_*` open 1 and 146 with `--cpp` and judge the references against the calibrated limits; `sampled_catalogue_starters_compile` checks (`c++ -fsyntax-only`, on every core) the starter and harness of 150+ problems of the catalogue (lists, trees, design and every in-place problem included). The `cpp` CI job runs them all but the two that need data.
