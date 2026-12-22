# whlah.nvim

Neovim front end of [WeHaveLeetcodeAtHome](../../README.md): pick a problem, read its statement next to your answer, judge it without leaving the editor, browse your attempts and your statistics. Everything runs through the `whlah` binary; the plugin never touches the data itself.

Requires Neovim 0.10 or later (for `vim.system`), the `whlah` binary on your `PATH` (`cargo install --path cli` from the repository) and the data built once with `whlah fetch`. Judging needs Docker, or with `--local` the toolchain of the language. `:checkhealth whlah` tells you what is missing.

## Install

With [lazy.nvim](https://github.com/folke/lazy.nvim), the plugin lives in the `editors/nvim` subfolder of the repository, so point `dir` at your checkout:

```lua
{
  dir = "~/Projects/WeHaveLeetcodeAtHome/editors/nvim",
  name = "whlah.nvim",
  cmd = "Whlah",
  opts = {
    default_language = "py",
  },
}
```

With a plain path, no plugin manager:

```lua
vim.opt.runtimepath:append("~/Projects/WeHaveLeetcodeAtHome/editors/nvim")
require("whlah").setup({ default_language = "py" })
```

`setup()` is optional: `:Whlah` works without it. To use `:help whlah`, run `:helptags ALL` once (lazy.nvim does it for you) or `:helptags ~/Projects/WeHaveLeetcodeAtHome/editors/nvim/doc` with a plain path.

## Options

`setup()` takes these, shown with their defaults:

```lua
require("whlah").setup({
  binary = "whlah",           -- path or name of the executable
  default_language = nil,     -- language `open` uses when none is given: odin, rust, py, cpp, hs, ocaml
  layout = { statement = "left", width = 0.5 }, -- side of the statement and its share of the tab
  work_dir = nil,             -- where answer files are created (default: Neovim's state folder)
  picker = "auto",            -- "float", "select" (vim.ui.select) or "auto"
  test_on_save = false,       -- run :Whlah test each time the answer is written
  keymaps = {},               -- extra mappings: { ["<leader>lx"] = "test --local" }
  default_keymaps = true,     -- define the <leader>l mappings
  time_box = nil,             -- minutes after which a problem's timer turns red
})
```

## Commands

`:Whlah <command>` completes the commands, the problem numbers and slugs of your catalogue, and the languages. A problem is a number or a slug; a language is written as a bare word (`py`) or `--lang py`.

| Command | What it does |
|---|---|
| `:Whlah open <problem> [lang]` | Opens a tab: the statement on one side, your answer on the other |
| `:Whlah random [lang]` | Opens a random problem (filters of `whlah random` apply) |
| `:Whlah daily` | Opens the daily problem |
| `:Whlah list [filters]` | Picker over the catalogue, with the statement as preview |
| `:Whlah hints` | Shows the tags of the current problem, hidden until asked |
| `:Whlah lang <lang>` | Switches the answer to another language (refused while a test runs) |
| `:Whlah test [--local]` | Judges the answer and shows the verdict |
| `:Whlah examples [--local]` | Judges only the official examples |
| `:Whlah history` | Lists the attempts of the problem; choosing one opens a diff |
| `:Whlah save` | Saves the answer as an attempt |
| `:Whlah close` | Saves and closes the problem |
| `:Whlah reset` | Deletes everything in your whlah home (`~/.whlah`, or `WHLAH_HOME`: the prompt names the real folder; data, saved answers, history), only after a confirmation |
| `:Whlah timer [minutes\|off]` | Shows the time spent, or sets or removes the time box |
| `:Whlah stats` | Opens the statistics tab |
| `:Whlah show`, `clean`, `fetch`, `completions` | Passed to the binary; its output is shown as a notification |

Closing the problem tab saves the answer. The plugin writes the answer file before `close`, `save`, `test` and `lang`; if that write fails it shows an error and stops, and the answer buffer is never deleted while it has unsaved changes. Runs use Docker unless you pass `--local`.

A verdict opens in the tab of its problem. If another tab is in front when the test ends, you keep the focus: a notification tells the verdict, and its windows open when you go back to the problem. `:Whlah close` is refused while a test runs, and when `whlah close` fails the tab and the answer stay open. In the diff of a Wrong Answer, long values are shortened to the part around the first difference, whose index the verdict gives.

## Keymaps

With `default_keymaps = true`, these normal-mode mappings exist (and are declared as the group `whlah` to [which-key](https://github.com/folke/which-key.nvim) when it is installed):

| Key | Command |
|---|---|
| `<leader>lo` | `:Whlah open` |
| `<leader>ll` | `:Whlah list` |
| `<leader>lr` | `:Whlah random` |
| `<leader>ld` | `:Whlah daily` |
| `<leader>lt` | `:Whlah test` |
| `<leader>le` | `:Whlah examples` |
| `<leader>lw` | `:Whlah save` |
| `<leader>lq` | `:Whlah close` |
| `<leader>lh` | `:Whlah history` |
| `<leader>li` | `:Whlah hints` |
| `<leader>ls` | `:Whlah stats` |
| `<leader>lT` | `:Whlah timer` |

Set `default_keymaps = false` to define none, and add your own with `keymaps = { ["<leader>lx"] = "test --local" }`.

Inside the plugin's windows: `q` closes the stats tab, the verdict float and the diff tab (the float also closes on `<Esc>`); in the picker `<CR>` opens the problem under the cursor and `q` or `<Esc>` leaves.

## Statusline

`require("whlah").statusline()` returns the problem, language, last verdict and time spent, or an empty string outside a problem tab:

```lua
vim.o.statusline = "%f %= %{v:lua.require('whlah').statusline()}"
```

## What it looks like

The problem tab:

```
 1. Two Sum · Easy · 1000 ms · 256 MB        │ py · Accepted · 04:12
┌─────────────────────────────────────────────┬───────────────────────────────────┐
│ Given an array of integers `nums` and an   │ class Solution:                   │
│ integer `target`, return the indices of     │     def twoSum(self, nums, target):│
│ the two numbers that add up to `target`.    │         ...                       │
│                                             │                                   │
│ Example 1: ...                              │                                   │
└─────────────────────────────────────────────┴───────────────────────────────────┘
```

The verdict, in a floating window (green for Accepted, red otherwise):

```
┌ Accepted ──────────────┐
│ 57 / 57 tests          │
│ 31 ms · 14.2 MB        │
└────────────────────────┘
```

The stats tab (`q` closes it):

```
 Solved 42

 Easy    ██████████░░░░░░░░░░  20
 Medium  ████████░░░░░░░░░░░░  16
 Hard    ██░░░░░░░░░░░░░░░░░░   6

 Last 52 weeks
 ░░▒░░▓░░░▒░░░░▓▓░░░▒░░ ...

 Streak 3 days (longest 9)   ▁▂▅▇▃▁▁▂
```

The exact figures depend on your data; the layout is drawn with highlight groups (`WhlahEasy`, `WhlahMedium`, `WhlahHard`, `WhlahAccepted`, `WhlahRejected`, `WhlahBar`, `WhlahHeat0` to `WhlahHeat4`, `WhlahTimer`...) that link to the diagnostic groups of your colorscheme; override them with `:highlight`.

## Tests

From this folder: `nvim --headless -u NONE -l tests/run.lua`. The tests that drive the real `whlah` are skipped, with a `SKIP` line, unless `WHLAH_TEST_BINARY` holds the path of a built binary: run `cargo build` in `cli/`, then add `WHLAH_TEST_BINARY=../../cli/target/debug/whlah` in front of the command (they need `python3`).
