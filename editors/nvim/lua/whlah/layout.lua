-- The problem tab: statement on one side, the answer file on the other.
local cli = require("whlah.cli")

local M = {}

-- Language words and flags the plugin accepts, and the extension of each answer file.
local canonical = {
  odin = "odin", rust = "rust", py = "py", python = "py", cpp = "cpp",
  hs = "hs", haskell = "hs", ocaml = "ocaml",
}
local extension = { odin = "odin", rust = "rs", py = "py", cpp = "cpp", hs = "hs", ocaml = "ml" }
M.extension = extension

---@class whlah.Session
---@field tab integer
---@field id integer
---@field slug string
---@field lang string|nil canonical language of the answer
---@field dir string
---@field statement_buf integer
---@field statement_win integer
---@field answer_win integer
---@field data table the `show --json` object
---@field hints boolean
---@field closed boolean the layout is gone
---@field closing boolean|nil `whlah close` is running
---@field judging boolean|nil a test is running
---@field verdict string|nil last verdict
---@field pending table|nil verdict to show when the user returns to the tab

---@type table<integer, whlah.Session> by tab handle
local sessions = {}

require("whlah.highlights")

local function warn(msg)
  vim.notify("Whlah: " .. msg, vim.log.levels.WARN)
end

--- Split `open` style arguments into a problem and a language.
---@param args string[] arguments after the subcommand
---@return string|nil problem, string|nil lang
function M.parse(args)
  local problem, lang
  local i = 1
  while i <= #args do
    local a = args[i]
    if a == "--lang" or a == "-l" then
      i = i + 1
      lang = canonical[args[i] or ""] or lang
    elseif a:sub(1, 2) == "--" and canonical[a:sub(3)] then
      lang = canonical[a:sub(3)]
    elseif canonical[a] and problem then
      lang = canonical[a]
    elseif not problem then
      problem = a
    end
    i = i + 1
  end
  return problem, lang
end

local function work_dir()
  local dir = require("whlah.config").options.work_dir or vim.fs.joinpath(vim.fn.stdpath("state"), "whlah", "work")
  vim.fn.mkdir(dir, "p")
  return dir
end

--- The answer file `whlah open` left in `dir` for a problem.
local function find_answer(dir, id, slug, lang)
  local stem = ("%04d-%s"):format(id, slug)
  if lang then
    local path = vim.fs.joinpath(dir, stem .. "." .. extension[lang])
    return vim.uv.fs_stat(path) and path or nil
  end
  return vim.fn.glob(vim.fs.joinpath(dir, stem .. ".*"), false, true)[1]
end

local function lang_of(path)
  local ext = path:match("%.(%w+)$")
  for name, e in pairs(extension) do
    if e == ext then
      return name
    end
  end
end

local function winbar(data)
  local function esc(s)
    return (tostring(s):gsub("%%", "%%%%"))
  end
  local parts = { ("%%#Title# %d. %s %%*"):format(data.id, esc(data.title)) }
  local diff = data.difficulty
  if diff then
    table.insert(parts, ("%%#Whlah%s#%s%%*"):format(diff:sub(1, 1):upper() .. diff:sub(2), esc(diff)))
  end
  local l = data.limits
  if type(l) == "table" then
    table.insert(parts, ("%d ms · %d MB"):format(l.timeMs, l.memoryMb))
  end
  return table.concat(parts, "  ")
end

-- Right side: language, last verdict and time spent, drawn on every redraw.
local function answer_bar(path)
  return ("%%#Title# answer %%* %s%%=%%{%%v:lua.require('whlah.comfort').winbar()%%}"):format(vim.fs.basename(path):gsub("%%", "%%%%"))
end

--- The statement without its category and tag lines, which `:Whlah hints` shows on demand.
local function statement_lines(data)
  local lines = {}
  for _, line in ipairs(vim.split(data.statement or "", "\n", { plain = true })) do
    if not (line:match("^%- %*%*Categories:%*%*") or line:match("^%- %*%*Tags:%*%*")) then
      table.insert(lines, line)
    end
  end
  return lines
end

local function make_statement(data)
  local buf = vim.api.nvim_create_buf(false, true)
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].swapfile = false
  local name = ("whlah://%04d-%s"):format(data.id, data.slug)
  -- A statement left over from an earlier tab of the same problem would make the name clash.
  for _, other in ipairs(vim.api.nvim_list_bufs()) do
    if other ~= buf and vim.api.nvim_buf_get_name(other):find(name, 1, true) then
      pcall(vim.api.nvim_buf_delete, other, { force = true })
    end
  end
  vim.api.nvim_buf_set_name(buf, name)
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, statement_lines(data))
  vim.bo[buf].filetype = "markdown"
  vim.bo[buf].modifiable = false
  vim.bo[buf].readonly = true
  return buf
end

--- The session of the current tab; none while it closes, so that no command recreates the file.
local function current_session()
  local s = sessions[vim.api.nvim_get_current_tabpage()]
  return s and not s.closing and s or nil
end

--- The problem session of the current tab, if the layout is open there.
---@return whlah.Session|nil
M.statement_lines = statement_lines

function M.session()
  return current_session()
end

--- The problem session of a tab, if the layout is open there.
---@param tab integer
---@return whlah.Session|nil
function M.session_of_tab(tab)
  return sessions[tab]
end

--- Session whose answer window shows `buf`.
---@param buf integer
---@return whlah.Session|nil
function M.session_of_buffer(buf)
  for _, s in pairs(sessions) do
    if not s.closing and vim.api.nvim_win_is_valid(s.answer_win) and vim.api.nvim_win_get_buf(s.answer_win) == buf then
      return s
    end
  end
end

--- Path of the answer file of a session, if it exists.
---@param s whlah.Session
---@param lang string|nil language of the file; the session's when omitted
---@return string|nil
function M.answer_path(s, lang)
  return find_answer(s.dir, s.id, s.slug, lang or s.lang)
end

--- Write the answer buffer if it has unsaved changes. A failed write is reported as an error.
---@param s whlah.Session
---@param lang string|nil language of the file to write; the session's when omitted
---@return boolean ok false when the write failed: the caller must stop
function M.write_answer(s, lang)
  local path = find_answer(s.dir, s.id, s.slug, lang or s.lang)
  local buf = path and vim.fn.bufnr(path) or -1
  if buf == -1 or not vim.bo[buf].modified then
    return true
  end
  local ok, err = pcall(vim.api.nvim_buf_call, buf, function()
    vim.cmd("write")
  end)
  if not ok or vim.bo[buf].modified then
    vim.notify("Whlah: cannot write the answer: " .. tostring(ok and "it is still modified" or err), vim.log.levels.ERROR)
    return false
  end
  return true
end

--- Save the answer of a session (writes the buffer first: `whlah save` reads the file).
---@return boolean started false when the write failed: the caller must stop
local function save(s, done)
  if not M.write_answer(s) then
    return false
  end
  local args = { "save", tostring(s.id) }
  if s.lang then
    vim.list_extend(args, { "--lang", s.lang })
  end
  cli.run(args, function(res)
    if res.code ~= 0 then
      warn("save failed: " .. vim.trim(res.stderr))
    end
    if done then
      done(res)
    end
  end, s.dir)
  return true
end

--- Save the answer of a session on request (`:Whlah save`).
---@param s whlah.Session
---@param done fun(res: table)|nil
function M.save(s, done)
  save(s, done)
end

--- Close a session: `whlah close` saves the answer and removes its file, then the tab goes.
--- Refused while a test runs (its verdict would be lost); when `whlah close` fails the tab stays.
---@param s whlah.Session
function M.close(s)
  if s.closed or s.closing then
    return
  end
  if s.judging then
    return warn("a test is running: close the problem after its verdict")
  end
  -- Mark it first: the write would otherwise start a test (`test_on_save`), and the tab's
  -- WinClosed handler would save, and so recreate the file.
  s.closing = true
  -- A failed write leaves everything open: the unsaved changes must not be lost.
  if not M.write_answer(s) then
    s.closing = nil
    return
  end
  local path = find_answer(s.dir, s.id, s.slug, s.lang)
  local buf = path and vim.fn.bufnr(path) or -1
  local args = { "close", tostring(s.id) }
  if s.lang then
    vim.list_extend(args, { "--lang", s.lang })
  end
  cli.run(args, function(res)
    s.closing = nil
    if res.code ~= 0 then
      warn("close failed: " .. vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
      if vim.api.nvim_win_is_valid(s.statement_win) and vim.api.nvim_win_is_valid(s.answer_win) then
        return
      end
    end
    s.closed = true
    sessions[s.tab] = nil
    pcall(vim.api.nvim_del_augroup_by_name, "whlah_tab_" .. s.tab)
    if res.code ~= 0 then
      -- the user closed a window meanwhile: the layout is over, but its buffer and file stay
      return
    end
    if vim.api.nvim_tabpage_is_valid(s.tab) then
      if #vim.api.nvim_list_tabpages() > 1 then
        vim.cmd("tabclose! " .. vim.api.nvim_tabpage_get_number(s.tab))
      else
        vim.cmd("enew")
      end
    end
    if buf ~= -1 and vim.api.nvim_buf_is_valid(buf) and not vim.bo[buf].modified then
      pcall(vim.api.nvim_buf_delete, buf, { force = true })
    end
  end, s.dir)
end

--- Create the tab once `show` and `open` have succeeded.
local function build(data, lang, dir, path)
  vim.cmd("tabnew")
  local tab = vim.api.nvim_get_current_tabpage()
  local left = vim.api.nvim_get_current_win()
  local buf = make_statement(data)
  vim.cmd("rightbelow vsplit")
  local right = vim.api.nvim_get_current_win()
  local statement_left = require("whlah.config").options.layout.statement ~= "right"
  local statement_win, answer_win = left, right
  if not statement_left then
    statement_win, answer_win = right, left
  end
  vim.api.nvim_win_set_buf(statement_win, buf)
  vim.api.nvim_win_call(answer_win, function()
    vim.cmd("edit " .. vim.fn.fnameescape(path))
  end)
  vim.wo[statement_win].wrap = true
  vim.wo[statement_win].linebreak = true
  vim.wo[statement_win].conceallevel = 2
  vim.wo[statement_win].concealcursor = "nc"
  vim.wo[statement_win].number = false
  vim.wo[statement_win].relativenumber = false
  vim.wo[statement_win].winbar = winbar(data)
  vim.wo[answer_win].winbar = answer_bar(path)
  local width = math.floor(vim.o.columns * require("whlah.config").options.layout.width)
  vim.api.nvim_win_set_width(statement_win, math.max(width, 20))
  vim.api.nvim_set_current_win(answer_win)
  vim.cmd("tcd " .. vim.fn.fnameescape(dir))

  local s = {
    tab = tab, id = data.id, slug = data.slug, lang = lang or lang_of(path), dir = dir,
    statement_buf = buf, statement_win = statement_win, answer_win = answer_win,
    data = data, hints = false, closed = false,
  }
  sessions[tab] = s
  require("whlah.comfort").start(s)
  local group = vim.api.nvim_create_augroup("whlah_tab_" .. tab, { clear = true })
  local function on_close(ev)
    local w = tonumber(ev.match)
    if s.closed or s.closing or (w ~= s.statement_win and w ~= s.answer_win) then
      return
    end
    s.closed = true
    save(s)
    sessions[tab] = nil
    vim.api.nvim_del_augroup_by_id(group)
    -- closing one side ends the layout: drop the other so the tab does not linger half open
    local other = w == s.statement_win and s.answer_win or s.statement_win
    if vim.api.nvim_win_is_valid(other) and #vim.api.nvim_tabpage_list_wins(tab) > 1 then
      vim.schedule(function()
        if vim.api.nvim_win_is_valid(other) then
          pcall(vim.api.nvim_win_close, other, true)
        end
      end)
    end
  end
  vim.api.nvim_create_autocmd("WinClosed", { group = group, callback = on_close })
  return s
end

--- Open a problem in a new tab: statement beside the answer.
---@param problem string number or slug
---@param lang string|nil canonical language
function M.open(problem, lang)
  lang = lang or canonical[require("whlah.config").options.default_language or ""]
  cli.json({ "show", problem }, function(data, err)
    if not data then
      return warn(err or "cannot read the problem")
    end
    local dir = work_dir()
    -- Answers of other languages stay in the folder, and the binary refuses to guess between
    -- them: name the language of the most recently touched one.
    if not lang then
      local newest, when = nil, -1
      for _, f in ipairs(vim.fn.glob(vim.fs.joinpath(dir, ("%04d-%s.*"):format(data.id, data.slug)), false, true)) do
        local st = vim.uv.fs_stat(f)
        local t = st and (st.mtime.sec * 1e9 + st.mtime.nsec) or -1
        if lang_of(f) and t > when then
          newest, when = lang_of(f), t
        end
      end
      lang = newest
    end
    local args = { "open", tostring(data.id) }
    if lang then
      vim.list_extend(args, { "--lang", lang })
    end
    cli.run(args, function(res)
      if res.code ~= 0 then
        return warn(vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
      end
      local path = find_answer(dir, data.id, data.slug, lang)
      if not path then
        return warn("`whlah open` left no answer file in " .. dir)
      end
      build(data, lang, dir, path)
    end, dir)
  end)
end

--- `:Whlah hints`: show the tags of the problem under the statement.
function M.hints()
  local s = current_session()
  if not s then
    return warn("no problem is open in this tab")
  end
  if s.hints then
    return
  end
  s.hints = true
  local tags = s.data.tags or {}
  local buf = s.statement_buf
  vim.bo[buf].modifiable = true
  vim.api.nvim_buf_set_lines(buf, -1, -1, false, {
    "", "---", "", "**Tags:** " .. (#tags > 0 and table.concat(tags, ", ") or "none"),
  })
  vim.bo[buf].modifiable = false
  vim.bo[buf].modified = false
end

--- `:Whlah lang <lang>`: replace the answer by the one in another language.
---@param lang string|nil
function M.switch(lang)
  local s = current_session()
  if not s then
    return warn("no problem is open in this tab")
  end
  if s.judging then
    return warn("a test is running: change the language after its verdict")
  end
  lang = canonical[lang or ""]
  if not lang then
    return warn("give a language: odin, rust, py, cpp, hs or ocaml")
  end
  if lang == s.lang then
    return
  end
  -- A failed write is already reported; switching would hide the unsaved answer.
  if not save(s) then
    return
  end
  cli.run({ "open", tostring(s.id), "--lang", lang }, function(res)
    if res.code ~= 0 then
      return warn(vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
    end
    local path = find_answer(s.dir, s.id, s.slug, lang)
    if not path or not vim.api.nvim_win_is_valid(s.answer_win) then
      return warn("cannot show the " .. lang .. " answer")
    end
    local old = vim.api.nvim_win_get_buf(s.answer_win)
    vim.api.nvim_win_call(s.answer_win, function()
      vim.cmd("edit " .. vim.fn.fnameescape(path))
    end)
    if old ~= vim.api.nvim_win_get_buf(s.answer_win) and vim.api.nvim_buf_is_valid(old) then
      pcall(vim.api.nvim_buf_delete, old, {})
    end
    s.lang = lang
    vim.wo[s.answer_win].winbar = answer_bar(path)
  end, s.dir)
end

--- Offer every problem of the built catalogue.
local function pick(on_choice)
  local problems = require("whlah.complete").problems()
  if #problems == 0 then
    return warn("no data: run `whlah fetch` first")
  end
  vim.ui.select(problems, {
    prompt = "Problem",
    format_item = function(p)
      return ("%d. %s"):format(p.id, p.slug)
    end,
  }, function(p)
    if p then
      on_choice(p)
    end
  end)
end

--- Subcommands handled here instead of being forwarded to the binary.
M.commands = {
  open = function(args)
    local rest = { unpack(args, 2) }
    local problem, lang = M.parse(rest)
    if problem then
      return M.open(problem, lang)
    end
    pick(function(p)
      M.open(tostring(p.id), lang)
    end)
  end,
  random = function(args)
    local _, lang = M.parse({ "_", unpack(args, 2) })
    -- Filters (`--difficulty easy`, `--tag dp`...) go to the binary; language words do not.
    local forward = { "random" }
    local skip = false
    for i = 2, #args do
      local a = args[i]
      if skip then
        skip = false
      elseif a == "--lang" or a == "-l" then
        skip = true
      elseif not (canonical[a] or (a:sub(1, 2) == "--" and canonical[a:sub(3)])) then
        table.insert(forward, a)
      end
    end
    cli.json(forward, function(data, err)
      if not data then
        return warn(err or "no random problem")
      end
      M.open(tostring(data.id), lang)
    end)
  end,
  daily = function(args)
    local _, lang = M.parse({ "_", unpack(args, 2) })
    local problems = require("whlah.complete").problems()
    if #problems == 0 then
      return warn("no data: run `whlah fetch` first")
    end
    -- One problem per UTC day, the same for everyone with the same catalogue.
    local day = math.floor(os.time() / 86400)
    M.open(tostring(problems[day % #problems + 1].id), lang)
  end,
  list = function(args)
    require("whlah.catalogue").list({ unpack(args, 2) })
  end,
  history = function()
    require("whlah.catalogue").history()
  end,
  save = function()
    require("whlah.catalogue").save()
  end,
  close = function()
    require("whlah.catalogue").close()
  end,
  reset = function()
    require("whlah.catalogue").reset()
  end,
  timer = function(args)
    require("whlah.comfort").command(args)
  end,
  stats = function()
    require("whlah.stats").open()
  end,
  hints = function()
    M.hints()
  end,
  lang = function(args)
    M.switch(args[2])
  end,
  test = function(args)
    require("whlah.judge").run(args, false)
  end,
  examples = function(args)
    require("whlah.judge").run(args, true)
  end,
}

return M
