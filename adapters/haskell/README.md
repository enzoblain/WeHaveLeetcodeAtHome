# Haskell adapter

How a neutral signature becomes Haskell. The translation is done by the CLI (`cli/src/haskell.rs`); this page is the contract the harness, the starter file and the user's answer share. Choose it with `--hs` (or `--haskell`) on `open`, `test` and `close`.

LeetCode has no Haskell, so these conventions are the project's own: pure functions over lists, linked lists as plain lists, a `Tree` type, in-place problems that return the new value, and design problems as `IO` operations on a value made by a constructor function.

## Files

`whlah open <n> --hs` writes one file in the current folder, named after the problem folder: `0001-two-sum.hs`. It is the module `Solution` (keep the `module Solution where` line), with the `Tree` import when the problem uses trees, and the function to write, or the design type and its functions, each with a type signature and a body that compiles (`error "not implemented"`, or `return ()` for an operation returning `IO ()`). `whlah test <n>` copies it into the build folder next to the harness: `build.sh`, `WhlahTypes.hs` and `WhlahRuntime.hs` (static), and `WhlahMain.hs` (generated for the problem).

## Names and types

Function and parameter names are LeetCode's, camel case already: `twoSum`, `isValidBST`. A first capital is lowered, and a Haskell keyword gets a trailing `'` (`type'`). A design type keeps the class name (`LRUCache`), with a `'` when the harness or the Prelude has it (`Tree'`); its constructor function is `new` and the type name (`newLRUCache`). When a top-level name is also a Prelude function (`lookup`, `sum`), the starter hides it from the Prelude (`import Prelude hiding (sum)`), so the answer can use its own. The harness calls by position, so parameter names may be changed.

| Neutral | Haskell |
|---|---|
| `int` | `Int` (64 bits: integers above 2^53 stay exact) |
| `float` | `Double` |
| `bool` | `Bool` |
| `string` | `String` |
| `list<T>` | `[T]` (`[Int]`, `[[String]]`) |
| `ListNode` | `[Int]` |
| `TreeNode` | `Tree` |
| `void` | `()` |

A linked list is a plain list of its values: `[]` is the empty list. The tree type is given by the harness; the starter imports it when the problem uses trees:

```haskell
import WhlahTypes (Tree (..))
-- data Tree = Nil | Node Int Tree Tree   (deriving Eq, Ord, Show)
```

`Nil` is the empty tree, `Node value left right` a node. Defining another `Tree` in the answer makes a different type, so the harness's calls no longer fit. The answer may import any package that ships with GHC (`containers` for `Data.Map` and `Data.Set`, `array`, `bytestring`, `mtl`...); nothing is downloaded.

## Problems

- **Function**: a pure function, `twoSum :: [Int] -> Int -> [Int]`. A function without parameters is a plain value. Helpers may be defined around it.
- **In place** (`mutates` in `problem.json`): Haskell values do not change, so the function returns the new value of the argument the other languages change, with its type: `merge :: [Int] -> Int -> [Int] -> Int -> [Int]` returns the merged `nums1`, `flatten :: Tree -> Tree` the flattened tree. The harness writes that value.
- **Design**: a type named after the class, a constructor function in `IO` taking the constructor's parameters, and one `IO` function per operation taking the object first: `newLRUCache :: Int -> IO LRUCache`, `get :: LRUCache -> Int -> IO Int`, `put :: LRUCache -> Int -> Int -> IO ()`. The state lives where the answer wants it: `IORef`s (`Data.IORef`), `IOArray`s, `STRef`s through `stToIO`. The starter's `data LRUCache = LRUCache` is a placeholder to replace. The harness calls the constructor function for the first operation of a test and the functions in order (`null` in the output for the constructor and for functions returning `IO ()`).

## The harness

`harness/WhlahRuntime.hs` is static: a small JSON reader over a `ByteString` (numbers keep their text, so integers are read exactly) and writer, the `Value` class that reads, writes and fully evaluates the answer's types, the measure and the test loop. The generated `WhlahMain.hs` holds `whlahCase`, which reads one test's arguments and calls the answer (module `Solution`, imported qualified) through `measure`. Only packages that ship with GHC are used (`base`, `array`, `bytestring`).

- **Compile**: `sh build.sh <src> <out>` runs `ghc -O2` on the four modules from `<src>` (by relative path, so the messages name the answer's own file and lines), with the objects in `<out>/obj` (the sources may be read-only) and the program in `<out>/harness`, linked with `-with-rtsopts=-T` so the program reads its RTS statistics. Warnings are silenced, as LeetCode shows none. A type error in the answer, or a signature changed so that the harness's call no longer fits, is a *Compile Error*.
- **Run**: `<out>/harness <tests.json>` prints one JSON line per test, as the Odin harness does:

```json
{"test":0,"output":[0,1],"ns":1200,"kb":3}
```

Haskell is lazy, so the inputs are fully evaluated before the measure and the result within it: `ns` is the time of the call and of all the work its result needs (`getMonotonicTimeNSec`), the result being written after. `kb` comes from the RTS statistics (`GHC.Stats`): a major collection before each test leaves only what is alive (mostly the inputs); the memory of the test is how far the live data grew above that (the live bytes after the last collection during the call, or the new peak of the major collections when it rose), plus what the call allocated (the thread's allocation counter), at most the nursery's size: small allocations live in the nursery until they are collected. When the RTS took more than that from the system during the call (a large array that lived between two collections, the copies of a collection), that growth is the figure. Tests therefore do not add up, and it is measured in Docker and with `--local` alike. A `kb` above the problem's limit is a Memory Limit Exceeded; the Docker memory limit (or the resident-size check of `--local`), 160 MB higher, stops an answer that takes far more. The tests file is the one `whlah test` writes, with one test per line: they are read one at a time, and the line `whlah-loaded` comes before each call, once its inputs are ready, to start the CLI's clock (see [What a test is charged for](../../docs/architecture.md#what-a-test-is-charged-for)).

Whatever the answer prints (`putStrLn` in a design operation, `Debug.Trace`) goes to stderr (the standard output handle is pointed there before the tests start; the results keep a duplicate of the real one), so it never mixes with the results; the CLI shows it only with a Runtime Error. An exception (`error`, `head []`, `!!` out of range, a failed pattern match, a stack or heap overflow) stops the program with status 1 and `uncaught exception: ` followed by its message (`Prelude.!!: index too large`) and call stack. A malformed tests file or an unknown operation exits with status 111 after a last stderr line `whlah-harness-failure` (the CLI reads both as a harness failure; an answer that exits by itself with 111 or any other status gets a Runtime Error with that status). A float that is NaN or infinite is written as the string `"NaN"`, `"Infinity"` or `"-Infinity"`, and text that is not valid UTF-8 has U+FFFD in place of its bad bytes: neither can equal an expected output, so both are a Wrong Answer showing what came back. GHC's stack grows on the heap up to 80% of the memory, so recursive answers on deep lists and trees work.

## Running in Docker

The image is described by `Dockerfile`: the official `haskell:9.10.3-slim-bookworm`, pinned by digest, with nothing installed (GHC's own packages are all the harness and the answers use). The CLI builds it on first use and runs the compile and run containers with the same isolation and limits as Odin (see `adapters/odin/README.md`). With `--local`, `ghc` from the `PATH` is used (GHC 9.4 or later).

## Tests

`reference/` holds answers to 1 (Two Sum), 21 (lists), 88 (in place), 104 (trees), 146 (LRU Cache) and 2847 (integers above 2^53). `variants/` holds the wrong Two Sum answers (`wrong`, `slow`, `hungry`, `crashing`, `broken`), `printing.hs` (prints, still Accepted) and `lru-fifo.hs` (Wrong Answer on 146). They are never shown to users.

```
cargo test haskell -- --ignored   # in cli/: needs ghc, Docker running and the data built by `whlah fetch`
```

`haskell_gives_the_six_verdicts_in_docker` and `..._without_a_container` judge the variants; `haskell_references_from_the_catalogue_*` open 1 and 146 with `--hs` and judge the references against the calibrated limits; `sampled_catalogue_starters_compile` builds (on every core) the starter and harness of 150+ problems of the catalogue (lists, trees, design and every in-place problem included). The `haskell` CI job runs them all but the two that need data.
