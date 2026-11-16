On laptop MSK-40448 use FIRST_SITTING_LAPTOP.md
# First sitting: the twelve things only a person at a PC can see

For one person at a Windows 10/11 PC or a virtual machine, about 90 minutes. Use a VM or a spare Windows account: the
first-run screen writes into your agents' own folders (`%USERPROFILE%\.claude`, `.codex` ...; a `.cursio-backup` of
each file is kept). Bring the zip (`cursio-VERSION-windows-x64.zip`), Node.js, and an account for Claude Code and for
Codex. Everything else was already run on a Windows PC, offscreen, with stand-in agents (`release/windows/proof/`, 18
proofs). Mark each line OK or NOT OK with one line of what you saw (a picture when NOT OK). Ids in brackets are rows
of `release/windows/proof/matrix_2026-11-15.tsv`; the app's logs are in `%LOCALAPPDATA%\cursio\logs`.

1. **SmartScreen, first start** [S07 S17]. Unzip a zip that a browser downloaded; double-click `cursio-launch.exe`.
   Expect: the blue "Windows protected your PC" page (More info, Run anyway), then the window, and no black console
   window before or beside it.
2. **First-run screen** [G16 G26]. Read it before touching it: with Node.js missing it says so. Press Continue (spare
   account or VM only). Expect: the notice "Cursio is set up for Claude Code. You can undo it in Settings, Agents.",
   Cursio's hook lines in `%USERPROFILE%\.claude\settings.json` with your own lines still there, and
   `settings.json.cursio-backup` beside it.
3. **Open a folder from a terminal** [S06 S05]. In PowerShell, in a project folder, with the zip's folder on the PATH,
   run `cursio .` (or `.\cursio.cmd .`): once with no window open, once with one open. Expect: a window on that folder
   (a new tab when one was open, never a second window). If it cannot start a window, copy its words down.
4. **Display scale 125, 150, 175, 200 %, and the frame** [W08 W02 W11 W05]. With the window open change Windows
   Settings, System, Display, Scale. At each: text sharp, no seams or blank rows; drag the bar and every edge and
   corner; double-click the bar; minimise, maximise, restore; Win+Arrow, snap left, a third, a quarter. Expect: never
   narrower than 560 points; close and start again: the window is where it was and as large. Note whether the glass
   (see-through look) shows the desktop at all.
5. **A second monitor at another scale** [W09]. Drag the window from one monitor to the other and back. Expect: text
   sharp again at once, no jump, no shrink.
6. **Sign in to Claude Code and Codex** [G12 G13 G20]. `npm install -g @anthropic-ai/claude-code @openai/codex`; run
   `claude` and `codex` once in a pane and sign in. Then `cursio agent list --json`: expect for both
   `"installed": true` with a version and `"signed_in": "yes"` ("unknown" is what it says when it cannot tell: write
   that down). `cursio hooks look claude --usage` shows your usage and limits.
7. **A first Thread of each** [G12 G13 G19 G21 V07]. New Thread: "list the files here". Expect: the answer streams; a
   permission card when it wants a tool, answerable by click and by key; the tab shows working, waiting, done; no pause
   before each tool call and no red "hook failed" line in the agent's own screen. Then Ask on the side, hand the session
   over to the other agent, switch to the agent's own screen and back, and Undo All of a turn that edited a file (a
   second turn on a PC where git is slow may say "Undo off"; a restored file may gain CR LF under
   `core.autocrlf=true`: write down which).
8. **Tray icon, keys from any app, open at login** (only if this build has them; one that has not says "Not available
   on Windows" on Show Cursio, Answer agents and Next agent that waits and has no tray or login rows: write that
   down) [W18 W19]. Expect: an icon beside the clock; a click brings the window back; its menu has Show Cursio and
   Quit; each key works from another app; a key that another program holds is named in words; "Open Cursio at login"
   writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` only when you turn it on (turn it off after).
9. **A PDF, an image, a Markdown file** [F12 F11 F13]. Files panel on a folder with one of each. Expect: each opens in
   a pane, readable; Open in Explorer opens that folder, a file opens in your own editor. In a real repository: Stage
   all, Commit, Push from the Changes panel; with `gh auth login` done, the pull-request chip [F08].
10. **Banner, flash, sound, number, one icon** [W14 W13 W15 W12 W16]. Put another window in front while an agent waits
    for you. Expect: a banner, the taskbar button flashing and carrying a number, a sound; one Cursio on the taskbar,
    and when you pin it, close it and start it from the pin: one button, not two. The first banner writes the key
    `HKCU\Software\Classes\AppUserModelId\dev.cursio.terminal`: remove it afterwards with
    `Remove-Item -Recurse 'HKCU:\Software\Classes\AppUserModelId\dev.cursio.terminal'`.
11. **Typing** [W36 T11 W17]. AltGr+Q, AltGr+7 on a German layout and typing in Russian, in a pane and in a Thread's
    field; an input method (Japanese) in a Thread's field; Ctrl+C copies with text selected and interrupts without.
    With your own PowerShell profile (a custom `prompt`) and the default script policy, and with PowerShell 7: no red
    "running scripts is disabled" in the first row, the tab follows `cd`. Turn High contrast on: the colours follow.
12. **If you have them**: Windows 10 22H2 or 11 23H2 [S15]: run `1..200000 | % { $_ }` and close the pane at once, ten
    times. Expect: Task Manager shows no `conhost.exe`, `OpenConsole.exe` or `cursio.exe` left over, and the window
    never stops answering. A WSL distribution [R03]: a pane that starts its bash, prompt marks on. Drag a file onto
    the window [W37].

Afterwards: quit with Alt+Shift+Q (Quit and End All Panes: closing the window leaves the session server and your panes
running). The rows that no step above reaches need another computer, a real update or an account (S11 G14 G25 T12 L15
V13 V14 V15 V16 R01 R02 R04 R05): the matrix says why for each.
