-- Catalogue and history: `:Whlah list`, `history`, `save`, `close` and `reset`.
local cli = require("whlah.cli")
local layout = require("whlah.layout")

local M = {}

local function warn(msg)
  vim.notify("Whlah: " .. msg, vim.log.levels.WARN)
end

local ns = vim.api.nvim_create_namespace("whlah_picker")

---@class whlah.PickOpts
---@field title string
---@field format fun(item: any): string, { [1]: integer, [2]: integer, [3]: string }[]|nil Line and highlight spans (byte columns).
---@field preview fun(item: any, set: fun(lines: string[], ft: string|nil))|nil
---@field on_choice fun(item: any)

--- Whether the floating picker is used instead of `vim.ui.select`.
local function use_float()
  local picker = require("whlah.config").options.picker
  return picker == "float" or (picker ~= "select" and #vim.api.nvim_list_uis() > 0)
end

--- Choose one of `items`: a floating list with a preview beside it, or `vim.ui.select`.
---@param items any[]
---@param opts whlah.PickOpts
function M.pick(items, opts)
  if #items == 0 then
    return warn("nothing to choose from")
  end
  if not use_float() then
    return vim.ui.select(items, {
      prompt = opts.title,
      format_item = function(item)
        return (opts.format(item))
      end,
    }, function(item)
      if item then
        opts.on_choice(item)
      end
    end)
  end

  local total_w, total_h = math.floor(vim.o.columns * 0.9), math.floor(vim.o.lines * 0.7)
  local row, col = math.floor((vim.o.lines - total_h) / 2), math.floor((vim.o.columns - total_w) / 2)
  local list_w = opts.preview and math.floor(total_w * 0.4) or total_w
  local lbuf = vim.api.nvim_create_buf(false, true)
  local lines = {}
  for i, item in ipairs(items) do
    lines[i] = (opts.format(item))
  end
  vim.api.nvim_buf_set_lines(lbuf, 0, -1, false, lines)
  for i, item in ipairs(items) do
    local _, spans = opts.format(item)
    for _, sp in ipairs(spans or {}) do
      vim.api.nvim_buf_set_extmark(lbuf, ns, i - 1, sp[1], { end_col = sp[2], hl_group = sp[3] })
    end
  end
  vim.bo[lbuf].modifiable = false
  vim.bo[lbuf].bufhidden = "wipe"
  local lwin = vim.api.nvim_open_win(lbuf, true, {
    relative = "editor", row = row, col = col, width = list_w, height = total_h,
    style = "minimal", border = "rounded", title = " " .. opts.title .. " ",
  })
  vim.wo[lwin].cursorline = true

  local pbuf, pwin
  if opts.preview then
    pbuf = vim.api.nvim_create_buf(false, true)
    vim.bo[pbuf].bufhidden = "wipe"
    pwin = vim.api.nvim_open_win(pbuf, false, {
      relative = "editor", row = row, col = col + list_w + 2, width = total_w - list_w - 2, height = total_h,
      style = "minimal", border = "rounded", title = " preview ", focusable = false,
    })
    vim.wo[pwin].wrap = true
    vim.wo[pwin].linebreak = true
  end

  local function current()
    return items[vim.api.nvim_win_get_cursor(lwin)[1]]
  end
  local function show_preview()
    if not (pbuf and vim.api.nvim_buf_is_valid(pbuf)) then
      return
    end
    local item = current()
    opts.preview(item, function(text, ft)
      -- the cursor may have moved on while the statement was loading
      if current() ~= item or not vim.api.nvim_buf_is_valid(pbuf) then
        return
      end
      vim.api.nvim_buf_set_lines(pbuf, 0, -1, false, text)
      vim.bo[pbuf].filetype = ft or ""
    end)
  end
  local function close()
    for _, w in ipairs({ pwin, lwin }) do
      if w and vim.api.nvim_win_is_valid(w) then
        pcall(vim.api.nvim_win_close, w, true)
      end
    end
  end
  local function choose()
    local item = current()
    close()
    opts.on_choice(item)
  end
  for _, key in ipairs({ "q", "<Esc>" }) do
    vim.keymap.set("n", key, close, { buffer = lbuf, nowait = true })
  end
  vim.keymap.set("n", "<CR>", choose, { buffer = lbuf, nowait = true })
  vim.api.nvim_create_autocmd("CursorMoved", { buffer = lbuf, callback = show_preview })
  vim.api.nvim_create_autocmd("BufWipeout", { buffer = lbuf, once = true, callback = close })
  show_preview()
end

local difficulty_group = { easy = "WhlahEasy", medium = "WhlahMedium", hard = "WhlahHard" }

--- Line and spans of a problem of `list --json`: number, title, colored difficulty.
---@param p table
local function format_problem(p)
  local head = ("%4d. %s"):format(p.id, p.title or p.slug)
  local diff = p.difficulty or ""
  local line = head .. "  " .. diff
  return line, { { #head + 2, #line, difficulty_group[diff] or "Normal" } }
end

local preview_cache = {}

local function preview_problem(p, set)
  local cached = preview_cache[p.id]
  if cached then
    return set(cached, "markdown")
  end
  set({ "loading..." }, nil)
  cli.json({ "show", tostring(p.id) }, function(data)
    local text = data and vim.split(data.statement or "", "\n", { plain = true }) or { "no statement" }
    preview_cache[p.id] = text
    set(text, "markdown")
  end)
end

--- `:Whlah list [filters] [words]`: pick a problem of the catalogue and open it.
--- Filters are the binary's own (`-d easy`, `-t dp`, `-c <category>`, `-a`, `-n 20`);
--- a language word or `--lang` chooses the language of the answer.
---@param args string[]
function M.list(args)
  local forward, lang = {}, nil
  local i = 1
  local with_value = { ["-d"] = true, ["--difficulty"] = true, ["-t"] = true, ["--tag"] = true,
    ["-c"] = true, ["--category"] = true, ["-n"] = true, ["--limit"] = true }
  while i <= #args do
    local a = args[i]
    if a == "--lang" or a == "-l" then
      lang = args[i + 1]
      i = i + 1
    elseif a:sub(1, 2) == "--" and select(2, layout.parse({ "_", a })) then
      lang = select(2, layout.parse({ "_", a }))
    elseif with_value[a] then
      vim.list_extend(forward, { a, args[i + 1] })
      i = i + 1
    else
      table.insert(forward, a)
    end
    i = i + 1
  end
  cli.json(vim.list_extend({ "list" }, forward), function(data, err)
    if not data then
      return warn(err or "cannot list the problems")
    end
    if #data.problems == 0 then
      return warn("no problem matches")
    end
    M.pick(data.problems, {
      title = ("Problems (%d)"):format(data.total or #data.problems),
      format = format_problem,
      preview = preview_problem,
      on_choice = function(p)
        local _, canonical = layout.parse({ "_", "--lang", lang or "" })
        layout.open(tostring(p.id), canonical)
      end,
    })
  end)
end

--- Dated copies of the answer of a session in `history/<n>/`, newest first.
---@param s whlah.Session
---@return { path: string, stamp: string, tag: string }[]
function M.attempts(s)
  local ext = layout.extension[s.lang or ""]
  local dir = vim.fs.joinpath(require("whlah.complete").home(), "history", tostring(s.id))
  local out = {}
  for name, kind in vim.fs.dir(dir) do
    if kind == "file" and ext and name:sub(-#ext - 1) == "." .. ext then
      local day, time, rest = name:sub(1, -#ext - 2):match("^(%d+)%-(%d+)%-%d+%-(.+)$")
      if day then
        local tag = rest:gsub("^%d+%-", "")
        local stamp = ("%s-%s-%s %s:%s:%s"):format(day:sub(1, 4), day:sub(5, 6), day:sub(7, 8),
          time:sub(1, 2), time:sub(3, 4), time:sub(5, 6))
        table.insert(out, { path = vim.fs.joinpath(dir, name), stamp = stamp, tag = tag, name = name })
      end
    end
  end
  table.sort(out, function(a, b)
    return a.name > b.name
  end)
  return out
end

--- Show an old version in a diff against the current answer, in the problem tab.
---@param s whlah.Session
---@param attempt { path: string, stamp: string, tag: string }
function M.diff(s, attempt)
  if not vim.api.nvim_win_is_valid(s.answer_win) then
    return warn("the answer window is closed")
  end
  -- Choosing the same attempt again must not fail with E95 on its buffer name: the old
  -- window goes first, and a buffer left under the name is wiped.
  if s.diff_win and vim.api.nvim_win_is_valid(s.diff_win) then
    vim.api.nvim_win_close(s.diff_win, true)
  end
  local name = ("whlah://history/%s %s"):format(attempt.stamp, attempt.tag)
  local old = vim.fn.bufnr("^" .. vim.fn.escape(name, "\\.*$^~[]") .. "$")
  if old ~= -1 and vim.api.nvim_buf_is_valid(old) then
    pcall(vim.api.nvim_buf_delete, old, { force = true })
  end
  vim.api.nvim_set_current_win(s.answer_win)
  local answer_win = s.answer_win
  vim.cmd("diffthis")
  vim.cmd("leftabove vsplit")
  local win = vim.api.nvim_get_current_win()
  local buf = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, vim.fn.readfile(attempt.path))
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].modifiable = false
  vim.bo[buf].filetype = vim.bo[vim.api.nvim_win_get_buf(answer_win)].filetype
  vim.api.nvim_buf_set_name(buf, name)
  vim.api.nvim_win_set_buf(win, buf)
  vim.wo[win].winbar = ("%%#Title# %s %%* %s"):format(attempt.stamp, attempt.tag)
  vim.cmd("diffthis")
  s.diff_win = win
  vim.keymap.set("n", "q", function()
    if vim.api.nvim_win_is_valid(win) then
      vim.api.nvim_win_close(win, true)
    end
  end, { buffer = buf, desc = "close the old version" })
  vim.api.nvim_create_autocmd("WinClosed", {
    pattern = tostring(win),
    once = true,
    callback = function()
      s.diff_win = nil
      if vim.api.nvim_win_is_valid(answer_win) then
        vim.api.nvim_win_call(answer_win, function()
          vim.cmd("diffoff")
        end)
      end
    end,
  })
end

--- `:Whlah history`: attempts of the open problem; choosing one diffs it with the answer.
function M.history()
  local s = layout.session()
  if not s then
    return warn("no problem is open in this tab")
  end
  local items = M.attempts(s)
  if #items == 0 then
    return warn("no attempt saved yet for this problem and language")
  end
  M.pick(items, {
    title = ("History of %d. %s"):format(s.id, s.slug),
    format = function(a)
      local line = a.stamp .. "  " .. a.tag
      local manual = a.tag == "saved" or a.tag == "closed" or a.tag == "previous"
      return line, { { #a.stamp + 2, #line, manual and "Comment" or require("whlah.judge").highlight(a.tag) } }
    end,
    preview = function(a, set)
      set(vim.fn.readfile(a.path), vim.bo[vim.api.nvim_win_get_buf(s.answer_win)].filetype)
    end,
    on_choice = function(a)
      M.diff(s, a)
    end,
  })
end

--- `:Whlah save`: keep the answer of the open problem as a new version.
function M.save()
  local s = layout.session()
  if not s then
    return warn("no problem is open in this tab")
  end
  layout.save(s, function(res)
    if res.code == 0 then
      vim.notify("Whlah: saved " .. s.slug)
    end
  end)
end

--- `:Whlah close`: save the answer, remove its file and close the tab.
function M.close()
  local s = layout.session()
  if not s then
    return warn("no problem is open in this tab")
  end
  layout.close(s)
end

--- `:Whlah reset`: delete the whole home folder, only after an explicit yes.
function M.reset()
  local home = require("whlah.complete").home()
  local ok, choice = pcall(vim.fn.confirm,
    ("Delete everything in %s (data, saved code and history)? This cannot be undone."):format(home),
    "&Yes\n&No", 2)
  if not ok or choice ~= 1 then
    return vim.notify("Whlah: reset cancelled")
  end
  cli.run({ "reset", "--yes" }, function(res)
    local text = vim.trim(res.stdout ~= "" and res.stdout or res.stderr)
    vim.notify(text ~= "" and text or "Whlah: reset done", res.code == 0 and vim.log.levels.INFO or vim.log.levels.ERROR)
  end)
end

return M
