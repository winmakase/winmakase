# KVM switches and docks

A KVM switch shares monitors, a keyboard and a mouse between computers. Some switches keep your monitors visible to Windows while you're away. Others disconnect them or present a temporary display. Docks can do this too.

## What happens to your windows

When a display disappears, workspaces can move to a remaining display. When it returns, Winmakase tries to match it using the make, model and serial number the monitor reports. Identical displays can depend on connector order. Give Windows time to detect the screens before moving windows yourself.

If you can, reconnect the real displays **before restarting or updating**. Restarting with displays away can bring a minimized window back into view or change the active workspace. An update can be refused if there are no usable screens.

## Find the screen

After switching away and back, run this while Winmakase is running.

    winmakase monitors

You'll see current and remembered monitors. Disconnected entries show when they were last seen. Look for a name that appears only while your real monitors are away. Check that it isn't a TV, projector or display at another desk. The list can include serial numbers, so keep it private.

## Ignore it

Only do this for a temporary display you've identified. Disabling a display here tells Winmakase to leave it alone. Windows can still light it or move windows there. If it's the only screen connected, you can lose the bar and workspaces on that screen.

1. Open the file named by `winmakase monitors`. The default is `%LOCALAPPDATA%\Winmakase\home\.config\hypr\monitors.lua`.
2. The command prints an example rule **for the last entry**. Use it only if that entry is the temporary display. The rule looks like this, with an invented description.

       hl.monitor({ output = "desc:Example temporary display", disabled = true })

3. Keep the full description and any escaping the command prints. The text after `desc:` matches a prefix, so a shorter name could disable another screen too.
4. Save and run `winmakase monitors` again. Check which entry says `left alone by your config`. Delete the line and save to undo it.

For changes to Windows' own display layout, use Windows Display settings.

## If you're buying a KVM switch

Look for a model that continues reporting the real monitors to both PCs when you switch. Vendors call this EDID emulation. EDID is the information a display supplies about itself. Check the behavior of the specific switch with your displays.
