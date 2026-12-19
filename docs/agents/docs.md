# Documentation

Read when your task changes behavior, setup, architecture, environment variables, folders or a public API, or edits the README. Docs are updated **in the same pull request as the change**; a PR that changes behavior without its docs is incomplete and the reviewer flags it.

| If your change... | Update |
|---|---|
| adds or changes a user-facing feature or CLI command | README: *Usage* |
| changes the architecture, a component, a data flow or the normalized format | README: *How it works* diagram, `docs/architecture.md`, and `schema/` |
| changes setup, commands, dependencies or prerequisites | README: *Getting started*, and the commands in `CLAUDE.md` |
| adds or renames an environment variable | `.env.example` |
| adds, moves or removes a top-level folder | README: *Project structure* |
| changes a public function, API route or contract interface | its docstring, and `docs/api.md` if it exists |
| finishes or drops a planned item | README: *Roadmap* |

- English, professional tone, no secrets, nothing the code does not actually do; never describe a feature before it works.
- Docs go in the same commit or in a `docs(<scope>): ...` commit on the same branch; architecture notes that do not fit the README go in `docs/`, diagrams in Mermaid.

## README structure

1. Title and one-line pitch, badges if relevant.
2. **Why**: what is wrong with the existing LeetCode test data and what this project fixes.
3. **Usage**: the `whlah` commands with a short example each.
4. **How it works**: components, normalized format and runner, with a Mermaid diagram.
5. **Getting started**: prerequisites (Rust, Python with uv, Docker, Odin) and setup that works in under 5 minutes on a clean machine, including `whlah fetch`.
6. **Project structure**: short tree of the main folders.
7. **Data and licensing**: where the data comes from, that problem statements are never committed, and the licences involved.
8. **Roadmap**: what comes next (more languages, editor integrations).
9. **License**.

Concise and factual: no marketing superlatives, no emoji in headings, no claim the code does not support.
