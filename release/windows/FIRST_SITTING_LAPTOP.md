# First sitting on laptop MSK-40448

The twelve points of `FIRST_SITTING.md`, made to fit one company PC: Kaspersky is on it, you have no administrator rights, and no
login of yours or of the company's may be typed on it. So the sitting runs in a PRIVATE PROFILE: every folder that Cursio, git and the
agents use is under `C:\cp\sitting\`, and Cursio reads and writes nothing in the company's profile or in your own. Each point below is
`as written`, `changed: how` or `not on this laptop: why`. Mark each OK or NOT OK with one line of what you saw (a picture when NOT OK),
as in the first file. Ids in brackets are rows of `release/windows/proof/matrix_2026-11-15.tsv`.

Two things no variable can move, so they stay real: the registry (the login key of point 8 is never written; the banner key of point 10
is written unless you refuse it) and what Windows itself does (Explorer, its file dialogs, the taskbar, Kaspersky). So do not browse
your own folders from Cursio's dialogs, and do not pin Cursio to the taskbar.

Before you sit down, someone at the Mac runs `pcrun build REV --tag preview` (the zip) and, for point 7, `pcagents router up` (it opens
the Mac's model router to this laptop through `lanproxy`).

Where the zip stands: **fill in at the preview**. No zip stands under `C:\cp\out\preview` yet. `pcrun build REV --tag preview` leaves it
at `C:\cp\out\preview\VERSION\cursio-VERSION-windows-x64.zip`, with its `.sha256` and the tree it was made from in `VERSION\stage\`;
`C:\cp\logs\build_preview.json` names all three. Put the VERSION (the name of that folder) into line 4 below.

## The lines to type

Open ONE `cmd` window and type these lines in it, in this order. Keep it open for the whole sitting: every start of Cursio and every
terminal you use comes from it (a terminal from the Start menu has your real profile, not this one). Every start after the first is the
last line again, in the same window, after Alt+Shift+Q (Quit and End All Panes).

```bat
rem 1. Only for points 6 and 7: the model's door, with a placeholder key and no login. It must come first: line 2 replaces what it sets for the folders.
call C:\cp\agents\env_claude.cmd
rem 2. The private profile.
mkdir C:\cp\sitting\profile\AppData\Roaming C:\cp\sitting\profile\AppData\Local C:\cp\sitting\profile\Documents C:\cp\sitting\tmp C:\cp\sitting\cursio C:\cp\sitting\project
set "USERPROFILE=C:\cp\sitting\profile"
set "HOME=C:\cp\sitting\profile"
set "HOMEDRIVE=C:"
set "HOMEPATH=\cp\sitting\profile"
set "APPDATA=C:\cp\sitting\profile\AppData\Roaming"
set "LOCALAPPDATA=C:\cp\sitting\profile\AppData\Local"
set "TEMP=C:\cp\sitting\tmp"
set "TMP=C:\cp\sitting\tmp"
set "CURSIO_HOME=C:\cp\sitting\cursio"
set "CURSIO_CONFIG=C:\cp\sitting\cursio\config.toml"
rem 3. With line 1 only: take back what it set for the folders of the other tests, and give the agent's own screen its first-run answers.
set "CLAUDE_CONFIG_DIR="
set "npm_config_cache=C:\cp\sitting\npm-cache"
copy C:\cp\home\claude\home\.claude.json C:\cp\sitting\profile\.claude.json
rem 4. Unpack the zip into the sitting, and put its folder on this window's PATH.
powershell -NoProfile -Command "Expand-Archive -LiteralPath 'C:\cp\out\preview\VERSION\cursio-VERSION-windows-x64.zip' -DestinationPath 'C:\cp\sitting\zip' -Force"
set "PATH=C:\cp\sitting\zip;%PATH%"
rem 5. Start it.
start "" "C:\cp\sitting\zip\cursio-launch.exe"
```

Read it back before the first start; nothing opens:

```bat
echo %USERPROFILE%
echo %APPDATA%
echo %LOCALAPPDATA%
echo %TEMP%
echo %CURSIO_HOME%
echo %CURSIO_CONFIG%
where node
cursio doctor
```

Expect the first six lines to be folders under `C:\cp\sitting\`, and `cursio doctor` to put its `data folder` line, `cursio command` line
and `git` line under that same profile and zip. If the `data folder` line names a folder outside `C:\cp\sitting\`, stop: a variable did not
take. The carried agents need Node.js: `where node` must name a `node.exe`; if it finds none, type
`set "PATH=C:\Users\RZuev\scoop\apps\nodejs-lts\current;%PATH%"` and read it back again.

The sample project, for points 3, 9 and 11 (any time before point 3):

```bat
cd /d C:\cp\sitting\project
git init
git init --bare C:\cp\sitting\remote.git
git remote add origin C:\cp\sitting\remote.git
echo # Notes> notes.md
```

## Agents without a login (points 6 and 7)

- **Claude Code** runs through the Mac's router with a placeholder key: line 1 above puts its program and the adapter that Cursio starts
  on the PATH, points it at the router and names the router's small model. Nothing in it is a key.
- **omp, OpenCode and pi** are carried here too and set up for the router the same way; they are not part of this sitting's lines.
- **Codex** speaks only the Responses API, and the router does not. What then: a stand-in that answers by fixed rules and is no model
  (point 7 has its lines), or another PC.
- **Gemini CLI, Cursor Agent, Grok and dsh** are not carried: not on this laptop.

## The twelve points

1. **SmartScreen, first start** [S07 S17]. `changed:` start it with line 5, never by a double-click (a double-click starts it in your real
   profile). A zip unpacked here was never downloaded by a browser, so Windows puts no download mark on it and shows no SmartScreen page:
   write "no page" for that half. Expect the window, and no black console window before or beside it.
2. **First-run screen** [G16 G26]. `changed:` Continue is pressed here, and is safe: it writes only under `C:\cp\sitting\profile\`. Read the
   screen first; Node.js is on this laptop, so a line that says it is missing means the window's PATH lacks it (write that down). To see
   your own lines kept, type `mkdir C:\cp\sitting\profile\.claude` and `echo {"theme":"dark"}> C:\cp\sitting\profile\.claude\settings.json`
   before you press Continue. Expect a notice that names the agents it found (with line 1 there are five on the PATH), Cursio's hook lines
   in `C:\cp\sitting\profile\.claude\settings.json` with your own line still there, and `settings.json.cursio-backup` beside it.
3. **Open a folder from a terminal** [S06 S05]. `changed:` type `powershell` in the sitting's cmd window and use that terminal (it has the
   private profile and, from line 4, `cursio` on its PATH); in it type `cd C:\cp\sitting\project` and `cursio .`: once with no window open,
   once with one open. Expect a window on that folder (a new tab when one was open, never a second window). If it cannot start a window,
   copy its words down.
4. **Display scale 125, 150, 175, 200 %, and the frame** [W08 W02 W11 W05]. `as written.` Put the scale back to where it was afterwards.
5. **A second monitor at another scale** [W09]. `as written.` If this laptop has no second monitor, write that and go on.
6. **Sign in to Claude Code and Codex** [G12 G13 G20]. `not on this laptop:` no login is typed on this company PC, and `npm install -g` has
   no registry here. Do it on another PC. What line 1 allows instead: `cursio agent list --json` names the carried agents as installed;
   Claude Code may say `"signed_in": "yes"` only because the placeholder key is set (`src/vendors/claude.rs:148`): that is not a sign-in,
   write down what it says. `cursio hooks look claude --usage` needs a real account: do it on another PC.
7. **A first Thread of each** [G12 G13 G19 G21 V07]. `changed:` Claude Code only, on the router (line 1; the Mac must have run
   `pcagents router up`). New Thread, Claude Code: "list the files here". Expect what the first file says: the answer streams (from the
   router's small model, which is not Claude), a permission card answerable by click and by key, the tab showing working, waiting, done,
   no pause before each tool call, and no red "hook failed" line in the agent's own screen. Then Ask on the side, switch to the agent's own
   screen and back, and Undo All of a turn that edited a file (a later turn may say "Undo off"; a restored file may gain CR LF: write down
   which). If the Thread says it cannot reach the model, the road to the router is closed: write that down and ask for `pcagents router up`.
   **Codex** has no model on the router, so use the stand-in: open a second `cmd` window, leave it open, and type
   `python3 C:\cp\live\stub_scripted.py C:\cp\sitting\stub 18791` (it listens on this laptop only; Ctrl+C ends it). In the first window,
   BEFORE line 5, type:

   ```bat
   mkdir C:\cp\sitting\codex-home
   echo model = "glm-5.3-flash"> C:\cp\sitting\codex-home\config.toml
   echo model_provider = "stand-in">> C:\cp\sitting\codex-home\config.toml
   echo check_for_update_on_startup = false>> C:\cp\sitting\codex-home\config.toml
   echo [model_providers.stand-in]>> C:\cp\sitting\codex-home\config.toml
   echo name = "stand-in">> C:\cp\sitting\codex-home\config.toml
   echo base_url = "http://127.0.0.1:18791/v1">> C:\cp\sitting\codex-home\config.toml
   echo env_key = "ROUTER_API_KEY">> C:\cp\sitting\codex-home\config.toml
   echo wire_api = "responses">> C:\cp\sitting\codex-home\config.toml
   set "CODEX_HOME=C:\cp\sitting\codex-home"
   set "ROUTER_API_KEY=placeholder-not-a-key"
   ```

   New Thread, Codex: "Reply with the single word HELLO and nothing else". Expect `HELLO`; any other words get `ok`. That shows a Thread of
   Codex opens, answers and changes the tab's state; hand a session over to it from the Claude Code Thread if you did both. A real Codex
   answer, its sign-in and its usage are not on this laptop: do them on another PC.
8. **Tray icon, keys from any app, open at login** [W18 W19 W20]. `changed:` everything but the login row. Leave "Open Cursio at login"
   OFF and write "row there, left off": it writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, which stays after Cursio quits and
   is what a company scanner reads as a way in (not on this laptop: do it on another PC). The tray icon and the keys from any app last
   only while Cursio runs and need no registry; expect them as written. A build that has none says "Not available on Windows": write that
   down.
9. **A PDF, an image, a Markdown file** [F12 F11 F13]. `changed:` use the sample project. Copy (do not move) any PDF and any picture you
   already have into `C:\cp\sitting\project`; `notes.md` is there. Expect each to open in a pane, readable; Open in Explorer opens that
   folder; a file opens in your own editor (which keeps its list of recent files in your real profile: skip that line if that matters).
   Stage all, Commit, Push from the Changes panel: the private profile has no git name, so the first Commit shows the red box that says
   what to type; type its two lines in the sitting's cmd window (they write `C:\cp\sitting\profile\.gitconfig`, not yours) and Commit
   again. Push goes to `C:\cp\sitting\remote.git`. The pull-request chip needs `gh auth login`, a login: not on this laptop, do it on
   another PC.
10. **Banner, flash, sound, number, one icon** [W14 W13 W15 W12 W16]. `changed:` as written, but not the pin: a pin starts Cursio from the
    taskbar, outside the private profile, and its first-run Continue would then write into your real agent folders. So skip "pin it, close
    it and start it from the pin"; keep "one Cursio on the taskbar, not two". Put another window in front while an agent waits for you.
    Expect a banner, the taskbar button flashing and carrying a number, a sound. The first banner writes the key
    `HKCU\Software\Classes\AppUserModelId\dev.cursio.terminal` with one value, `DisplayName`: it is the one thing in this sitting that
    writes outside `C:\cp\sitting\`. You may refuse it: leave the banner undone and write "refused"; the flash, the number and the sound
    do not need it. If you let it be written, remove it afterwards with
    `Remove-Item -Recurse 'HKCU:\Software\Classes\AppUserModelId\dev.cursio.terminal'`.
11. **Typing** [W36 T11 W17]. `changed:` only what this laptop already has; no layout, input method or PowerShell version is installed for
    this, because each stays after the sitting. AltGr and typing in Russian with the layouts you already use, in a pane and in a Thread's
    field; Ctrl+C copies with text selected and interrupts without; turn High contrast on, the colours follow, turn it off. The German
    layout, the Japanese input method and PowerShell 7: not on this laptop, do them on another PC. So is the default script policy: here
    `LocalMachine` is `Unrestricted`, and a policy is not changed on this PC. Your PowerShell profile with a custom `prompt` can be tried:
    a pane's PowerShell finds its profile through the Documents folder, and in the private profile that is `C:\cp\sitting\profile\Documents`,
    so your real profile is not read. Type `mkdir C:\cp\sitting\profile\Documents\WindowsPowerShell` and
    `echo function prompt { "SITTING: " }> C:\cp\sitting\profile\Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`, then open a
    new pane. Expect the first row without a red error, `SITTING: ` as the prompt, and the tab following `cd`.
12. **If you have them**: Windows 10 22H2 or 11 23H2 [S15], WSL [R03], a file dragged onto the window [W37]. `as written.`

Afterwards: quit with Alt+Shift+Q, end the stand-in with Ctrl+C, and, if a session server is left, type `cursio.cmd --kill-server` in the
zip's folder. Everything this sitting wrote is under `C:\cp\sitting\` (its logs are in `C:\cp\sitting\cursio\logs`), except the key of
point 10 if you let it be written; `rmdir /s /q C:\cp\sitting` takes it all away once you have read the logs. The rows that no step
reaches need another computer, a real update or an account (S11 G14 G25 T12 L15 V13 V14 V15 V16 R01 R02 R04 R05), as in the first file.

## Where each variable is read (found in the code)

| Variable | What it moves | Read at |
|---|---|---|
| `CURSIO_HOME` | the data folder: the layout, the session server's port file, and `logs\` | `src/config.rs:104` and `:196-202`; `cursio doctor` reports it at `src/doctor/windows.rs:177` |
| `CURSIO_CONFIG` | the settings file | `src/config.rs:209` |
| `USERPROFILE` | the home: the agents' own folders (`.claude`, `.codex`) and `.gitconfig`; `HOMEDRIVE` and `HOMEPATH` are read only when it is empty | `src/os_paths.rs:24`; `src/config.rs:76` |
| `APPDATA`, `LOCALAPPDATA` | the settings file and the data folder when the two above are not set | `src/os_paths.rs:44` and `:65` |
| `TEMP`, `TMP` | scratch files | `src/os_paths.rs:190` |
| `CLAUDE_CONFIG_DIR`, `CODEX_HOME` | one agent's own folder, when set | `src/vendors/claude.rs:78`; `src/vendors/codex.rs:66` |
| `HOME` | not read by Cursio on Windows; git and Node read it | |

No variable moves the login key (`src/settings_ui/login_item/run.rs:2` and `:203-207`) or the banner key (the window library's toast code,
`gpui-fast-windows-0.1.12/src/system_notifications.rs:192-194`). The tray icon is `src/tray.rs:294` and the keys from any app are
`src/hotkey/win32.rs:62`.
