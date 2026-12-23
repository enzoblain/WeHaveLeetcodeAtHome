# WeHaveLeetcodeAtHome

A local LeetCode in the terminal: cleaned tests, problem sheets, solution stubs and a Docker runner.

Personal project built on a cleaned LeetCodeDataset. Solution languages: Odin, Python, Rust, C++, Haskell and OCaml.

## Project context

- **Project note** (Obsidian vault, in French): `~/Obsidian/Projets/WeHaveLeetcodeAtHome/Projet.md`. Goal, scope, normalized format, plan, decision log. When your work decides something about scope, stack, architecture or way of working, add a French line to its decision log (`- YYYY-MM-DD — décision — raison`, with the PR number) and update the part of the plan it changes. It is outside the repository: nothing to commit.
- **Roadmap**: [`docs/roadmap.md`](docs/roadmap.md), the task breakdown. Work only on your task; update its row in your own pull request.
- **Detailed rules**, read only when your task needs them:

| Read | When your task... |
|---|---|
| [`docs/agents/secrets.md`](docs/agents/secrets.md) | touches config, environment variables, keys or LLM API calls |
| [`docs/agents/docs.md`](docs/agents/docs.md) | changes behavior, setup, architecture, env vars, folders or a public API (it says which doc to update), or edits the README |
| [`docs/agents/branches.md`](docs/agents/branches.md) | creates a branch, opens or merges a pull request |
| [`docs/agents/hygiene.md`](docs/agents/hygiene.md) | adds files, dependencies or folders, or before opening a pull request |
| [`docs/agents/review.md`](docs/agents/review.md) | is a review, or needs one |

## One task per session

- A session handles **exactly one task**: a roadmap row, a review or an audit. A session started by the pilot (`/pilot`) has its task confirmed; otherwise propose the next ⬜ task whose dependencies are ✅ and wait for confirmation.
- Read this file, the project note, the roadmap, and only what the task needs.
- Work outside the task (another feature, a bug elsewhere) goes to a new session: say so and hand it off. Review fixes for this task are part of it.
- **End** once the pull request is open and its checks have run; do not start the next task. Report: PR number, CI result, what was done, how it was tested, anything uncertain. Without the pilot, suggest `/pilot` for the next task.
- Nothing lives only in the conversation: what the next session needs goes in the PR body, the roadmap row or the decision log.
- Parallel sessions on one machine each use their own git worktree.

## Repository layout

| Folder | Role | Language |
|---|---|---|
| `cli/` | the `whlah` CLI, output comparison | Rust (cargo) |
| `pipeline/` | builds, cleans and categorizes the data | Python (uv) |
| `adapters/odin/` | stub, JSON harness, Docker image | Odin |
| `adapters/python/` | starter, JSON harness, Docker image | Python |
| `adapters/rust/` | starter, JSON harness, Docker image | Rust |
| `adapters/cpp/` | starter, JSON harness, Docker image | C++ |
| `adapters/haskell/` | starter, JSON harness, Docker image | Haskell |
| `adapters/ocaml/` | starter, JSON harness, Docker image | OCaml |
| `schema/` | `problem.json` and `tests.json` schemas, the contract | JSON Schema |

- **Normalized format**: one language-neutral signature and JSON tests per problem; outputs are compared only in the CLI. A new language is an adapter plus a `Language` description in `cli/src/language.rs`, never a data change. A `schema/` change updates pipeline and CLI in the same pull request.
- **Never commit problem statements** (public repository): data lives in `~/.whlah/data/`, built locally by `whlah fetch`; builds in a folder per run of `~/.whlah/build/`.
- Commit scope = the folder: `feat(cli): ...`, `fix(pipeline): ...`, `feat(odin): ...` (likewise `python`, `rust`, `cpp`, `haskell`, `ocaml`), `feat(schema): ...`; `docs`, `ci`, `repo` for cross-cutting changes.

## Stack and commands

Each component's first task creates it and writes its commands here. `cli/`: `cargo audit` (CI job `audit`: known vulnerabilities in `Cargo.lock`), `cargo test`, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`; `cargo test -- --ignored` also runs `odin check` on generated Odin files, builds and runs the Odin reference solutions (21 of them also run through Docker or the local compiler against the calibrated limits), runs the Two Sum variants through Docker, runs plausible wrong outputs (`wrong_answers.rs`: input unchanged, lists swapped, order ignored, one element dropped, duplicated or altered) against every unordered, float and checker problem of the catalogue, judges a correct and a wrong LRU Cache of the catalogue, judges fast and slow Python answers to 3, 53, 84, 121, 128 and 239 and quadratic C++ answers to 53, 84, 121 and 239 on their large tests (`adapters/python/large/`, `adapters/cpp/large/`: the slow ones must get Time Limit Exceeded), judges in Docker the first doocs Python solution of a fixed random sample of 400 problems (at most 4 refused, each listed with its reason in `SAMPLE_REFUSALS` of `cli/src/runner.rs`), runs an answer that does nothing over every test of the 8 problems with the largest tests in each language (`<lang>_largest_of_the_sampled_catalogue_*`: loading them must take none of the answer's time or memory), checks the harness times the doocs Python answers to 3317, 1655 and 2528 within 1.5 times of a bare call (`adapters/python/timing/`), and does the same for the Python, Rust, C++, Haskell and OCaml adapters (needs `odin`, `python3`, `rustc`, `c++`, `ghc`, `ocamlopt`, Docker running and data built by `whlah fetch`; add `--skip sampled_catalogue --skip reference_solutions_pass --skip doocs_solutions_pass_the_checkers --skip lru_cache_from_the_catalogue --skip no_wrong_output_is_accepted_in_the_catalogue --skip python_references_from_the_catalogue --skip rust_references_from_the_catalogue --skip cpp_references_from_the_catalogue --skip haskell_references_from_the_catalogue --skip ocaml_references_from_the_catalogue` to run without data); `doocs_solutions_pass_the_checkers` needs `uv run pipeline outputs` first. Each adapter's tests are the ones of `cli/` filtered by its name, which is what its CI job runs: `cargo test --all-targets <lang> -- --ignored --skip sampled_catalogue --skip <lang>_references_from_the_catalogue` with `<lang>` one of `python`, `rust`, `cpp`, `haskell`, `ocaml` (the Odin ones are the other ignored tests); they need that language's toolchain and Docker (OCaml: run under `opam exec --`). `pipeline/`: `uv run pytest`, `uv run pipeline outputs` (saves the doocs outputs of the checker problems for the CLI test), `uv run ruff check .`, `uv run ruff format --check .`. `schema/`: the same three uv commands, which check the schemas against `schema/examples/`. `editors/nvim/`: `nvim --headless -u NONE -l tests/run.lua` from that folder; `tests/real_binary_spec.lua` drives the real `whlah` with `--local` in Python on a throwaway home, and prints `SKIP` unless `WHLAH_TEST_BINARY` holds the path of a built binary (`cargo build` in `cli/`, then `WHLAH_TEST_BINARY=../../cli/target/debug/whlah`); CI always sets it. On macOS, CI runs `cargo test --all-targets`, `cargo test --all-targets -- --ignored python rust cpp --skip in_docker --skip docker_memory --skip sampled_catalogue --skip from_the_catalogue` (no Docker, no data) and the pipeline's `uv run pytest`.

## Rules

### Language

Everything in the repository is in **English**: code, identifiers, comments, commits, docs, README, issues, pull requests. Talking to the user (chat, questions, reports) is always in **French**.

### Commits

[Conventional Commits](https://www.conventionalcommits.org/), enforced by `.githooks/commit-msg`: `<type>(<scope>): <subject>`, types `feat fix docs style refactor perf test build ci chore revert`, imperative lowercase subject, no trailing period, 72 characters max. One logical change per commit; every commit builds. Never `--no-verify`: if a hook blocks by mistake, tell the user.

### Branches and pull requests

**Never commit or push to `main`** (the hooks block it). Work is organised by feature; full rules in [`docs/agents/branches.md`](docs/agents/branches.md), read before any branch or pull request.
- Each feature (a roadmap milestone) has a branch `feature/<name>` from `main`; nobody commits on it directly.
- Each task gets a branch `<type>/<name>-<task>` from its feature branch and a pull request back to it, squash-merged once CI passes and no blocking review finding is left.
- A feature reaches `main` only when finished, in one squash pull request reviewed in full by a separate agent.
- A request that serves no open feature starts a new feature branch and its roadmap rows.
- Merging is autonomous when these conditions hold; never merge when they do not.

**CI.** Every pull request must pass the `ci` check before merging. Never disable a job, skip a test or loosen a lint rule to make it pass; fix the cause or tell the user.

### Process level

This project runs at the **light** level.

**`light`**: one branch and one pull request per feature (a feature too big for one session is split into tasks sharing its branch; the last one opens the PR). A separate review is required only for PRs touching secrets, auth, payments, transactions or smart contracts, or changing more than about 300 lines. Review comments do not block the merge; blocking findings must be fixed. `/project-audit` reviews the whole project when asked.


### Always

- No secret in code, tests, docs, comments, commits or logs: environment variables only, listed in `.env.example`. If one is committed or exposed, stop and tell the user at once.
- Comments explain why, not what; no commented-out code, no vague `TODO`; public functions have a docstring.
- Docs are updated in the same pull request as the change (`docs/agents/docs.md` says which).
- No scratch files, dead code or template leftovers.
