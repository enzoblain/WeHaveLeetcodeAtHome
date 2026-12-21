local function eq(a, b)
  assert(vim.deep_equal(a, b), "expected " .. vim.inspect(b) .. " got " .. vim.inspect(a))
end

return {
  bare_language_becomes_a_flag = function()
    local build = require("whlah").build_args
    eq(build({ "open", "1", "py" }), { "open", "1", "--lang", "py" })
    eq(build({ "test", "two-sum", "rust" }), { "test", "two-sum", "--lang", "rust" })
    eq(build({ "random", "py" }), { "random", "--lang", "py" })
  end,

  flags_and_other_words_are_untouched = function()
    local build = require("whlah").build_args
    eq(build({ "open", "1", "--lang", "py" }), { "open", "1", "--lang", "py" })
    eq(build({ "open", "1", "--py" }), { "open", "1", "--py" })
    eq(build({ "list", "rust" }), { "list", "rust" })
  end,

  bare_language_suppresses_the_default = function()
    require("whlah").setup({ default_language = "ocaml" })
    eq(require("whlah").build_args({ "open", "1", "py" }), { "open", "1", "--lang", "py" })
    eq(require("whlah").build_args({ "open", "1" }), { "open", "1", "--lang", "ocaml" })
  end,

  converted_arguments_are_accepted_by_the_binary = function()
    if vim.fn.executable("whlah") == 0 then
      return
    end
    local args = require("whlah").build_args({ "open", "1", "py" })
    table.insert(args, 2, "--help")
    local res = vim.system(vim.list_extend({ "whlah" }, args), { text = true }):wait(5000)
    assert(res.code == 0, res.stderr)
  end,
}
