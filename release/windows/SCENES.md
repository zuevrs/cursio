# Scenes: a window of Cursio on Windows that a script drives and a picture is taken of

A scene is a script of the harness (`CURSIO_SCRIPT`: one step a line, the steps are listed at the top of `src/harness.rs`). It runs in a world of its own and writes pictures and texts. Nobody is at the keyboard or the mouse.

## Run one
    cargo build --release --features offscreen --target-dir C:\cp\t\scenes
    powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\tools\scene.ps1 -Exe C:\cp\t\scenes\release\cursio.exe -Script release\windows\scenes\01_start.txt -Tag start [-Scale 1.0]
The results are in `C:\cp\logs\scene_TAG\`, one printed line for each file (a PNG with its size). 90 s ends the run: only the process the tool started and its children are ended. One app at a time; the tool refuses to start when a process holds the home of the run.
`-Scale 1.0` (the default) gives the app a 96 dpi screen: a point is a pixel. `-Scale 0` leaves the display's own scale (1.25 on the PC of scenes 13 to 20). `-Scale 1.5` and `-Scale 2.0` make `dpi 150` and `dpi 200` the first step: the window is told that it is on a screen of that scale, as a move to one tells it, and the display is not set (`src/harness/dpi.rs`). The scale is in each picture's name (`start@1.5x.png`) and in `scale.txt`.

## What a scene may touch
Its world only: `USERPROFILE`, `HOME`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `CURSIO_HOME` and `CURSIO_CONFIG` are folders under `C:\cp\wintest_home`, made for the run and deleted after it, with a small git project in it. Keys and the mouse go through the app's own input path and never to another window. No real agent is started: a Thread talks to a stand-in that answers from a script and reaches no model, no network and no sign-in. A scene that needs an agent in a pane puts a stand-in on its PATH (`#@ fixture agents`: `claude.exe`, a copy of `findstr` that shows the screen of an agent). A scene uses only steps that work on Windows (`src/harness/win_steps_tests.rs` has the table). Lines `#@ config KEY = VALUE`, `#@ size W H`, `#@ env NAME=VALUE` and `#@ fixture NAME` (`tree`, `kinds`, `update`, `agents`: `tools\fixtures.ps1`) are for the tool; `{{OUT}}`, `{{PROJECT}}`, `{{WORLD}}`, `{{AGENT}}` (the stand-in `stand_in_agent.ps1`), `{{ACP}}` (the stand-in `stand_in_acp.ps1`, which also makes a tool call), `{{THREAD}}` (the line that starts a Thread of that one) and `{{SHIM}}` (the line that starts a Thread of it through a `.cmd` file on the PATH) are filled in.

## A picture is, and is not
It is the window drawn by the app's own renderer (Direct3D 11 and DirectWrite) into a texture and read back: the drawing of the window on a screen, not a capture of it, so no desktop is in it. Its size is the window's points times the scale in its name. It has no frame of Windows (the shadow, the rounded corners), no backdrop behind it (the `glass` look is not worn on Windows; `render PATH 202020` puts the dark ground of a Windows 11 window behind a dark scene, the default is light), and the PC's own faces, with ClearType's coloured edges. It is not a Mac's picture: no Menlo or SF, no grey smoothing, no scale of 2. The window is never narrower than 560 points.

## The scenes
- `01_start`: the window at start, a Terminal in the sample project.
- `02_terminal_output`: a Terminal with the output of `cmd`, `git` and `dir`.
- `03_tabs_vertical`: the vertical list of tabs, three tabs.
- `04_tabs_horizontal`: the tabs along the top, three tabs.
- `05_palette`: the command palette open, with a word typed.
- `06_settings`: Settings (a window of their own, pictured by `settingsshot`) at its first page, at Appearance lower down, at Shortcuts and at Dictation.
- `07_sessions_left`: the Sessions panel at the left.
- `08_files_changes_right`: the Files and Changes panel at the right.
- `09_narrow`: a window asked to be 520 points wide (it gets 560).
- `10_light`: a light scheme.
- `11_glass`: the `glass` setting on.
- `12_plus_menu`: a menu open, the one of the `+` and then the one of `...`.
- `13_thread`: a Thread of the stand-in: a file put on the message, the message sent and answered, a tool row, the end of the turn, then Find (`ctrl-shift-f`), at the usual width, a narrow one and a wide one.
- `14_rail`: the rail beside a Thread that asks for a permission: its card opens with the question, is hovered, clicked, typed in and picked, the question is allowed from its banner, and the rail is taken along its edge.
- `15_thread_keys`: the keys of a Thread's field and of its turn: Shift+Enter, Ctrl+Left and Right, Ctrl+Backspace, a paste with carriage returns, Enter, the bar over a selection (Ctrl+C copies, Ctrl+Shift+L quotes), and Escape and Ctrl+C on a turn that goes on.
- `16_pager`: a pager in a pane: what is typed goes to the pager (its help screen comes), `q` gives the prompt back and a line typed after it is run; an Enter that comes in the same instant as the `q` is turned by the `less` of Git for Windows into an `m` on the next line.
- `17_thread_shim`: a Thread of the stand-in that is started the way the programs of npm are on Windows, by a `.cmd` file that is found by its bare name on the PATH: it comes up, is answered, shows its tool row and ends its turn.
- `18_thread_long`: a long answer (sixty lines) in a Thread: at its end, taken up with the wheel and to its first line, and back to the last.
- `13_settings_pages`: Settings, every page of its list and the Customize sheet, and the stretches below the window.
- `14_tab_overview`: the tab overview (Show All Tabs) with five tabs, a card under the pointer, the arrows. `15_board_manager`: the Board with a Manager's card and the cards of three helpers (stand-in agents).
- `16_context_menus`: the context menu of a tab (pinned or not) and of a pane's head. `17_close_question`: the question that a close asks first (agent at work or waiting, pinned tab, restart).
- `18_files_changes`: the Files tree (deep folder, long names, emoji, spaces), the Changes panel and the diff peek. `19_find_selection`: the find bar and the selection bar in a Terminal with long lines.
- `20_firstrun_update`: the first-run screen and the update card (card, mark, list, Settings, About). `21_pc_setup_page`: the page Set up this PC over the PC that runs it: while the first look is out, what it found (text and picture), and the look made again with Check again.
- `22_dictation_target`: dictated words stay with the Thread where the talk began: the key goes down in a Thread of the stand-in, the keyboard goes to a new shell before the last words come, the words are kept over the Thread's field (the shell is typed nothing), and Insert puts them in the field and sends nothing. The microphone is the stand-in one (`#@ env CURSIO_VOICE_SAY`), so no sound is heard.
