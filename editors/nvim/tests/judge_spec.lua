-- Judge tests run against a fake `whlah` that answers `test` by the content of the answer
-- file, as the real binary would for the Python Two Sum variants (correct, wrong, broken).
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local function wait(cond, msg)
  assert(vim.wait(8000, cond, 20), msg or "timeout")
end

local function fake_binary(delay)
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir, "p")
  local bin = dir .. "/whlah"
  vim.fn.writefile({
    "#!/bin/sh",
    'echo "$@" >> "' .. dir .. '/calls"',
    'case "$1" in',
    '  show) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"limits":{"timeMs":1000,"memoryMb":256},"statement":"# Two Sum"}\' ;;',
    "  open)",
    '    if [ ! -f 0001-two-sum.py ]; then printf "class Solution:\\n    def twoSum(self, nums, target):\\n        return []\\n" > 0001-two-sum.py; fi ;;',
    "  test)",
    "    sleep " .. (delay or 0),
    "    if grep -q broken 0001-two-sum.py; then",
    '      echo \'{"problem":1,"language":"python","file":"0001-two-sum.py","examples":false,"verdict":"compile-error","message":"SyntaxError: invalid syntax","location":{"file":"0001-two-sum.py","line":3,"column":null}}\'; exit 1',
    "    elif grep -q wrong 0001-two-sum.py; then",
    '      echo \'{"problem":1,"language":"python","file":"0001-two-sum.py","examples":false,"verdict":"wrong-answer","text":"x","test":2,"tests":3,"input":{"nums":[3,2,4],"target":6},"expected":[1,2],"got":[0,1]}\'; exit 1',
    "    else",
    '      echo \'{"problem":1,"language":"python","file":"0001-two-sum.py","examples":false,"verdict":"accepted","text":"x","tests":3,"maxMs":4,"peakMb":9}\'',
    "    fi ;;",
    "esac",
  }, bin)
  vim.fn.setfperm(bin, "rwxr-xr-x")
  require("whlah").setup({ binary = bin, work_dir = dir .. "/work", default_language = "py" })
  return dir
end

local function calls(dir)
  return vim.fn.filereadable(dir .. "/calls") == 1 and vim.fn.readfile(dir .. "/calls") or {}
end

--- Open Two Sum in Python and write `body` to the answer.
local function open_with(dir, body)
  vim.cmd("Whlah open 1 py")
  wait(function()
    return require("whlah.layout").session() ~= nil
  end, "no layout")
  local s = require("whlah.layout").session()
  local buf = vim.api.nvim_win_get_buf(s.answer_win)
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, vim.split(body, "\n"))
  return s, buf
end

local function cleanup()
  vim.cmd("cclose")
  while #vim.api.nvim_list_tabpages() > 1 do
    vim.cmd("tabclose!")
  end
  for _, w in ipairs(vim.api.nvim_list_wins()) do
    if vim.api.nvim_win_get_config(w).relative ~= "" then
      vim.api.nvim_win_close(w, true)
    end
  end
end

local function floats()
  return vim.tbl_filter(function(w)
    return vim.api.nvim_win_get_config(w).relative ~= ""
  end, vim.api.nvim_list_wins())
end

local function verdict_wait(s)
  wait(function()
    return s.verdict ~= nil
  end, "no verdict")
end

return {
  lang_is_refused_while_a_test_runs = function()
    local dir = fake_binary(1)
    local s = open_with(dir, "def twoSum(): pass")
    vim.cmd("Whlah test")
    eq(s.judging, true)
    vim.cmd("Whlah lang rust")
    vim.wait(300)
    eq(s.lang, "py", "language changed during the run")
    for _, c in ipairs(calls(dir)) do
      assert(not c:find("--lang rust", 1, true), "the language was switched: " .. c)
    end
    verdict_wait(s)
    cleanup()
  end,

  results_go_to_the_file_that_was_judged = function()
    local dir = fake_binary()
    local s, py = open_with(dir, "broken")
    vim.api.nvim_buf_call(py, function()
      vim.cmd("silent write")
    end)
    local rust_path = dir .. "/work/0001-two-sum.rs"
    vim.fn.mkdir(dir .. "/work", "p")
    vim.fn.writefile({ "fn main() {", "", "}" }, rust_path)
    local rust = vim.fn.bufadd(rust_path)
    vim.fn.bufload(rust)
    vim.cmd("Whlah test rust")
    verdict_wait(s)
    eq(#vim.diagnostic.get(py), 0, "diagnostic on the answer shown")
    eq(#vim.diagnostic.get(rust), 1, "no diagnostic on the judged file")
    eq(vim.fn.getqflist()[1].bufnr, rust)
    cleanup()
  end,

  results_reach_a_judged_file_that_is_not_loaded = function()
    local dir = fake_binary()
    local s, py = open_with(dir, "broken")
    vim.api.nvim_buf_call(py, function()
      vim.cmd("silent write")
    end)
    local rust_path = dir .. "/work/0001-two-sum.rs"
    vim.fn.mkdir(dir .. "/work", "p")
    vim.fn.writefile({ "fn main() {", "", "}" }, rust_path)
    vim.cmd("Whlah test rust")
    verdict_wait(s)
    eq(#vim.diagnostic.get(py), 0, "diagnostic on the answer shown")
    eq(vim.fn.getqflist()[1].bufnr, vim.fn.bufnr(rust_path))
    eq(#vim.diagnostic.get(vim.fn.bufnr(rust_path)), 1, "no diagnostic on the judged file")
    cleanup()
  end,

  accepted_shows_a_green_verdict = function()
    local dir = fake_binary()
    local s = open_with(dir, "ok")
    vim.cmd("Whlah test")
    verdict_wait(s)
    local wins = floats()
    eq(#wins, 1)
    local buf = vim.api.nvim_win_get_buf(wins[1])
    eq(vim.api.nvim_buf_get_lines(buf, 0, 1, false)[1], "Accepted")
    local marks = vim.api.nvim_buf_get_extmarks(buf, -1, 0, -1, { details = true })
    eq(marks[1][4].hl_group, "WhlahAccepted")
    eq(vim.api.nvim_get_hl(0, { name = "WhlahAccepted", link = true }).link, "DiagnosticOk")
    local last = calls(dir)
    assert(last[#last]:find("test 1 --json --lang py", 1, true), last[#last])
    cleanup()
  end,

  wrong_answer_opens_a_diff = function()
    local dir = fake_binary()
    local s = open_with(dir, "wrong")
    vim.cmd("Whlah test")
    verdict_wait(s)
    local wins = vim.tbl_filter(function(w)
      return vim.wo[w].diff
    end, vim.api.nvim_tabpage_list_wins(0))
    eq(#wins, 2)
    table.sort(wins, function(a, b)
      return vim.api.nvim_win_get_position(a)[2] < vim.api.nvim_win_get_position(b)[2]
    end)
    local function text(w)
      return table.concat(vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(w), 0, -1, false), " ")
    end
    eq((text(wins[1]):gsub("%s+", "")), "[1,2]")
    eq((text(wins[2]):gsub("%s+", "")), "[0,1]")
    eq(#floats(), 1)
    cleanup()
  end,

  broken_variant_puts_a_diagnostic_on_the_line = function()
    local dir = fake_binary()
    local s, buf = open_with(dir, "broken\n\nx = (")
    vim.cmd("Whlah test")
    verdict_wait(s)
    local d = vim.diagnostic.get(buf)
    eq(#d, 1)
    eq(d[1].lnum, 2)
    assert(d[1].message:find("SyntaxError", 1, true))
    local qf = vim.fn.getqflist()
    eq(#qf, 1)
    eq(qf[1].lnum, 3)
    eq(qf[1].bufnr, buf)
    -- a later accepted run clears them
    s.verdict = nil
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, { "ok" })
    vim.cmd("cclose")
    vim.cmd("Whlah test")
    verdict_wait(s)
    eq(#vim.diagnostic.get(buf), 0)
    cleanup()
  end,

  examples_and_local_flags_reach_the_binary = function()
    local dir = fake_binary()
    local s = open_with(dir, "ok")
    vim.cmd("Whlah examples --local")
    verdict_wait(s)
    local last = calls(dir)
    assert(last[#last]:find("--local", 1, true) and last[#last]:find("--examples", 1, true), last[#last])
    cleanup()
  end,

  editor_stays_responsive_during_a_run = function()
    local dir = fake_binary(1)
    local s = open_with(dir, "ok")
    local ticks = 0
    local timer = vim.uv.new_timer()
    timer:start(0, 50, vim.schedule_wrap(function()
      ticks = ticks + 1
    end))
    local t0 = vim.uv.hrtime()
    vim.cmd("Whlah test")
    assert((vim.uv.hrtime() - t0) / 1e6 < 300, "the command blocked")
    assert(s.judging)
    assert(vim.wo[s.answer_win].winbar:find("testing", 1, true), vim.wo[s.answer_win].winbar)
    vim.wait(500, function()
      return false
    end)
    assert(ticks >= 5, "timer starved: " .. ticks)
    verdict_wait(s)
    timer:stop()
    timer:close()
    assert(not vim.wo[s.answer_win].winbar:find("testing", 1, true))
    cleanup()
  end,

  test_on_save_runs_the_judge = function()
    local dir = fake_binary()
    require("whlah.config").options.test_on_save = true
    local s, buf = open_with(dir, "ok")
    vim.api.nvim_buf_call(buf, function()
      vim.cmd("silent write")
    end)
    verdict_wait(s)
    cleanup()
  end,

  test_on_save_does_not_double_a_manual_run = function()
    local dir = fake_binary()
    require("whlah.config").options.test_on_save = true
    local s = open_with(dir, "ok")
    vim.cmd("Whlah examples --local")
    verdict_wait(s)
    vim.wait(300, function()
      return false
    end)
    local runs = vim.tbl_filter(function(l)
      return l:find("^test ")
    end, calls(dir))
    eq(#runs, 1)
    assert(runs[1]:find("--examples", 1, true))
    assert(not vim.wo[s.answer_win].winbar:find("testing", 1, true))
    cleanup()
  end,
}
