-- `:checkhealth whlah`.
local complete = require("whlah.complete")

local M = {}

--- Compiler or interpreter each language needs on the host (Docker is the alternative).
M.toolchains = {
  { "Odin", "odin" },
  { "Rust", "rustc" },
  { "Python", "python3" },
  { "C++", "c++" },
  { "Haskell", "ghc" },
  { "OCaml", "ocamlopt" },
}

--- Run every check and return `{ level, message }` pairs, level being `ok`, `warn` or `error`.
---@return { [1]: string, [2]: string }[]
function M.collect()
  local out = {}
  local function add(level, msg)
    table.insert(out, { level, msg })
  end

  if vim.fn.has("nvim-0.10") == 1 then
    add("ok", "Neovim " .. tostring(vim.version()))
  else
    add("error", "Neovim 0.10 or later is required (vim.system)")
  end

  local binary = require("whlah.config").options.binary
  if vim.fn.executable(binary) == 1 then
    local res = vim.system({ binary, "--version" }, { text = true }):wait(5000)
    add("ok", ("`%s` found: %s"):format(binary, vim.trim(res.stdout or "")))
  else
    add("error", ("`%s` is not executable; install whlah or set `binary` in setup()"):format(binary))
  end

  if #complete.problems() > 0 then
    add("ok", ("data built: %d problems"):format(#complete.problems()))
  else
    add("warn", "no problem data found; run `:Whlah fetch`")
  end

  if vim.fn.executable("docker") == 1 then
    local res = vim.system({ "docker", "version", "--format", "{{.Server.Version}}" }, { text = true }):wait(10000)
    if res.code == 0 then
      add("ok", "Docker running, server " .. vim.trim(res.stdout))
    else
      add("warn", "Docker is installed but its daemon is not running; `--docker` runs will fail")
    end
  else
    add("warn", "Docker not found; `--docker` runs will fail")
  end

  for _, tc in ipairs(M.toolchains) do
    if vim.fn.executable(tc[2]) == 1 then
      add("ok", ("%s: `%s` found"):format(tc[1], tc[2]))
    else
      add("warn", ("%s: `%s` not found; only `--docker` runs work for it"):format(tc[1], tc[2]))
    end
  end
  return out
end

function M.check()
  vim.health.start("whlah")
  for _, item in ipairs(M.collect()) do
    vim.health[item[1]](item[2])
  end
end

return M
