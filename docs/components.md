# What's in the desktop

The Rust workspace builds Winmakase's programs. Running the desktop also takes the shell, its runtime, scripts and assets. The packaged version lists components, versions, licenses and source references in `licences\components.md` beside the programs. In a source checkout, [the package list](../installer/v2/parts.txt) supplies the entries and [the packaging script](../installer/v2/pack.ps1) assembles the inventory.

| Component | What it does |
|---|---|
| Winmakase | Starts and stops the session, tiles windows, handles shortcuts and answers the shell's requests for Hyprland features on Windows. |
| Omarchy | Supplies the bar, panels, menus, default bindings, themes and backgrounds. [Some actions differ on Windows](limits.md). |
| Quickshell and Qt | Run the desktop interface using a Windows port of Quickshell with Winmakase changes. |
| Bash and its tools | Run Omarchy's scripts. They aren't in the package: setup copies them from [your Git for Windows](install.md#what-you-need) into Winmakase's own folder. |
| jq | Processes the output of commands. |
| JetBrains Mono Nerd Font, Font Awesome and Omarchy's font | Supply text and icons. Setup registers fonts for your account. |
| Omarchy speed test | Transfers data when you request a [speed test](PRIVACY.md#what-goes-out-when-you-ask-for-it). |

Shortcuts can open a browser, a terminal or other programs already on your PC. Winmakase doesn't install those apps for you. Check a shortcut's target before relying on it.
