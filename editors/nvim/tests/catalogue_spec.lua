-- Catalogue tests run against a fake `whlah` script, so they need no data, Docker or compiler.
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local function fake_binary()
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir, "p")
  local bin = dir .. "/whlah"
  vim.fn.writefile({
    "#!/bin/sh",
    'echo "$@" >> "' .. dir .. '/calls"',
    'case "$1" in',
    '  list) echo \'{"total":2,"problems":[{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[]},{"id":4,"slug":"median-of-two-sorted-arrays","title":"Median of Two Sorted Arrays","difficulty":"hard","tags":[],"categories":[]}]}\' ;;',
    '  show) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"limits":{"timeMs":1000,"memoryMb":256},"statement":"# Two Sum\\n\\nFind **two** numbers."}\' ;;',
    "  open)",
    '    echo "def twoSum(): pass" > "0001-two-sum.py" ;;',
    "  close) rm -f 0001-two-sum.py ;;",
    "esac",
  }, bin)
  vim.fn.setfperm(bin, "rwxr-xr-x")
  vim.env.WHLAH_HOME = dir .. "/home"
  require("whlah").setup({ binary = bin, work_dir = dir .. "/work", picker = "select" })
  return dir
end

local function calls(dir)
  return vim.fn.filereadable(dir .. "/calls") == 1 and vim.fn.readfile(dir .. "/calls") or {}
end

local function wait(cond, msg)
  assert(vim.wait(5000, cond, 20), msg or "timeout")
end

local function cleanup()
  while #vim.api.nvim_list_tabpages() > 1 do
    vim.cmd("tabclose!")
  end
end

--- Replace `vim.ui.select` for one test, recording what it is offered and choosing `pick`.
local function stub_select(pick)
  local seen = {}
  local original = vim.ui.select
  vim.ui.select = function(items, opts, on_choice)
    seen.items, seen.lines = items, vim.tbl_map(opts.format_item, items)
    on_choice(items[pick])
  end
  return seen, function()
    vim.ui.select = original
  end
end

local function open_problem(dir)
  vim.cmd("Whlah open two-sum --py")
  wait(function()
    return #vim.api.nvim_list_tabpages() > 1
  end, "no tab; calls " .. vim.inspect(calls(dir)))
end

local function write_history(dir)
  local h = dir .. "/home/history/1"
  vim.fn.mkdir(h, "p")
  vim.fn.writefile({ "def twoSum(): return 1" }, h .. "/20240101-100000-000-wrong-answer.py")
  vim.fn.writefile({ "def twoSum(): return 2" }, h .. "/20240102-100000-000-accepted.py")
  vim.fn.writefile({ "x = 1" }, h .. "/20240102-100000-000-accepted.ml")
end

return {
  list_forwards_filters_and_opens_the_choice = function()
    local dir = fake_binary()
    local seen, restore = stub_select(1)
    vim.cmd("Whlah list -d easy two --py")
    wait(function()
      return #vim.api.nvim_list_tabpages() > 1
    end, "no tab; calls " .. vim.inspect(calls(dir)))
    restore()
    eq(calls(dir)[1], "list -d easy two --json")
    eq(#seen.items, 2)
    assert(seen.lines[1]:find("Two Sum", 1, true) and seen.lines[1]:find("easy", 1, true), seen.lines[1])
    assert(vim.tbl_contains(calls(dir), "open 1 --lang py"), vim.inspect(calls(dir)))
    cleanup()
  end,

  float_picker_colors_difficulty_and_previews_the_statement = function()
    local dir = fake_binary()
    require("whlah.config").options.picker = "float"
    vim.cmd("Whlah list")
    wait(function()
      return vim.bo.buftype == "nofile" and #vim.api.nvim_list_wins() == 3
    end, "no float; calls " .. vim.inspect(calls(dir)))
    local buf = vim.api.nvim_get_current_buf()
    local marks = vim.api.nvim_buf_get_extmarks(buf, -1, 0, -1, { details = true })
    local groups = vim.tbl_map(function(m)
      return m[4].hl_group
    end, marks)
    eq(groups, { "WhlahEasy", "WhlahHard" })
    local preview
    for _, w in ipairs(vim.api.nvim_list_wins()) do
      if vim.api.nvim_win_get_buf(w) ~= buf and vim.api.nvim_win_get_config(w).relative ~= "" then
        preview = vim.api.nvim_win_get_buf(w)
      end
    end
    wait(function()
      return table.concat(vim.api.nvim_buf_get_lines(preview, 0, -1, false), "\n"):find("Find **two** numbers.", 1, true)
    end, "no preview")
    vim.api.nvim_feedkeys(vim.keycode("<CR>"), "x", false)
    wait(function()
      return #vim.api.nvim_list_tabpages() > 1
    end, "choice did not open the layout")
    cleanup()
  end,

  history_choice_opens_a_diff_with_the_answer = function()
    local dir = fake_binary()
    open_problem(dir)
    write_history(dir)
    local seen, restore = stub_select(1)
    vim.cmd("Whlah history")
    restore()
    -- newest first, and only the answer's language
    eq(#seen.items, 2)
    assert(seen.lines[1]:find("accepted", 1, true), seen.lines[1])
    local diffing = vim.tbl_filter(function(w)
      return vim.wo[w].diff
    end, vim.api.nvim_tabpage_list_wins(0))
    eq(#diffing, 2)
    local old = vim.tbl_filter(function(w)
      return vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(w)):find("whlah://history", 1, true)
    end, diffing)[1]
    eq(vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(old), 0, -1, false), { "def twoSum(): return 2" })
    vim.api.nvim_win_close(old, true)
    for _, w in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      eq(vim.wo[w].diff, false)
    end
    cleanup()
  end,

  choosing_the_same_attempt_twice_reuses_its_buffer = function()
    local dir = fake_binary()
    open_problem(dir)
    write_history(dir)
    for _ = 1, 2 do
      local _, restore = stub_select(1)
      vim.cmd("Whlah history")
      restore()
    end
    local s = require("whlah.layout").session()
    local old = vim.tbl_filter(function(w)
      return vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(w)):find("whlah://history", 1, true)
    end, vim.api.nvim_tabpage_list_wins(0))
    eq(#old, 1, "one window per attempt")
    eq(s.diff_win, old[1])
    cleanup()
  end,

  history_without_a_problem_or_attempt_only_warns = function()
    local dir = fake_binary()
    vim.cmd("Whlah history")
    open_problem(dir)
    local seen, restore = stub_select(1)
    vim.cmd("Whlah history")
    restore()
    eq(seen.items, nil)
    cleanup()
  end,

  save_and_close_use_the_binary = function()
    local dir = fake_binary()
    open_problem(dir)
    vim.cmd("Whlah save")
    wait(function()
      return vim.tbl_contains(calls(dir), "save 1 --lang py")
    end, vim.inspect(calls(dir)))
    local tabs = #vim.api.nvim_list_tabpages()
    vim.cmd("Whlah close")
    wait(function()
      return #vim.api.nvim_list_tabpages() < tabs
    end, "tab still open")
    assert(vim.tbl_contains(calls(dir), "close 1 --lang py"), vim.inspect(calls(dir)))
    eq(#vim.tbl_filter(function(c)
      return c:find("^save") ~= nil
    end, calls(dir)), 1, "closing must not save again")
  end,

  clean_goes_to_the_binary = function()
    local dir = fake_binary()
    vim.cmd("Whlah clean")
    wait(function()
      return vim.tbl_contains(calls(dir), "clean")
    end)
  end,

  reset_does_nothing_without_confirmation = function()
    local dir = fake_binary()
    local confirm = vim.fn.confirm
    vim.fn.confirm = function()
      return 2
    end
    vim.cmd("Whlah reset")
    vim.wait(300)
    eq(calls(dir), {})
    vim.fn.confirm = function()
      return 0
    end
    vim.cmd("Whlah reset")
    vim.wait(300)
    eq(calls(dir), {})
    vim.fn.confirm = function()
      return 1
    end
    vim.cmd("Whlah reset")
    wait(function()
      return vim.tbl_contains(calls(dir), "reset --yes")
    end, vim.inspect(calls(dir)))
    vim.fn.confirm = confirm
  end,

  reset_prompt_names_the_real_home = function()
    fake_binary()
    local confirm = vim.fn.confirm
    local message
    vim.fn.confirm = function(msg)
      message = msg
      return 2
    end
    vim.cmd("Whlah reset")
    vim.fn.confirm = confirm
    local home = require("whlah.complete").home()
    assert(message and message:find(home, 1, true), message)
  end,

  completion_does_not_offer_docker = function()
    local items = require("whlah.complete").complete("--", "Whlah test 1 --", 15)
    assert(not vim.tbl_contains(items, "--docker"), vim.inspect(items))
  end,
}
