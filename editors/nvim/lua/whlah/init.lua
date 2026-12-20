local cli = require("whlah.cli")

local M = {}

local language_flags = {
  ["--lang"] = true, ["-l"] = true, ["--odin"] = true, ["--rust"] = true, ["--py"] = true,
  ["--python"] = true, ["--cpp"] = true, ["--hs"] = true, ["--haskell"] = true, ["--ocaml"] = true,
}

--- Configure the plugin; calling it with no argument keeps the defaults.
---@param opts whlah.Config|nil
function M.setup(opts)
  require("whlah.config").set(opts)
  for lhs, args in pairs(require("whlah.config").options.keymaps) do
    vim.keymap.set("n", lhs, "<Cmd>Whlah " .. args .. "<CR>", { desc = "whlah " .. args })
  end
end

--- Arguments to hand to the binary: `open` gets the default language when none is given.
---@param args string[]
---@return string[]
function M.build_args(args)
  local out = vim.list_extend({}, args)
  local lang = require("whlah.config").options.default_language
  if out[1] == "open" and lang then
    local given = vim.iter(out):any(function(a)
      return language_flags[a] == true
    end)
    if not given then
      vim.list_extend(out, { "--lang", lang })
    end
  end
  return out
end

--- Handle `:Whlah <args>`: run the binary in the background and show what it prints.
---@param args string[]
function M.command(args)
  if #args == 0 then
    vim.notify("Whlah: give a command, e.g. `:Whlah list two sum`", vim.log.levels.WARN)
    return
  end
  cli.run(M.build_args(args), function(res)
    local text = vim.trim(res.stdout ~= "" and res.stdout or res.stderr)
    if res.code == 127 then
      vim.notify("Whlah: " .. text, vim.log.levels.ERROR)
    elseif text ~= "" then
      vim.notify(text, res.code == 0 and vim.log.levels.INFO or vim.log.levels.WARN)
    end
  end)
end

return M
