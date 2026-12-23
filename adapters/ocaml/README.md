# OCaml adapter

How a neutral signature becomes OCaml. The translation is done by the CLI (`cli/src/ocaml.rs`); this page is the contract the harness, the starter file and the user's answer share. Choose it with `--ocaml` on `open`, `test` and `close`.

LeetCode has no OCaml, so these conventions are the project's own: plain functions over arrays, a `list_node` and a `tree` type, and design problems as a record type with a `create` function and functions on it.

## Files

`whlah open <n> --ocaml` writes one file in the current folder, named after the problem folder: `0001-two-sum.ml`. It holds the node types it uses (commented out) and the function to write, or the design record and its functions, each with a body that compiles (`failwith "not implemented"`, or `()` for a function returning `unit`). `whlah test <n>` copies it into the build folder next to the harness: `build.sh`, `whlah_types.ml` and `whlah_runtime.ml` (static), and `whlah_main.ml` (generated for the problem).

## Names and types

Function, parameter and class names are LeetCode's in snake case: `twoSum` is `two_sum`, `isValidBST` is `is_valid_bst`, `LRUCache` is the type `lru_cache`. An OCaml keyword gets a trailing `_` (`to_`), and so does a design type named like a built-in or harness type (`tree_`) and a design operation named `create` (`create_`). The harness calls by position, so parameter names may be changed.

| Neutral | OCaml |
|---|---|
| `int` | `int` (63 bits: integers above 2^53 stay exact; a test value beyond ±2^62 cannot be read) |
| `float` | `float` |
| `bool` | `bool` |
| `string` | `string` |
| `list<T>` | `T array` (`int array`, `string array array`) |
| `ListNode` | `list_node` |
| `TreeNode` | `tree` |
| `void` | `unit` |

The node types are given by the harness (the answer is compiled with `-open Whlah_types`), and defining them again in the answer only shadows them, so the harness's calls no longer fit:

```ocaml
type list_node = Nil | Cons of { mutable value : int; mutable next : list_node }
type tree = Leaf | Node of { mutable value : int; mutable left : tree; mutable right : tree }
```

`Nil` is the empty list and `Leaf` the empty tree. The fields are mutable, so problems that relink a list or a tree in place work as in the other languages. The answer sees the standard library and nothing else.

## Problems

- **Function**: one top-level function, `let two_sum (nums : int array) (target : int) : int array = ...`; a function without parameters takes `()`. Helpers may be defined around it.
- **In place** (`mutates` in `problem.json`): the function changes its array (or list or tree) argument and returns `unit`; the harness reads that argument after the call.
- **Design**: a record type named after the class, `create` taking the constructor's parameters, and one function per operation taking the object first: `let get (self : lru_cache) (key : int) : int`. The starter's record has a placeholder field to replace; the type may also be any other type (a variant, an abstract one with the right functions). The harness calls `create` for the first operation of a test and the functions in order (`null` in the output for `create` and for functions returning `unit`).

## The harness

`harness/whlah_runtime.ml` is static: a small JSON reader (numbers keep their text, so integers are read exactly) and writer, readers and writers of the answer's types, the measure and the test loop. The generated `whlah_main.ml` holds `whlah_case`, which reads one test's arguments and calls the answer (module `Whlah_answer`) through `measure`. Only the standard library and `unix`, which ships with the compiler, are used.

- **Compile**: `sh build.sh <src> <out>`. The script copies the sources to `<out>/obj` (the sources may be read-only), makes the answer module `Whlah_answer` with a line directive that keeps the answer's file name and line numbers in the messages, and builds `<out>/harness` with `ocamlfind ocamlopt -package unix -O3` when `ocamlfind` is there and the compiler has flambda (as in the image), else with `ocamlopt -I +unix unix.cmxa`. Warnings are silenced, as LeetCode shows none. A type error in the answer, or a signature changed so that the harness's call no longer fits, is a *Compile Error*.
- **Run**: `<out>/harness <tests.json>` prints one JSON line per test, as the Odin harness does:

```json
{"test":0,"output":[0,1],"ns":1200,"kb":3}
```

`ns` is the time of the call alone (`Unix.gettimeofday`, microsecond resolution), inputs being built before and the result written after. `kb` comes from the `Gc` statistics: the heap is compacted before each test, so the major heap holds only what is alive (mostly the inputs); the memory of the test is how far the major heap grew above that (sampled by a `Gc` alarm at the end of every major cycle, and after the call) plus the part of the minor heap the answer filled, at most its size. Tests therefore do not add up, and it is measured in Docker and with `--local` alike. A `kb` above the problem's limit is a Memory Limit Exceeded; the Docker memory limit (or the resident-size check of `--local`), 160 MB higher, stops an answer that takes far more. The tests file is the one `whlah test` writes, with one test per line: they are read one at a time, and the line `whlah-loaded` comes before each call, once its inputs are ready, to start the CLI's clock (see [What a test is charged for](../../docs/architecture.md#what-a-test-is-charged-for)).

Whatever the answer prints (`print_endline`, `Printf.printf`) goes to stderr (file descriptor 1 is pointed there before the tests start; the results keep a copy of the real standard output), so it never mixes with the results; the CLI shows it only with a Runtime Error. An uncaught exception stops the program with status 1 and the exception (`uncaught exception Invalid_argument("index out of bounds")`); `Stack_overflow` and `Out_of_memory` are exceptions too. A malformed tests file or an unknown operation exits with status 111 after a last stderr line `whlah-harness-failure` (the CLI reads both as a harness failure; an answer that exits by itself with 111 or any other status gets a Runtime Error with that status). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back. OCaml 5 keeps the OCaml stack on the heap (up to 1 GiB by default), so recursive answers on deep lists and trees work.

## Running in Docker

The image is described by `Dockerfile`: the official `ocaml/opam:debian-12-ocaml-5.3-flambda`, pinned by digest, with `ocamlfind` 1.9.8 installed by opam when the image is built (the only download), the switch made readable by the user the CLI runs as, and the base image's `opam exec` entry point removed. The CLI builds it on first use and runs the compile and run containers with the same isolation and limits as Odin (see `adapters/odin/README.md`). With `--local`, `ocamlopt` from the `PATH` is used (OCaml 5.2 or later; `ocamlfind` and flambda are used when present).

## Tests

`reference/` holds answers to 1 (Two Sum), 21 (lists), 88 (in place), 104 (trees), 146 (LRU Cache) and 2847 (integers above 2^53). `variants/` holds the wrong Two Sum answers (`wrong`, `slow`, `hungry`, `crashing`, `broken`), `printing.ml` (prints, still Accepted) and `lru-fifo.ml` (Wrong Answer on 146). They are never shown to users.

```
cargo test ocaml -- --ignored   # in cli/: needs ocamlopt, Docker running and the data built by `whlah fetch`
```

`ocaml_gives_the_six_verdicts_in_docker` and `..._without_a_container` judge the variants; `ocaml_references_from_the_catalogue_*` open 1 and 146 with `--ocaml` and judge the references against the calibrated limits; `sampled_catalogue_starters_compile` builds (on every core) the starter and harness of 150+ problems of the catalogue (lists, trees, design and every in-place problem included). The `ocaml` CI job runs them all but the two that need data.
