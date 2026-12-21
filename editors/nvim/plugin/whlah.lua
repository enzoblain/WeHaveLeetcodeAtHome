-- Defines :Whlah once; everything else lives in lua/whlah/.
if vim.g.loaded_whlah then
  return
end
vim.g.loaded_whlah = true

vim.api.nvim_create_user_command("Whlah", function(opts)
  require("whlah").command(opts.fargs)
end, {
  nargs = "*",
  complete = function(arglead, cmdline, cursorpos)
    return require("whlah.complete").complete(arglead, cmdline, cursorpos)
  end,
  desc = "Run a whlah command",
})
