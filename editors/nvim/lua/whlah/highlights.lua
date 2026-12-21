-- Highlight groups of the plugin, all links to groups every colorscheme defines.
local M = {}

local links = {
  WhlahEasy = "DiagnosticOk",
  WhlahMedium = "DiagnosticWarn",
  WhlahHard = "DiagnosticError",
  WhlahAccepted = "DiagnosticOk",
  WhlahRejected = "DiagnosticError",
  WhlahLimit = "DiagnosticWarn",
  WhlahTitle = "Title",
  WhlahLabel = "Comment",
  WhlahBar = "DiagnosticInfo",
  WhlahBarEmpty = "NonText",
  WhlahStreak = "DiagnosticWarn",
  WhlahSpark = "DiagnosticInfo",
  WhlahHeat0 = "NonText",
  WhlahHeat1 = "DiagnosticHint",
  WhlahHeat2 = "DiagnosticHint",
  WhlahHeat3 = "DiagnosticOk",
  WhlahHeat4 = "DiagnosticOk",
  WhlahTimer = "Comment",
  WhlahTimerOver = "DiagnosticError",
}

--- (Re)define every group. `default = true` lets a user override win; a `ColorScheme` event
--- calls this again because `:hi clear` drops links made before it.
function M.apply()
  for name, target in pairs(links) do
    vim.api.nvim_set_hl(0, name, { link = target, default = true })
  end
end

M.apply()
vim.api.nvim_create_autocmd("ColorScheme", {
  group = vim.api.nvim_create_augroup("whlah_highlights", { clear = true }),
  callback = M.apply,
})

return M
