-- Layout tests run against a fake `whlah` script, so they need no data, Docker or compiler.
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

--- A fake binary: `show` prints a Two Sum object, `open` writes the starter in the current
--- folder, `save` and `random` are logged to `calls`.
local function fake_binary()
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir, "p")
  local bin = dir .. "/whlah"
  vim.fn.writefile({
    "#!/bin/sh",
    'echo "$@" >> "' .. dir .. '/calls"',
    'case "$1" in',
    '  show) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":["array","hash-table"],"categories":[],"limits":{"timeMs":1000,"memoryMb":256},"statement":"# Two Sum\\n\\nFind **two** numbers."}\' ;;',
    '  random) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[]}\' ;;',
    "  open)",
    '    ext=odin; case "$*" in *py*) ext=py;; esac',
    '    echo "starter $ext" > "0001-two-sum.$ext" ;;',
    "esac",
  }, bin)
  vim.fn.setfperm(bin, "rwxr-xr-x")
  require("whlah").setup({ binary = bin, work_dir = dir .. "/work" })
  return dir
end

local function calls(dir)
  return vim.fn.filereadable(dir .. "/calls") == 1 and vim.fn.readfile(dir .. "/calls") or {}
end

local function wait(cond, msg)
  assert(vim.wait(5000, cond, 20), msg or "timeout")
end

local function open(dir, args)
  local before = #vim.api.nvim_list_tabpages()
  vim.cmd("Whlah " .. args)
  wait(function()
    return #vim.api.nvim_list_tabpages() > before
  end, "no tab opened; calls: " .. vim.inspect(calls(dir)))
end

local function sides()
  local wins = vim.api.nvim_tabpage_list_wins(0)
  table.sort(wins, function(a, b)
    return vim.api.nvim_win_get_position(a)[2] < vim.api.nvim_win_get_position(b)[2]
  end)
  return wins[1], wins[2]
end

local function cleanup()
  while #vim.api.nvim_list_tabpages() > 1 do
    vim.cmd("tabclose!")
  end
end

return {
  open_gives_statement_and_answer = function()
    local dir = fake_binary()
    open(dir, "open two-sum")
    local left, right = sides()
    eq(#vim.api.nvim_tabpage_list_wins(0), 2)
    local lb, rb = vim.api.nvim_win_get_buf(left), vim.api.nvim_win_get_buf(right)
    eq(vim.bo[lb].filetype, "markdown")
    eq(vim.bo[lb].modifiable, false)
    eq(vim.bo[lb].readonly, true)
    eq(vim.wo[left].wrap, true)
    eq(vim.wo[left].conceallevel, 2)
    assert(vim.wo[left].winbar:find("Two Sum", 1, true), vim.wo[left].winbar)
    assert(vim.wo[left].winbar:find("easy", 1, true))
    assert(vim.wo[left].winbar:find("1000 ms", 1, true))
    eq(vim.fs.basename(vim.api.nvim_buf_get_name(rb)), "0001-two-sum.odin")
    cleanup()
  end,

  default_language_picks_the_extension = function()
    local dir = fake_binary()
    require("whlah.config").options.default_language = "py"
    open(dir, "open 1")
    local _, right = sides()
    eq(vim.fs.basename(vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(right))), "0001-two-sum.py")
    cleanup()
  end,

  tags_stay_hidden_until_hints = function()
    local dir = fake_binary()
    open(dir, "open two-sum")
    local left = sides()
    local function text()
      return table.concat(vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(left), 0, -1, false), "\n")
    end
    assert(not text():find("hash-table", 1, true))
    vim.cmd("Whlah hints")
    assert(text():find("hash-table", 1, true), text())
    vim.cmd("Whlah hints")
    eq(select(2, text():gsub("Tags", "")), 1)
    eq(vim.bo[vim.api.nvim_win_get_buf(left)].modifiable, false)
    cleanup()
  end,

  lang_switches_the_answer = function()
    local dir = fake_binary()
    open(dir, "open two-sum")
    vim.cmd("Whlah lang py")
    local _, right = sides()
    wait(function()
      return vim.fs.basename(vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(right))) == "0001-two-sum.py"
    end, "answer is still " .. vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(right)))
    eq(#vim.api.nvim_tabpage_list_wins(0), 2)
    cleanup()
  end,

  closing_the_tab_saves = function()
    local dir = fake_binary()
    open(dir, "open two-sum --py")
    vim.cmd("tabclose")
    wait(function()
      return vim.tbl_contains(calls(dir), "save 1 --lang py")
    end, "no save in " .. vim.inspect(calls(dir)))
  end,

  random_and_daily_open_the_layout = function()
    local dir = fake_binary()
    open(dir, "random")
    cleanup()
    vim.fn.writefile({ vim.json.encode({ problems = { { id = 1, slug = "two-sum" } } }) }, dir .. "/index.json")
    vim.fn.mkdir(dir .. "/h/data", "p")
    vim.fn.writefile({ vim.json.encode({ problems = { { id = 1, slug = "two-sum" } } }) }, dir .. "/h/data/index.json")
    vim.env.WHLAH_HOME = dir .. "/h"
    open(dir, "daily")
    cleanup()
  end,

  open_without_language_after_a_switch_names_one = function()
    local dir = fake_binary()
    open(dir, "open two-sum")
    vim.cmd("Whlah lang py")
    local _, right = sides()
    wait(function()
      return vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(right)):match("%.py$")
    end)
    cleanup()
    vim.wait(200)
    local n = #calls(dir)
    open(dir, "open two-sum")
    wait(function()
      return vim.tbl_contains(vim.list_slice(calls(dir), n + 1), "open 1 --lang py")
    end, vim.inspect(calls(dir)))
    cleanup()
  end,

  random_forwards_filters = function()
    local dir = fake_binary()
    open(dir, "random --difficulty easy --py")
    assert(vim.tbl_contains(calls(dir), "random --difficulty easy --json"), vim.inspect(calls(dir)))
    cleanup()
  end,

  parse_reads_problem_and_language = function()
    local parse = require("whlah.layout").parse
    eq({ parse({ "1" }) }, { "1" })
    eq({ parse({ "1", "py" }) }, { "1", "py" })
    eq({ parse({ "two-sum", "--lang", "python" }) }, { "two-sum", "py" })
    eq({ parse({ "1", "--rust" }) }, { "1", "rust" })
  end,
}
