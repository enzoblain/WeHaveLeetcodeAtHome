# Odin adapter

How a neutral signature becomes Odin. The translation is done by the CLI (`cli/src/odin.rs`); this page is the contract the harness, the starter file and the user's answer share.

## Files

`whlah open <n>` writes one file in the current folder, named after the problem folder: `0001-two-sum.odin`. It holds no `main` procedure and needs no other file. `whlah test <n>` copies it into a hidden build folder (in `~/.whlah/build/`) next to the generated harness, which provides `main`.

- **Package**: every file is in `package solution`.
- **Harness names**: everything the harness declares starts with `whlah_` (or is `main`), so it never clashes with the answer.

## Names

LeetCode's camelCase names become snake_case: `twoSum` → `two_sum`, `isValidBST` → `is_valid_bst`, `LRUCache` → `lru_cache`. A name that is an Odin keyword, a built-in type or a common built-in procedure (`matrix`, `map`, `string`, `len`, `min`, `max`...) gets a trailing `_`: `matrix_`.

## Types

| Neutral | Odin |
|---|---|
| `int` | `int` |
| `float` | `f64` |
| `bool` | `bool` |
| `string` | `string` |
| `list<T>` | `[]T` |
| `ListNode` | `^ListNode` (`nil` for an empty list) |
| `TreeNode` | `^TreeNode` (`nil` for an empty tree) |
| `void` | no result |

When the signature uses them, the starter file defines the node structs; the harness builds and reads them, so they must stay as written:

```odin
ListNode :: struct {
	val:  int,
	next: ^ListNode,
}

TreeNode :: struct {
	val:   int,
	left:  ^TreeNode,
	right: ^TreeNode,
}
```

## Procedures

A function problem is one procedure with an empty body that returns the zero value:

```odin
two_sum :: proc(nums: []int, target: int) -> []int {
	return {}
}
```

An in-place problem (`mutates` in `problem.json`) has no result; a comment names the parameter to modify, and the harness reads it after the call.

## Design problems

A design problem is a struct, a constructor `<class>_create` returning a pointer to it, and one procedure `<class>_<method>` per method taking the object as `this`:

```odin
LRUCache :: struct {
}

lru_cache_create :: proc(capacity: int) -> ^LRUCache {
	this := new(LRUCache)
	return this
}

lru_cache_get :: proc(this: ^LRUCache, key: int) -> int {
	return {}
}

lru_cache_put :: proc(this: ^LRUCache, key: int, value: int) {
}
```

The harness calls the constructor for the first operation of a test, then the method procedures in the order of the operations.

## The harness

Two files, both in `package solution`, are assembled with the answer file:

- `harness/runtime.odin` (static, `odin::RUNTIME` in the CLI): converts JSON to Odin values and back (`int`, `f64`, `bool`, `string`, slices, list and tree nodes; trees are level-order arrays with `null` gaps) and reads the tests file, parsing integers as `i64` so values above 2^53 stay exact. It never names `ListNode` or `TreeNode`.
- `main.odin` (generated per problem by `odin::harness`): calls the procedures described above.

The built program takes the path of the `tests.json` that `whlah test` writes (one test per line, read one at a time) as its only argument and prints one JSON line per test on its standard output, in order, as soon as the test finishes:

```json
{"test":0,"output":[0,1],"ns":1200,"kb":3480}
```

`output` is the return value, the modified parameter for in-place problems, or one entry per operation for design problems (`null` for the constructor and `void` methods); `ns` is the time spent in the solution; `kb` is the peak resident memory of the process during that test less what loading had added to it (the test and its inputs, and what globals kept from earlier tests): on Linux from `VmHWM`, reset before each call; on macOS, which cannot reset the peak, from `ru_maxrss` when the call raised it, else from the resident size after the call. Before each call, once its inputs are ready, the line `whlah-loaded` starts the CLI's clock (see [What a test is charged for](../../docs/architecture.md#what-a-test-is-charged-for)). Each test runs in its own memory region, a TLSF heap over a mapping: memory freed during a test is reused, as with the default heap. After the test, the region is unmapped, so memory a solution leaks in one test does not count in the next, unless something still reaches it: the harness scans the program's globals (`.data` and `.bss` on Linux, the `__DATA` segment on macOS) and the resident pages of the regions they reach, as a conservative collector would, and keeps every region an aligned word points into. So a global memo table, cache or map filled in one test is still valid in the next; a region is unmapped as soon as nothing reaches it any more. A kept region allocates no more: every allocator a test hands out puts new blocks in the region of the running test and frees a block in the region that holds it, so a kept region gives back its address space above its highest block (each region reserves 4 GB, and `--local` on Linux limits the address space). Variables marked `@(thread_local)` are not scanned: one that keeps memory from a test finds it gone in the next. While a thread the answer started is still running, every region is kept, since its stack may point anywhere. The first and last 2 MB of a region use 4 KB pages (`MADV_NOHUGEPAGE`), so the few bytes a kept region holds do not keep 2 MB huge pages resident. Outputs are not compared here: the CLI does it. A malformed tests file or an unknown operation stops the program with status 111 after a message and the line `whlah-harness-failure` on stderr (the CLI reads both as a harness failure; an answer exiting with 111 by itself gets a Runtime Error). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back; a crash in the solution kills it, and the lines already printed stay valid.

The answer may print for debugging. Before the first test, `whlah_load` keeps a copy of the standard output for the result lines and points file descriptor 1 at stderr, so whatever the answer prints (`fmt.println`, libc `printf`) goes to stderr and never mixes with the results. The CLI keeps the last 64 KB of stderr and shows it only with a Runtime Error, where it comes before the crash message; with any other verdict it is dropped.

`reference/` holds reference solutions for the three schema examples (Two Sum, Reverse Linked List, LRU Cache) and for 18 other problems of the catalogue. They are the answer file in the tests below and are never shown to users.

## Running in Docker

`whlah test <n>` (`cli/src/runner.rs`, `cli/src/docker.rs`) makes a new folder `~/.whlah/build/<n>-<pid>-<count>/` for every run and removes it at the end:

```
src/0001-two-sum.odin   copy of the answer     src/runtime.odin, src/main.odin   the harness
out/harness             compiled program       tests.json                        the tests
```

The user's folder is never written to. Two containers are started from the image described by `adapters/odin/Dockerfile` (Debian pinned by digest, clang and the Odin release pinned in CI, checked against its SHA-256; the CLI builds it on first use, tagged with a hash of the Dockerfile):

- **compile**: `src/` mounted read-only, `out/` writable, no network, 2 GB, 2 CPUs; a failure is a *Compile Error* and shows the compiler's messages.
- **run**: `out/` and `tests.json` mounted read-only, no network, read-only root with an empty `/tmp`, all capabilities dropped, 1 CPU, 64 processes and memory capped 160 MB above the problem's `limits.memoryMb` (room for the harness and the inputs) with no swap (`--memory-swap` equals `--memory`; the compile container sets it too). Host paths are bound with `-v`, or with `--mount` when they hold a colon, which `-v` cannot take.

A test gets the `limits` of `problem.json`, calibrated by the pipeline (a problem without them gets 1000 ms and 256 MB). The first failing test decides the verdict:

| Verdict | When |
|---|---|
| Wrong Answer | the output differs under the problem's comparison mode; shows input, expected and got |
| Time Limit Exceeded | the harness reports more than `limits.timeMs` for a test, or no result arrives within the limit plus 1 s (the container is killed) |
| Memory Limit Exceeded | a test whose `kb` is above the limit, or a container killed by the kernel for going over its own (the cgroup counted an OOM kill: any other SIGKILL is a Runtime Error) |
| Runtime Error | the program crashes (failed bounds check, assertion, stack overflow) or stops early; shows its message |
| Compile Error | the answer does not compile |
| Not judged | the problem's `checker` comparison mode has no built-in checker; the code is still saved and recorded, and `list` / `random` hide such problems unless `--all` |

Problems whose `comparison` is a `checker` are judged by checkers built into the CLI (`cli/src/checkers.rs`), which check the output against the input instead of a fixed expected value.

`variants/` holds thirteen answers. Seven are wrong Two Sum answers: `wrong`, `slow` (never returns), `hungry` (memory-hungry), `crashing`, `broken` (does not compile), `endless` (the compiler never finishes, so the compile times out) and `exiting` (ends the program by itself: a Runtime Error naming the exit code); with the reference solution they give the six verdicts in the tests below. `allocating.odin` leaks 8 MB per call and must still be accepted, with a peak of one test, on 4 tests and on 64 (512 MB in all, twice the limit). `global.odin` is 509 Fibonacci Number keeping a global `[dynamic]int` and a global map of results boxed in the test that first asked for them: on 101 tests where 91 keep memory, it must be accepted with a peak under 20 MB. `threaded.odin` is the reference Two Sum leaving a thread that still writes memory of its test 300 ms after the call: it must be accepted. `churning.odin` makes and deletes a 1 MB buffer 1024 times per call (1 GB in all, 1 MB alive) and must be accepted too, since freed memory is reused within a test. A further one, `printing.odin`, is the reference solution with debug prints (one of them shaped like a result line) and must still be accepted. `lru-fifo.odin` is an LRU Cache whose `get` does not refresh a key, so it evicts first in, first out: it must get Wrong Answer on the design tests of the catalogue. They are never shown to users.

## Checking the signatures

The generated `main` pins each procedure it calls to the exact type it expects (`whlah_p0: proc(_: []int, _: int) -> []int = two_sum`), so an answer whose signature changed fails to compile with a clear error. Two ignored tests in `cli/` assemble starter files with it and run `odin check -vet` (they need `odin` on the `PATH`):

```
cargo test examples_pass_odin_check -- --ignored        # the schema examples, LRU Cache included
cargo test sampled_catalogue_passes_odin_check -- --ignored   # 100+ problems of ~/.whlah/data, list and tree ones included
cargo test reference_solutions_produce_the_expected_outputs -- --ignored   # builds and runs the reference solutions on the example tests
cargo test trees_and_in_place_parameters_round_trip -- --ignored   # tree and in-place conversions
```

`cargo test reference_solutions_pass -- --ignored` runs the 21 catalogue references against the calibrated limits of the data built by `whlah fetch` (in Docker, and with the local compiler for the time limit); `cargo test docker_gives_the_six_verdicts -- --ignored` runs the six variants through Docker (it needs Docker running); `the_pipeline_gives_the_verdicts_without_a_container` runs the same variants with the local compiler, without the memory case. `cargo test lru_cache_from_the_catalogue -- --ignored` opens problem 146 of the built data and judges the reference and `lru-fifo.odin`, in Docker and with the local compiler.

The `odin` CI job installs a pinned Odin release and runs every ignored test except the ones that need data built by `whlah fetch` (the sampled catalogue and the reference solutions against the calibrated limits).
