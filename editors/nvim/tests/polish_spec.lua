-- Details found by trying the plugin on the real catalogue.
local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

return {
  statement_hides_categories_and_tags_until_hints = function()
    local lines = require("whlah.layout").statement_lines({
      statement = "# 1. Two Sum\n\n- **Difficulty:** Easy\n- **Categories:** hashing\n- **Tags:** Array, Hash Table\n\n## Statement",
    })
    eq(lines, { "# 1. Two Sum", "", "- **Difficulty:** Easy", "", "## Statement" })
  end,

  accepted_summary_rounds_time_and_memory = function()
    local lines = require("whlah.judge").summary({
      verdict = "accepted", tests = 32, maxMs = 0.031083, peakMb = 0.0068359375,
    })
    assert(vim.tbl_contains(lines, "slowest 0.03 ms, peak 0.0 MB"), vim.inspect(lines))
  end,

  stats_keeps_long_category_names_and_says_one_day = function()
    local lines = require("whlah.stats").render({
      solved = 1, total = 10, streak = 1, longestStreak = 1,
      byDifficulty = { { name = "easy", solved = 1, total = 10 } },
      byCategory = { { name = "dynamic-programming", solved = 1, total = 4 } },
      byLanguage = {}, attemptedNotSolved = {}, perDay = {},
    }, 100, 20000)
    local text = table.concat(lines, "\n")
    assert(text:find("dynamic-programming ", 1, true), text)
    assert(text:find("Streak 1 day   Longest 1 day", 1, true), text)
  end,
}
