-- Runs that end badly or at a bad time: nulls and extracts in the diff, a verdict while another
-- tab is in front, `close` during a run, a failing `whlah close`, `lang` on an unwritable file.
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local function wait(cond, msg)
  assert(vim.wait(8000, cond, 20), msg or "timeout")
end

--- A fake binary: `test` waits for the file `go`, then prints the file `result`; `close` fails
--- when the file `refuse` exists.
local function fake_binary(result)
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir, "p")
  local bin = dir .. "/whlah"
  vim.fn.writefile({
    "#!/bin/sh",
    'dir="' .. dir .. '"',
    'echo "$@" >> "$dir/calls"',
    'case "$1" in',
    '  show) echo \'{"id":1,"slug":"two-sum","title":"Two Sum","difficulty":"easy","tags":[],"categories":[],"limits":null,"statement":"# Two Sum"}\' ;;',
    "  open)",
    '    ext=py; case "$*" in *rust*) ext=rs;; esac',
    '    [ -f "0001-two-sum.$ext" ] || echo "starter $ext" > "0001-two-sum.$ext" ;;',
    "  test)",
    '    i=0; while [ ! -f "$dir/go" ] && [ $i -lt 100 ]; do sleep 0.05; i=$((i+1)); done',
    '    cat "$dir/result"; exit 1 ;;',
    '  close) if [ -f "$dir/refuse" ]; then echo "disk full" >&2; exit 2; fi ;;',
    "esac",
  }, bin)
  vim.fn.setfperm(bin, "rwxr-xr-x")
  vim.fn.writefile({ result or "" }, dir .. "/result")
  require("whlah").setup({ binary = bin, work_dir = dir .. "/work", default_language = "py" })
  return dir
end

local function touch(path)
  vim.fn.writefile({}, path)
end

local function calls(dir, command)
  return vim.tbl_filter(function(l)
    return vim.startswith(l, command)
  end, vim.fn.readfile(dir .. "/calls"))
end

local function open()
  vim.cmd("Whlah open 1 py")
  wait(function()
    return require("whlah.layout").session() ~= nil
  end, "no layout")
  local s = require("whlah.layout").session()
  return s, vim.api.nvim_win_get_buf(s.answer_win)
end

local function floats()
  return vim.tbl_filter(function(w)
    return vim.api.nvim_win_get_config(w).relative ~= ""
  end, vim.api.nvim_list_wins())
end

local function lines(win)
  return vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(win), 0, -1, false)
end

--- Windows of the diff in the current tab: expected, then got.
local function diff_windows()
  local wins = vim.tbl_filter(function(w)
    return vim.wo[w].diff
  end, vim.api.nvim_tabpage_list_wins(0))
  table.sort(wins, function(a, b)
    return vim.api.nvim_win_get_position(a)[2] < vim.api.nvim_win_get_position(b)[2]
  end)
  eq(#wins, 2, "diff windows")
  return wins[1], wins[2]
end

--- Run `body` with the notifications collected, then close every tab and float.
local function case(body)
  return function()
    local notes = {}
    local notify = vim.notify
    vim.notify = function(msg, level)
      table.insert(notes, { msg = msg, level = level })
    end
    local ok, err = xpcall(body, debug.traceback, notes)
    vim.notify = notify
    for _, w in ipairs(floats()) do
      vim.api.nvim_win_close(w, true)
    end
    vim.cmd("cclose")
    while #vim.api.nvim_list_tabpages() > 1 do
      vim.cmd("tabclose!")
    end
    assert(ok, err)
  end
end

local function noted(notes, text)
  return vim.iter(notes):any(function(n)
    return n.msg:find(text, 1, true) ~= nil
  end)
end

local function judge(dir, s)
  touch(dir .. "/go")
  vim.cmd("Whlah test")
  wait(function()
    return s.verdict ~= nil
  end, "no verdict")
end

local wrong = '{"verdict":"wrong-answer","test":2,"tests":3,"input":{"root":[1,null,2],"p":null},"expected":[1,null,2],"got":[1,2,null,false]}'

return {
  diff_keeps_null_and_false_items = case(function()
    local dir = fake_binary(wrong)
    local s = open()
    judge(dir, s)
    local left, right = diff_windows()
    eq(lines(left), { "[", "  1,", "  null,", "  2", "]" })
    eq(lines(right), { "[", "  1,", "  2,", "  null,", "  false", "]" })
    local bar = vim.wo[left].winbar
    assert(bar:find("[ 1, null, 2 ]", 1, true), bar)
    assert(bar:find('"p": null', 1, true), bar)
  end),

  diff_shows_a_null_result = case(function()
    local dir = fake_binary('{"verdict":"wrong-answer","test":1,"tests":1,"input":{"root":[]},"expected":[1],"got":null}')
    local s = open()
    judge(dir, s)
    local _, right = diff_windows()
    eq(lines(right), { "null" })
  end),

  shortened_values_are_shown_as_text = case(function()
    local expected = '[… 9 items, "a", "b", … 80 items] (91 items)'
    local got = '[… 9 items, "a", "c", … 80 items] (91 items)'
    local dir = fake_binary(vim.json.encode({
      verdict = "wrong-answer", test = 7, tests = 7, input = '{"nums": [1, … 9 items] (10 items), "k": 3}',
      expected = expected, got = got, shortened = true, firstDifference = 10,
    }))
    local s = open()
    judge(dir, s)
    local left, right = diff_windows()
    eq(lines(left), { expected })
    eq(lines(right), { got })
    eq(vim.wo[left].wrap, true)
    assert(vim.wo[left].winbar:find('{"nums": [1, … 9 items] (10 items), "k": 3}', 1, true), vim.wo[left].winbar)
    local text = lines(floats()[1])
    assert(vim.tbl_contains(text, "first difference at index 10"), vim.inspect(text))
    assert(vim.tbl_contains(text, "long values are shortened"), vim.inspect(text))
  end),

  shortened_verdict_keeps_short_values_and_a_null_difference = case(function()
    -- only the input was long: the outputs are real values, a string among them
    local dir = fake_binary('{"verdict":"wrong-answer","test":1,"tests":1,"input":"{}","expected":"ab","got":[null],"shortened":true,"firstDifference":null}')
    local s = open()
    judge(dir, s)
    local left, right = diff_windows()
    eq(lines(left), { '"ab"' })
    eq(lines(right), { "[", "  null", "]" })
    assert(not table.concat(lines(floats()[1])):find("first difference", 1, true))
  end),

  verdict_waits_for_the_tab_of_its_problem = case(function(notes)
    local dir = fake_binary(wrong)
    local s = open()
    vim.cmd("Whlah test")
    vim.cmd("tabnew")
    local other, win = vim.api.nvim_get_current_tabpage(), vim.api.nvim_get_current_win()
    local tabs = #vim.api.nvim_list_tabpages()
    touch(dir .. "/go")
    wait(function()
      return s.verdict ~= nil
    end, "no verdict")
    vim.wait(100)
    eq(vim.api.nvim_get_current_tabpage(), other, "tab")
    eq(vim.api.nvim_get_current_win(), win, "window")
    eq(#vim.api.nvim_list_tabpages(), tabs, "tabs")
    eq(#floats(), 0, "floats")
    assert(noted(notes, "1. Two Sum: Wrong Answer"), vim.inspect(notes))
    -- back on the problem, the verdict opens, once
    vim.api.nvim_set_current_tabpage(s.tab)
    wait(function()
      return #floats() == 1
    end, "the verdict did not open")
    diff_windows()
    vim.api.nvim_win_close(floats()[1], true)
    vim.cmd("tabclose")
    vim.api.nvim_set_current_tabpage(other)
    vim.api.nvim_set_current_tabpage(s.tab)
    vim.wait(100)
    eq(#floats(), 0, "shown twice")
  end),

  background_compile_error_leaves_the_quickfix_alone = case(function()
    local dir = fake_binary('{"verdict":"compile-error","message":"bad","location":{"file":"0001-two-sum.py","line":1,"column":null}}')
    local s, buf = open()
    vim.fn.setqflist({}, " ", { title = "mine", items = {} })
    vim.cmd("Whlah test")
    vim.cmd("tabnew")
    touch(dir .. "/go")
    wait(function()
      return s.verdict ~= nil
    end, "no verdict")
    eq(#vim.api.nvim_tabpage_list_wins(0), 1, "windows")
    eq(vim.fn.getqflist({ title = 0 }).title, "mine")
    eq(#vim.diagnostic.get(buf), 1, "diagnostics")
    vim.api.nvim_set_current_tabpage(s.tab)
    wait(function()
      return #floats() == 1
    end, "the verdict did not open")
    eq(vim.fn.getqflist()[1].text, "bad")
  end),

  verdict_of_a_closed_tab_is_notified = case(function(notes)
    local dir = fake_binary(wrong)
    local s = open()
    vim.cmd("Whlah test")
    vim.cmd("tabclose")
    touch(dir .. "/go")
    wait(function()
      return s.verdict ~= nil
    end, "no verdict")
    eq(#floats(), 0)
    eq(#vim.api.nvim_list_tabpages(), 1)
    assert(noted(notes, "1. Two Sum: Wrong Answer"), vim.inspect(notes))
  end),

  close_is_refused_while_a_test_runs = case(function(notes)
    local dir = fake_binary(wrong)
    local s = open()
    vim.cmd("Whlah test")
    vim.cmd("Whlah close")
    assert(noted(notes, "a test is running"), vim.inspect(notes))
    touch(dir .. "/go")
    wait(function()
      return s.verdict ~= nil
    end, "no verdict")
    eq(#calls(dir, "close"), 0)
    eq(#floats(), 1)
    -- once judged, it closes
    vim.api.nvim_set_current_tabpage(s.tab)
    vim.cmd("Whlah close")
    wait(function()
      return not vim.api.nvim_tabpage_is_valid(s.tab)
    end, "the tab is still there")
  end),

  failed_close_keeps_the_tab_and_the_buffer = case(function(notes)
    local dir = fake_binary()
    local s, buf = open()
    touch(dir .. "/refuse")
    vim.cmd("Whlah close")
    wait(function()
      return noted(notes, "close failed: disk full")
    end, "no error")
    assert(vim.api.nvim_tabpage_is_valid(s.tab), "tab closed")
    assert(vim.api.nvim_buf_is_valid(buf), "buffer deleted")
    eq(vim.api.nvim_win_get_buf(s.answer_win), buf)
    eq(require("whlah.layout").session(), s)
    -- the layout still works: closing again succeeds, and saves nothing on its own
    vim.fn.delete(dir .. "/refuse")
    vim.cmd("Whlah close")
    wait(function()
      return not vim.api.nvim_tabpage_is_valid(s.tab)
    end, "the tab is still there")
    eq(#calls(dir, "save"), 0)
  end),

  lang_stops_when_the_write_fails = case(function(notes)
    local dir = fake_binary()
    local s, buf = open()
    vim.fn.setfperm(vim.api.nvim_buf_get_name(buf), "r--r--r--")
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, { "unsaved work" })
    vim.cmd("Whlah lang rust")
    vim.wait(300)
    local shown, modified = vim.api.nvim_win_get_buf(s.answer_win), vim.bo[buf].modified
    -- let the cleanup close the tab without another failing write
    vim.bo[buf].modified = false
    assert(noted(notes, "cannot write the answer"), vim.inspect(notes))
    eq(shown, buf)
    eq(modified, true)
    eq(s.lang, "py")
    eq(#calls(dir, "open"), 1)
  end),

  close_does_not_start_a_test_on_save = case(function()
    local dir = fake_binary(wrong)
    local options = require("whlah.config").options
    options.test_on_save = true
    local s, buf = open()
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, { "unsaved work" })
    vim.cmd("Whlah close")
    touch(dir .. "/go")
    wait(function()
      return not vim.api.nvim_tabpage_is_valid(s.tab)
    end, "the tab is still there")
    options.test_on_save = false
    eq(#calls(dir, "close"), 1)
    eq(#calls(dir, "test"), 0)
  end),
}
