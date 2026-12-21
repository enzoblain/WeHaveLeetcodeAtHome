-- Asynchronous calls to the `whlah` binary.

local M = {}

--- Run `whlah <args>` without blocking the editor.
--- `on_exit` always runs on the main loop, also when the binary cannot be started
--- (then `code` is 127 and `stderr` says why).
---@param args string[]
---@param on_exit fun(result: { code: integer, stdout: string, stderr: string })
---@param cwd string|nil Folder to run in (`open` writes the answer file there).
---@return vim.SystemObj|nil
function M.run(args, on_exit, cwd)
  local cmd = { require("whlah.config").options.binary }
  vim.list_extend(cmd, args)
  local ok, proc = pcall(vim.system, cmd, { text = true, cwd = cwd }, vim.schedule_wrap(on_exit))
  if not ok then
    vim.schedule(function()
      on_exit({ code = 127, stdout = "", stderr = ("cannot run `%s`: %s"):format(cmd[1], proc) })
    end)
    return nil
  end
  return proc
end

--- Run `whlah <args> --json` and hand over the decoded object, or an error message.
---@param args string[]
---@param on_done fun(data: table|nil, err: string|nil)
function M.json(args, on_done)
  local full = vim.list_extend({}, args)
  table.insert(full, "--json")
  M.run(full, function(res)
    if res.code ~= 0 then
      return on_done(nil, vim.trim(res.stderr ~= "" and res.stderr or res.stdout))
    end
    local ok, data = pcall(vim.json.decode, res.stdout)
    if not ok then
      return on_done(nil, "invalid JSON from whlah: " .. tostring(data))
    end
    on_done(data, nil)
  end)
end

return M
