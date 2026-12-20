# Roadmap

The task breakdown of WeHaveLeetcodeAtHome. Every agent picks a task here, works only on it in a session of its own, and updates its status in its own pull request.

Last updated: 2026-12-20.

States: ⬜ to do, 🔄 in progress, ✅ done, ✂️ cut.

## Milestones
| # | Milestone | Done when | Status |
|---|-----------|-----------|--------|
| M1 | Normalized, cleaned data (`feature/data`) | `uv run pipeline build` produces every problem in the normalized format, and every accepted doocs solution passes the cleaned tests | ✅ |
| M2 | CLI catalogue (`feature/cli`) | `whlah fetch`, `search`, `random`, `show` and `clean` work on the full catalogue, from any folder | ⬜ |
| M3 | Odin adapter and runner (`feature/odin-runner`) | `whlah open 1` then `whlah test 1` with a correct Odin Two Sum prints Accepted, and wrong, slow, memory-hungry, crashing and non-compiling variants get the matching verdict; `close` then `open` restores the code; `stats` reports it | ✅ |
| M4 | Reliable judge (`feature/judge`) | A correct solution is never rejected: every problem in the catalogue gets a real verdict, answers with several valid forms are accepted, memory is judged per test, and no test can be passed by a constant answer; `clean` and `reset` never delete outside a real whlah home; the code is under the MIT license |✅ |
| M5 | Every trusted solution passes (`feature/doocs-agreement`) | `failingSolutions` in `report.json` is empty after a full `whlah fetch`: each of the 42 problems is fixed, or a solution or problem is excluded with its reason in the report | ⬜ |

## M1 — Normalized, cleaned data
Feature branch: `feature/data`.

| # | Task | Component | Depends on | Branch | Files | Done when | Status |
|---|------|-----------|------------|--------|-------|-----------|--------|
| 1.1 | Define the normalized format: neutral signature types, comparison modes, limits, tests (hard) | schema | — | `feat/data-schema` | `schema/`, `docs/architecture.md` | Hand-written Two Sum, Reverse Linked List and LRU Cache examples validate against the schemas in a test | ✅ |
| 1.2 | Pipeline scaffold: download LeetCodeDataset and convert it (signature from Python annotations, JSON tests, `index.json`); add the pipeline CI job | pipeline | 1.1 | `feat/data-convert` | `pipeline/`, `.github/workflows/ci.yml` | `uv run pipeline build --limit 50` writes 50 problem folders that validate against the schemas; unconvertible problems are listed in a report, not dropped silently | ✅ |
| 1.3 | Parse the official examples from each statement and add them as reference tests | pipeline | 1.2 | `feat/data-examples` | `pipeline/` | Two Sum's three examples appear in its tests, flagged as official; the share of problems with parsed examples is printed | ✅ |
| 1.4 | Differential cleaning: run every doocs Python solution on every test, drop tests where an accepted solution crashes or disagrees | pipeline | 1.2 | `feat/data-differential` | `pipeline/` | Two Sum's `target = -8` test is dropped; a report gives tests removed per problem and problems without enough solutions | ✅ |
| 1.5 | Detect comparison modes (any order, float tolerance, multiple valid answers) and write custom checkers where needed (hard) | pipeline | 1.4 | `feat/data-comparison` | `pipeline/`, `schema/` | Every doocs solution of the "any order" problems passes; the list of problems needing a custom checker is in the report | ✅ |
| 1.6 | Technique categories for each problem (dynamic programming, two pointers, BFS/DFS, greedy, heap, binary search…) | pipeline | 1.2 | `feat/data-categories` | `pipeline/` | Every problem in `index.json` has at least one category; 30 sampled problems are checked by hand in the PR | ✅ |
| 1.7 | Constraint validators written ahead of time, with no LLM API: parse each statement's Constraints section into a validator at build time (lengths, value ranges, sizes), checked against the official examples; drop rejected tests (hard) | pipeline | 1.3, 1.4 | `feat/data-validators` | `pipeline/` | The parser builds a validator for most problems; every validator accepts every official example; a report gives tests rejected per problem and the problems the parser could not read; no API key and no network call | ✅ |
| 1.8 | Hand-written validators, hardcoded in `pipeline/` by the agent, for the problems the 1.7 parser could not read; checked against the official examples (hard) | pipeline | 1.7 | `feat/data-validators-manual` | `pipeline/` | Every converted problem has a validator (generated or hand-written) or is listed in the report with the reason; every validator accepts every official example; no statement text is committed | ✅ |

## M2 — CLI catalogue
Feature branch: `feature/cli`.

| # | Task | Component | Depends on | Branch | Files | Done when | Status |
|---|------|-----------|------------|--------|-------|-----------|--------|
| 2.1 | CLI scaffold, the `~/.whlah` home folder (`WHLAH_HOME` overrides it), `whlah fetch` running the pipeline into `~/.whlah/data/`, loading `index.json`; add the CLI CI job | cli | 1.2 | `feat/cli-fetch` | `cli/`, `.github/workflows/ci.yml` | `whlah fetch` on a clean machine builds `~/.whlah/data/` and works from any folder; `cargo test` covers index loading and `WHLAH_HOME` | ✅ |
| 2.2 | `whlah search` (tag, category, difficulty, text) and `whlah random` | cli | 2.1 | `feat/cli-search` | `cli/` | `whlah search --tag dp --difficulty medium` lists matching problems; `whlah random --difficulty easy` prints one; tests cover the filters | ✅ |
| 2.3 | Markdown sheet generation and `whlah show <n>` opening it in `$VISUAL` / `$EDITOR` | cli, pipeline | 2.1 | `feat/cli-show` | `cli/`, `pipeline/` | `whlah show 1` opens `~/.whlah/data/problems/0001-two-sum/README.md` with title, difficulty, categories, statement, examples and constraints | ✅ |
| 2.4 | `whlah clean` empties build files and caches; `whlah clean --all` also removes `~/.whlah/data/`; `whlah reset` deletes everything in `~/.whlah`, saved code, history and stats included, after the user types `reset` (or with `--yes`) | cli | 2.1 | `feat/cli-clean` | `cli/` | Tests show `clean` keeps `data/`, `solutions/` and `history/`; `clean --all` keeps `solutions/` and `history/`; `reset` refuses without confirmation and empties `~/.whlah` with it; nothing outside `WHLAH_HOME` is ever deleted | ✅ |

## M3 — Odin adapter and runner
Feature branch: `feature/odin-runner`.

| # | Task | Component | Depends on | Branch | Files | Done when | Status |
|---|------|-----------|------------|--------|-------|-----------|--------|
| 3.1 | Odin adapter: neutral signature to Odin (procedures, `ListNode` / `TreeNode` structs, design problems) and `whlah open <n>` creating the starter file (hard) | odin, cli | 2.1 | `feat/odin-runner-init` | `adapters/odin/`, `cli/` | `whlah open 1` creates only `0001-two-sum.odin` in the current folder (no `src/`, no `main`, no project files); generated files for 100 sampled problems, including list, tree and design ones, pass `odin check` once assembled with the harness | ✅ |
| 3.2 | Odin harness: read normalized JSON tests, call the solution, write JSON outputs; add the Odin CI job | odin | 3.1 | `feat/odin-runner-harness` | `adapters/odin/`, `.github/workflows/ci.yml` | The reference Two Sum, Reverse Linked List and LRU Cache in Odin produce the expected outputs on their tests | ✅ |
| 3.3 | Docker image and `whlah test <n>`: assemble the harness, `main` and a copy of the answer file in a hidden build folder (`~/.whlah/build/<n>/`, answer mounted read-only in Docker), compile, run every test with no network and bounded CPU and memory, compare outputs, print verdicts | odin, cli | 3.2 | `feat/odin-runner-test` | `adapters/odin/`, `cli/` | The user's folder holds only the answer file after a run; correct, wrong, slow, memory-hungry, crashing and non-compiling Two Sum variants get Accepted, Wrong Answer (with input, expected, got), TLE, MLE, Runtime Error and Compile Error | ✅ |
| 3.4 | Calibrate time and memory limits per problem from the reference solution | pipeline, cli | 3.3 | `feat/odin-runner-limits` | `pipeline/`, `cli/` | Every problem has limits in `problem.json`; reference Odin solutions for 20 sampled problems pass within them | ✅ |
| 3.5 | `whlah test <n> --local`: same tests without a container, approximate limits | cli | 3.3 | `feat/odin-runner-local` | `cli/` | `whlah test 1 --local` gives the same verdicts as Docker on the six Two Sum variants, without starting a container, using the same hidden build folder | ✅ |
| 3.6 | Saved answers: every `whlah test` saves the latest code to `~/.whlah/solutions/odin/` and a dated copy with its verdict to `~/.whlah/history/<n>/`; `whlah open <n>` restores the latest saved version (keeps a differing local file and warns); `whlah close <n>` saves then removes the file from the current folder | cli | 3.3 | `feat/odin-runner-saves` | `cli/` | Tests: `open`, edit, `test`, `close`, `open` again gives back the edited code; a local file that differs from the save is never overwritten; each `test` adds one history copy and one `runs.jsonl` line | ✅ |
| 3.7 | `whlah stats`: solved problems by difficulty and category, attempted but unsolved, day streak; `whlah stats <n>`: attempt history with verdict, time, memory and percentage of the limits on the worst test | cli | 3.4, 3.6 | `feat/odin-runner-stats` | `cli/` | With a fixture history, `stats` prints the right counts per difficulty and category and `stats 1` shows each attempt with its percentage of the time and memory limits | ✅ |

## M4 — Reliable judge
Feature branch: `feature/judge`. Fixes from the 2026-12-20 project audit (`~/Obsidian/Projets/WeHaveLeetcodeAtHome/Audit.md`).

| # | Task | Component | Depends on | Branch | Files | Done when | Status |
|---|------|-----------|------------|--------|-------|-----------|--------|
| 4.1 | `clean` and `reset` delete only inside a real whlah home: `fetch` writes a marker file in `WHLAH_HOME`, `clean` and `reset` require it and compare canonicalized paths | cli | — | `fix/judge-home-guard` | `cli/` | Tests: with `WHLAH_HOME` pointing at a folder without the marker (e.g. a fake `~/Documents`), at `$HOME`, at `$HOME/../<user>` or at a symlink to `$HOME`, `clean`, `clean --all` and `reset --yes` refuse and delete nothing; a home made by `fetch` still works | ✅ |
| 4.2 | Per-test memory in the Odin harness: one heap per test (freed memory reused within the test), released between tests, memory measured per test | odin, cli | — | `fix/judge-memory` | `adapters/odin/`, `cli/` | A Two Sum variant that allocates 8 MB per call is Accepted in Docker and with `--local`; the memory-hungry variant still gets Memory Limit Exceeded in both; a variant that makes and deletes 1 GB per call, 1 MB alive, is Accepted | ✅ |
| 4.3 | Several valid answers: check the uniqueness each statement promises ("Only one valid answer exists", "exactly one solution") on every test, drop the tests that break it, and switch problems with no such promise to `unordered` or a checker (hard) | pipeline | — | `fix/judge-unique-answer` | `pipeline/` | Two Sum's 31 tests with several valid pairs are dropped; a nested-loop Two Sum is Accepted; `report.json` gives the tests dropped per problem and the total | ✅ |
| 4.4 | Problems whose answer cannot be encoded (cycles, shared nodes: 141, 160 and the like) are rejected at conversion instead of getting constant expected outputs | pipeline | — | `fix/judge-unencodable` | `pipeline/` | 141 and 160 are in `unconvertible` with the reason; a scan of the catalogue lists no other problem whose tests all expect the same output, or each one left is explained in the report (`constantOutput`: 877 and 2396) | ✅ |
| 4.5 | `checker` problems never crash `whlah test`: until their checker exists they get a clear "Not judged" verdict, the code is saved and recorded, and `search` / `random` hide them unless `--all` | cli | — | `fix/judge-not-judged` | `cli/` | `whlah test 89` saves the code, adds a history entry and explains why it is not judged; `search` shows problem 89 only with `--all` | ✅ |
| 4.6 | Built-in checkers, by family, for the "any valid answer" problems (topological orders, constructions that respect a property, valid balanced trees, strings that follow rules…), first half of the 73 (hard) | cli, pipeline | 4.5 | `feat/judge-checkers-1` | `cli/src/compare.rs`, `cli/`, `pipeline/` | Each checker has unit tests with valid and invalid answers; every doocs solution of the problems it covers is Accepted; the problems covered move from "Not judged" to judged | ✅ |
| 4.7 | Built-in checkers for the rest of the 73 "any valid answer" problems (hard) | cli, pipeline | 4.6 | `feat/judge-checkers-2` | `cli/src/compare.rs`, `cli/`, `pipeline/` | Same as 4.6 for the remaining problems; none of the 73 is left "Not judged" | ✅ |
| 4.8 | The 21 other `needsChecker` problems (no solution reproduces the examples, or trusted solutions disagree): find why and fix the data, write a checker, or drop the problem with its reason in the report (hard) | pipeline, cli | 4.7 | `fix/judge-divergent` | `pipeline/`, `cli/` | No problem in the catalogue is left "Not judged"; each one dropped is in `report.json` with its reason | ✅ |
| 4.9 | MIT license: add a `LICENSE` file (MIT, year 2026, copyright holder = the repository owner's name as in the git author of the first commit) and replace the README's "To be decided" License section | repo | — | `docs/judge-license` | `LICENSE`, `README.md` | `LICENSE` holds the standard MIT text; GitHub shows the repository as MIT; the README License section says MIT and links to `LICENSE` | ✅ |

## M5 — Every trusted solution passes
Feature branch: `feature/doocs-agreement`. After M4, 42 problems still have a doocs solution that fails the cleaned tests (`failingSolutions` in `report.json`, which gives no reason).

| # | Task | Component | Depends on | Branch | Files | Done when | Status |
|---|------|-----------|------------|--------|-------|-----------|--------|
| 5.1 | Record why each doocs solution fails (wrong answer with the failing input, crash, timeout) in `failingSolutions`, then fix the first half of the problems: 5, 29, 365, 777, 803, 848, 912, 999, 1000, 1170, 1185, 1370, 1462, 1808, 1922, 1930, 2014, 2086, 2182, 2272, 2309. For each, find the cause and fix it at the right place: several valid answers (unordered mode or a built-in checker), a wrong or out-of-constraint test (validator or drop), a doocs solution that is itself wrong or too slow (exclude that solution with its reason), or a problem that cannot be judged (drop it with its reason) (hard) | pipeline, cli | — | `fix/doocs-agreement-1` | `pipeline/`, `cli/` | After a full build, none of these 21 problems is in `failingSolutions`; each fix has a test; every solution or problem excluded is listed in `report.json` with its reason | ✅ |
| 5.2 | Same for the second half: 2325, 2334, 2370, 2383, 2435, 2490, 2573, 2842, 2865, 2930, 3081, 3106, 3120, 3121, 3170, 3266, 3324, 3366, 3376, 3445, 3474 (hard) | pipeline, cli | 5.1 | `fix/doocs-agreement-2` | `pipeline/`, `cli/` | After a full build, `failingSolutions` is empty; each fix has a test; every exclusion is in `report.json` with its reason | ⬜ |

## Later
- Editor integration for `show`: VS Code tab next to the code, Neovim floating or split window.
- More solution languages, each as a new adapter.
- Problems published after May 2025 (vault idea 5).
