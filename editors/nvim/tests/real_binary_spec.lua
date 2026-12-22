-- The plugin against the real `whlah`: every other spec uses a fake binary, so only this one
-- notices when the JSON, the flags or the files of the CLI no longer match what the plugin reads.
-- Needs WHLAH_TEST_BINARY (path of a built `whlah`) and `python3`.
local BINARY = vim.env.WHLAH_TEST_BINARY

if not BINARY or BINARY == "" then
  assert(not vim.env.GITHUB_ACTIONS, "WHLAH_TEST_BINARY must be set in CI: these tests may not be skipped there")
  io.stdout:write("SKIP real_binary_spec.lua: set WHLAH_TEST_BINARY to a built whlah (cd cli && cargo build)\n")
  return {}
end
-- The plugin runs the binary from the work folder, where a relative path would not resolve.
BINARY = vim.fn.fnamemodify(BINARY, ":p")
assert(vim.fn.executable(BINARY) == 1, "WHLAH_TEST_BINARY is not an executable file: " .. BINARY)

local repo = vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h:h:h:h")
local layout = require("whlah.layout")

local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

local function wait(cond, msg)
  assert(vim.wait(30000, cond, 20), msg or "timeout")
end

local function read(path)
  return vim.fn.readfile(vim.fs.joinpath(repo, path))
end

--- A home holding a catalogue of two of the hand-written schema examples.
local function make_home(home)
  local problems = {}
  for _, folder in ipairs({ "0001-two-sum", "0206-reverse-linked-list" }) do
    local target = vim.fs.joinpath(home, "data", "problems", folder)
    vim.fn.mkdir(target, "p")
    for _, file in ipairs({ "problem.json", "tests.json" }) do
      vim.fn.writefile(read("schema/examples/" .. folder .. "/" .. file), target .. "/" .. file)
    end
    local p = vim.json.decode(table.concat(read("schema/examples/" .. folder .. "/problem.json"), "\n"))
    vim.fn.writefile({ "# " .. p.title, "", "Fixture statement of " .. p.slug .. "." }, target .. "/README.md")
    table.insert(problems, {
      id = p.id, slug = p.slug, title = p.title, difficulty = p.difficulty,
      tags = p.tags, categories = p.categories, folder = folder,
    })
  end
  vim.fn.writefile({ vim.json.encode({ formatVersion = 1, problems = problems }) }, home .. "/data/index.json")
  vim.fn.writefile({ "whlah home" }, home .. "/.whlah-home")
end

--- Run a case in a throwaway home, and leave no tab, window or variable behind even if it fails.
local function case(body)
  return function()
    local dir = vim.fn.tempname()
    local env = { home = dir .. "/home", work = dir .. "/work" }
    make_home(env.home)
    local previous = vim.env.WHLAH_HOME
    vim.env.WHLAH_HOME = env.home
    require("whlah").setup({ binary = BINARY, work_dir = env.work, picker = "select" })
    local ok, err = xpcall(body, debug.traceback, env)
    vim.cmd("cclose")
    -- Closing a tab by hand would start a save that outlives the home it writes in.
    for _, tab in ipairs(vim.api.nvim_list_tabpages()) do
      local s = layout.session_of_tab(tab)
      if s then
        layout.close(s)
        vim.wait(5000, function()
          return not vim.api.nvim_tabpage_is_valid(tab)
        end, 20)
      end
    end
    while #vim.api.nvim_list_tabpages() > 1 do
      vim.cmd("tabclose!")
    end
    vim.env.WHLAH_HOME = previous
    vim.fn.delete(dir, "rf")
    assert(ok, err)
  end
end

local function lines_of(win)
  return vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(win), 0, -1, false)
end

local function wait_layout()
  wait(function()
    return layout.session() ~= nil
  end, "no problem tab")
  return layout.session()
end

local function open_two_sum()
  vim.cmd("Whlah open 1 py")
  return wait_layout()
end

--- Put a file of the repository in the answer, run `command` and return the verdict window's lines.
local function judge(s, answer, command)
  vim.api.nvim_set_current_tabpage(s.tab)
  vim.api.nvim_set_current_win(s.answer_win)
  vim.api.nvim_buf_set_lines(vim.api.nvim_win_get_buf(s.answer_win), 0, -1, false, read(answer))
  s.verdict = nil
  vim.cmd(command)
  wait(function()
    return s.verdict ~= nil
  end, "no verdict")
  for _, win in ipairs(vim.api.nvim_list_wins()) do
    if vim.api.nvim_win_get_config(win).relative ~= "" then
      local lines = lines_of(win)
      vim.api.nvim_win_close(win, true)
      return lines
    end
  end
  error("no verdict window for " .. s.verdict)
end

--- Check the verdict window of an accepted run, whose time and memory vary.
local function assert_accepted(lines, count)
  eq(lines[1], "Accepted")
  eq(lines[#lines - 1], count .. " tests passed")
  assert(lines[#lines]:match("^slowest [%d.]+ ms, peak [%d.]+ MB$"), lines[#lines])
end

return {
  open_test_stats_and_close = case(function(env)
    local tabs = #vim.api.nvim_list_tabpages()
    local s = open_two_sum()
    local answer = env.work .. "/0001-two-sum.py"
    eq(vim.list_slice(lines_of(s.statement_win), 1, 3), { "# Two Sum", "", "Fixture statement of two-sum." })
    local bar = vim.wo[s.statement_win].winbar
    for _, text in ipairs({ "1. Two Sum", "easy", "1000 ms · 256 MB" }) do
      assert(bar:find(text, 1, true), "no `" .. text .. "` in " .. bar)
    end
    assert(table.concat(lines_of(s.answer_win), "\n"):find("def twoSum", 1, true), "no Python starter")
    vim.cmd("Whlah hints")
    assert(vim.tbl_contains(lines_of(s.statement_win), "**Tags:** Array, Hash Table"), "no tags")

    local lines = judge(s, "adapters/python/variants/wrong.py", "Whlah test --local")
    eq(lines, { "Wrong Answer", "test 2 of 4" })
    local diff = {}
    for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      if vim.wo[win].diff then
        local name = vim.wo[win].winbar:match("expected") or vim.wo[win].winbar:match("got")
        diff[name] = table.concat(lines_of(win)):gsub("%s+", "")
        if name == "expected" then
          assert(vim.wo[win].winbar:find('"nums"', 1, true), "no input in " .. vim.wo[win].winbar)
        end
      end
    end
    eq(diff, { expected = "[1,2]", got = "[0,1]" })
    vim.cmd("tabclose")

    assert_accepted(judge(s, "adapters/python/reference/0001-two-sum.py", "Whlah test --local"), 4)
    local tags = vim.tbl_map(function(a)
      return a.tag
    end, require("whlah.catalogue").attempts(s))
    eq(tags, { "accepted", "wrong-answer" }, "history")

    vim.cmd("Whlah stats")
    wait(function()
      return vim.b.whlah_stats
    end, "no stats tab")
    local text = table.concat(lines_of(0), "\n")
    for _, pattern in ipairs({
      "Solved 1 / 2", "Streak 1 day   Longest 1 day", "\neasy[^\n]* 1/2\n", "\nhash%-map[^\n]* 1/1\n", "\nPython[^\n]* 1\n",
    }) do
      assert(text:find(pattern), "no `" .. pattern .. "` in\n" .. text)
    end
    -- Only a day with attempts reaches the top of the sparkline.
    assert(vim.trim(text:match("Attempts per day[^\n]*\n([^\n]*)")):find("█", 1, true), "no attempt in\n" .. text)
    vim.cmd("tabclose")

    vim.api.nvim_set_current_tabpage(s.tab)
    vim.cmd("Whlah close")
    wait(function()
      return #vim.api.nvim_list_tabpages() == tabs
    end, "the problem tab is still open")
    eq(vim.fn.filereadable(answer), 0, "answer file")
    eq(#vim.fn.glob(env.home .. "/history/1/*-closed.py", false, true), 1, "saved copy")
  end),

  history_twice_and_lang_during_a_test = case(function()
    local s = open_two_sum()
    judge(s, "adapters/python/reference/0001-two-sum.py", "Whlah test --local")
    local original = vim.ui.select, nil
    vim.ui.select = function(items, _, on_choice)
      on_choice(items[1], 1)
    end
    for _ = 1, 2 do
      vim.api.nvim_set_current_tabpage(s.tab)
      vim.cmd("Whlah history")
    end
    vim.ui.select = original
    local named = vim.tbl_filter(function(b)
      return vim.api.nvim_buf_get_name(b):find("whlah://history", 1, true)
    end, vim.api.nvim_list_bufs())
    eq(#named, 1, "history buffers")
    vim.cmd("Whlah test --local")
    eq(s.judging, true)
    vim.cmd("Whlah lang rust")
    eq(s.lang, "py", "language changed during the run")
    wait(function()
      return not s.judging
    end, "no verdict")
    for _, win in ipairs(vim.api.nvim_list_wins()) do
      if vim.api.nvim_win_get_config(win).relative ~= "" then
        vim.api.nvim_win_close(win, true)
      end
    end
  end),

  examples_run_only_the_official_tests = case(function()
    local lines = judge(open_two_sum(), "adapters/python/reference/0001-two-sum.py", "Whlah examples --local")
    eq(lines[2], "examples only: nothing is recorded")
    assert_accepted(lines, 3)
  end),

  a_compile_error_points_at_the_line = case(function()
    local s = open_two_sum()
    eq(judge(s, "adapters/python/variants/broken.py", "Whlah test --local")[1], "Compile Error")
    local found = vim.diagnostic.get(vim.api.nvim_win_get_buf(s.answer_win))
    eq(#found, 1)
    assert(found[1].message:find("SyntaxError", 1, true), found[1].message)
    eq(#vim.fn.getqflist(), 1)
    eq(vim.fn.getqflist()[1].lnum, found[1].lnum + 1)
  end),

  list_offers_the_catalogue_and_opens_the_choice = case(function()
    local original, seen = vim.ui.select, nil
    vim.ui.select = function(items, opts, on_choice)
      seen = { prompt = opts.prompt, lines = vim.tbl_map(opts.format_item, items) }
      on_choice(items[1])
    end
    local ok, err = pcall(function()
      vim.cmd("Whlah list --py -n 1")
      wait(function()
        return seen ~= nil
      end, "nothing was offered")
    end)
    vim.ui.select = original
    assert(ok, err)
    -- The title counts every match, the list holds at most `-n` of them.
    eq(seen, { prompt = "Problems (2)", lines = { "   1. Two Sum  easy" } })
    eq(wait_layout().slug, "two-sum")
  end),
}
