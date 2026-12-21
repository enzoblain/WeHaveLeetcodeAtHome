-- Comfort: the statusline and winbar component, the timer of each problem and the keymaps.
local layout = require("whlah.layout")
require("whlah.highlights")

local M = {}

--- Default mappings under `<leader>l`: key to `:Whlah` arguments and description.
M.default_keymaps = {
  { "<leader>lo", "open", "Open a problem" },
  { "<leader>ll", "list", "Pick a problem from the catalogue" },
  { "<leader>lr", "random", "Open a random problem" },
  { "<leader>ld", "daily", "Open the daily problem" },
  { "<leader>lt", "test", "Judge the answer" },
  { "<leader>le", "examples", "Run the examples only" },
  { "<leader>lw", "save", "Save the answer as an attempt" },
  { "<leader>lq", "close", "Save and close the problem" },
  { "<leader>lh", "history", "Browse the attempts" },
  { "<leader>li", "hints", "Show the tags of the problem" },
  { "<leader>ls", "stats", "Open the statistics" },
  { "<leader>lT", "timer", "Show the timer" },
}

local applied = {}

--- Define the default keymaps (or remove them) according to the options, and declare the
--- group to which-key when it is installed.
function M.setup_keymaps()
  for _, lhs in ipairs(applied) do
    pcall(vim.keymap.del, "n", lhs)
  end
  applied = {}
  if not require("whlah.config").options.default_keymaps then
    return
  end
  for _, k in ipairs(M.default_keymaps) do
    vim.keymap.set("n", k[1], "<Cmd>Whlah " .. k[2] .. "<CR>", { desc = "whlah: " .. k[3] })
    table.insert(applied, k[1])
  end
  local ok, wk = pcall(require, "which-key")
  if ok and type(wk.add) == "function" then
    wk.add({ { "<leader>l", group = "whlah" } })
  end
end

--- Clock in seconds; replaced in tests.
---@return number
function M.now()
  return vim.uv.hrtime() / 1e9
end

---@class whlah.Timer
---@field session whlah.Session
---@field started number
---@field box number|nil time box in seconds
---@field over boolean the box has run out and the user has been told

---@type table<integer, whlah.Timer> by tab handle
local timers = {}
---@type table<integer, number> seconds already spent on a problem in closed layouts
local banked = {}
local handle

local function elapsed(t)
  return (banked[t.session.id] or 0) + M.now() - t.started
end

local function stop_if_idle()
  if next(timers) == nil and handle then
    handle:stop()
    handle:close()
    handle = nil
  end
end

--- One second of the timer: drop the timers of closed layouts, tell about an expired box
--- and redraw the bars.
function M.tick()
  for tab, t in pairs(timers) do
    if layout.session_of_tab(tab) ~= t.session then
      banked[t.session.id] = elapsed(t)
      timers[tab] = nil
    elseif t.box and not t.over and elapsed(t) >= t.box then
      t.over = true
      vim.notify(("Whlah: time box of %d min is over on %d. %s"):format(t.box / 60, t.session.id, t.session.data.title), vim.log.levels.WARN)
    end
  end
  stop_if_idle()
  vim.cmd("redrawstatus!")
end

--- Start the timer of a freshly opened layout; time already spent on the problem counts.
---@param s whlah.Session
function M.start(s)
  local minutes = require("whlah.config").options.time_box
  timers[s.tab] = { session = s, started = M.now(), box = minutes and minutes * 60 or nil, over = false }
  if not handle then
    handle = vim.uv.new_timer()
    handle:start(1000, 1000, vim.schedule_wrap(M.tick))
  end
end

--- Set or clear (`nil`) the time box of the current layout, in minutes.
---@param minutes number|nil
---@return boolean ok false outside a layout
function M.set_box(minutes)
  local s = layout.session()
  local t = s and timers[s.tab]
  if not t then
    return false
  end
  t.box = minutes and minutes * 60 or nil
  t.over = t.box ~= nil and elapsed(t) >= t.box
  return true
end

--- `mm:ss`, or `h:mm:ss` from one hour.
---@param seconds number
---@return string
function M.format(seconds)
  seconds = math.floor(seconds)
  if seconds >= 3600 then
    return ("%d:%02d:%02d"):format(seconds / 3600, seconds % 3600 / 60, seconds % 60)
  end
  return ("%02d:%02d"):format(seconds / 60, seconds % 60)
end

--- Time spent on the problem of a tab, with the box when there is one, or nil.
---@param tab integer
---@return string|nil text
---@return boolean over
function M.time_text(tab)
  local t = timers[tab]
  if not t then
    return nil, false
  end
  local text = M.format(elapsed(t))
  if t.box then
    text = text .. "/" .. M.format(t.box)
  end
  return text, t.box ~= nil and elapsed(t) >= t.box
end

local function session_of_window()
  local win = vim.g.statusline_winid
  if not win or win == 0 or not vim.api.nvim_win_is_valid(win) then
    win = vim.api.nvim_get_current_win()
  end
  return layout.session_of_tab(vim.api.nvim_win_get_tabpage(win))
end

local function escape(text)
  return (tostring(text):gsub("%%", "%%%%"))
end

--- Plain text for any statusline: problem, language, last verdict and time spent; empty
--- outside a problem tab.
---@return string
function M.statusline()
  local s = session_of_window()
  if not s then
    return ""
  end
  local parts = { ("%d. %s"):format(s.id, s.data.title) }
  if s.lang then
    table.insert(parts, s.lang)
  end
  if s.verdict then
    table.insert(parts, s.verdict)
  end
  local time = M.time_text(s.tab)
  if time then
    table.insert(parts, time)
  end
  return table.concat(parts, " · ")
end

--- Same content with highlight groups, for a winbar (`%{%...%}` evaluates it).
---@return string
function M.winbar()
  local s = session_of_window()
  if not s then
    return ""
  end
  local parts = {}
  if s.lang then
    table.insert(parts, escape(s.lang))
  end
  if s.verdict then
    table.insert(parts, ("%%#%s#%s%%*"):format(require("whlah.judge").highlight(s.verdict), escape(s.verdict)))
  end
  local time, over = M.time_text(s.tab)
  if time then
    table.insert(parts, ("%%#%s#%s%%*"):format(over and "WhlahTimerOver" or "WhlahTimer", time))
  end
  return table.concat(parts, " · ") .. " "
end

--- `:Whlah timer [minutes|off]`: show the time spent, or set or remove the time box.
---@param args string[]
function M.command(args)
  local s = layout.session()
  if not s then
    return vim.notify("Whlah: open a problem first", vim.log.levels.WARN)
  end
  local arg = args[2]
  if arg == "off" then
    M.set_box(nil)
  elseif arg then
    local minutes = tonumber(arg)
    if not minutes or minutes <= 0 then
      return vim.notify("Whlah: timer takes a number of minutes or `off`", vim.log.levels.WARN)
    end
    M.set_box(minutes)
  end
  vim.notify("Whlah: " .. (M.time_text(s.tab) or "no timer"))
end

return M
