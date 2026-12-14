On laptop MSK-40448 use FIRST_SITTING_LAPTOP.md
# First sitting: the twelve things only a person at a PC can see

For one person at a Windows 10/11 PC or a virtual machine, about 90 minutes. Use a VM or a spare Windows account: the
first-run screen writes into your agents' own folders (`%USERPROFILE%\.claude`, `.codex` ...; a `.cursio-backup` of
each file is kept). Bring the zip (`cursio-VERSION-windows-x64.zip`), Node.js, and an account for Claude Code and for
Codex. Everything else was already run on a Windows PC, offscreen, with stand-in agents (`release/windows/proof/`, 24
proofs, 22 of them green on 19.11 and 2 red on faults of the product, and the scenes of `release/windows/scenes/`).
Of the 159 rows of `release/windows/proof/matrix_2026-11-19.tsv` 86 are HAS, 18 PARTLY, 12 NO, 38 UNSURE and 5
NOT-FOR-US; the UNSURE rows are what this page asks of you (the closing paragraph names those that no step reaches).
Mark each line OK or NOT OK with one line of what you saw (a picture when NOT OK). A bracket names the rows of that
matrix that are still UNSURE (PARTLY where it says so) and, after the colon, why a run on a shared PC could not show
them; the app's logs are in `%LOCALAPPDATA%\cursio\logs`.

1. **SmartScreen, first start** [S07: the page is Windows' own and comes only for a file that a browser downloaded;
   S17: an offscreen run has no desktop for a console window to be seen beside]. Unzip a zip that a browser
   downloaded; double-click `cursio-launch.exe`. Expect: the blue "Windows protected your PC" page (More info, Run
   anyway), then the window, and no black console window before or beside it.
2. **First-run screen** (G16 and G26 are HAS: proof 10 pressed Continue in a scratch home and read the files after it,
   13 checks of 13 again on 19.11; here it is your own account). Read it before touching it: with Node.js missing it
   says so. Press Continue (spare account or VM only). Expect: the notice "Cursio is set up for Claude Code. You can
   undo it in Settings, Agents.", Cursio's hook lines in `%USERPROFILE%\.claude\settings.json` with your own lines
   still there, and `settings.json.cursio-backup` beside it.
3. **Open a folder from a terminal** [S06 is PARTLY: `start_cursio` ran in tests with a stand-in launcher in a made-up
   install (5 tests, and 37 of `control::open`), and a word typed as a Windows path is a path to open; no real window
   was started by it, since a run from a build folder is no install and the app runs only in a scratch world on a
   shared PC]. In PowerShell, in a project folder, with the zip's folder on the PATH, run `cursio .` (or
   `.\cursio.cmd .`): once with no window open, once with one open. Expect: a window on that folder (a new tab when one
   was open, never a second window). If it cannot start a window, copy its words down. (S05, `cursio` typed in any
   terminal, is PARTLY: nothing puts the folder on the PATH for you.)
4. **Display scale 125, 150, 175, 200 %, and the frame** [W02: an offscreen window has no pointer and no snap flyout;
   W11: each scene makes a new scratch world, so no window was ever started again; W05: an offscreen window has no
   desktop behind it; W39 is PARTLY: proof 23 saw the three buttons gone at rest in a window told to hide them, and a
   scripted pointer at the top right brought no pill]. With the window open change Windows Settings, System, Display,
   Scale. At each: text sharp, no seams or blank rows; drag the bar and every edge and corner; double-click the bar;
   minimise, maximise, restore; Win+Arrow, snap left, a third, a quarter. Expect: never narrower than 560 points; close
   and start again: the window is where it was and as large. Note whether the glass (see-through look) shows the
   desktop at all. In your own window (700 points wide or more, not maximised) the three buttons at the top right are
   not drawn at rest: minimise, maximise and close come as ONE pill over that corner while the pointer rests in the
   free band along the top edge, and the snap layouts open from its maximise button; `chrome_when_list_away = "always"`
   in Cursio's config file draws the three buttons again. (W08 is HAS: pictures at 150, 175 and 200 % came from a
   window that was told the scale; what only you see is a running window changing from one scale to another.) At each
   scale also open a page in a Browser pane (`cursio browser open https://example.com`, then the Browser tab): sharp
   and filling the pane; Take over, then a click and typing reach it; the pane's head is one quiet row like a Thread's
   (L18: no Browser pane was opened in a window of the 19.11 count). (V14 and L17 are PARTLY: a real run at 125 % on
   an older build (313) showed a page in a Browser pane, and after Take over a click and typed keys posted to the
   window reached it, and the browser's headless tests passed on 19.11; what only you see is the other scales and a
   real click and real keys. The Mac's native web view with your own logins is not here, L19 is NO: the pane shows
   the pictures of the agent's Chrome.)
5. **A second monitor at another scale** [W09: it needs a second monitor with a scale of its own and a real window to
   drag between them]. Drag the window from one monitor to the other and back. Expect: text sharp again at once, no
   jump, no shrink.
6. **Sign in to Claude Code and Codex** [G12 G13: an account for each, Node.js and the network, and no agent is
   installed on the shared PC; G20: usage and limits need that sign-in]. `npm install -g @anthropic-ai/claude-code
   @openai/codex`; run `claude` and `codex` once in a pane and sign in. Then `cursio agent list --json`: expect for both
   `"installed": true` with a version and `"signed_in": "yes"` ("unknown" is what it says when it cannot tell: write
   that down). `cursio hooks look claude --usage` shows your usage and limits, and so does Settings, Agents, in the
   card of the agent (G30 is HAS: that card stands with no plan and says so; its bars need your sign-in).
7. **A first Thread of each** [G12 G13: a real agent behind a sign-in; G19: handing a session to the other agent needs
   both signed in; G21 is PARTLY: the four states of a hook ran in tests against a real session server (2 passed), and
   no tab of a window took a state from a hook, since a scene has no server; L20: a scripted press of the Board's key
   types `^\` into the pane and opens no Board]. New Thread: "list the files here". Expect: the answer streams; a
   permission card when it wants a tool, answerable by click and by key; the tab shows working, waiting, done; no
   pause before each tool call and no red "hook failed" line in the agent's own screen. (V07 is HAS: the hook line is
   a PowerShell started for each event and costs 0.3 to 0.5 s on a PC with a scanner, measured by
   `release/windows/proof/hook_cost.ps1`; what only you see is whether you feel it with a real Claude Code.) Then Ask
   on the side, hand the session over to the other agent, switch to the agent's own screen and back, and Undo All of a
   turn that edited a file (G08 and G10 are HAS: on 19.11 proof 04 undid three files and put README.md back byte for
   byte; the agent's first message goes at once now and only its first request for a tool waits, up to 10 seconds, for
   the first snapshot of a folder: on a PC where git is slow the card may still say "Undo off", on the first turn too,
   and a later turn waits 2.5 seconds: write down which of them you see). Then press Ctrl+Shift+\ while a Terminal
   pane has the keyboard. Expect: the Board opens (a scripted run opens it by the bar's Board button).
8. **Tray icon, keys from any app, the Quick Entry key, open at login, keep awake** [W18 W19 W20 W21: a scripted run
   puts nothing on a shared PC (no icon, no key given to the system, nothing written to the registry). The unit tests
   of the code passed on a Windows PC, and two of them had the system take a test icon and a test key for a moment,
   but no run saw Cursio's own icon or key, and nothing ever wrote the login value; W40: the hold that keeps the PC
   awake is a real call of the window's platform (PowerCreateRequest, system required) that nobody here saw taken,
   because `powercfg /requests` answers "Insufficient permissions" without administrator rights]. Expect: an icon
   beside the clock; a click brings the window back; its menu has `Show Cursio` and `Exit Cursio`; the close button of
   the window only sends it away while the icon is there, and the panes keep running. The keys start off, because
   `Ctrl+Alt` with a letter is what AltGr types on some keyboards: expect none of them to work from another app until
   the switch `Keys that work from any app` in Settings, Keyboard is on, which sets Show Cursio `Ctrl+Alt+C`, Answer
   agents `Ctrl+Alt+I` and Quick Entry `Ctrl+Alt+Q` (the small bar); each also has a row of its own there, and Next
   agent that waits has none until you set one. Then each works from another app. A key that another program holds is
   said in words in Settings ("Show Cursio: Ctrl+Alt+C is not available: another program already uses that
   shortcut"): hold one first to see it. "Open Cursio at login" (General page, under Startup beside "Tray icon"; only
   a Cursio that has `cursio-launch.exe` beside it, as the zip has, shows the switch) writes one value, `Cursio`, in
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` only when you turn it on and takes it away when you turn it
   off (turn it off after); Settings, Apps, Startup can turn it off too, and the row then reads off. "Keep this PC
   awake" (General, Off or While agents work): with it on and an agent working, `powercfg /requests` in a PowerShell
   run as administrator lists Cursio under SYSTEM with "An agent is working in Cursio", and the list is clear about 20
   seconds after the last agent stops; closing the lid may still sleep the PC.
9. **A PDF, an image, a Markdown file** [F11: Explorer and the editor of the person are the system's, and no run opened
   one; F12 is PARTLY: the PDF is drawn by Windows.Data.Pdf since build299 and its 26 tests passed on 19.11 (7 through
   Windows itself), but no run opened a PDF, an image or a Markdown file in a pane; F13: the panel's buttons were
   pictured with fixtures and not clicked on a real repository; F08: the real `gh` needs a GitHub account]. Files
   panel on a folder with one of each. Expect: each opens in a pane, readable; Open in Explorer opens that folder, a
   file opens in your own editor. In a real repository: Stage all, Commit, Push from the Changes panel; with
   `gh auth login` done, the pull-request chip.
10. **Banner, flash, sound, number, one icon** [W14: only a person sees a banner; W13: a taskbar button flashes only
    on a real desktop; W15: only a person hears a sound; W12: the number needs a taskbar button; W16: one button or two
    is seen on a taskbar]. Put another window in front while an agent waits for you. Expect: a banner, the taskbar
    button flashing and carrying a number, a sound; one Cursio on the taskbar, and when you pin it, close it and start
    it from the pin: one button, not two. Start it once more while it runs (the pin again): the first window comes to
    the front, and no second window and no second icon in the notification area appear (b1929; a window that only
    flashes its button and stays behind is to be written down). The first banner writes the key
    `HKCU\Software\Classes\AppUserModelId\dev.cursio.terminal`: remove it afterwards with
    `Remove-Item -Recurse 'HKCU:\Software\Classes\AppUserModelId\dev.cursio.terminal'`.
11. **Typing, and the shells** [W36: real keys of other layouts and an input method are not pressed by a script; T11 is
    PARTLY: tests started PowerShell panes with a profile and with each script policy in a made-up home (12 passed), but
    PowerShell 7 is not on the shared PC and no profile of a person was read; W17: high contrast is a setting of the
    system that a scripted run must not turn on; T15 is PARTLY: in proofs 20 and 21 a scripted key `ctrl-c` reached no
    pane while a typed byte 3 stopped the program, so whether your own Ctrl+C reaches a pane is the question]. AltGr+Q,
    AltGr+7 on a German layout and typing in Russian, in a pane and in a Thread's field; an input method (Japanese) in a
    Thread's field; Ctrl+C copies with text selected and interrupts without: try the interrupt in a PowerShell, a
    Command Prompt and a Git Bash pane while `ping -n 30 127.0.0.1` or `sleep 30` runs. With your own PowerShell profile
    (a custom `prompt`) and the default script policy, and with PowerShell 7: no red "running scripts is disabled" in
    the first row, the tab follows `cd`. The menu of `+` lists the shells of the PC (T13 is HAS: Windows PowerShell and
    Command Prompt, and Git Bash and PowerShell 7 where they are found; the 19.11 picture had the first two on a PC
    whose Git is a scoop install, with no Git Bash in the usual place): open each. In a Command Prompt and a Git Bash
    pane a `cd` does not move the Files panel or a new split yet (T16 is NO, proofs 20 and 21); in PowerShell it does.
    Turn High contrast on: the colours follow.
12. **If you have them** [S15: the shared PC is Windows 11 past 24H2, where the hang of a busy pane was gone; R03: no
    WSL distribution is on it; W37: no scene drags a file]: Windows 10 22H2 or 11 23H2: run `1..200000 | % { $_ }` and
    close the pane at once, ten times. Expect: Task Manager shows no `conhost.exe`, `OpenConsole.exe` or `cursio.exe`
    left over, and the window never stops answering. A WSL distribution: a pane that starts its bash, prompt marks on.
    Drag a file onto the window.

Afterwards: quit with Alt+Shift+Q (Exit and end all panes: closing the window leaves the session server and your panes
running). The rows that no step above reaches [S11: a real update needs a release on the network and a person; R05: the
daily ask of GitHub, npm and the download pages needs the network; R04: the Recycle Bin is where a person's own files
go; R01: another computer; V15 V16: no real agent ran; G14: none of the other agents is installed; L15: no window was
started again; R02 is PARTLY: the scripts that another Cursio sends ran here in tests (22 passed), with no ssh and no
second computer; T12 G25 V13 are PARTLY: their server side ran in tests against a real session server (18, 15 and 11
tests passed), and no verb was run against a server that a window is attached to] need another computer, a real
update or an account: the matrix says why for each.
