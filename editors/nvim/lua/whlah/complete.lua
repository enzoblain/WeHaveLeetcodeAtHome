-- Completion of `:Whlah`: subcommands, problem numbers and slugs, languages.
local M = {}

--- Subcommands of the `whlah` binary.
M.commands = {
  "fetch", "list", "random", "show", "open", "save", "close", "test",
  "stats", "history", "clean", "reset", "completions", "daily", "hints", "timer", "lang", "examples",
}

--- Subcommands whose first argument is a problem number or slug.
local takes_problem = {
  show = true, open = true, save = true, close = true, test = true, examples = true,
  history = true, clean = true, reset = true,
}

--- Subcommands that accept a language.
local takes_language = { open = true, save = true, close = true, test = true, examples = true, random = true, lang = true }

-- The binary also accepts `python` and `haskell`; only the short canonical names are offered.
M.languages = { "odin", "rust", "py", "cpp", "hs", "ocaml" }

function M.home()
  local env = vim.env.WHLAH_HOME
  if env and env ~= "" then
    return env
  end
  return vim.fs.joinpath(vim.uv.os_homedir(), ".whlah")
end

local cache = { path = nil, mtime = nil, problems = {} }

--- Problems of the built catalogue, re-read only when the index file changes.
---@return { id: integer, slug: string }[]
function M.problems()
  local path = vim.fs.joinpath(M.home(), "data", "index.json")
  local stat = vim.uv.fs_stat(path)
  if not stat then
    return {}
  end
  local mtime = stat.mtime.sec .. "." .. stat.mtime.nsec
  if cache.path == path and cache.mtime == mtime then
    return cache.problems
  end
  local lines = vim.fn.readfile(path)
  local ok, data = pcall(vim.json.decode, table.concat(lines, "\n"))
  local problems = {}
  if ok and type(data) == "table" and type(data.problems) == "table" then
    for _, p in ipairs(data.problems) do
      table.insert(problems, { id = p.id, slug = p.slug })
    end
  end
  cache = { path = path, mtime = mtime, problems = problems }
  return problems
end

local function starting_with(candidates, lead)
  return vim.tbl_filter(function(c)
    return vim.startswith(c, lead)
  end, candidates)
end

--- Candidates for `:Whlah <...>`.
---@param arglead string
---@param cmdline string
---@return string[]
function M.complete(arglead, cmdline, _)
  local words = vim.split(cmdline, "%s+", { trimempty = true })
  -- Arguments already typed, not counting `Whlah` and the word being completed.
  local done = #words - 1
  if arglead ~= "" then
    done = done - 1
  end
  if done <= 0 then
    return starting_with(M.commands, arglead)
  end
  local sub = words[2]

  if arglead:sub(1, 2) == "--" then
    return starting_with({ "--lang", "--local", "--docker", "--examples", "--json" }, arglead)
  end
  if words[#words - (arglead ~= "" and 1 or 0)] == "--lang" or words[#words - (arglead ~= "" and 1 or 0)] == "-l" then
    return starting_with(M.languages, arglead)
  end
  if takes_problem[sub] and done == 1 then
    local out = {}
    for _, p in ipairs(M.problems()) do
      table.insert(out, tostring(p.id))
      table.insert(out, p.slug)
    end
    return starting_with(out, arglead)
  end
  if takes_language[sub] and (done == 2 or (done == 1 and not takes_problem[sub])) then
    return starting_with(M.languages, arglead)
  end
  return {}
end

return M
