-- Judging in the editor: `:Whlah test` and `:Whlah examples`.
local cli = require("whlah.cli")
local layout = require("whlah.layout")

local M = {}

local ns = vim.api.nvim_create_namespace("whlah")
local frames = { "⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏" }

require("whlah.highlights")

local titles = {
  ["accepted"] = "Accepted",
  ["wrong-answer"] = "Wrong Answer",
  ["time-limit"] = "Time Limit Exceeded",
  ["memory-limit"] = "Memory Limit Exceeded",
  ["runtime-error"] = "Runtime Error",
  ["compile-error"] = "Compile Error",
  ["not-judged"] = "Not judged",
}

local function warn(msg)
  vim.notify("Whlah: " .. msg, vim.log.levels.WARN)
end

--- Highlight group of a verdict.
---@param verdict string
---@return string
function M.highlight(verdict)
  if verdict == "accepted" then
    return "WhlahAccepted"
  elseif verdict == "time-limit" or verdict == "memory-limit" or verdict == "not-judged" then
    return "WhlahLimit"
  end
  return "WhlahRejected"
end

--- Pretty-print a JSON value, one array element per line, so a diff points at the element.
---@param v any
---@param indent string|nil
---@return string[]
function M.pretty(v, indent)
  indent = indent or ""
  if type(v) ~= "table" or vim.tbl_isempty(v) then
    return { indent .. (v == vim.NIL and "null" or vim.json.encode(v)) }
  end
  local lines = {}
  local is_list = vim.islist(v)
  table.insert(lines, indent .. (is_list and "[" or "{"))
  local keys = nil
  if not is_list then
    keys = vim.tbl_keys(v)
  end
  if keys then
    table.sort(keys)
  end
  local count = is_list and #v or #keys
  for i = 1, count do
    local key = keys and keys[i]
    -- not `is_list and v[i] or v[key]`: a `false` item would fall through
    local item = v[i]
    if key then
      item = v[key]
    end
    local sub = M.pretty(item, indent .. "  ")
    if key then
      sub[1] = indent .. "  " .. vim.json.encode(key) .. ": " .. vim.trim(sub[1])
    end
    if i < count then
      sub[#sub] = sub[#sub] .. ","
    end
    vim.list_extend(lines, sub)
  end
  table.insert(lines, indent .. (is_list and "]" or "}"))
  return lines
end

--- Decode the `test --json` object. A field that does not apply is nil, but the values of a wrong
--- answer keep their `null`s (as `vim.NIL`): dropping them would change a tree like `[1,null,2]`.
---@param text string
---@return table|nil r nil when `text` is not a verdict
function M.decode(text)
  local ok, r = pcall(vim.json.decode, text, { luanil = { object = true, array = true } })
  if not ok or type(r) ~= "table" or not r.verdict then
    return nil
  end
  local raw = vim.json.decode(text)
  r.input, r.expected, r.got = raw.input, raw.expected, raw.got
  return r
end

--- Lines of a value of a wrong answer. In a `shortened` verdict the long values are extracts,
--- already readable text (`[… 3 items, 1, 2] (90000 items)`): encoding them again would quote them.
---@param r table
---@param value any
---@return string[]
local function value_lines(r, value)
  if r.shortened and type(value) == "string"
    and (value == r.input or value:match("%(%d+ items%)$") or value:match("%(%d+ characters%)$")) then
    return vim.split(value, "\n", { plain = true })
  end
  return M.pretty(value)
end

--- Lines of the verdict window.
---@param r table the `test --json` object
---@return string[]
function M.summary(r)
  local lines = { titles[r.verdict] or r.verdict }
  local function add(s)
    table.insert(lines, s)
  end
  if r.examples then
    add("examples only: nothing is recorded")
  end
  if r.verdict == "accepted" then
    add(("%d tests passed"):format(r.tests or 0))
    local function num(v, fmt)
      return type(v) == "number" and fmt:format(v) or "?"
    end
    add(("slowest %s ms, peak %s MB"):format(num(r.maxMs, "%.2f"), num(r.peakMb, "%.1f")))
  elseif r.verdict == "wrong-answer" then
    add(("test %d of %d"):format(r.test, r.tests))
    if r.shortened then
      add("long values are shortened")
    end
    if r.firstDifference then
      add(("first difference at index %d"):format(r.firstDifference))
    end
  elseif r.verdict == "time-limit" then
    add(("test %d of %d, limit %d ms"):format(r.test, r.tests, r.limitMs))
  elseif r.verdict == "memory-limit" then
    add(("test %d of %d, limit %d MB"):format(r.test, r.tests, r.limitMb))
  elseif r.verdict == "runtime-error" then
    add(("test %d of %d"):format(r.test, r.tests))
    vim.list_extend(lines, vim.split(vim.trim(r.message or ""), "\n", { plain = true }))
  elseif r.verdict == "compile-error" then
    vim.list_extend(lines, vim.split(vim.trim(r.message or ""), "\n", { plain = true }))
  elseif r.verdict == "not-judged" then
    add(r.checker and ("no built-in checker: " .. tostring(r.checker)) or "no checker for this problem")
  end
  return lines
end

--- Show lines in a floating window, the first one in the verdict color; `q` or `<Esc>` closes it.
---@return integer win
local function float(lines, hl)
  local buf = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.bo[buf].modifiable = false
  vim.bo[buf].bufhidden = "wipe"
  vim.api.nvim_buf_add_highlight(buf, ns, hl, 0, 0, -1)
  local width = 20
  for _, l in ipairs(lines) do
    width = math.max(width, vim.fn.strdisplaywidth(l))
  end
  width = math.min(width + 2, math.max(vim.o.columns - 4, 20))
  local height = math.min(#lines, math.max(vim.o.lines - 6, 3))
  local win = vim.api.nvim_open_win(buf, true, {
    relative = "editor", style = "minimal", border = "rounded", title = " whlah ", title_pos = "center",
    width = width, height = height,
    row = math.max(math.floor((vim.o.lines - height) / 2) - 1, 0),
    col = math.max(math.floor((vim.o.columns - width) / 2), 0),
  })
  vim.wo[win].winhighlight = "FloatBorder:" .. hl
  vim.wo[win].wrap = true
  for _, key in ipairs({ "q", "<Esc>" }) do
    vim.keymap.set("n", key, function()
      if vim.api.nvim_win_is_valid(win) then
        vim.api.nvim_win_close(win, true)
      end
    end, { buffer = buf, nowait = true })
  end
  return win
end

--- Open the failing test: expected on the left, got on the right, in diff mode.
---@param r table
---@return integer tab
function M.diff(r)
  vim.cmd("tabnew")
  local tab = vim.api.nvim_get_current_tabpage()
  local function fill(win, name, value)
    local buf = vim.api.nvim_create_buf(false, true)
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, value_lines(r, value))
    vim.bo[buf].filetype = "json"
    vim.bo[buf].modifiable = false
    vim.bo[buf].bufhidden = "wipe"
    pcall(vim.api.nvim_buf_set_name, buf, ("whlah://%s/test-%d"):format(name, r.test))
    vim.api.nvim_win_set_buf(win, buf)
    vim.wo[win].winbar = ("%%#Title# %s %%*  test %d"):format(name, r.test)
    vim.keymap.set("n", "q", "<Cmd>tabclose<CR>", { buffer = buf, nowait = true })
    vim.api.nvim_win_call(win, function()
      vim.cmd("diffthis")
    end)
    -- an extract is one long line, and diff mode turns wrapping off
    vim.wo[win].wrap = r.shortened == true
    return buf
  end
  local left = vim.api.nvim_get_current_win()
  fill(left, "expected", r.expected)
  vim.cmd("rightbelow vsplit")
  local right = vim.api.nvim_get_current_win()
  fill(right, "got", r.got)
  local input = r.input ~= nil and table.concat(value_lines(r, r.input), " "):gsub("%s+", " ") or ""
  if input ~= "" then
    vim.wo[left].winbar = vim.wo[left].winbar .. "  " .. input:gsub("%%", "%%%%")
  end
  vim.cmd("wincmd =")
  return tab
end

--- Buffer of the answer of a session, or -1.
---@param s whlah.Session
---@param lang string|nil language that was judged
---@return integer
local function answer_buffer(s, lang)
  local path = layout.answer_path(s, lang)
  local buf = path and vim.fn.bufnr(path) or -1
  -- another language than the one shown: its file gets a buffer of its own, never the shown one
  if buf == -1 and path and lang and lang ~= s.lang then
    return vim.fn.bufadd(path)
  end
  if buf == -1 and vim.api.nvim_win_is_valid(s.answer_win) then
    buf = vim.api.nvim_win_get_buf(s.answer_win)
  end
  return buf
end

--- Replace the diagnostics of the answer by the compile error, or clear them.
---@param s whlah.Session
---@param r table
---@param lang string|nil
local function set_diagnostics(s, r, lang)
  local buf = answer_buffer(s, lang)
  if buf == -1 then
    return
  end
  vim.diagnostic.reset(ns, buf)
  local loc = r.location
  if r.verdict == "compile-error" and type(loc) == "table" and loc.line then
    vim.diagnostic.set(ns, buf, { {
      lnum = loc.line - 1,
      col = (loc.column or 1) - 1,
      severity = vim.diagnostic.severity.ERROR,
      source = "whlah",
      message = vim.trim(r.message or ""),
    } })
  end
end

--- Open the compile error in the quickfix list.
---@param s whlah.Session
---@param r table
---@param lang string|nil
local function open_quickfix(s, r, lang)
  local buf = answer_buffer(s, lang)
  local loc = r.location
  local message = vim.trim(r.message or "")
  if type(loc) == "table" and loc.line and buf ~= -1 then
    vim.fn.setqflist({}, " ", {
      title = "whlah: compile error",
      items = { { bufnr = buf, lnum = loc.line, col = loc.column or 1, text = message, type = "E" } },
    })
  else
    vim.fn.setqflist({}, " ", {
      title = "whlah: compile error",
      items = { { text = message ~= "" and message or "compile error", type = "E" } },
    })
  end
  vim.cmd("botright copen")
end

--- Open the windows of a verdict in the current tab, which must be the one of its problem.
---@param s whlah.Session
---@param r table
local function show(s, r)
  if r.verdict == "compile-error" then
    open_quickfix(s, r, r.lang)
  elseif r.verdict == "wrong-answer" then
    M.diff(r)
  end
  float(M.summary(r), M.highlight(r.verdict))
end

--- Whether the layout of a session is still open, and in the current tab.
---@param s whlah.Session
---@return boolean open, boolean front
local function placement(s)
  local open = layout.session_of_tab(s.tab) == s
  return open, open and vim.api.nvim_get_current_tabpage() == s.tab
end

--- Show a verdict in the tab of its problem. When another tab is in front, the focus stays there:
--- a notification tells the verdict, and its windows open when the user returns to the problem.
---@param s whlah.Session
---@param r table
local function deliver(s, r)
  local open, front = placement(s)
  if front then
    return show(s, r)
  end
  vim.notify(
    ("Whlah: %d. %s: %s%s"):format(s.id, s.data.title, titles[r.verdict] or r.verdict,
      open and " (details in its tab)" or ""),
    r.verdict == "accepted" and vim.log.levels.INFO or vim.log.levels.WARN
  )
  if not open then
    return
  end
  s.pending = r
  vim.api.nvim_create_autocmd("TabEnter", {
    group = "whlah_tab_" .. s.tab, -- goes with the layout
    callback = function()
      if not s.pending then
        return true
      end
      -- scheduled: opening windows inside TabEnter would disturb the command that switched tabs
      vim.schedule(function()
        local pending = s.pending
        if pending and select(2, placement(s)) then
          s.pending = nil
          show(s, pending)
        end
      end)
    end,
  })
end

--- Spinner in the answer window's winbar until the returned function is called.
---@param s whlah.Session
---@return fun()
local function spin(s, label)
  local win = s.answer_win
  local saved = vim.api.nvim_win_is_valid(win) and vim.wo[win].winbar or ""
  local i = 0
  local timer = assert(vim.uv.new_timer())
  local function draw()
    if vim.api.nvim_win_is_valid(win) then
      vim.wo[win].winbar = ("%%#Title# %s %s %%*"):format(frames[i % #frames + 1], label)
    end
  end
  draw()
  timer:start(100, 100, vim.schedule_wrap(function()
    i = i + 1
    draw()
  end))
  return function()
    timer:stop()
    timer:close()
    if vim.api.nvim_win_is_valid(win) then
      vim.wo[win].winbar = saved
    end
  end
end

--- Judge the answer of the current tab.
---@param args string[] `:Whlah test` arguments: flags (`--local`; Docker is the default) and an optional language
---@param examples boolean run only the examples of the statement
function M.run(args, examples)
  local s = layout.session()
  if not s then
    return warn("no problem is open in this tab")
  end
  if s.judging then
    return warn("a run is already in progress")
  end
  local local_run = false
  local lang = s.lang
  local _, parsed = layout.parse({ "_", unpack(args, 2) })
  lang = parsed or lang
  for i = 2, #args do
    if args[i] == "--local" then
      local_run = true
    end
  end
  -- set before the write: it fires BufWritePost, which must not start a second run
  s.judging = true
  if not layout.write_answer(s, lang) then
    s.judging = false
    return
  end
  s.pending = nil
  local cmd = { "test", tostring(s.id), "--json" }
  if lang then
    vim.list_extend(cmd, { "--lang", lang })
  end
  if local_run then
    table.insert(cmd, "--local")
  end
  if examples then
    table.insert(cmd, "--examples")
  end
  local stop = spin(s, examples and "examples" or "testing")
  cli.run(cmd, function(res)
    stop()
    s.judging = false
    -- `test --json` exits non-zero for any verdict but Accepted; a failure to judge is not JSON.
    local r = M.decode(res.stdout)
    if not r then
      return warn(vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
    end
    s.verdict = r.verdict
    -- the file that was judged, whatever the session shows by now
    r.lang = lang
    set_diagnostics(s, r, lang)
    deliver(s, r)
    vim.api.nvim_exec_autocmds("User", { pattern = "WhlahVerdict", data = r })
  end, s.dir)
end

--- Test the answer on every write when the `test_on_save` option is on.
function M.setup()
  local group = vim.api.nvim_create_augroup("whlah_test_on_save", { clear = true })
  vim.api.nvim_create_autocmd("BufWritePost", {
    group = group,
    callback = function(ev)
      if not require("whlah.config").options.test_on_save then
        return
      end
      local s = layout.session_of_buffer(ev.buf)
      if s and not s.judging then
        local tab = vim.api.nvim_get_current_tabpage()
        if tab == s.tab then
          M.run({ "test" }, false)
        end
      end
    end,
  })
end

return M
