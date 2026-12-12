# First sitting on laptop MSK-40448

Open ONE `cmd` window and type these lines in it, in this order. Keep it open for the whole sitting: every start of Cursio and every
terminal you use comes from it (a terminal from the Start menu has your real profile, not this one). Step 4 names the zip; where it
stands is told under the lines.

```bat
rem 1. Only for points 6 and 7: the model's door, with a placeholder key and no login. It comes first: step 2 replaces what it sets for the folders.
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
rem 3. With step 1 only: take back what it set for the folders of the other tests, and give the agent's own screen its first-run answers.
set "CLAUDE_CONFIG_DIR="
set "npm_config_cache=C:\cp\sitting\npm-cache"
copy C:\cp\home\claude\home\.claude.json C:\cp\sitting\profile\.claude.json
rem 4. Unpack the zip into the sitting, and put its folder on this window's PATH.
powershell -NoProfile -Command "Expand-Archive -LiteralPath 'C:\cp\out\preview\VERSION\cursio-VERSION-windows-x64.zip' -DestinationPath 'C:\cp\sitting\zip' -Force"
set "PATH=C:\cp\sitting\zip;%PATH%"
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
rem With step 1: the agents' programs.
where claude claude-agent-acp
cursio doctor
```

Expect the first six lines to be folders under `C:\cp\sitting\`; `cursio doctor` to say `ok  cursio command` with
`C:\cp\sitting\zip\cursio.cmd` and `ok  data folder` with `%CURSIO_HOME%` (that is how it names a folder that the variable CURSIO_HOME
points to); and, with step 1, `ok  coding agents` naming Claude Code, Codex, omp, pi and OpenCode. If a folder is outside `C:\cp\sitting\`,
or the data folder is named by anything but `%CURSIO_HOME%`, stop: a variable did not take. The carried agents need Node.js: `where node`
must name a `node.exe`; if it finds none, type `set "PATH=C:\Users\RZuev\scoop\apps\nodejs-lts\current;%PATH%"` and read it back again.

Then the start (step 5), here and again after every Alt+Shift+Q (Quit and End All Panes), in the same window:

```bat
start "" "C:\cp\sitting\zip\cursio-launch.exe"
```

Where the zip stands: **fill in at the preview**. No zip stands under `C:\cp\out\preview` yet. `pcrun build REV --tag preview` leaves it
at `C:\cp\out\preview\VERSION\cursio-VERSION-windows-x64.zip`, with its `.sha256` and the tree it was made from in `VERSION\stage\`;
`C:\cp\logs\build_preview.json` names all three. Put the VERSION (the name of that folder) into step 4. The build and, for point 7,
`pcagents router up` (it opens the Mac's model router to this laptop through `lanproxy`) are run at the Mac before you sit down.

## What this is

The twelve points of `FIRST_SITTING.md`, made to fit one company PC: Kaspersky is on it, you have no administrator rights, and no login
of yours or of the company's may be typed on it. So the sitting runs in a PRIVATE PROFILE: every folder that Cursio, git and the agents
use is under `C:\cp\sitting\`, and Cursio reads and writes nothing in the company's profile or in your own. Each point below is
`as written`, `changed: how` or `not on this laptop: why`. Mark each OK or NOT OK with one line of what you saw (a picture when NOT OK),
as in the first file. Ids in brackets are rows of `release/windows/proof/matrix_2026-11-15.tsv`.

Two things no variable can move, so they stay real: the registry (the login key of point 8 is never written; the banner key of point 10
is written unless you refuse it) and what Windows itself does (Explorer, its file dialogs, the taskbar, Kaspersky). So do not browse
your own folders from Cursio's dialogs, and do not pin Cursio to the taskbar.

The sample project, for points 3, 9 and 11. Type it once, any time before point 3. It gives git a name and an address in the private
profile (`C:\cp\sitting\profile\.gitconfig`, not yours) and a folder on this disk for Push to go to:

```bat
cd /d C:\cp\sitting\project
git init -b main
git init --bare -b main C:\cp\sitting\remote.git
git remote add origin C:\cp\sitting\remote.git
git config branch.main.remote origin
git config branch.main.merge refs/heads/main
git config --global user.name "Sitting"
git config --global user.email "sitting@example.invalid"
echo # Notes> notes.md
```

## Agents without a login (points 6 and 7)

- **Claude Code** runs through the Mac's router with a placeholder key: step 1 puts its program and the adapter that Cursio starts on the
  PATH, points it at the router and names the router's small model. Nothing in it is a key.
- **omp, OpenCode and pi** are carried here too and set up for the router the same way; they are not part of this sitting's lines. Step 1
  puts them on the PATH, so Cursio finds them.
- **Codex** speaks only the Responses API, and the router does not. What then: a stand-in that answers by fixed rules and is no model
  (point 7 has its lines), or another PC.
- **Gemini CLI, Cursor Agent, Grok and dsh** are not carried: not on this laptop.

## The twelve points

1. **SmartScreen, first start** [S07 S17]. `changed:` start it with step 5, never by a double-click (a double-click starts it in your real
   profile). A zip unpacked here was never downloaded by a browser, so Windows puts no download mark on it and shows no SmartScreen page:
   write "no page" for that half. Expect the window, and no black console window before or beside it.
2. **First-run screen** [G16 G26]. `changed:` Continue is pressed here, and is safe: it writes only under `C:\cp\sitting\profile\`. Read the
   screen first; Node.js is on this laptop, so a line that says it is missing means the window's PATH lacks it (write that down). To see
   your own line kept, type this before you press Continue:

   ```bat
   mkdir C:\cp\sitting\profile\.claude
   echo {"cleanupPeriodDays":30}> C:\cp\sitting\profile\.claude\settings.json
   ```

   Expect the notice "Cursio is set up for Claude Code. You can undo it in Settings, Agents.", Cursio's hook lines in
   `C:\cp\sitting\profile\.claude\settings.json` with your own line still there, and `settings.json.cursio-backup` beside it.
3. **Open a folder from a terminal** [S06 S05]. `changed:` type `powershell` in the sitting's cmd window and use that terminal (it has the
   private profile and, from step 4, `cursio` on its PATH); in it type `cd C:\cp\sitting\project` and `cursio .`: once with no window open,
   once with one open. Expect a window on that folder (a new tab when one was open, never a second window). If it cannot start a window,
   copy its words down.
4. **Display scale 125, 150, 175, 200 %, and the frame** [W08 W02 W11 W05]. `as written.` Put the scale back to where it was afterwards.
5. **A second monitor at another scale** [W09]. `as written.` If this laptop has no second monitor, write that and go on.
6. **Sign in to Claude Code and Codex** [G12 G13 G20]. `not on this laptop:` a real account is needed, and no login is typed on this
   company PC: do it on another PC. What step 1 allows instead: `cursio agent list --json` names the carried agents as installed; write
   down what it says for Claude Code and for Codex under `signed_in`: for Claude Code `"yes"` can come only from the placeholder key
   (`src/vendors/claude.rs:148`), and that is not a sign-in. `cursio hooks look claude --usage` shows the usage of a real account: do it
   on another PC.
7. **A first Thread of each** [G12 G13 G19 G21 V07]. `changed:` Claude Code only, on the router (step 1; the Mac must have run
   `pcagents router up`). New Thread, Claude Code: "list the files here". Expect the answer to stream (from the router's small model, which
   is not Claude), a permission card when it wants a tool, answerable by click and by key, the tab showing working, waiting, done, no pause
   before each tool call and no red "hook failed" line in the agent's own screen. Then Ask on the side, switch to the agent's own screen
   and back, and Undo All of a turn that edited a file (a second turn on a PC where git is slow may say "Undo off"; a restored file may
   gain CR LF under `core.autocrlf=true`: write down which). Handing the session over needs a second agent that answers: use Codex below.
   If the Thread says it cannot reach the model, the road to the router is closed: write that down and ask for `pcagents router up`.

   **Codex** has no model on the router, so use the stand-in. Open a second `cmd` window, leave it open, and type
   `python3 C:\cp\live\stub_scripted.py C:\cp\sitting\stub 18791` in it (it listens on this laptop only; Ctrl+C ends it). In the first
   window, BEFORE step 5 (or quit Cursio, type it, and start again), type:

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

   New Thread, Codex: "Reply with the single word HELLO and nothing else". Expect `HELLO`; any other words get `ok`. That shows that a
   Thread of Codex opens, answers and changes the tab's state, and that a session can be handed over to it. A real Codex answer, its
   sign-in and its usage are not on this laptop: do it on another PC.
8. **Tray icon, keys from any app, open at login** (only if this build has them; one that has not says "Not available on Windows" on Show
   Cursio, Answer the waiting agent and Go to the waiting agent and has no tray or login rows: write that down) [W18 W19]. `changed:` everything but
   the login row. The login row [W20], "Open Cursio at login", is `not on this laptop`: it writes
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, a key that stays after Cursio quits and starts a program at every sign-in, and
   nothing like that is put on this company PC. Leave it OFF, write "row there, left off", and do it on another PC. The tray icon and the
   keys from any app last only while Cursio runs and write nothing to the registry: expect them as written (an icon beside the clock; a
   click brings the window back; its menu has Show Cursio and Quit; the keys start off, and with the switch `Keys that work from any app` on (Settings, Keyboard) each key works from another app; a key that another program holds
   is named in words).
9. **A PDF, an image, a Markdown file** [F12 F11 F13]. `changed:` use the sample project. Copy (do not move) any PDF and any picture you
   already have into `C:\cp\sitting\project`; `notes.md` is there. Expect each to open in a pane, readable; Open in Explorer opens that
   folder; a file opens in your own editor (which keeps its list of recent files in your real profile: skip that line if that matters).
   Stage all, Commit, Push from the Changes panel: the sample project already has a name, an address and a place for Push to go
   (`C:\cp\sitting\remote.git`). The pull-request chip [F08] needs `gh auth login`, a login: not on this laptop, do it on another PC.
10. **Banner, flash, sound, number, one icon** [W14 W13 W15 W12 W16]. `changed:` as written, but not the pin: a pin starts Cursio from the
    taskbar, outside the private profile, and its first-run Continue would then write into your real agent folders. So skip "pin it, close
    it and start it from the pin"; keep "one Cursio on the taskbar, not two", and start Cursio once more while it runs, the way the sitting started it:
    the first window comes to the front, and no second window and no second icon in the notification area appear (b1929; a window that only flashes
    its button and stays behind is to be written down). Put another window in front while an agent waits for you.
    Expect a banner, the taskbar button flashing and carrying a number, a sound. The first banner writes the key
    `HKCU\Software\Classes\AppUserModelId\dev.cursio.terminal`, with one value, `DisplayName`: it is the one thing in this sitting that
    writes outside `C:\cp\sitting\`. You may refuse it: leave the banner undone and write "refused"; the flash, the number and the sound
    do not need it. If you let it be written, remove it afterwards with
    `Remove-Item -Recurse 'HKCU:\Software\Classes\AppUserModelId\dev.cursio.terminal'`.
11. **Typing** [W36 T11 W17]. `changed:` only what this laptop already has; no layout, input method or PowerShell version is installed for
    this, because each stays after the sitting. AltGr and typing in Russian with the layouts you already use, in a pane and in a Thread's
    field; Ctrl+C copies with text selected and interrupts without; turn High contrast on, the colours follow, turn it off. The German
    layout, the Japanese input method and PowerShell 7: not on this laptop, do them on another PC. So is the default script policy: here
    `LocalMachine` is `Unrestricted`, and a policy is not changed on this PC. A custom `prompt` can be tried: a pane's PowerShell finds
    its profile through the Documents folder, and in the private profile that is `C:\cp\sitting\profile\Documents`, so your real profile
    is not read. Type this, then open a new pane:

    ```bat
    mkdir C:\cp\sitting\profile\Documents\WindowsPowerShell
    echo function prompt { "SITTING: " }> C:\cp\sitting\profile\Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1
    ```

    Expect the first row without a red error, `SITTING: ` as the prompt, and the tab following `cd`.
12. **If you have them**: Windows 10 22H2 or 11 23H2 [S15]: run `1..200000 | % { $_ }` and close the pane at once, ten times. Expect: Task
    Manager shows no `conhost.exe`, `OpenConsole.exe` or `cursio.exe` left over, and the window never stops answering. A WSL distribution
    [R03]: a pane that starts its bash, prompt marks on. Drag a file onto the window [W37]. `as written.`

Afterwards: quit with Alt+Shift+Q (Quit and End All Panes: closing the window leaves the session server and your panes running); if a
server is still there, type `cursio --kill-server`; end the stand-in with Ctrl+C. Everything this sitting wrote is under `C:\cp\sitting\`
(its logs are in `C:\cp\sitting\cursio\logs`), except the key of point 10 if you let it be written; `rmdir /s /q C:\cp\sitting` takes it
all away once you have read the logs. The rows that no step above reaches need another computer, a real update or an account (S11 G14 G25
T12 L15 V13 V14 V15 V16 R01 R02 R04 R05): the matrix says why for each.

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
