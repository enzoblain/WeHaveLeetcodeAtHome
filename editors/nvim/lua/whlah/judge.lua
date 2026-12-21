-- Judging in the editor: `:Whlah test` and `:Whlah examples`.
local cli = require("whlah.cli")
local layout = require("whlah.layout")

local M = {}

local ns = vim.api.nvim_create_namespace("whlah")
local frames = { "⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏" }

vim.api.nvim_set_hl(0, "WhlahAccepted", { link = "DiagnosticOk", default = true })
vim.api.nvim_set_hl(0, "WhlahRejected", { link = "DiagnosticError", default = true })
vim.api.nvim_set_hl(0, "WhlahLimit", { link = "DiagnosticWarn", default = true })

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
    local sub = M.pretty(is_list and v[i] or v[key], indent .. "  ")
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
    add(("slowest %s ms, peak %s MB"):format(r.maxMs or "?", r.peakMb or "?"))
  elseif r.verdict == "wrong-answer" then
    add(("test %d of %d"):format(r.test, r.tests))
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
    vim.api.nvim_buf_set_lines(buf, 0, -1, false, M.pretty(value))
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
    return buf
  end
  local left = vim.api.nvim_get_current_win()
  fill(left, "expected", r.expected)
  vim.cmd("rightbelow vsplit")
  local right = vim.api.nvim_get_current_win()
  fill(right, "got", r.got)
  local input = r.input ~= nil and table.concat(M.pretty(r.input), " "):gsub("%s+", " ") or ""
  if input ~= "" then
    vim.wo[left].winbar = vim.wo[left].winbar .. "  " .. input:gsub("%%", "%%%%")
  end
  vim.cmd("wincmd =")
  return tab
end

--- Replace the diagnostics and the quickfix list by the compile error, or clear them.
---@param s whlah.Session
---@param r table
local function report_errors(s, r)
  local path = layout.answer_path(s)
  local buf = path and vim.fn.bufnr(path) or -1
  if buf == -1 and vim.api.nvim_win_is_valid(s.answer_win) then
    buf = vim.api.nvim_win_get_buf(s.answer_win)
  end
  if buf ~= -1 then
    vim.diagnostic.reset(ns, buf)
  end
  if r.verdict ~= "compile-error" then
    return
  end
  local loc = r.location
  local message = vim.trim(r.message or "")
  if type(loc) == "table" and loc.line and buf ~= -1 then
    vim.diagnostic.set(ns, buf, { {
      lnum = loc.line - 1,
      col = (loc.column or 1) - 1,
      severity = vim.diagnostic.severity.ERROR,
      source = "whlah",
      message = message,
    } })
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
---@param args string[] `:Whlah test` arguments: flags (`--local`, `--docker`) and an optional language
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
  local path = layout.answer_path(s)
  if path then
    local buf = vim.fn.bufnr(path)
    if buf ~= -1 and vim.bo[buf].modified then
      vim.api.nvim_buf_call(buf, function()
        vim.cmd("silent! write")
      end)
    end
  end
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
    local ok, r = pcall(vim.json.decode, res.stdout, { luanil = { object = true, array = true } })
    if not ok or type(r) ~= "table" or not r.verdict then
      return warn(vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
    end
    s.verdict = r.verdict
    report_errors(s, r)
    if r.verdict == "wrong-answer" then
      M.diff(r)
    end
    float(M.summary(r), M.highlight(r.verdict))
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
