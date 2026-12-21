local function complete(line)
  return vim.fn.getcompletion(line, "cmdline")
end

local function eq(a, b, msg)
  assert(vim.deep_equal(a, b), (msg or "") .. " expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

--- A WHLAH_HOME holding a two-problem catalogue.
local function fake_home()
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir .. "/data", "p")
  vim.fn.writefile({ vim.json.encode({ problems = {
    { id = 1, slug = "two-sum" },
    { id = 2, slug = "add-two-numbers" },
  } }) }, dir .. "/data/index.json")
  vim.env.WHLAH_HOME = dir
  return dir
end

return {
  command_is_defined = function()
    eq(vim.fn.exists(":Whlah"), 2)
  end,

  completes_every_command = function()
    local got = complete("Whlah ")
    for _, c in ipairs(require("whlah.complete").commands) do
      assert(vim.tbl_contains(got, c), "missing " .. c)
    end
    eq(complete("Whlah te"), { "test" })
  end,

  completes_problems_and_languages = function()
    fake_home()
    eq(complete("Whlah open t"), { "two-sum" })
    assert(vim.tbl_contains(complete("Whlah show "), "1"))
    assert(vim.tbl_contains(complete("Whlah show "), "add-two-numbers"))
    eq(complete("Whlah open 1 py"), { "py" })
    assert(vim.tbl_contains(complete("Whlah test 1 "), "rust"))
    assert(vim.tbl_contains(complete("Whlah open 1 --lang "), "ocaml"))
    eq(complete("Whlah list zz"), {})
  end,

  completion_without_data_is_empty = function()
    vim.env.WHLAH_HOME = vim.fn.tempname()
    eq(complete("Whlah show "), {})
  end,

  setup_without_options_works = function()
    require("whlah").setup()
    local o = require("whlah.config").options
    eq(o.binary, "whlah")
    eq(o.layout.statement, "left")
    eq(o.keymaps, {})
  end,

  setup_merges_options_and_maps_keys = function()
    require("whlah").setup({ binary = "/x/whlah", layout = { width = 0.4 }, keymaps = { ["<leader>zl"] = "list" } })
    local o = require("whlah.config").options
    eq(o.binary, "/x/whlah")
    eq(o.layout, { statement = "left", width = 0.4 })
    assert(vim.fn.maparg("<leader>zl", "n") ~= "")
  end,

  default_language_applies_to_open_only = function()
    require("whlah").setup({ default_language = "py" })
    local w = require("whlah")
    eq(w.build_args({ "open", "1" }), { "open", "1", "--lang", "py" })
    eq(w.build_args({ "open", "1", "--rust" }), { "open", "1", "--rust" })
    eq(w.build_args({ "test", "1" }), { "test", "1" })
  end,

  cli_runs_async_and_reports_missing_binary = function()
    require("whlah").setup({ binary = "/nonexistent/whlah" })
    local res
    require("whlah.cli").run({ "--version" }, function(r)
      res = r
    end)
    assert(res == nil, "callback must not run synchronously")
    vim.wait(2000, function()
      return res ~= nil
    end)
    eq(res.code, 127)
  end,

  cli_runs_a_real_binary = function()
    require("whlah").setup({ binary = "echo" })
    local res
    require("whlah.cli").run({ "hi" }, function(r)
      res = r
    end)
    vim.wait(2000, function()
      return res ~= nil
    end)
    eq(vim.trim(res.stdout), "hi")
  end,

  health_reports_missing_binary_as_error = function()
    require("whlah").setup({ binary = "/nonexistent/whlah" })
    local errors = vim.tbl_filter(function(i)
      return i[1] == "error"
    end, require("whlah.health").collect())
    eq(#errors, 1)
    assert(errors[1][2]:find("/nonexistent/whlah", 1, true))
  end,

  checkhealth_shows_the_error = function()
    require("whlah").setup({ binary = "/nonexistent/whlah" })
    vim.cmd("checkhealth whlah")
    -- Since Neovim 0.12 `:checkhealth` fills its buffer asynchronously: wait for the report.
    local function text()
      return table.concat(vim.api.nvim_buf_get_lines(0, 0, -1, false), "\n")
    end
    vim.wait(5000, function()
      return text():find("/nonexistent/whlah", 1, true) ~= nil
    end)
    local text = text()
    assert(text:find("ERROR", 1, true), text)
    assert(text:find("/nonexistent/whlah", 1, true), text)
  end,

  health_accepts_an_existing_binary = function()
    require("whlah").setup({ binary = "echo" })
    for _, i in ipairs(require("whlah.health").collect()) do
      assert(i[1] ~= "error", i[2])
    end
  end,
}
