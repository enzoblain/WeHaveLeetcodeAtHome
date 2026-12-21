local M = {}

---@class whlah.Config
---@field binary string Path or name of the `whlah` executable.
---@field default_language string|nil Language `open` uses when none is given (`py`, `rust`...).
---@field layout { statement: "left"|"right", width: number } Statement side and its share of the tab.
---@field keymaps table<string, string> Normal-mode mappings: key sequence to `:Whlah` arguments.
M.defaults = {
  binary = "whlah",
  default_language = nil,
  layout = { statement = "left", width = 0.5 },
  keymaps = {},
}

M.options = vim.deepcopy(M.defaults)

--- Merge user options over the defaults; `nil` resets to the defaults.
---@param opts whlah.Config|nil
function M.set(opts)
  M.options = vim.tbl_deep_extend("force", vim.deepcopy(M.defaults), opts or {})
  return M.options
end

return M
