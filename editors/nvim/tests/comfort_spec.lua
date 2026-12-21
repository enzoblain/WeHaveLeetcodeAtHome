-- Comfort tests: statusline, timer and keymaps, on a session built by the fake binary.
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local function fake_binary()
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir, "p")
  local bin = dir .. "/whlah"
  vim.fn.writefile({
    "#!/bin/sh",
    'case "$1" in',
    '  show) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"statement":"# Two Sum"}\' ;;',
    '  open) echo "starter" > "0001-two-sum.py" ;;',
    "esac",
  }, bin)
  vim.fn.setfperm(bin, "rwxr-xr-x")
  return bin, dir
end

-- Timers and banked time live in the module: start each test from a fresh one.
local function fresh()
  package.loaded["whlah.comfort"] = nil
end

--- Open the layout and fake the clock; returns the session and a function moving the clock.
local function open_layout(opts, keep)
  if not keep then
    fresh()
  end
  local bin, dir = fake_binary()
  require("whlah").setup(vim.tbl_extend("force", { binary = bin, work_dir = dir .. "/work" }, opts or {}))
  local comfort = require("whlah.comfort")
  local clock = 1000
  comfort.now = function()
    return clock
  end
  vim.cmd("Whlah open 1 py")
  assert(vim.wait(5000, function()
    return require("whlah.layout").session() ~= nil
  end, 20), "layout did not open")
  return require("whlah.layout").session(), function(seconds)
    clock = clock + seconds
  end
end

local function cleanup()
  while #vim.api.nvim_list_tabpages() > 1 do
    vim.cmd("tabclose!")
  end
  require("whlah.comfort").tick()
end

return {
  statusline_is_empty_outside_a_problem = function()
    eq(require("whlah").statusline(), "")
  end,

  statusline_has_problem_language_and_verdict = function()
    local s = open_layout()
    s.verdict = "accepted"
    local text = require("whlah").statusline()
    assert(text:find("1. Two Sum", 1, true), text)
    assert(text:find("py", 1, true), text)
    assert(text:find("accepted", 1, true), text)
    local bar = require("whlah.comfort").winbar()
    assert(bar:find("WhlahAccepted", 1, true), bar)
    assert(vim.wo[s.answer_win].winbar:find("whlah.comfort", 1, true))
    cleanup()
  end,

  timer_counts_while_the_layout_is_open = function()
    local s, advance = open_layout()
    local comfort = require("whlah.comfort")
    eq((comfort.time_text(s.tab)), "00:00")
    advance(75)
    eq((comfort.time_text(s.tab)), "01:15")
    assert(require("whlah").statusline():find("01:15", 1, true))
    cleanup()
    eq((comfort.time_text(s.tab)), nil)
  end,

  time_spent_is_kept_when_the_problem_is_reopened = function()
    local s, advance = open_layout()
    advance(60)
    cleanup()
    local s2, advance2 = open_layout(nil, true)
    eq((require("whlah.comfort").time_text(s2.tab)), "01:00")
    advance2(5)
    eq((require("whlah.comfort").time_text(s2.tab)), "01:05")
    assert(s ~= s2)
    cleanup()
  end,

  time_box_warns_once_and_marks_over = function()
    local s, advance = open_layout({ time_box = 1 })
    local comfort = require("whlah.comfort")
    local notes = {}
    local notify = vim.notify
    vim.notify = function(msg)
      table.insert(notes, msg)
    end
    eq((comfort.time_text(s.tab)), "00:00/01:00")
    advance(61)
    comfort.tick()
    comfort.tick()
    vim.notify = notify
    eq(#notes, 1)
    local _, over = comfort.time_text(s.tab)
    eq(over, true)
    assert(comfort.winbar():find("WhlahTimerOver", 1, true))
    cleanup()
  end,

  timer_command_sets_and_clears_the_box = function()
    local s = open_layout()
    local comfort = require("whlah.comfort")
    comfort.command({ "timer", "10" })
    eq((comfort.time_text(s.tab)), "00:00/10:00")
    comfort.command({ "timer", "off" })
    eq((comfort.time_text(s.tab)), "00:00")
    cleanup()
  end,

  default_keymaps_have_descriptions = function()
    require("whlah").setup()
    local map = vim.fn.maparg("<leader>lt", "n", false, true)
    eq(map.desc, "whlah: Judge the answer")
    assert(map.rhs:find("Whlah test", 1, true))
    for _, k in ipairs(require("whlah.comfort").default_keymaps) do
      assert(vim.fn.maparg(k[1], "n", false, true).desc, k[1])
    end
  end,

  default_keymaps_can_be_turned_off = function()
    require("whlah").setup()
    assert(vim.fn.maparg("<leader>lt", "n") ~= "")
    require("whlah").setup({ default_keymaps = false })
    eq(vim.fn.maparg("<leader>lt", "n"), "")
  end,

  keymaps_are_declared_to_which_key = function()
    local groups = {}
    package.loaded["which-key"] = {
      add = function(specs)
        vim.list_extend(groups, specs)
      end,
    }
    require("whlah").setup()
    package.loaded["which-key"] = nil
    eq(groups, { { "<leader>l", group = "whlah" } })
  end,

  highlights_survive_a_colorscheme_change = function()
    vim.cmd("highlight clear WhlahTimer")
    vim.api.nvim_exec_autocmds("ColorScheme", {})
    eq(vim.api.nvim_get_hl(0, { name = "WhlahTimer", link = true }).link, "Comment")
    eq(vim.api.nvim_get_hl(0, { name = "WhlahAccepted", link = true }).link, "DiagnosticOk")
  end,
}
