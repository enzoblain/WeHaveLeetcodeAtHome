-- Stats dashboard tests on a fixture of `stats --json`, with a fixed "today".
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local stats = require("whlah.stats")
-- 2024-06-12 is a Wednesday.
local TODAY = math.floor(os.time({ year = 2024, month = 6, day = 12, hour = 12 }) / 86400)

local fixture = {
  solved = 6, total = 40, streak = 3, longestStreak = 5,
  byDifficulty = {
    { name = "easy", solved = 4, total = 8 },
    { name = "medium", solved = 2, total = 8 },
    { name = "hard", solved = 0, total = 4 },
  },
  byCategory = { { name = "Arrays", solved = 3, total = 6 } },
  byLanguage = { { id = "python", name = "Python", solved = 4 }, { id = "rust", name = "Rust", solved = 2 } },
  attemptedNotSolved = {},
  perDay = {
    { date = "2024-06-12", solved = 1, attempts = 2 },
    { date = "2024-06-11", solved = 1, attempts = 8 },
    { date = "2024-06-10", solved = 0, attempts = 1 },
  },
}

local function find(lines, prefix)
  for i, l in ipairs(lines) do
    if vim.startswith(l, prefix) then
      return i, l
    end
  end
  error("no line starting with " .. prefix)
end

local function count(text, ch)
  return select(2, text:gsub(ch, ""))
end

local function groups_on(spans, line)
  local out = {}
  for _, s in ipairs(spans) do
    if s[1] == line - 1 then
      out[s[4]] = true
    end
  end
  return out
end

return {
  bars_have_the_right_widths = function()
    local lines = stats.render(fixture, 80, TODAY)
    local bar_w = math.max(10, math.min(40, 80 - 12 - 14))
    local _, easy = find(lines, "easy")
    eq(count(easy, "█"), bar_w / 2, "half of the easy bar")
    eq(count(easy, "█") + count(easy, "░"), bar_w)
    local _, medium = find(lines, "medium")
    eq(count(medium, "█"), bar_w / 4)
    local _, hard = find(lines, "hard")
    eq(count(hard, "█"), 0)
    assert(easy:find("4/8", 1, true))
    eq(stats.bar_width(1, 1000, 20), 1, "a nonzero part stays visible")
  end,

  heatmap_has_52_columns = function()
    local lines = stats.render(fixture, 80, TODAY)
    local first = find(lines, "Mon")
    local cols = {}
    for row = 0, 6 do
      local line = lines[first + row]
      cols[row] = vim.fn.strchars(line) - 4
    end
    for row = 0, 6 do
      eq(cols[row], 52, "row " .. row)
    end
    -- today is a Wednesday: its column holds Mon..Wed and nothing after
    local wed = lines[first + 2]
    eq(vim.fn.strcharpart(wed, 55, 1), "■")
    eq(vim.fn.strcharpart(lines[first + 3], 55, 1), " ")
  end,

  streaks_are_shown = function()
    local lines = stats.render(fixture, 80, TODAY)
    local _, l = find(lines, "Streak")
    eq(l, "Streak 3 days   Longest 5 days")
    local _, head = find(lines, "Solved")
    eq(head, "Solved 6 / 40")
  end,

  sparkline_follows_attempts = function()
    local lines = stats.render(fixture, 80, TODAY)
    local i = find(lines, "Attempts per day")
    local spark = lines[i + 1]
    local chars = vim.fn.split(spark, "\\zs")
    eq(chars[#chars], "▂", "today: 2 of 8 attempts")
    eq(chars[#chars - 1], "█", "peak")
    eq(chars[#chars - 2], "▁", "one attempt")
  end,

  every_element_has_a_highlight = function()
    local lines, spans = stats.render(fixture, 80, TODAY)
    for _, label in ipairs({ "Solved", "Streak", "Difficulty", "Category", "Language", "Last 52", "Attempts", "easy", "Arrays", "Python", "Mon" }) do
      local i = find(lines, label)
      assert(next(groups_on(spans, i)), "no highlight on " .. label)
    end
    local easy = groups_on(spans, (find(lines, "easy")))
    assert(easy.WhlahEasy and easy.WhlahBarEmpty, "easy bar colors")
    assert(groups_on(spans, (find(lines, "medium"))).WhlahMedium)
    assert(groups_on(spans, (find(lines, "hard"))).WhlahHard)
    local heat = groups_on(spans, (find(lines, "Mon")))
    assert(heat.WhlahHeat0, "empty days are drawn")
    for _, s in ipairs(spans) do
      eq(vim.fn.hlexists(s[4]), 1, s[4] .. " is defined")
    end
  end,

  tab_draws_redraws_and_closes = function()
    local tabs = #vim.api.nvim_list_tabpages()
    local buf = stats.show(fixture)
    eq(#vim.api.nvim_list_tabpages(), tabs + 1)
    local marks = vim.api.nvim_buf_get_extmarks(buf, vim.api.nvim_create_namespace("whlah_stats"), 0, -1, {})
    assert(#marks > 20, "highlights are applied to the buffer")
    local before = vim.api.nvim_buf_get_lines(buf, 0, -1, false)
    local win = vim.api.nvim_get_current_win()
    vim.cmd("rightbelow vsplit")
    vim.api.nvim_win_set_width(win, 50)
    vim.api.nvim_exec_autocmds("WinResized", {})
    assert(not vim.deep_equal(before, vim.api.nvim_buf_get_lines(buf, 0, -1, false)), "redrawn narrower")
    vim.cmd("close")
    vim.api.nvim_set_current_win(win)
    vim.api.nvim_feedkeys("q", "x", false)
    eq(#vim.api.nvim_list_tabpages(), tabs)
  end,
}
