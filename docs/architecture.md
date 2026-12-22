# Architecture

How the components fit together, and the normalized format they share.

## Components

```mermaid
flowchart LR
  DS[LeetCodeDataset] --> P[pipeline]
  P -->|problem.json, tests.json, README.md| D[(~/.whlah/data)]
  S[schema/] -. contract .-> P
  S -. contract .-> C
  D --> C[whlah CLI]
  C -->|signature| A[language adapter]
  A -->|stub, harness| R[runner]
  R -->|JSON outputs| C
```

- `pipeline/` (Python) converts and cleans the dataset into the normalized format.
- `cli/` (Rust) reads it, compares outputs and prints verdicts.
- `adapters/<language>/` turns a neutral signature into a starter file, and provides a harness that reads JSON inputs, calls the solution and writes JSON outputs. There is one for each of the six languages: Odin, Python, Rust, C++, Haskell and OCaml. Each has a `README.md` with its conventions, a harness written in its own language with a small JSON reader, a Dockerfile, reference solutions and the Two Sum variants used by the tests. See [The language layer](#the-language-layer).
- `schema/` holds the JSON Schemas of the format, the contract between the others. A change to it updates the pipeline and the CLI in the same pull request.

## The language layer

`cli/src/language.rs` holds one `Language` description per language: name, id (folder of its saves, `language` of its runs, name of its Docker image), flags, answer-file extension and an `Adapter`. The adapter gives the starter generator (`cli/src/<language>.rs`, which turns the neutral signature into the language's types), the harness files, the Dockerfile, the compile and run commands, and the check and install hint for `--local`. A language is chosen by flag on `open`, `test` and `close`; without a flag `test` and `close` use the language of the answer in the folder (an error naming the flags if there are several), and `open` uses the language of the latest save, else Odin.

The data never changes with the language: tests are JSON, and outputs are compared in the CLI. A harness only reads the inputs, calls the answer and reports each test's output, time and peak memory (measured in the language: a counting allocator in Rust and C++, `tracemalloc` in Python, RTS statistics in Haskell, `Gc` statistics in OCaml). Limits are shared by all languages. Answers, history and `runs.jsonl` are kept per language, and `stats` counts solved problems per language. Each Docker image is built on demand from its Dockerfile, without a build context, from a base image pinned by digest (the Odin image pins a release checked by SHA-256).

## JSON output for editors

`--json` on `list`, `random`, `show`, `test`, `history` and `stats` prints one JSON object on one line to stdout, for the Neovim plugin and other editors; nothing else goes to stdout (the count line of `list` is dropped). Keys are camelCase. A failure is not JSON: the message goes to stderr and the exit status is 2, as without the flag. `test --json` keeps the exit status (0 only when Accepted). `random --json` cannot be combined with `--open`, nor `show --json` with `--edit`. A value that does not apply is absent (verdict fields) or `null` (listed below).

- **Problem** (the base of `random`, `show` and `history`, and the items of `list`): `id`, `slug`, `title`, `difficulty` (`easy`, `medium`, `hard`), `tags` and `categories` (arrays of strings).
- **`list`**: `{ "total", "problems": [Problem] }`; `total` counts all matches, `problems` holds at most `--limit` of them.
- **`random`**: a Problem.
- **`show`**: a Problem with `limits` (`{ "timeMs", "memoryMb" }`, `null` before calibration) and `statement`, the Markdown sheet.
- **`test`**: `problem`, `language` (id: `odin`, `rust`, `python`, `cpp`, `haskell`, `ocaml`), `file` (the answer file name), `examples` (`true` with `--examples`), `verdict`, `text` (the plain text `whlah test` prints) and, by verdict:
  - `accepted`: `tests`, `maxMs`, `peakMb` (`null` when the backend cannot measure it);
  - `wrong-answer`: `test` (the failing test, from 1), `tests`, `input` (an object by parameter name), `expected` and `got` (the JSON values, whole, unlike `text`, which cuts them);
  - `time-limit`: `test`, `tests`, `limitMs`; `memory-limit`: `test`, `tests`, `limitMb`;
  - `runtime-error`: `test`, `tests`, `message`;
  - `compile-error`: `message` (the compiler's output, paths relative to the sources) and `location`, `{ "file", "line", "column" }` or `null` when the message names no position in the answer. `line` is a line of the answer file (the harness files have other names and are never reported); `column` is 1-based, `null` when the compiler gives none (Python);
  - `not-judged`: `checker`.
- **`history`**: a Problem with `limits` (from the latest attempt that has them) and `attempts`, oldest first, each `{ "at" (Unix seconds), "verdict", "language", "maxMs", "peakMb", "limitMs", "limitMb" }`; `null` where the run did not produce a value (old runs have no `language`).
- **`stats`**: `solved`, `total`, `byDifficulty` (`easy`, `medium`, `hard`) and `byCategory`, arrays of `{ "name", "solved", "total" }`; `byLanguage`, `{ "id", "name", "solved" }` for the languages with a solved problem; `attemptedNotSolved`, `{ "id", "title", "attempts" }`; `perDay`, one `{ "date" (`YYYY-MM-DD`, UTC), "solved" (problems first solved that day), "attempts" }` per day with an attempt, oldest first; `streak` (as in the text, ending today or yesterday) and `longestStreak`, in days.

`test --examples` runs only the tests marked `official` in `tests.json` (the examples of the statement), through the same build and backend; it saves nothing and adds nothing to the history, so a few examples never count as solving the problem. A problem without an official example is an error.

## Data layout

Everything is built locally into `~/.whlah` (`WHLAH_HOME` moves it); problem statements are never committed.

```
~/.whlah/data/
  index.json
  report.json
  problems/0001-two-sum/
    problem.json   metadata, signature, comparison mode, limits
    tests.json     inputs and expected outputs
    README.md      the problem sheet
```

The folder name is the id on four digits, then the slug. The downloaded dataset is kept in `~/.whlah/cache/`.

`index.json` holds `formatVersion` and `problems`, one entry per problem with `id`, `slug`, `title`, `difficulty`, `tags`, `categories` and `folder`. The dataset has no title, so the pipeline takes it from the doocs statement heading and rebuilds it from the slug only when doocs has none; `report.json` counts both in `titles` (`fromDoocs`, `fromSlug`). `report.json` lists the problems left out with the reason (`unconvertible`: unsupported types, no usable test, design problems that cannot be built) and, per problem, the tests dropped (`droppedTests`: values outside the neutral types, such as `None` where a list is expected, or infinite floats). The dataset's own spellings are read as their type: tuples as lists, integral floats (`32.0`) and numeric strings (`"16"`) as integers, and a parameter named with a capital (`A`) gets a lowercase name (`a`). Problems whose real input the values cannot describe (a cycle in 141, nodes shared by two lists in 160, hidden APIs in 278, 1242 and 2782, random links in 1485, and nodes of an input tree given as values in 236, 1379, 1602 and 1644, which the format has no type for) are in `unconvertible` with that reason, since their tests would all expect one output that any wrong answer returns. Every other problem whose tests (two or more) all expect the same output is listed in `constantOutput` with its id, slug, number of tests, the output and the reason: a known constant answer (877, where the first player always wins, and 2396, where no number is strictly palindromic) carries its explanation from `pipeline/.../unencodable.py`, any other one is marked `not explained` so its tests are checked.

**Powers in statements.** LeetCodeDataset flattened `10<sup>5</sup>` to `105`; the doocs README keeps the `<sup>`. Before anything reads a statement, `pipeline/.../exponents.py` locates each doocs superscript in the dataset statement by the text around it (whitespace and backticks ignored) and writes it back with a `^` (`10^5`, `-10^9`). A power is never guessed: a statement with a superscript that cannot be located stays as it is. A statement whose superscripts were all located is *confirmed*: every number left without `^` is a real number, so its constraint validator no longer reads `105` as 10^5 (the guess stays on for the others). A statement doocs does not confirm that still holds a number shaped like a lost power (`104`, `109`, `231`) is *doubtful*. `report.json` gives `exponents`: `statementsRestored`, `powersRestored`, `statementsConfirmed`, `statementsDoubtful` and `doubtful` (id, slug and the numbers). Counts cover every statement read, including those later left unconvertible. The doocs READMEs are fetched by every build, `--no-differential` included.

**Constraint validators.** Before the differential cleaning, the pipeline reads the Constraints section of each statement into a validator (`pipeline/.../constraints.py`), with no LLM and no network call; only the validator's checks are used, the statement text is never written to the repository. Each line it understands becomes a clause over the parameters: comparison chains (`1 <= nums.length <= 10^4`, `1 <= m, n <= 300`, with exponents lost by the statement's superscripts restored, so `104` reads as 10^4 and `231` as 2^31), definitions (`m == grid.length`, `edges[i] = [ai, bi]`, `The number of nodes in the list is n`), node counts and `Node.val` bounds, and sentences on characters (`consists of lowercase English letters`, `digits from '1' to '9'`, quoted symbols, `exactly one '*'`), allowed values (`is either 0 or 1`), order, uniqueness and parity, divisibility, sums (`The sum of nums does not exceed 10^5`), leading zeros, leading or trailing spaces, single spacing, permutations, membership (`c occurs in s`), balanced brackets, valid trees, binary search trees, tree depth, connected graphs, repeated edges (ordered pairs or not), self-loops and cycles, parity, powers of two, palindromes, coprime pairs, subsets and subsequences, `between a and b`, counts (`at least one word in s`, `exactly one '*'`), how often values appear, `HH:MM` times and `k divides n`. Sizes `n` and `m` that the statement never defines are the length (or rows and columns) of the only array parameter, unless the statement writes them as `2n` or `n + 1`. Names the statement defines around the constraints count too (`edges[i] = [ai, bi]`, `each element of edges is a pair [ui, vi]`, `nums of length n`, `an m x n matrix grid`), and `nums.length == n + 1` defines `n`. A trailing condition (`0 <= parent[i] < n for all i >= 1`) guards its chain, and `The answer fits in a 32-bit integer` is checked on the expected output. Index variables `i`, `j`, `k`, `r`, `c`, `u`, `d`, `row`, `col` range over every position (`arr[i] < arr[i + 1]` says nothing past the end); `sum(...)`, `min(...)` and `max(...)` of an indexed term aggregate over them. A clause that rejects an official example, or cannot be evaluated on one, is discarded, so every validator accepts every official example; a problem without official examples gets no validator. A test is dropped when it breaks a clause; official examples are never dropped and a clause that cannot be evaluated on a test does not reject it. `report.json` gives `withValidator`, `constraintsRejected` (tests dropped per problem, out of how many, first broken clause), `constraintsUnread` (problems without a validator and why: no Constraints section, no official example, no readable line), `constraintsDiscarded` (clauses an official example broke) and `constraintLines`: `total` and `unread` lines, `guarantees` (unread lines that state a semantic guarantee no generic parser can check: the validity of an expression, a tree or a graph, what the answer fits in, what the test cases are generated to satisfy), `unreadRate`, `unreadRateWithoutGuarantees` (guarantees left out of both counts) and `unreadByKind`, the count and lines of each kind: `guarantee`, `relation`, `graph`, `count`, `text`, `order` or `other`. A line counts as read when at least one of its clauses only names parameters or defined names; a line that only allows something (`may contain self-loops`) is read and checks nothing. Bounds whose superscript is ambiguous (`2n`, which is 2 * n or 2^n) are left unread on purpose.

**Hand-written validators.** When the parser builds no validator for a problem, the pipeline falls back on clauses written by hand for it in `pipeline/.../manual.py`, keyed by problem id. Each clause is a short label stating the rule in our own words (`1 <= nums.length <= 3 * 10**4`, `valid date between 1971 and 2100`) and a Python check of the inputs; they cover what the parser cannot read: formats (dates, clock times, IPv4 addresses, fractions, complex numbers), sentences (`exactly one value is repeated`, `edges form a valid tree`), constraints on sizes implied by another parameter (`nums.length == n + 1`) and problems whose examples do not parse. They follow the same rule as parsed clauses: one that rejects an official example is discarded. `report.json` counts them in `withManualValidator` (included in `withValidator`); `constraintsUnread` keeps only the problems with neither a parsed nor a hand-written validator, and `constraintsDiscarded` entries for hand-written clauses carry `"manual": true`. Some statements of the dataset carry the two characters `\r` before each line break; the dataset reader removes them, so that their examples and constraints parse like the others.

**Promises.** Some statements also guarantee something no bound expresses, often that a valid answer exists (a fair swap exists, half of `nums` is even, no garden has more than three paths, the tree is a binary search tree, the preorder and postorder come from one tree, the edges form a grid). Tests generated without that guarantee have no valid answer, and a checker rejects whatever a solution returns on them. `PROMISES` in `pipeline/.../manual.py` holds these clauses by problem id; they are added to the parsed or hand-written validator, or used alone, and follow the same rules (a clause rejecting an official example is discarded, with `"promise": true` in `constraintsDiscarded`). Other promises make the answer unique: the words are made of letters, digits and spaces (151), the tree is complete (222), the tree is well formed with unique values and holds `k` (742), `nums` is 1..n with one value repeated (645), `k` is within row `n` (779), one value fills half of `nums` (961), the parentheses are balanced (1190), `arr` is a progression missing one inner value (1228), the command is made of `G`, `()` and `(al)` (1678). Tests breaking them made the doocs solutions disagree, each answering what its algorithm happens to give.

**Broken official examples.** The dataset's statements lost their HTML tags, so the examples of 591 (Tag Validator), 616 and 758 (bold tags) no longer show their real inputs or outputs, the expected output of example 4 of 1730 does not match its grid, and the first row of example 2 of 999 has 7 squares instead of 8. Kept, such an example pins a wrong output that no solution reproduces, so no solution is trusted. `BROKEN` in `pipeline/.../examples.py` lists them with the reason, and they are not parsed; the dataset's own tests still cover those inputs.

**Values outside the promises.** Some statements promise that the test cases are generated so that the answer, or a product or sum on the way to it, fits in a 32-bit integer (377, 1352 and their design siblings). `pipeline/.../bounds.py` reads that sentence from the statement (never guessed) and drops the generated tests whose expected output has an integer outside the promised width; official examples are kept. Design tests are filtered the same way once generated, which covers the intermediate products of 1352. A promise about an input value is a clause of `PROMISES` (1844: no shift goes past `z`). `report.json` gives `outsidePromises`: `dropped` (per problem, tests dropped and out of how many) and `total`. Float answers are compared with an absolute tolerance, `10^-5` as the statements say, not a relative one: an average rounded to one decimal is Wrong Answer on 1491.

**Uniqueness promises.** Some statements promise a single valid answer ("Only one valid answer exists", "exactly one solution", "the answer is unique"), and their outputs are then compared without a checker, so a test with several valid answers rejects a correct solution that picks another one (a nested-loop Two Sum finds the first pair, a hash map the last), and the differential cleaning misses it when every reference solution uses the same algorithm. After the constraint validators, `pipeline/.../uniqueness.py` counts the valid answers of each test, capped at two, for the problems where a test can break the promise: Two Sum (1) and Two Sum II (167), 3Sum Closest (16), Minimum Window Substring (76), Gas Station (134), Top K Frequent Elements (347), K Closest Points to Origin (973, then compared `unordered` since only the order is free) and problem 2190. The other promised problems hold their promise by construction once the input has the shape the statement describes, so their counter checks that shape and gives none for a malformed test: 640 (an equation whose single solution is an integer), 669 (a binary search tree), 1047, 1209, 1520, 1544 and 1957 (the alphabet, and `k >= 2`), 1557 (an acyclic graph), 1632 (a rectangular matrix), 1720 and 2433 (integers), 1734 (a permutation of 1..n with n odd). A test with none or several valid answers is dropped; official examples are kept and counted. Without a promise in the statement, a counted problem whose tests have several answers keeps them and gets a `checker` mode instead. Promises without a counter are listed in `unchecked`; every promise of the current dataset has one. `report.json` gives `uniqueness`: `dropped` (tests dropped per problem, out of how many, official examples breaking the promise, the first dropped input and its number of valid answers), `total` (tests dropped in all) and `unchecked`. A problem left with no test is listed in `unconvertible`.

**Differential cleaning.** Every Python solution of two sources, doocs/leetcode (every Python3 block of its English README) and walkccc/LeetCode (MIT, every `<id>.py` and `<id>-<n>.py` of `solutions/`), each at a pinned revision with its archive checked against a SHA-256 before anything is written (`archive.py`), runs on every test in its own sandboxed process (`sandbox.py`: no network and a temporary working folder on both platforms, writes denied outside it on both (`sandbox-exec` on macOS, which also denies fork; on Linux bubblewrap when installed, else Landlock, and `RLIMIT_NPROC` limits processes), the isolation in use is printed on stderr at the first run, `RLIMIT_CPU`/`FSIZE`, 4 GB of memory by `RLIMIT_AS` on Linux or a resident-size watchdog on macOS, 120 s wall-clock; a killed run is a load error and the build goes on; without `sandbox-exec`, or `unshare` plus bubblewrap or Landlock, nothing runs), 2 s per test, with the names LeetCode's Python environment provides (the usual standard-library imports, `operator`, `string`, `random`, `copy`, `datetime` and `sortedcontainers`, with the built-in three-argument `pow` that `math` and `operator` would shadow). Arguments are passed by position, as LeetCode does, since doocs and walkccc sometimes name a parameter differently from the dataset. A solution is trusted when it passes all official examples, or most tests when there are none. A solution is trusted when it passes under the loosest mode of the return type (lists in any order, floats within the tolerance). A test is removed when a trusted solution crashes on it or fails it under the problem's comparison mode (with a `checker` mode, only crashes count); official examples are never removed, timeouts count for nothing, and a problem with no trusted solution keeps its tests. `report.json` gives `differentialRemoved` (tests removed per problem, first reason, trusted solutions) and `fewSolutions` (problems with fewer than two trusted solutions over both sources, with the number found and trusted; one trusted solution still cleans). walkccc is the second source and may add no regression: the comparison mode, the `failingSolutions`, and the limits of a problem doocs can calibrate come from doocs alone. A walkccc solution is used on a problem only if it loads, passes the official examples (or most tests), crashes on no test, and the mode is not `checker`. Together, the used walkccc solutions must keep at least 80 % of the tests that doocs alone keeps (`MIN_SECOND_KEPT`); otherwise walkccc is ignored on that problem. A test on which a used walkccc solution disagrees is removed with the reason "a second-source solution disagrees with the expected output". Every walkccc solution left out is in `walkcccExcluded` (per problem: `count` and, in `solutions`, its number among the problem's walkccc solutions from 1 and the reason). Results that are ordered iterables (dict views, generators, `map`, `itertools` objects) are read as lists, as LeetCode serializes them; sets and dicts are not. A problem left with no test is listed in `unconvertible`. Solutions can share an error with the expected output. Nothing is dropped silently.

**In-place problems.** The dataset's asserts of an in-place problem all expect `None`, so the pipeline computes the expected outputs (`pipeline/.../inplace.py`): the official examples state the mutated parameter, the first doocs solution that reproduces them exactly (or runs them without crashing, for Wiggle Sort and Wiggle Sort II, whose built-in checkers accept any valid order) is trusted, and its mutated parameter after the call becomes the expected output of every other test. Tests it crashes or times out on are dropped (`droppedTests`); the differential cleaning then checks the outputs against the other trusted solutions as for any problem. Without a trusted solution, or with `--no-differential`, the problem is in `unconvertible`.

**Limits.** The runs of the differential cleaning also time every kept test and measure the peak memory each solution adds to its process. Among the trusted solutions the one whose slowest kept test is fastest is the reference: `timeMs` is 3 times that time, `memoryMb` is 4 times its peak memory plus 6 times the size of `tests.json` (the compiled harness parses it into memory), rounded up to 64 MB. Time stays between 1000 ms and 10 s and memory between 256 MB and 1 GB; a solution that timed out or crashed on a kept test is not a reference, and a problem with no trusted solution gets 1000 ms and 256 MB. Python is slower than the compiled answers the runner judges, so these limits leave room for a correct answer.

## Normalized format

[`schema/problem.schema.json`](../schema/problem.schema.json) and [`schema/tests.schema.json`](../schema/tests.schema.json) are the reference (JSON Schema 2020-12). [`schema/examples/`](../schema/examples/) holds hand-written Two Sum, Reverse Linked List and LRU Cache, and `schema/tests/` checks them. Both files carry `"formatVersion": 1`, raised on any breaking change.

### problem.json

| Field | Content |
|---|---|
| `id`, `slug`, `title` | LeetCode number, title slug and title |
| `difficulty` | `easy`, `medium` or `hard` |
| `tags` | LeetCode topic tags from the dataset |
| `categories` | technique categories in kebab-case, derived from the dataset tags (`pipeline/.../categories.py`); at least one per problem, `ad-hoc` when no tag names a technique |
| `signature` | the neutral signature (below) |
| `comparison` | how outputs are compared (below) |
| `limits` | `timeMs` per test case, `memoryMb` peak for the process running the tests; calibrated by the pipeline from the trusted Python reference solutions (see below), the defaults (1000 ms, 256 MB) when none can be measured |

### Neutral types

| Type | JSON encoding | Notes |
|---|---|---|
| `int` | integer | 64-bit signed |
| `float` | number | 64-bit |
| `bool` | `true` / `false` | |
| `string` | string | a Python `str`, also used for single characters |
| `list<T>` | array of `T` | nested at most three levels (`list<list<list<int>>>`) |
| `ListNode` | array of the node values, `[]` for an empty list | values are `int` |
| `TreeNode` | level-order array with `null` gaps, as LeetCode writes it (`[3,9,20,null,null,15,7]`), `[]` for an empty tree | no leading or trailing `null` |
| `void` | `null` | return type only |

`ListNode` and `TreeNode` may appear inside lists (`list<ListNode>`). Types with no encoding yet (graph `Node`, lists with a random pointer, nested-integer interfaces) are not convertible: the pipeline reports them instead of guessing.

### Signatures

A **function** problem has a `name` (as LeetCode spells it, `twoSum`), `params` (name and type, in call order) and `returns`:

```json
{ "kind": "function", "name": "twoSum",
  "params": [{ "name": "nums", "type": "list<int>" }, { "name": "target", "type": "int" }],
  "returns": "list<int>" }
```

An **in-place** problem (`rotate(nums)`) sets `mutates` to a parameter name and returns `void`; the expected output is that parameter's value after the call. Problems that both return and mutate (Remove Duplicates) need a custom checker.

A **design** problem has a `className`, `constructor.params` and `methods`, each with `name`, `params` and `returns`.

LeetCodeDataset holds no design problem: the pipeline builds them from doocs alone (`pipeline/.../design.py`), for each doocs README the dataset lacks whose Python solution carries LeetCode's "object will be instantiated and called as such" comment. That comment names the class and its public methods, the annotations of a doocs solution give their types, and the statement (turned from HTML into text, powers written `10^4`) gives the metadata, the sheet and the official examples. The other tests are generated: sequences of one to 500 calls (fewer when the statement says "At most N calls"), whose arguments follow the `lo <= name <= hi` ranges of the constraints (or the values of the examples when there is none) and reuse values already drawn so that keys are found and words repeat. Every doocs solution that reproduces the official examples runs them in the sandbox, call by call; a call on which one crashes, times out or disagrees with the others is left out, which also drops the calls that break a precondition of the statement (`pop` on an empty stack). Problems left out are in `unconvertible` with the reason: random outputs no solution reproduces, a codec or iterator not driven by a call sequence, a type the format lacks. `report.json` gives under `design` the number converted, the generated tests kept and, per problem, its tests; a design problem with a single trusted solution is also in `fewSolutions`. Class and method names keep LeetCode's spelling, so a few are not camelCase (`matrix3D`, `Front`).

### tests.json

`problemId` and `kind` (`function` or `design`) repeat the problem's id and signature kind, so the file can be read alone. `tests` holds at least one test, each with:

- `input`: for a function, one entry per parameter keyed by its name (`{"nums": [2,7,11,15], "target": 9}`); for a design problem, LeetCode's encoding: `operations` (the class name, then method names) and `arguments` (one array per operation).
- `output`: the return value, the mutated parameter for in-place problems, or for design problems one entry per operation, `null` for the constructor and `void` methods.
- `official` (default `false`): `true` for the examples of the statement, the only tests known to come from LeetCode.

JSON Schema checks each file alone. That every value matches its declared type, every parameter is present and design operations line up with their arguments spans both files; `schema/tests` checks it for the examples, and the pipeline must check it for every problem it writes.

### Comparison modes

The CLI compares outputs, the same way for every language.

| `mode` | Extra field | Rule |
|---|---|---|
| `exact` | | values equal, lists in order |
| `unordered` | `levels` (1 to 3), `ordered` (0 or 1, default 0) | `levels` list levels may come in any order, below `ordered` outer levels that keep theirs: `levels` 1 for Two Sum's indices, 2 for Group Anagrams and 3Sum (every triplet is a set too), `ordered` 1 with `levels` 1 for Find the Difference of Two Arrays (a pair of lists, each in any order, the pair keeping its order) |
| `float` | `tolerance` | each float matches when `abs(actual - expected) <= tolerance` (absolute, as statements give it), everything else exact |
| `checker` | `checker` (kebab-case name) | a custom checker built into the CLI (`cli/src/checkers.rs`) judges the output from the input, for problems with several valid answers; where the statement asks for an optimum (longest, fewest, largest sum) or says when no answer exists, it reads the optimal size or value, or the "no answer" case, from the expected output |

For design problems the mode applies to each operation's output.

**Detection.** The pipeline chooses the mode of each problem (`pipeline/src/whlah_pipeline/comparison.py`):
- a return type holding a float gets `float` with tolerance `1e-5`;
- a problem listed in `IMPLIED_CHECKERS` with its reason gets `checker`: its statement does not say so, but several answers are valid (Longest Palindromic Substring, where several substrings can share the longest length, and 2334, whose "Return the size of any such subarray" the wording below misses);
- a problem listed in `REVIEWED` gets the mode decided by hand, listed with its reason in [`comparison-review.md`](comparison-review.md): the phrase is about the input (950's deck), not the answer, or it frees the order of the inner lists too (15, 77, 1192) or of an inner level only (2215, 1489, 366), or the statement accepts several answers without saying so (1030, 379, 3313, 162, 800);
- otherwise a statement accepting several answers ("return any permutation", "return any of them", "any valid answer", "any of them will be accepted") gets `checker`, named after the slug; tolerance wording ("answers within 10^-5 ... will be accepted"), "return true if any ..." and an example's "[4,9] is also accepted" do not count;
- otherwise, of `exact` and `unordered` 1 up to the list depth of the return type, the strictest mode under which the trusted solutions fail as few tests as under the loosest one wins; a statement freeing the order of the answer ("in any order", "in any arbitrary order", "the order ... does not matter") rules out `exact`, unless the sentence is about what the solver does or receives ("You can order the deck in any order you want", "tasks can be completed in any order"). The tests still failing are bad tests, left to the differential cleaning;
- trusted solutions giving different outputs on at least 2 tests and 5% of them, or solutions that run the official examples without crashing while none reproduces them, also mean `checker`.

`report.json` gives `comparisonModes` (problems per mode), `needsChecker` (problems with a `checker` mode and why; their checkers belong to the CLI) and `failingSolutions` (problems where some doocs solutions, untrusted ones included, still fail a kept test under the chosen mode, timeouts aside). Each entry gives `count` and, in `solutions`, one entry per failing solution: its number among the problem's doocs solutions (from 1), the number of kept tests it fails, the first failing `input`, its `kind` (`wrong` with `expected` and `got`, or `crash` with `error`) and how many tests it timed out on (`timeouts`); inputs and outputs longer than 300 characters of JSON are cut.

The CLI has no Python, so `pipeline outputs` runs every doocs solution of each `checker` problem on its kept tests and saves what they return in `<data>/checker-outputs.json`; the ignored CLI test `doocs_solutions_pass_the_checkers` then requires every built-in checker to accept every one of them, and the expected output of every test. An empty Python block of a doocs page (premium problems) is no solution; the two checker problems left without one (411 and 751) are checked on their expected outputs only. Every `checker` problem of the catalogue has a built-in checker: the 73 whose statement accepts any valid answer, and 8 where the doocs solution reproduces no example because the statement allows other answers without saying "any" (balanced trees of 108 and 109, any nearest leaf of 742, any stamp sequence of 936, any alternation of 1417, any matrix of 1605, any maximum split of 2178, frequencies in any order of 3063), plus the two of `IMPLIED_CHECKERS` (5 and 2334). The other problems once flagged by disagreeing solutions or unreproduced examples were fixed in the data instead (promises and broken examples above), so none is dropped. A problem whose checker is not built in gets a "Not judged" verdict and is hidden by `list` and `random` unless `--all`.
