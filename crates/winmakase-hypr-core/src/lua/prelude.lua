-- Runs before Omarchy's config and gives it the world it expects: POSIX paths
-- and pipes on Windows, and Hyprland's "hl" table. "wm" holds the primitives
-- the stand-in provides (src/lua/mod.rs). Returns the stand-in's own entry points.
local wm = ...
local internal = {}

-- What Winmakase's own config.toml says, for windows.lua.
winmakase = wm.settings

-- Files, processes and paths ------------------------------------------------

local real_open, real_type = io.open, io.type

-- Omarchy probes directories by opening them, which only POSIX allows.
local Directory = {}
Directory.__index = Directory
function Directory:read() return nil, "Is a directory", 21 end
function Directory:lines() return function() return nil end end
function Directory:close() return true end

-- What io.popen returns: the command has already run and this is its output.
local Output = {}
Output.__index = Output

local function read_one(self, format)
  local data, pos = self.data, self.pos
  if type(format) == "number" then
    if format == 0 then return pos <= #data and "" or nil end
    if pos > #data then return nil end
    self.pos = pos + format
    return data:sub(pos, pos + format - 1)
  end
  format = tostring(format or "l"):gsub("^%*", ""):sub(1, 1)
  if format == "a" then
    self.pos = #data + 1
    return data:sub(pos)
  end
  if pos > #data then return nil end
  if format == "n" then
    local first, last = data:find("^%s*[%w%.%+%-]+", pos)
    if not first then return nil end
    self.pos = last + 1
    return tonumber(data:sub(first, last))
  end
  local stop = data:find("\n", pos, true)
  self.pos = (stop or #data) + 1
  if format == "L" then return data:sub(pos, stop or #data) end
  return data:sub(pos, stop and stop - 1 or #data)
end

function Output:read(...)
  if select("#", ...) == 0 then return read_one(self, "l") end
  local results = {}
  for i = 1, select("#", ...) do
    results[i] = read_one(self, (select(i, ...)))
    if results[i] == nil then break end
  end
  return table.unpack(results, 1, select("#", ...))
end
function Output:lines(format)
  return function() return read_one(self, format or "l") end
end
function Output:close()
  if self.code == 0 then return true, "exit", 0 end
  return nil, "exit", self.code
end

-- What a file opened for writing is when nothing may be written, see Core::pretend.
local Nowhere = {}
Nowhere.__index = Nowhere
function Nowhere:write() return self end
function Nowhere:flush() return self end
function Nowhere:seek() return 0 end
function Nowhere:close() return true end

function io.open(path, mode)
  mode = mode or "r"
  -- Where Linux keeps what a program was started with. On Windows that is in the program's own
  -- memory, and we open nobody's.
  if path:match("^/proc/%d+/environ$") then return nil, path .. ": No such file or directory", 2 end
  local native, kind = wm.path(path)
  local reading = mode:sub(1, 1) == "r"
  if kind == "dir" then
    if reading and not mode:find("+", 1, true) then return setmetatable({}, Directory) end
    return nil, path .. ": Is a directory", 21
  end
  if wm.pretend and mode:find("[wa+]") then return setmetatable({}, Nowhere) end
  -- Text mode would turn every \n into \r\n, which the shell and bash read back.
  if not mode:find("b", 1, true) then mode = mode .. "b" end
  -- A POSIX layer finds foo.exe under the name foo.
  if reading and not kind then
    local exe, exe_kind = wm.path(path .. ".exe")
    if exe_kind == "file" then native = exe end
  end
  local file, message, code = real_open(native, mode)
  if not file then return nil, (message:gsub("^.-: ", function() return path .. ": " end, 1)), code end
  return file
end

function io.lines(path, ...)
  if not path then error("io.lines without a file is not available here", 2) end
  local file, message = io.open(path, "r")
  if not file then error(message, 2) end
  return file:lines(...)
end

function io.type(value)
  local meta = getmetatable(value)
  if meta == Directory or meta == Output or meta == Nowhere then return "file" end
  return real_type(value)
end

function io.popen(command, mode)
  if mode and mode:sub(1, 1) == "w" then return nil, "writing to a command is not available here", 22 end
  local data, code = wm.popen(command)
  if not data then return nil, code, 2 end
  return setmetatable({ data = data, pos = 1, code = code }, Output)
end

os.getenv = wm.getenv

function os.execute(command)
  if command == nil then return true end
  local data, code = wm.popen(command)
  if data and code == 0 then return true, "exit", 0 end
  return nil, "exit", data and code or 127
end

local real_remove, real_rename = os.remove, os.rename
function os.remove(path)
  if wm.pretend then
    local _, kind = wm.path(path)
    if kind then return true end
    return nil, path .. ": No such file or directory", 2
  end
  local ok, message, code = real_remove((wm.path(path)))
  return ok, message, code
end
function os.rename(from, to)
  if wm.pretend then return true end
  to = wm.path(to)
  -- POSIX rename replaces; the C library here refuses.
  real_remove(to)
  return real_rename((wm.path(from)), to)
end
function os.exit() wm.warn("os.exit ignored: the config cannot stop the desktop") end

local function load_file(path, mode, env)
  local file, message = io.open(path, "r")
  if not file then return nil, "cannot open " .. message end
  local source = file:read("a")
  file:close()
  if not source then return nil, "cannot read " .. path end
  wm.loaded(path)
  source = source:gsub("^\239\187\191", ""):gsub("^#[^\n]*", "")
  if env == nil then env = _G end
  return load(source, "@" .. path, "t", env)
end

function loadfile(path, mode, env) return load_file(path, mode, env) end

-- Runs a config file's code. Profiled, it also says how long that took.
local function timed(path, chunk)
  if not wm.begin then return chunk end
  return function(...)
    wm.begin()
    local results = table.pack(xpcall(chunk, function(failure) return failure end, ...))
    wm.end_file(path)
    if not results[1] then error(results[2], 0) end
    return table.unpack(results, 2, results.n)
  end
end

function dofile(path)
  local chunk, message = load_file(path)
  if not chunk then error(message, 0) end
  return timed(path, chunk)()
end

function package.searchpath(name, path, separator, replacement)
  separator, replacement = separator or ".", replacement or "/"
  if separator ~= "" then
    name = name:gsub("%" .. separator, (replacement:gsub("%%", "%%%%")))
  end
  local tried = {}
  for template in path:gmatch("[^;]+") do
    local candidate = template:gsub("%?", (name:gsub("%%", "%%%%")))
    local _, kind = wm.path(candidate)
    if kind == "file" then return candidate end
    tried[#tried + 1] = candidate
  end
  -- The config goes on without some of them, as without a theme's that has none. When such a
  -- file comes, the config has changed.
  for i, candidate in ipairs(tried) do
    wm.loaded(candidate)
    tried[i] = "no file '" .. candidate .. "'"
  end
  return nil, table.concat(tried, "\n\t")
end

package.searchers = {
  package.searchers[1],
  function(name)
    local path, message = package.searchpath(name, package.path)
    if not path then return message end
    local chunk, failure = load_file(path)
    if not chunk then error("error loading module '" .. name .. "' from file '" .. path .. "':\n\t" .. failure, 0) end
    return timed(path, chunk), path
  end,
}

function print(...)
  local parts = table.pack(...)
  for i = 1, parts.n do parts[i] = tostring(parts[i]) end
  wm.log("lua: the config printed something", "lua: " .. table.concat(parts, "\t"))
end

-- Live handles --------------------------------------------------------------

-- A handle holds an identity and reads the current state on every access, as
-- Hyprland's do: it follows a workspace that changes number, and answers nil to
-- every field once what it named has gone.
local Window, Workspace, Monitor = {}, {}, {}

local function handle(meta, key)
  if key == nil then return nil end
  return setmetatable({ __key = key }, meta)
end

local function live(meta, kind, name, read, methods)
  meta.__name = name
  meta.__kind = kind
  meta.__index = function(self, field)
    if methods and methods[field] then return methods[field] end
    local fields = read(self.__key)
    if not fields then return nil end
    local value = fields[field]
    if field == "workspace" or field == "active_workspace" or field == "active_special_workspace" then
      return handle(Workspace, value)
    elseif field == "monitor" then
      return handle(Monitor, value)
    elseif field == "last_window" then
      return handle(Window, value)
    end
    return value
  end
  meta.__newindex = function() error(name .. " fields are read-only", 2) end
  meta.__eq = function(a, b) return rawget(a, "__key") == rawget(b, "__key") end
  meta.__tostring = function(self)
    if not read(self.__key) then return name .. "(expired)" end
    return name .. "(" .. tostring(self.__key) .. ")"
  end
end

local dispatcher

live(Window, "window", "HL.Window", wm.window)
live(Workspace, "workspace", "HL.Workspace", wm.workspace, {
  get_windows = function(self)
    return hl.get_workspace_windows(self)
  end,
})
live(Monitor, "monitor", "HL.Monitor", wm.monitor, {
  -- Shows a workspace on this monitor without moving focus to it.
  set_workspace = function(self, target)
    if type(target) ~= "table" or getmetatable(target) == Workspace then target = { workspace = target } end
    return hl.dispatch(dispatcher("monitor.set_workspace", { monitor = self, workspace = target.workspace }))
  end,
})

-- A copy with handles replaced by selectors, for the stand-in to read.
local function plain(value, depth)
  if type(value) ~= "table" then return value end
  local meta = getmetatable(value)
  if meta == Window then return "address:" .. (value.address or "gone") end
  if meta == Workspace then return value.name or "gone" end
  if meta == Monitor then return value.name or "gone" end
  depth = depth or 0
  if depth > 16 then return nil end
  local copy = {}
  for key, item in pairs(value) do copy[key] = plain(item, depth + 1) end
  return copy
end

local function handles(meta, keys)
  local list = {}
  for i, key in ipairs(keys) do list[i] = handle(meta, key) end
  return list
end

-- Dispatchers ---------------------------------------------------------------

local Dispatcher = { __name = "HL.Dispatcher" }
Dispatcher.__tostring = function(self) return "HL.Dispatcher(" .. self.__dsp .. ")" end

dispatcher = function(name, ...)
  return setmetatable({ __dsp = name, args = table.pack(...) }, Dispatcher)
end

local function run(target)
  local arguments = {}
  for i = 1, target.args.n do arguments[i] = plain(target.args[i]) end
  local failure = wm.run(target.__dsp, arguments)
  if failure then
    local what = "dispatch " .. target.__dsp .. ": "
    wm.log(what .. "failed", what .. failure)
    internal.failure = failure
  end
  return failure == nil
end
Dispatcher.__call = run

local dispatchers = {}
local function make(name)
  dispatchers[name] = true
  return function(...) return dispatcher(name, ...) end
end

-- A table of functions where a name nobody defined still answers: with a
-- warning, once, and something harmless to call.
local function open_ended(known, path, unknown)
  local stubs = {}
  return setmetatable(known, {
    __index = function(_, name)
      if not stubs[name] then
        local full = path .. "." .. tostring(name)
        stubs[name] = function(...)
          wm.unknown(full)
          return unknown and unknown(full, ...)
        end
      end
      return stubs[name]
    end,
  })
end

local function no_op(full) return dispatcher("unknown", full) end

local function family(path, names)
  local known = {}
  for name in names:gmatch("%S+") do known[name] = make(path == "" and name or path .. "." .. name) end
  return open_ended(known, path == "" and "hl.dsp" or "hl.dsp." .. path, no_op)
end

local dsp = {}
for name in ("exec_cmd exec_raw exit submap pass send_shortcut send_key_state layout dpms event global "
  .. "force_renderer_reload force_idle no_op focus"):gmatch("%S+") do
  dsp[name] = make(name)
end
dsp.window = family("window", "close kill signal float fullscreen fullscreen_state pseudo move swap center "
  .. "cycle_next tag toggle_swallow pin bring_to_top alter_zorder set_prop deny_from_group drag resize")
dsp.workspace = family("workspace", "rename move swap_monitors toggle_special change_id")
dsp.cursor = family("cursor", "move move_to_corner")
dsp.group = family("group", "toggle next prev active move_window lock lock_active")
open_ended(dsp, "hl.dsp", no_op)

-- The hl table --------------------------------------------------------------

local api = { dsp = dsp }
local actions, listeners, timers = {}, {}, {}

local function call(label, fn, ...)
  if wm.begin then wm.begin() end
  local results = table.pack(xpcall(fn, wm.traceback, ...))
  if wm.begin then
    local what = fn == api.dispatch and ... or fn
    wm.end_callback(label, type(what) == "table" and what.__dsp or what)
  end
  if not results[1] then wm.error(label, tostring(results[2])) end
  return table.unpack(results, 1, results.n)
end

function api.dispatch(target)
  if type(target) == "function" then return target() end
  if getmetatable(target) == Dispatcher then return run(target) end
  local what = "WARN hl.dispatch: not a dispatcher"
  wm.log(what, what .. ": " .. tostring(target))
  return false
end

-- Binds

local Keybind = { __name = "HL.Keybind" }
Keybind.__index = function(self, field)
  local methods = {
    set_enabled = function(bind, on) wm.enable_bind(bind.__key, on ~= false) end,
    is_enabled = function(bind) local fields = wm.bind_info(bind.__key) return fields and fields.enabled or false end,
    unbind = function(bind) wm.remove_bind(bind.__key) actions[bind.__key] = nil end,
  }
  methods.remove = methods.unbind
  if methods[field] then return methods[field] end
  local fields = wm.bind_info(self.__key)
  return fields and fields[field]
end
Keybind.__tostring = function(self)
  return wm.bind_info(self.__key) and "HL.Keybind(" .. self.__key .. ")" or "HL.Keybind(expired)"
end

function api.bind(keys, action, options)
  if type(action) == "string" then action = dispatcher("exec_cmd", action) end
  if type(action) ~= "function" and getmetatable(action) ~= Dispatcher then
    wm.warn("hl.bind " .. tostring(keys) .. ": not something a key can run")
    return nil
  end
  options = plain(type(options) == "table" and options or {})
  local does = type(action) == "table" and action.__dsp
  -- A move or resize by mouse ends on release. A resize with dimensions is a single request.
  local both = does == "window.drag" or (does == "window.resize" and action.args.n == 0)
    or (does == "global" and not options.mouse)
  -- Only the built-in dispatcher's name can go in a timing line.
  local id = wm.bind(tostring(keys), options, both, dispatchers[does] and does or "function")
  actions[id] = action
  return setmetatable({ __key = id }, Keybind)
end

function api.unbind(keys)
  for _, id in ipairs(wm.unbind(tostring(keys))) do actions[id] = nil end
end

-- A key went down, or came back up for a shortcut that reports both.
function internal.key(id, down)
  local action = actions[id]
  if not action then return end
  if type(action) == "table" and action.__dsp == "global" then
    wm.global(tostring(action.args[1]), down)
  else
    call("bind", api.dispatch, action)
  end
end

local function literal(value, depth)
  depth = depth or 0
  local kind = type(value)
  if kind == "string" then return (string.format("%q", value):gsub("\\\n", "\\n")) end
  if kind == "number" or kind == "boolean" or kind == "nil" then return tostring(value) end
  if kind ~= "table" or depth > 8 then return "nil" end
  value = plain(value)
  if type(value) ~= "table" then return literal(value) end
  local parts, count = {}, #value
  for i = 1, count do parts[i] = literal(value[i], depth + 1) end
  local names = {}
  for key in pairs(value) do
    if type(key) == "string" then names[#names + 1] = key end
  end
  table.sort(names)
  for _, key in ipairs(names) do
    local name = key:match("^[%a_][%w_]*$") and key or "[" .. literal(key) .. "]"
    parts[#parts + 1] = name .. " = " .. literal(value[key], depth + 1)
  end
  return #parts > 0 and "{ " .. table.concat(parts, ", ") .. " }" or "{}"
end

-- What a bind runs, in the words the keybindings menu can hand back: a command,
-- or a Lua expression for "hyprctl dispatch". Hyprland only reports a number
-- here, and the menu then needs a lua program to work the rest out. The menu
-- leaves out a bind with no description, but only knows it for one in those terms.
function internal.describe(id, described)
  local action = actions[id]
  if not described then
    if type(action) == "table" then
      return "HL.Dispatcher(" .. action.__dsp:match("[^.]+$") .. ")", tostring(id)
    end
    return "function: 0x" .. tostring(action):match("%x+$"):lower(), tostring(id)
  end
  local commands, expressions = o and o.bind_commands or {}, o and o.bind_expressions or {}
  if type(action) == "function" then
    if commands[action] then return "exec", commands[action] end
    if expressions[action] then return "lua", expressions[action] end
    return "function: 0x" .. tostring(action):match("%x+$"):lower(), tostring(id)
  elseif action.__dsp == "exec_cmd" and type(action.args[1]) == "string" then
    return "exec", action.args[1]
  end
  local arguments = {}
  for i = 1, action.args.n do arguments[i] = literal(action.args[i]) end
  return "lua", "hl.dsp." .. action.__dsp .. "(" .. table.concat(arguments, ", ") .. ")"
end

-- Events and timers

function api.on(event, fn)
  wm.known_event(event)
  local list = listeners[event] or {}
  listeners[event] = list
  local entry = { fn = fn }
  list[#list + 1] = entry
  local function remove()
    for i, other in ipairs(list) do
      if other == entry then table.remove(list, i) break end
    end
  end
  return { remove = remove, unsubscribe = remove }
end

local kinds = { window = Window, workspace = Workspace, monitor = Monitor }

-- Arguments come as kind, key, kind, key.
function internal.fire(event, ...)
  local list = listeners[event]
  if not list then return end
  local arguments = {}
  for i = 1, select("#", ...), 2 do
    local kind, key = select(i, ...)
    arguments[#arguments + 1] = kinds[kind] and handle(kinds[kind], key) or key
  end
  for _, entry in ipairs({ table.unpack(list) }) do
    call("on " .. event, entry.fn, table.unpack(arguments))
  end
end

function api.timer(fn, options)
  options = options or {}
  local id = wm.timer(tonumber(options.timeout) or 0, options.type == "repeat")
  timers[id] = { fn = fn, once = options.type ~= "repeat" }
  return {
    set_enabled = function(_, on) wm.enable_timer(id, on ~= false) end,
    is_enabled = function() return timers[id] ~= nil end,
    set_timeout = function(_, timeout) wm.set_timer(id, tonumber(timeout) or 0) end,
  }
end

function internal.timer(id)
  local timer = timers[id]
  if not timer then return end
  if timer.once then timers[id] = nil end
  call("timer", timer.fn)
end

-- Config and rules

function api.config(values) wm.config(plain(values)) end
function api.get_config(name) return wm.get_config(tostring(name)) end
function api.env(name, value) wm.env(tostring(name), tostring(value)) end
function api.exec_cmd(command, rules) wm.run("exec_cmd", { command, plain(rules) }) end
api.exec_raw = api.exec_cmd

local Rule = { __name = "HL.Rule" }
Rule.__index = {
  set_enabled = function(rule, on) wm.enable_rule(rule.id, on ~= false) end,
  is_enabled = function(rule) return wm.rule_enabled(rule.id) end,
}
function api.window_rule(rule) return setmetatable({ id = wm.window_rule(plain(rule)) }, Rule) end
function api.workspace_rule(rule) wm.workspace_rule(plain(rule)) end

-- Taken and written down: nothing behind the stand-in does these yet.
local Recorded = { __name = "HL.Recorded" }
Recorded.__index = { set_enabled = function() end, is_enabled = function() return true end }
for name in ("layer_rule animation curve gesture device permission define_submap"):gmatch("%S+") do
  api[name] = function(...)
    wm.record(name, plain({ ... }))
    return setmetatable({}, Recorded)
  end
end
function api.monitor(rule)
  wm.monitor_rule(plain(rule))
  return setmetatable({}, Recorded)
end
api.plugin = { load = function(path) wm.record("plugin", { path }) end }
function api.exec_scheduled_prop_refresh_immediately() end

-- Queries

function api.get_active_window() return handle(Window, wm.active("window")) end
function api.get_active_workspace(monitor)
  if monitor ~= nil then
    local found = api.get_monitor(monitor)
    return found and found.active_workspace
  end
  return handle(Workspace, wm.active("workspace"))
end
function api.get_active_special_workspace(monitor)
  local found = monitor == nil and api.get_active_monitor() or api.get_monitor(monitor)
  return found and found.active_special_workspace
end
function api.get_active_monitor() return handle(Monitor, wm.active("monitor")) end
function api.get_window(selector) return handle(Window, wm.find("window", plain(selector))) end
function api.get_workspace(selector) return handle(Workspace, wm.find("workspace", plain(selector))) end
function api.get_monitor(selector) return handle(Monitor, wm.find("monitor", plain(selector))) end
function api.get_monitors() return handles(Monitor, wm.list("monitor")) end
function api.get_workspaces() return handles(Workspace, wm.list("workspace")) end
function api.get_windows(filter) return handles(Window, wm.list("window", plain(filter))) end
function api.get_workspace_windows(workspace) return api.get_windows({ workspace = workspace }) end
function api.get_cursor_pos() local x, y = wm.cursor() return { x = x, y = y } end
function api.get_monitor_at_cursor() local x, y = wm.cursor() return api.get_monitor_at(x, y) end
function api.get_monitor_at(x, y)
  if type(x) == "table" then x, y = x.x, x.y end
  return handle(Monitor, wm.monitor_at(x, y))
end
function api.get_last_window() return handle(Window, wm.active("last_window")) end
function api.get_urgent_window() return nil end
function api.get_layers() return {} end
function api.get_current_submap() return "" end
function api.version() return wm.version end

hl = open_ended(api, "hl")

-- What the sockets ask for --------------------------------------------------

-- Hyprland has three words for it, and hyprctl only fails on the first.
local function failed(message)
  message = tostring(message)
  return message:find("^warning: ") and message or "error: " .. message
end

function internal.eval(source)
  local chunk, message = load(source, "=eval", "t")
  if not chunk then return failed(message) end
  local ok, result = xpcall(chunk, wm.traceback)
  if not ok then return failed(result) end
  return "ok"
end

-- Where every monitor has workspaces of its own, as with Omarchy: the first and the last
-- of each, by the monitor's name.
function internal.own_workspaces()
  local mine = type(o) == "table" and o.workspaces
  if type(mine) ~= "table" or not mine.workspace_id then return {} end
  local own = {}
  for _, monitor in ipairs(api.get_monitors()) do
    own[monitor.name] = { mine.workspace_id(monitor, 1), mine.workspace_id(monitor, mine.slots or 10) }
  end
  return own
end

-- What is different on Windows, windows.lua, comes with the program and is not in the
-- user's folder. It runs once Omarchy's defaults have, and before the user's own files,
-- so that those have the last word.
local DEFAULTS = "default.hypr.omarchy"
local real_require, ours = require, nil
function require(name)
  local first = name == DEFAULTS and package.loaded[name] == nil
  -- Omarchy uses this tag while evaluating its own transparency rule. The
  -- Windows bindings below must still follow the defaults they replace.
  if first then
    api.window_rule({ match = { class = "(WindowsTerminal|mintty|conhost)" }, tag = "+terminal" })
  end
  local module, from = real_require(name)
  if first then
    local chunk, message = load(wm.windows, "=windows.lua", "t")
    ours = chunk ~= nil
    if chunk then ours, message = xpcall(chunk, wm.traceback) end
    if not ours then wm.error("Winmakase's own windows.lua", tostring(message)) end
  end
  return module, from
end

-- The chords that do what Windows has on them, which windows.lua took from Omarchy. Once
-- everything is loaded, as a bind of the user's own comes first.
function internal.give_chords()
  if not ours then return end
  for _, chord in ipairs(winmakase.windows_chords) do
    local keys = chord.mods .. "+" .. chord.key
    if not wm.is_bound(keys) then
      hl.bind(keys, hl.dsp.send_shortcut({ mods = chord.mods, key = chord.key }), { description = chord.description })
    end
  end
end

-- The file of Omarchy's that they wait for, when a config of Omarchy's never loaded it.
function internal.missed() return ours == nil and type(o) == "table" and DEFAULTS or nil end

-- An expression that gives a dispatcher or a function. Returns nil when the text
-- is not Lua, for the caller to try as one of Hyprland's older dispatchers.
function internal.dispatch(source)
  local chunk, message = load("return " .. source, "=dispatch", "t")
  if not chunk then return nil, message end
  local ok, target = xpcall(chunk, wm.traceback)
  if not ok then return failed(target) end
  if target == nil then return nil, "nothing to dispatch: " .. source end
  internal.failure = nil
  if type(target) == "function" then
    local ran, failure = xpcall(target, wm.traceback)
    if not ran then return failed(failure) end
    -- What a function's own dispatches ran into is its business.
    return "ok"
  elseif getmetatable(target) == Dispatcher then
    if target.__dsp == "global" then
      wm.global(tostring(target.args[1]), true)
      wm.global(tostring(target.args[1]), false)
      return "ok"
    end
    return run(target) and "ok" or failed(internal.failure)
  end
  return failed("not a dispatcher: " .. source)
end

return internal
