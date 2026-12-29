-- Omarchy on Windows: what Windows does itself, or Omarchy cannot do here yet.
-- Part of winmakase-hypr, which runs it after Omarchy's defaults and before your own
-- files. To change a key it sets, bind the key in ~/.config/hypr/bindings.lua: yours wins.
-- Four things have a setting in Winmakase's config.toml: [keys] alt_tab, [keys] console,
-- [keys.chords] and [agents] programs.

-- Windows doesn't copy a selection until you press Ctrl+C. Keep the keyboard
-- with the selection while the pointer moves toward the place to paste.
hl.config({ input = { follow_mouse = 0 } })

-- Winmakase's own rule. What a coding agent opens goes to special:agent, the hidden
-- workspace Omarchy gives its agent's browser (default/hypr/apps/agent.lua), and takes
-- neither your screen nor your keyboard. A window is an agent's if one of the agents'
-- programs has started what it shows, itself or through others: [agents] programs in
-- Winmakase's config.toml. When those in between have gone before the window is there,
-- nobody can tell any more, and it opens as yours. In Windows Terminal it is what runs in
-- the tabs that counts, in every one of them. Matching on "agent" is Winmakase's too;
-- Hyprland has no such thing.
if #winmakase.agents > 0 then
  o.window({ agent = true }, {
    workspace = "special:agent silent", no_initial_focus = true, focus_on_activate = false,
  })
end

-- Windows' terminals copy and paste with Ctrl+Shift too.
o.window("(WindowsTerminal|mintty|conhost)", { tag = "+terminal" })

-- A VPN's window with its state. Omarchy has rules like this for the apps it knows, and nothing
-- about this one tells that it is no tile.
o.window("^(Viscosity)$", { float = true, center = true })
o.window("^(Microsoft.WindowsCalculator)$", { float = true }) -- nor is a calculator

-- Task Manager comes where Omarchy has btop, which floats (default/hypr/apps/system.lua). Of the
-- programs that stand in for Omarchy's own, only these two have a rule there.
o.window("^(Taskmgr)$", { tag = "+floating-window" })

-- The media keys by themselves, and Print Screen, keep working as Windows has them. A key that
-- Omarchy's shell takes is a key Windows does not see. The volume keys are Omarchy's, and so
-- are Alt and Shift with the play key.
for _, keys in ipairs({
  "XF86AudioNext", "XF86AudioPrev", "XF86AudioPlay", "XF86AudioPause",
  "XF86Calculator",
  "PRINT",
}) do
  hl.unbind(keys)
end

-- Play and pause are one key on Windows. Bound to both, it would go to the next player twice.
hl.unbind("SHIFT + XF86AudioPause")
o.bind("SHIFT + XF86AudioPlay", "Switch media source", "omarchy-audio-source-switch", { locked = true })

-- Windows gets this one too, so a screenshot program that has it still hears it. Then ours does
-- nothing, and else it opens Windows' recorder.
hl.unbind("ALT + PRINT")
o.bind("ALT + PRINT", "Screenrecording", "winmakase-omarchy record", { non_consuming = true })

-- Omarchy's Alt+Tab steps to the next window on this workspace, with nothing shown.
-- Windows' own switcher shows a picture of every window. Winmakase's config.toml says
-- whose it is, and if it doesn't, it is Omarchy's:
--   [keys]
--   alt_tab = "windows"
if winmakase.alt_tab ~= "omarchy" then
  hl.unbind("ALT + TAB")
  hl.unbind("ALT + SHIFT + TAB")
end

-- The first time the console drops down, Omarchy starts your agent on it
-- (default/hypr/qconsole.lua). Here it is your terminal, the one Super+Return opens.
-- Winmakase's config.toml gives Omarchy's way back:
--   [keys]
--   console = "agent"
if winmakase.console ~= "agent" then
  local run = hl.exec_cmd
  hl.exec_cmd = function(command, rules)
    if command == "omarchy-agent --pick" and rules and rules.workspace == "special:qconsole silent" then
      command = "omarchy-launch-terminal"
    end
    return run(command, rules)
  end
end

-- Snap layouts take the keyboard even while snapping is off.
hl.bind("SUPER + Z", hl.dsp.no_op())

-- Where Omarchy's own does not work on Windows yet, the chord does what Windows has on it:
-- Super+D shows the desktop, Super+G opens the Game Bar.
-- Winmakase's config.toml says so for any chord, one by one:
--   [keys.chords]
--   "SUPER+G" = "omarchy"
--   "SUPER+SHIFT+S" = "windows"
for _, chord in ipairs(winmakase.windows_chords) do
  hl.unbind(chord.mods .. "+" .. chord.key)
end

-- Tells a Linux input method about the tmux prefix, by starting bash, each time.
hl.unbind("CTRL + SPACE")

-- For these Omarchy starts a program of Linux'. Where it is not on this PC, the chord does the
-- nearest thing that Windows has. Super+Ctrl+Return is Windows' Narrator, see above.
local function without(program, keys, description, action)
  if o.cmd_present(program) or not o.preinstalled_bindings_enabled() then return end
  hl.unbind(keys)
  if action then o.bind(keys, description, action) end
end
without("tmux", "SUPER + ALT + RETURN", "Terminal in a new tab", "winmakase-omarchy terminal-tab")
without("cliamp", "SUPER + SHIFT + ALT + M", "Music", { omarchy = "spotify" })
local docker = (os.getenv("ProgramFiles") or "") .. "/Docker/Docker/Docker Desktop.exe"
without("lazydocker", "SUPER + SHIFT + D", "Docker", o.cmd_present(docker) and '"' .. docker .. '"')
if not o.cmd_present("herdr") then hl.unbind("SUPER + CTRL + K") end

-- Windows' Magnifier enlarges the screen around the mouse. It has these two chords itself, and
-- each more of the first enlarges more.
hl.unbind("SUPER + CTRL + Z")
hl.unbind("SUPER + CTRL + ALT + Z")
o.bind("SUPER + CTRL + Z", "Zoom in (Windows' Magnifier)", hl.dsp.send_shortcut({ mods = "SUPER", key = "KP_Add" }))
o.bind("SUPER + CTRL + ALT + Z", "Reset zoom (Windows' Magnifier)", hl.dsp.send_shortcut({ mods = "SUPER", key = "Escape" }))

-- What a key is called here is what Omarchy's list of keys (Super+K) says of it, so each says
-- what it does on Windows. Omarchy's words come first, as people look for those.
-- For the first seven Windows' own page or app opens. Then come those that don't work on Windows
-- yet and say so on a card. The last two work, and Omarchy's words are not true of them here:
-- there are two layouts to go between, and Windows' recorder asks about the sound itself.
local key = require("default.hypr.keyboard").key
for _, bind in ipairs({
  { "SUPER + CTRL + R", "Set reminder (Windows' Clock)", "omarchy-reminder -i" },
  { "SUPER + CTRL + ALT + R", "Show reminders (Windows' Clock)", "omarchy-reminder show" },
  { "SUPER + SHIFT + CTRL + R", "Clear reminders (Windows' Clock)", "omarchy-reminder clear" },
  { "SUPER + CTRL + H", "Hardware menu (Windows' Settings)", "xdg-open ms-settings:" },
  { "SUPER + CTRL + Delete", "Toggle laptop display (Windows' Settings)", "xdg-open ms-settings:display" },
  { "SUPER + " .. key("SLASH"), "Monitor scaling up (Windows' Settings)", "omarchy-hyprland-monitor-scaling up" },
  { "SUPER + ALT + " .. key("SLASH"), "Monitor scaling down (Windows' Settings)", "omarchy-hyprland-monitor-scaling down" },
  { "SUPER + CTRL + S", "Share (not on Windows yet)", "omarchy-menu-share" },
  { "SUPER + CTRL + F", "Tiled full screen (not on Windows)", "winmakase-omarchy instead tiled-full-screen" },
  { "SUPER + CTRL + " .. key("PERIOD"), "Transcode (not on Windows yet)", "winmakase-omarchy instead transcode" },
  { "SUPER + ALT + code:34", "Make webcam overlay smaller (not on Windows yet)", "winmakase-omarchy instead webcam" },
  { "SUPER + ALT + code:35", "Make webcam overlay larger (not on Windows yet)", "winmakase-omarchy instead webcam" },
  { "SUPER + ALT + L", "Cycle workspace layout", "omarchy-hyprland-workspace-layout-toggle back" },
  { "SUPER + SHIFT + CTRL + ALT + C", "Screenrecording", "omarchy-capture-screenrecording" },
}) do
  hl.unbind(bind[1])
  o.bind(table.unpack(bind))
end
