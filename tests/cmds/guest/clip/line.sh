# The line that Omarchy's own script prints for the text on the clipboard, after those from before.
/t/cmds/wl-paste.exe --type text --no-newline | CLIPBOARD_STATE=data /t/omarchy/shell/plugins/clipboard/capture.sh text >> /t/run/script.txt
