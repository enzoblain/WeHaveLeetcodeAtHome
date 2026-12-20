-- Headless test runner: `nvim --headless -u NONE -l tests/run.lua` from editors/nvim.
-- Each tests/*_spec.lua returns a table of `name = function` cases.
local root = vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h:h")
vim.opt.runtimepath:prepend(root)
vim.opt.runtimepath:append(vim.fn.stdpath("data") .. "/none")
vim.cmd("runtime plugin/whlah.lua")

local failed, total = 0, 0
for _, file in ipairs(vim.fn.sort(vim.fn.glob(root .. "/tests/*_spec.lua", false, true))) do
  local cases = dofile(file)
  local names = vim.tbl_keys(cases)
  table.sort(names)
  for _, name in ipairs(names) do
    total = total + 1
    package.loaded["whlah.config"] = nil
    require("whlah.config").set(nil)
    local ok, err = xpcall(cases[name], debug.traceback)
    if ok then
      io.stdout:write("ok   " .. vim.fs.basename(file) .. ": " .. name .. "\n")
    else
      failed = failed + 1
      io.stdout:write("FAIL " .. vim.fs.basename(file) .. ": " .. name .. "\n" .. tostring(err) .. "\n")
    end
  end
end
io.stdout:write(("%d tests, %d failed\n"):format(total, failed))
os.exit(failed == 0 and 0 or 1)
