-- `:Whlah stats`: a full tab drawn from `whlah stats --json`.
local cli = require("whlah.cli")

local M = {}

local set_hl = vim.api.nvim_set_hl
set_hl(0, "WhlahTitle", { link = "Title", default = true })
set_hl(0, "WhlahLabel", { link = "Comment", default = true })
set_hl(0, "WhlahBar", { link = "DiagnosticInfo", default = true })
set_hl(0, "WhlahBarEmpty", { link = "NonText", default = true })
set_hl(0, "WhlahStreak", { link = "DiagnosticWarn", default = true })
set_hl(0, "WhlahSpark", { link = "DiagnosticInfo", default = true })
set_hl(0, "WhlahHeat0", { link = "NonText", default = true })
for level = 1, 4 do
  set_hl(0, "WhlahHeat" .. level, { link = level < 3 and "DiagnosticHint" or "DiagnosticOk", default = true })
end

local WEEKS = 52
local FULL, EMPTY, CELL = "█", "░", "■"
local SPARK = { "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█" }
local difficulty_group = { easy = "WhlahEasy", medium = "WhlahMedium", hard = "WhlahHard" }

--- Days since 1970-01-01 of a civil date (proleptic Gregorian, no time zone).
---@param y integer
---@param m integer
---@param d integer
---@return integer
local function days_from_civil(y, m, d)
  y = m <= 2 and y - 1 or y
  local era = math.floor(y / 400)
  local yoe = y - era * 400
  local doy = math.floor((153 * (m + (m > 2 and -3 or 9)) + 2) / 5) + d - 1
  local doe = yoe * 365 + math.floor(yoe / 4) - math.floor(yoe / 100) + doy
  return era * 146097 + doe - 719468
end

---@param date string `YYYY-MM-DD`
---@return integer|nil
local function day_number(date)
  local y, m, d = tostring(date):match("^(%d+)-(%d+)-(%d+)$")
  return y and days_from_civil(tonumber(y), tonumber(m), tonumber(d)) or nil
end

--- Width of a bar of `part` out of `whole` on `cells` cells; a nonzero part is never invisible.
---@param part number
---@param whole number
---@param cells integer
---@return integer
function M.bar_width(part, whole, cells)
  if whole <= 0 or part <= 0 then
    return 0
  end
  return math.min(cells, math.max(1, math.floor(part / whole * cells + 0.5)))
end

--- Heat level 0..4 of a day from its attempts.
local function level(attempts)
  if attempts <= 0 then
    return 0
  end
  return math.min(4, attempts <= 1 and 1 or attempts <= 3 and 2 or attempts <= 6 and 3 or 4)
end

--- Build the dashboard: its lines and highlight spans `{ line, col, end_col, group }` (0-based,
--- byte columns). Pure, so tests can check it without a window.
---@param data table `stats --json`
---@param width integer Columns available.
---@param today integer|nil Day number of today (days since the epoch), for tests.
---@return string[] lines
---@return table[] spans
function M.render(data, width, today)
  today = today or math.floor(os.time() / 86400)
  local lines, spans = {}, {}
  local function add(text, marks)
    table.insert(lines, text)
    for _, mark in ipairs(marks or {}) do
      table.insert(spans, { #lines - 1, mark[1], mark[2], mark[3] })
    end
  end

  local label_w = 12
  local bar_w = math.max(10, math.min(40, width - label_w - 14))

  --- One bar row: label, bar, count.
  local function bar_row(name, part, whole, group, count, label_group)
    local label = ("%-" .. label_w .. "s"):format(name:sub(1, label_w - 1))
    local filled = M.bar_width(part, whole, bar_w)
    local bar = FULL:rep(filled) .. EMPTY:rep(bar_w - filled)
    local text = label .. bar .. " " .. (count or ("%d/%d"):format(part, whole))
    local fill_end = #label + #FULL * filled
    local marks = { { 0, #label, label_group or "WhlahLabel" } }
    if filled > 0 then
      table.insert(marks, { #label, fill_end, group })
    end
    if filled < bar_w then
      table.insert(marks, { fill_end, #label + #FULL * filled + #EMPTY * (bar_w - filled), "WhlahBarEmpty" })
    end
    add(text, marks)
  end

  local function section(title)
    add("")
    add(title, { { 0, #title, "WhlahTitle" } })
  end

  local head = ("Solved %d / %d"):format(data.solved or 0, data.total or 0)
  add(head, { { 0, #head, "WhlahTitle" } })
  local streak = ("Streak %d days   Longest %d days"):format(data.streak or 0, data.longestStreak or 0)
  add(streak, { { 0, #streak, "WhlahStreak" } })

  section("Difficulty")
  for _, key in ipairs({ "easy", "medium", "hard" }) do
    local d = vim.iter(data.byDifficulty or {}):find(function(row)
      return row.name == key
    end) or { solved = 0, total = 0 }
    bar_row(key, d.solved, d.total, difficulty_group[key], nil, difficulty_group[key])
  end

  section("Category")
  for _, c in ipairs(data.byCategory or {}) do
    bar_row(c.name, c.solved, c.total, "WhlahBar")
  end

  section("Language")
  local most = 0
  for _, l in ipairs(data.byLanguage or {}) do
    most = math.max(most, l.solved)
  end
  for _, l in ipairs(data.byLanguage or {}) do
    bar_row(l.name or l.id, l.solved, most, "WhlahBar", tostring(l.solved))
  end

  -- Calendar heatmap: columns are weeks (Monday first), the last one holds today.
  local per_day = {}
  for _, e in ipairs(data.perDay or {}) do
    local n = day_number(e.date)
    if n then
      per_day[n] = e
    end
  end
  section("Last 52 weeks")
  local monday = today - (today + 3) % 7
  local first = monday - (WEEKS - 1) * 7
  local names = { "Mon", "   ", "Wed", "   ", "Fri", "   ", "   " }
  for row = 0, 6 do
    local text, marks = names[row + 1] .. " ", { { 0, 3, "WhlahLabel" } }
    for week = 0, WEEKS - 1 do
      local n = first + week * 7 + row
      local e = per_day[n]
      local lvl = n <= today and level(e and e.attempts or 0) or nil
      if lvl then
        table.insert(marks, { #text, #text + #CELL, "WhlahHeat" .. lvl })
        text = text .. CELL
      else
        text = text .. " "
      end
    end
    add(text, marks)
  end

  -- Sparkline of attempts per day over the most recent days that fit.
  local days = math.max(7, math.min(WEEKS * 7, width - label_w))
  local counts, peak = {}, 0
  for i = 1, days do
    local e = per_day[today - days + i]
    counts[i] = e and e.attempts or 0
    peak = math.max(peak, counts[i])
  end
  section(("Attempts per day (last %d days, peak %d)"):format(days, peak))
  local spark = {}
  for i, c in ipairs(counts) do
    spark[i] = c <= 0 and SPARK[1] or SPARK[math.max(1, math.min(8, math.ceil(c / peak * 8)))]
  end
  local line = table.concat(spark)
  add(line, { { 0, #line, "WhlahSpark" } })

  add("")
  add("q  close", { { 0, 1, "WhlahTitle" }, { 1, 8, "WhlahLabel" } })
  return lines, spans
end

local ns = vim.api.nvim_create_namespace("whlah_stats")

--- Draw `data` in `buf`, as wide as `win`.
local function draw(buf, win, data)
  local lines, spans = M.render(data, vim.api.nvim_win_get_width(win))
  vim.bo[buf].modifiable = true
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.bo[buf].modifiable = false
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  for _, s in ipairs(spans) do
    vim.api.nvim_buf_set_extmark(buf, ns, s[1], s[2], { end_col = s[3], hl_group = s[4] })
  end
end

--- Show `data` in a new tab; it redraws on resize and `q` closes it.
---@param data table
---@return integer buf
function M.show(data)
  vim.cmd("tabnew")
  local win = vim.api.nvim_get_current_win()
  local buf = vim.api.nvim_get_current_buf()
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].swapfile = false
  vim.api.nvim_buf_set_name(buf, "whlah://stats")
  for _, opt in ipairs({ "number", "relativenumber", "list", "wrap", "cursorline" }) do
    vim.wo[win][opt] = false
  end
  vim.wo[win].winbar = "%#WhlahTitle# whlah stats"
  vim.b[buf].whlah_stats = true
  draw(buf, win, data)
  vim.keymap.set("n", "q", function()
    vim.cmd("tabclose")
  end, { buffer = buf, nowait = true, desc = "close the stats" })
  local group = vim.api.nvim_create_augroup("whlah_stats_" .. buf, { clear = true })
  vim.api.nvim_create_autocmd({ "VimResized", "WinResized" }, {
    group = group,
    callback = function()
      if vim.api.nvim_buf_is_valid(buf) and vim.api.nvim_win_is_valid(win) then
        draw(buf, win, data)
      end
    end,
  })
  vim.api.nvim_create_autocmd("BufWipeout", { group = group, buffer = buf, once = true, callback = function()
    pcall(vim.api.nvim_del_augroup_by_id, group)
  end })
  return buf
end

--- `:Whlah stats`: fetch the figures and open the dashboard.
function M.open()
  cli.json({ "stats" }, function(data, err)
    if not data then
      return vim.notify("Whlah: " .. (err or "cannot read the stats"), vim.log.levels.WARN)
    end
    M.show(data)
  end)
end

return M
