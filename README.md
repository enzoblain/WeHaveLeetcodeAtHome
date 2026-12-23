# WeHaveLeetcodeAtHome

> A local LeetCode in the terminal: cleaned test data, Markdown problem sheets, ready-to-fill solution files and a sandboxed runner that judges correctness, time and memory.

**Status: early development.** Every command in the usage table below works, in six solution languages: Odin, Python, Rust, C++, Haskell and OCaml. See the [roadmap](docs/roadmap.md).

## Why

LeetCode keeps its test cases hidden. The best public dataset, [LeetCodeDataset](https://huggingface.co/datasets/newfacade/LeetCodeDataset), has about 2,900 Python problems with around 100 tests each, but its tests are generated: some inputs break the problem's constraints, answers that may come in any order are compared exactly, and everything is Python-only. A correct LeetCode solution can fail them, and a far too slow one can pass them, because the tests are small.

This project cleans those tests, stores every problem in one language-neutral format, and adds a CLI to browse problems, start a solution and run it in a sandbox.

## Usage

| Command | What it does |
|---|---|
| `whlah fetch [--limit N]` | Build the local problem data into `~/.whlah/data/` (runs the pipeline; `--limit` converts only N problems). Example: `whlah fetch --limit 50` |
| `whlah list two sum`, `whlah ls -d medium -t dp -n 10` | Find problems by words of the title, slug or number (positional `QUERY`) and filter with `-d/--difficulty` (easy, medium, hard), `-t/--tag` (`dp` = dynamic-programming), `-c/--category` (a wrong value suggests the closest one) and `-n/--limit`; filters combine. The count goes to stderr. `--json` prints one JSON object instead (also on `random`, `show`, `test`, `stats` and `history`, for editors; the shapes are in [`docs/architecture.md`](docs/architecture.md)). Problems that accept any valid answer are judged by a checker built into the CLI; those whose checker is not built in yet are hidden unless `-a/--all` (`random` too); `whlah test` saves them and says "Not judged" |
| `whlah random -d easy --open --py` | Pick a random problem, with the same filters as `list`; `--open` with a language flag opens it at once |
| `whlah show <problem>` | Print the problem statement, through `$PAGER` (else `less -R`) on a terminal. Every command that takes a problem accepts its number or its slug (`1` or `two-sum`; an unknown slug suggests the closest ones). `--edit` (`-e`) opens it in `$VISUAL` or `$EDITOR` instead. Example: `whlah show two-sum --edit` |
| `whlah open <problem> [--py]` | Create the Odin starter file (`0001-two-sum.odin`) in the current folder, with the procedure to fill in; if you saved an answer before, it is restored instead. An existing file is never overwritten; one that differs from your last save is kept with a warning. `open`, `save`, `close` and `test` take a language flag, or `-l/--lang <LANG>` (`--lang py` is `--py`): `--odin`, `--rust`, `--py` (`--python`), `--cpp`, `--hs` (`--haskell`) or `--ocaml`; Odin, Python (`adapters/python/README.md`), Rust (`adapters/rust/README.md`), C++ (`adapters/cpp/README.md`), Haskell (`adapters/haskell/README.md`) and OCaml (`adapters/ocaml/README.md`) are available: all six languages. Without a flag the language of the answer in the folder is used (for `open` with no answer there: that of your latest save, else Odin); answers to one problem in two languages in the same folder are an error that names the flags to choose from. Example: `whlah open 1 --py` |
| `whlah save <problem>` | Save your answer to `~/.whlah/solutions/<language>/` and add a dated copy to `~/.whlah/history/<n>/`, but keep the file in the current folder. Example: `whlah save two-sum --py` |
| `whlah close <problem>` | Like `save`, then remove the file from the current folder. Every `close` also adds a dated copy to `~/.whlah/history/<n>/`, so no earlier version is ever overwritten. An answer that is the saved file itself, or a link to it, is refused by `test`, `save` and `close`, since copying a file onto itself would empty it. Example: `whlah close 1 --cpp` |
| `whlah test <problem>` | Compile `0001-two-sum.odin` from the current folder and run its tests in a Docker container (no network, bounded CPU and memory), stopping at the first wrong, slow or crashing one, then print the verdict: Accepted, Wrong Answer (with input, expected and got), Time Limit Exceeded, Memory Limit Exceeded (measured for each test, or a program killed for taking far more), Runtime Error or Compile Error (a compiler still running after 60 seconds is stopped and gives a Compile Error that names the time limit). A test that never ends is stopped soon after its limit (one second more); starting the container and the program and reading the tests are not counted, in time or memory, and one of them taking more than 60 seconds is an error, never a Time Limit. Needs Docker running; the first run builds the image. `whlah test <problem> --local` skips the container and uses the toolchain of the language on your machine (`odin`, `python3` for Python answers, `rustc` for Rust answers, `c++` for C++ answers, `ghc` for Haskell answers, `ocamlopt` for OCaml answers): the answer runs in its own process group with CPU, memory and process limits and the whole group is killed when it ends, but nothing else isolates it, and the time and memory limits are approximate. Files go to a folder of `~/.whlah/build/` made for that run, never to your folder, so two runs of one problem can overlap; exit status 0 only when Accepted. `--examples` runs only the official examples of the statement and records nothing; `--json` prints the verdict as JSON, with the line and column of a compile error in your answer file. An answer that ends the program by itself (`exit`, `os._exit`, `std::process::exit`, `exitWith`, `Stdlib.exit`, `os.exit`) gets a Runtime Error naming its exit status. What your answer prints is not judged: it is shown only with a Runtime Error. Every run saves your code to `~/.whlah/solutions/<language>/` (the answer it replaces is kept as a `previous` dated copy in the history when none holds it yet), adds a dated copy with its verdict to `~/.whlah/history/<n>/` and one line naming the language to `~/.whlah/history/<n>/runs.jsonl`; the dated copies keep the extension of their language. Example: `whlah test two-sum --py --local` |
| `whlah clean [--data]` | Empty build files and caches (with `--data`, also the problem data) and remove the Docker images whlah built, old versions included, and no other image; your answers and history are kept. Example: `whlah clean --data` |
| `whlah reset [-y]` | Delete everything in `~/.whlah`, saved answers and history included; asks you to type `reset` unless `-y/--yes`. `clean` and `reset` refuse a folder that `whlah fetch` has not marked (`.whlah-home`) or that contains your own home folder; `whlah fetch` does not mark a folder that already holds files, so in an older home create the marker yourself (`touch ~/.whlah/.whlah-home`, or under `$WHLAH_HOME`); `open`, `save`, `close`, `test` and the other commands need no marker and work in it unchanged. Example: `whlah reset -y` |
| `whlah stats` | Overall progress: problems solved out of the catalogue by difficulty and category, the problems solved in each language, attempted but unsolved problems, and the day streak (UTC days in a row, ending today or yesterday, with at least one `whlah test`). Reads `~/.whlah/history/`. Example: `whlah stats` |
| `whlah history <problem>` (alias `log`) | Every attempt of that problem with its verdict, and for accepted runs the time and memory of the worst test with their percentage of the problem's limits. Memory is that of the answer alone, without the tests: Odin and Python from the resident size of the process, Rust with a counting allocator, C++ with a counting `operator new`, Haskell from the RTS statistics and OCaml from the `Gc` statistics, in Docker and with `--local`. Example: `whlah log 1` |
| `whlah completions <shell>` | Print a completion script for `bash`, `zsh` or `fish`. Example: `whlah completions zsh > ~/.zfunc/_whlah` |

### Global options and exit codes

`--color auto|always|never` (default `auto`: colors only on a terminal, and not when `NO_COLOR` is set) colors the verdicts and errors. `whlah completions bash|zsh|fish` prints a completion script. Every command's `--help` ends with examples.

| Exit code | Meaning |
|---|---|
| 0 | Success, or the answer is Accepted |
| 1 | Any other verdict (`whlah test`) |
| 2 | Usage or system error |
| 3 | `whlah test` printed its verdict but could not record it (a warning follows on stderr) |
| 130, 143 | Interrupted by SIGINT (Ctrl-C) or SIGTERM: the answer's processes and its container are stopped and the attempt is not recorded (SIGHUP gives 129) |

### Neovim

`editors/nvim/` is a Neovim plugin (0.10 or later) that wraps the binary: `:Whlah open 1 py` opens the statement beside your answer, `:Whlah test` judges it without freezing the editor and shows the verdict, `:Whlah history` diffs your attempts, `:Whlah stats` draws your progress. Add the folder to your runtime path (`vim.opt.runtimepath:append("<checkout>/editors/nvim")`) or point lazy.nvim at it with `dir`. Install, options, commands and keymaps are in [`editors/nvim/README.md`](editors/nvim/README.md) and, once `:helptags` has run, `:help whlah`.

## What a verdict guarantees

- **Wrong answers are caught on cleaned tests.** Tests that break the statement's constraints or promises are dropped, answers that may come in any order are compared without order, answers where order matters are compared exactly, and problems with several valid answers are judged by a checker built into the CLI. A problem whose checker is not built in yet is never judged: `whlah test` says "Not judged".
- **Too slow is caught on large inputs.** For most function problems whose constraints allow it, the build adds a few generated tests near the stated maximum (random, sorted, all equal, alternating, all distinct), checked by the constraint validator, with expected outputs that several trusted solutions agree on. They run after the small tests, so a wrong idea still fails on a short, readable test. The time limit of a test is calibrated on the slowest trusted solution (Python) within twice the fastest one, with a margin, times a small factor for Python and Haskell; the memory limit is calibrated on the leanest trusted solution, with a margin. An answer too slow for the stated sizes gets Time Limit Exceeded, in Docker and with `--local`.
- **Accepted is not LeetCode's Accepted.** The tests are generated, not LeetCode's hidden ones, so a wrong answer can slip through on an input nobody generated, and an answer that is slow only on an adversarial shape the generators do not produce can be accepted. Limits are calibrated against a Python reference on your machine, not against LeetCode's servers, so a time near the limit is a hint, not a proof. A large input starts at 90% of the stated length (smaller when the validator rejects it) and holds at most 120,000 generated values, so for the biggest bounds it stays below the maximum.
- **Design problems and some function problems have no large input**: design problems (classes driven by a list of calls), and function problems with no constraint validator, no stated bound of 10^4 or more, no trusted solution fast enough, trusted solutions that disagree, or no generator for a parameter type. On those, only the small tests run, so a quadratic answer can be Accepted.

To see whether a problem has a large input, look for `large.json.gz` in its folder: `ls ~/.whlah/data/problems/0053-maximum-subarray/`. After `whlah fetch`, `~/.whlah/data/report.json` lists them under `largeTests`: `eligible`, `covered` and `share` count the problems with a stated size of 10^4 or more, and `uncovered` gives each other one with its reason. Example: `jq '.largeTests.uncovered[] | select(.id == 1)' ~/.whlah/data/report.json`. The format and generation rules are in [`docs/architecture.md`](docs/architecture.md#largejsongz).

## How it works

```mermaid
flowchart LR
  DS[LeetCodeDataset] --> P[pipeline: convert, clean, categorize]
  P --> D[(~/.whlah/data: problem.json, tests.json, README.md)]
  D --> C[whlah CLI]
  C --> A[language adapter: stub and harness]
  A --> R[Docker runner]
  R --> C
```

Every problem has a language-neutral signature and JSON tests. Outputs are compared in one place, the CLI. Each solution language only needs an adapter that writes the stub and the harness. Six languages have one: see [Languages](#languages). The format is defined by the JSON Schemas in `schema/` and described in [docs/architecture.md](docs/architecture.md).

## Languages

| Language | Flag | Docker image pins | Toolchain for `--local` |
|---|---|---|---|
| Odin | `--odin` | Odin `dev-2026-09` on Debian bookworm | `odin` |
| Python | `--py` (`--python`) | Python 3.13 | `python3` (3.9 or newer; `sortedcontainers` and LeetCode's ready-made names such as `deque` and `inf` need no install or import) |
| Rust | `--rust` | Rust 1.92 | `rustc` |
| C++ | `--cpp` | GCC 14.3.0 (`-std=c++20 -O2`) | a C++20 compiler (`c++`) |
| Haskell | `--hs` (`--haskell`) | GHC 9.10.3 | GHC 9.4 or later (`ghc`) |
| OCaml | `--ocaml` | OCaml 5.3 with flambda | OCaml 5.2 or later (`ocamlopt`) |

Each image is built on demand from the Dockerfile in `adapters/<language>/`, from a base image pinned by digest. Docker is the default backend. `--local` needs only the toolchain of the language you test, not Docker. Each language's conventions are in `adapters/<language>/README.md`.

## Getting started

Prerequisites: Rust, Python with [uv](https://docs.astral.sh/uv/), Docker, and for `--local` the toolchain of each language you use (see [Languages](#languages)).

`whlah fetch` runs the pipeline for you from any folder: from `cli/`, `cargo install --path .` then `whlah fetch`. It needs [uv](https://docs.astral.sh/uv/) and finds the pipeline in the checkout the binary was built from (`WHLAH_PIPELINE` points elsewhere). `WHLAH_HOME` moves `~/.whlah`; `fetch` marks that folder as a whlah home only when it is empty, missing or already marked, and refuses any other (an older home from before the marker is refused too: add the marker with `touch`, see `whlah reset` above, or point `WHLAH_HOME` at a new folder). The pipeline also runs on its own: from `pipeline/`, `uv run pipeline build --limit 50` downloads LeetCodeDataset (once, into `~/.whlah/cache/`; both of its files are pinned by revision and checked against a SHA-256, and a cache of another revision is downloaded again) and writes 50 problems, `index.json` and `report.json` into `~/.whlah/data/`. Without `--limit` it converts everything. It drops the tests that break the Constraints section of the statement, read into a validator at build time without any network call (on the current dataset it reads all but 599 of its 9,471 lines: 6.3 % unread, or 4.6 % once the 175 lines that state a semantic guarantee no generic parser can check, such as "s is a valid expression", are set apart; `report.json` lists every unread line by kind), and those with several valid answers when the statement promises only one, then runs the Python solutions of [doocs/leetcode](https://github.com/doocs/leetcode) and [walkccc/LeetCode](https://github.com/walkccc/LeetCode) (MIT; each downloaded once into `~/.whlah/cache/doocs/` and `~/.whlah/cache/walkccc/`, pinned by commit and checked against a SHA-256) on every test and removes the tests on which a trusted solution crashes or disagrees (a walkccc solution is used only where it adds no regression, see `docs/architecture.md`); `--no-differential` skips this step. Those solutions are code from the internet, so each run is confined as far as the platform allows. On both macOS and Linux: no network, a throwaway working folder, and limits on CPU time (150 s), size of each file (16 MB), memory (4 GB, polled from outside on macOS) and wall-clock time. Writes are denied outside that folder on both: by `sandbox-exec` on macOS, which also denies forking, and on Linux by bubblewrap when installed, else Landlock (kernel 6.2 or newer); the build prints which one it uses. On Linux a solution can still fork up to 256 processes (a limit shared with all your processes); a run that cannot be isolated is refused. This is a guard against runaway or careless code on macOS (`sandbox-exec`) and Linux (`unshare`, which must be allowed to create namespaces, plus bubblewrap or Landlock), not a security boundary against a determined attacker: the pinned, checksummed download is what keeps the code trusted. The checksums cover the bytes of each download (LeetCodeDataset, doocs and walkccc), not the code they contain: they show it is the pinned one, not that it is harmless. Windows is not supported. The same runs calibrate the limits written to each `problem.json`: 3 times the slowest test of the slowest trusted Python solution within twice the fastest one for time (1 to 10 seconds; a much slower solution is another idea and sets nothing), 4 times the peak memory of the leanest trusted solution plus room for the parsed tests for memory (256 MB to 1 GB); problems without a trusted solution get 1000 ms and 256 MB.

## Project structure

```
cli/              the whlah CLI (Rust)
pipeline/         data conversion and cleaning (Python)
adapters/odin/    Odin stub, harness and Docker image
adapters/python/  Python starter, harness and Docker image
adapters/rust/    Rust starter, harness and Docker image
adapters/cpp/     C++ starter, harness and Docker image
adapters/haskell/ Haskell starter, harness and Docker image
adapters/ocaml/   OCaml starter, harness and Docker image
schema/           JSON Schemas of the normalized format
editors/nvim/     Neovim plugin (:Whlah, problem layout, judging, stats)
docs/             architecture, roadmap, contributor rules
```

## Data and licensing

Problem data comes from LeetCodeDataset (Apache-2.0) and is built on your machine by `whlah fetch` into `~/.whlah` (set `WHLAH_HOME` to move it). Your folder only ever holds your answer files. Problem statements belong to LeetCode and are never committed to this repository. The build also downloads, but never commits or redistributes, the solutions of doocs/leetcode (CC BY-SA 4.0) and walkccc/LeetCode (MIT), used only to check the tests.

## Roadmap

See [docs/roadmap.md](docs/roadmap.md). The six languages and the Neovim plugin are done; ideas for later are at its end.

## License

Released under the [MIT License](LICENSE).
