-- The documentation: `:help whlah` opens, and the README install snippets work.
local root = vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h:h")

--- First fenced block of `lang` after the text `from` in the README.
local function fenced(lang, from)
  local text = table.concat(vim.fn.readfile(root .. "/README.md"), "\n")
  local start = assert(text:find(from, 1, true), "README misses: " .. from)
  return text:sub(start):match("```" .. lang .. "\n(.-)\n```")
end

return {
  help_whlah_opens = function()
    local tmp = vim.fn.tempname()
    vim.fn.mkdir(tmp .. "/doc", "p")
    vim.fn.writefile(vim.fn.readfile(root .. "/doc/whlah.txt"), tmp .. "/doc/whlah.txt")
    vim.cmd("helptags " .. vim.fn.fnameescape(tmp .. "/doc"))
    vim.opt.runtimepath:append(tmp)
    vim.cmd("help whlah")
    assert(vim.bo.filetype == "help", "filetype " .. vim.bo.filetype)
    assert(vim.fn.expand("%:t") == "whlah.txt")
    vim.cmd("help :Whlah")
    vim.cmd("help whlah-keymaps")
    vim.cmd("help whlah.setup()")
    vim.cmd("only")
  end,

  every_command_is_documented = function()
    local help = table.concat(vim.fn.readfile(root .. "/doc/whlah.txt"), "\n")
    local readme = table.concat(vim.fn.readfile(root .. "/README.md"), "\n")
    for _, c in ipairs(require("whlah.complete").commands) do
      assert(help:find(c, 1, true), "help misses " .. c)
      assert(readme:find(c, 1, true), "README misses " .. c)
    end
  end,

  every_default_keymap_is_documented = function()
    local help = table.concat(vim.fn.readfile(root .. "/doc/whlah.txt"), "\n")
    local readme = table.concat(vim.fn.readfile(root .. "/README.md"), "\n")
    for _, k in ipairs(require("whlah.comfort").default_keymaps) do
      assert(help:find(k[1], 1, true), "help misses " .. k[1])
      assert(readme:find(k[1], 1, true), "README misses " .. k[1])
    end
  end,

  plain_path_snippet_works = function()
    local snippet = assert(fenced("lua", "With a plain path"), "snippet not found")
    -- Run it against this checkout in place of the author's path.
    snippet = snippet:gsub("~/Projects/WeHaveLeetcodeAtHome/editors/nvim", root)
    assert(loadstring(snippet, "readme"))()
    assert(require("whlah.config").options.default_language == "py")
    assert(vim.fn.exists(":Whlah") == 2)
  end,

  lazy_snippet_is_valid_spec = function()
    local snippet = assert(fenced("lua", "With [lazy.nvim]"), "snippet not found")
    local spec = assert(loadstring("return " .. snippet, "readme"))()
    assert(spec.cmd == "Whlah" and spec.opts.default_language == "py")
    require("whlah").setup(spec.opts)
    assert(require("whlah.config").options.default_language == "py")
  end,
}
