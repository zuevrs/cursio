# Reference

The tables of Cursio: its command line, its settings, its shortcuts, and how its code is put together. The [README](../README.md) says what Cursio is, and the [guide](GUIDE.md) goes through what it does.

## Command line

`cursio` with no word opens the window. The verbs are below; each one has `--help`. `cursio completions install` puts the completions of the whole command line where your shell looks (zsh, bash and fish): they complete the numbers of panes and tabs and the names of machines as you type, asking the running session server and the config at that moment, and offer nothing for a name when no server answers within 300 ms.

| Verb | What it does |
| --- | --- |
| `cursio open` | open a folder as a new tab with a Terminal in it, or show a file in the viewer; `cursio .` is the folder you are in, `cursio PATH` is the same, and `cursio` typed alone in a terminal does it too |
| `cursio -e` | run a command in a new tab, in the folder you are in, and end when the tab is open; with `--wait`, wait for the program to end and end with its code; with `--close`, the tab ends by itself when the program ends well, and a program that fails leaves it open with what it printed |
| `cursio status` | say how the agent in this pane is |
| `cursio hooks` | how to have Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, pi or OpenCode say it by themselves |
| `cursio statusline` | what the status line of Claude Code runs: reads what Claude Code says on standard input, keeps the limits, prints a short line |
| `cursio acp` | talk with an agent that speaks the Agent Client Protocol |
| `cursio adapters` | the adapters that Claude Code, Codex and pi speak through, kept on this computer at the version each card pins, and started without `npx`: list them, install, update (puts the pinned version in place), and the path of one |
| `cursio doctor` | what is set up for Cursio and what is not, and what to run for the rest; `--agents` says what the card of each of the nine agents says (the line that starts it, how it takes tools, how it comes back from a session), as JSON with `--json`, so that it can be set beside what the real agent says; `--session AGENT ID` counts the rows that a Thread would show at once from one session |
| `cursio browser` | a browser of its own for agents |
| `cursio mcp` | Cursio's panes and browser as tools for any agent that speaks the Model Context Protocol |
| `cursio screen` | look at windows and use the mouse and keyboard, as a person would, where macOS has been told to allow it |
| `cursio git` | what a person does with git before the work leaves this computer, and the pull request of the branch through gh; `checks --wait [--timeout SECONDS]` waits for its checks to end, or for one to fail (120 seconds if not said, 1 to 1800), instead of answering at once; `diff --head --context N` says all that differs from the last commit with N unchanged lines around each change (0 to 100000); `branches --gone --merged` lists the local branches that can be cleaned up and why the others are left alone, `branches delete` says what it would delete and does nothing until `--yes` (each tip is kept for 7 days, and `branches restore` brings the batch back) |
| `cursio project` | the folders and files of the project that a pane is in, and the text of one |
| `cursio checkpoint` | the files of a project as they were at the start and the end of each turn of an agent, what a turn changed, and a turn's edits taken back |
| `cursio schedule` | automations: runs that start by themselves, on a time or an event, kept by the session server |
| `cursio library` | one library of prompts, skills and MCP servers for every agent |
| `cursio sessions` | the sessions that agents had before, a project's or all of Codex's, newest first |
| `cursio account` | named account profiles and quota status for Claude Code, Codex, Cursor Agent, OpenCode and omp |
| `cursio rail` | what the rail's windows are as the system has them |
| `cursio completions` | the completions of this whole command line for your shell, printed, or put where the shell looks |
| `cursio report` | a file to read, and to send yourself if you want |
| `cursio import` | bring along what you set up in another terminal: its look and settings (`--from NAME`, with `--dry-run` to only say), or with `--keys` the keys that tmux, zellij, kitty, Herdr, WezTerm, Alacritty, Ghostty and iTerm2 left, each read for the command of Cursio's that does the same (`--keys` writes nothing; `--json` is the same plan as data) |
| `cursio worktree` | a task is a git worktree and an agent in it: make one, list them, take one away when nothing would be lost, and `clear-build NAME` (`--json`, `--machine NAME`) to take the build output (`target`, `.next`) out of its worktree: it says how much it freed, asks nothing, and refuses with exit 5 while an agent is at work in it |
| `cursio ps` | the panes, and how the agents in them are |
| `cursio whoami` | which pane this is, its parent and children, and what is left of the caps |
| `cursio spawn` | start a pane (prints its number) |
| `cursio read` | what a pane shows (with `-n`, its last lines) |
| `cursio send` | type text into a pane and press Return |
| `cursio keys` | press keys: enter esc tab up down left right backspace space ctrl-c alt-x f1 |
| `cursio answer` | what the agent in a pane is asking |
| `cursio wait` | wait until the agent is done, waiting for you or has failed |
| `cursio name` | name a pane, or take its name away |
| `cursio close` | end a pane |
| `cursio restart` | end the shell of a pane and start a fresh one in the same folder, place and name (prints the new pane's number; a pane with an agent or a Thread is refused) |
| `cursio notify` | show a banner of the window with some text (plain, 200 letters at most): from a pane it names that tab and a click goes there; a pane may ask 5 times in a minute and the next is dropped (exit 5); with no window open it says so and exits 3. A verb of the command line, no MCP tool |
| `cursio tab` | open one tab with a pane for each command (`new`), list tab groups (`ls`), or end one (`close`) |
| `cursio agent` | start an agent in a new pane and give it work (`start`), or give work to the agent in a pane (`prompt`) |
| `cursio plugin` | write and build a plugin (`new`, `build`, `dev`, `run`), get one (`install`, `update`, `rollback`, `outdated`, `search`), and see or steer the ones the session server keeps (`list`, `enable`, `disable`, `reload`, `logs`, `doctor`); `cursio plugin --skill` prints the guide for an agent that writes one |
| `cursio omp-config` | read, set and reset the settings of omp |
| `cursio actions` | every verb of the command line and every tool of the MCP server, as one list; `--json` is the same for a program to read |

And the flags that are not verbs: `cursio --safe`, `--list`, `--kill-server`, `--daemon`, `--stdio`, `--far`, `--version`, `--build`, `--skill` and `--voice`. `cursio --help` has everything, with each verb's options.

### Opening folders from a shell and from Finder

`cursio .` opens the folder you are in as a new tab, as `code .` does in an editor. `cursio PATH` opens any other folder, or shows a file in the viewer, and `cursio` typed alone in a terminal does what `cursio .` does. Cursio is started when it is not running. `cursio -e COMMAND` runs a command in a new tab in the folder you are in; the arguments of the program go after `--`, and `--wait` waits for it and ends with its code. A command that starts a helper with more power than its Manager has is refused, as `cursio spawn` refuses it.

Inside Cursio there is nothing to do: the shell of every pane has Cursio's own folder `bin` (in `$CURSIO_HOME`, else `~/.cursio`) first on its PATH, and `cursio` in it is a link to the program that is running, so `cursio ps` works in a pane of any Cursio (a build folder and a trial window too) and an agent started there finds it. The Cursio that starts a pane makes the link, whole or not at all, and mends it when the app was replaced; it is never made over a `cursio` that is not Cursio's own link, and no startup file of a shell is touched.

For a shell outside Cursio to find `cursio`, one link has to stand where it looks. The first time a Cursio that stands in `/Applications` or `~/Applications` runs, it makes that link by itself, quietly and once. The Terminal page of Settings has a row, Command line, that says so, and the palette has the same as Install the cursio command:

- Install makes a symbolic link named `cursio` to the program inside Cursio.app, in the first of `~/.local/bin`, `~/bin`, `/usr/local/bin` and `/opt/homebrew/bin` that your login shell searches and that Cursio can write to without a password. A folder is never made, and a password is never asked for.
- Repair makes the link again when the app was moved and the link points where it is not.
- Remove takes the link away, and after Remove Cursio never makes it again by itself. A `cursio` that is not Cursio's own link (a file, one from Homebrew, a link to a build) is never replaced, moved or removed.
- `cursio doctor` says whether the link is there and where it points, whether Cursio made it at its first run, and how the link of the panes stands.

The link is made only for a Cursio that stands in `/Applications` or `~/Applications`: a link to an app anywhere else would break when the app is moved. A copy that stands anywhere else (a disk image, Downloads, a build folder) is left alone: the row says why, and gives the `ln -s` line to run by hand where a link would last.

In Finder, a folder's Services menu has Open in Cursio, which opens the folder as a tab as Open Folder... does. A folder dropped on the Cursio icon in the Dock, and `open -a Cursio FOLDER`, do the same. If the entry is not in the menu, System Settings, Keyboard, Keyboard Shortcuts, Services lists it under Files and Folders, where it can be switched on.

## Settings

Every on and off switch of the Terminal and Notifications pages is also a command of the palette (`⌘P`): type `set`, a space and some words of the switch, and the list shows `Enable ...` or `Disable ...` for each switch that the words find, named by what the switch is now (`Enable done sound`, `Disable visual bell`). Return sets it, and a Settings window that is open shows the change at once. A switch that hangs under another that is off says so under its name and changes nothing.

The window's settings are on `⌘,` and write `~/.config/cursio/config.toml`, keeping your comments; what you change by hand there is taken up within a second. A new config file lists most of the keys, commented out, at their default, most with a comment that says what it does. The keys that stand alone, which must come before the first table of the file (the new file lists some of them below a commented `[tools]` line: a key written under a table that you turned on belongs to that table):

| Key | Default | What it does |
| --- | --- | --- |
| `theme` | `"auto"` | "auto" follows the system; "light" and "dark" fix it; or the id of a named look (Change Theme, in the palette, lists them: Cursio has 25 of its own, `dark` and `light` and 23 named for published palettes, `solarized-dark`, `solarized-light`, `gruvbox-dark`, `gruvbox-light`, `nord`, `dracula`, `tokyo-night`, `catppuccin-mocha`, `catppuccin-latte`, `one-dark`, `rose-pine`, `everforest-dark`, `kanagawa`, `ayu-mirage`, and nine more: `one-light`, `rose-pine-dawn`, `tokyo-night-day`, `everforest-light`, `kanagawa-lotus`, `ayu-light`, `monokai`, `github-dark` and `material`, which is Material Theme's own dark palette); a look that came from another terminal is `imported-` and its name; a look of your own is the name of its file in `schemes/` (see "A colour scheme of your own", below) |
| `theme_light`, `theme_dark` | not set | With `theme = "auto"`: the look worn while the system is light, and the one worn while it is dark, each the id of a named look as `theme` says it (a look that came from another terminal is `imported-` and its name). The window follows the system between the two while it is open, within a second and with no restart; a side that is not said is Cursio's own look for it, and so is an id that is no scheme, so with neither said `auto` follows the system between Cursio's own two. A named `theme`, or a look picked in the palette, ignores both. Settings, Appearance has the rows `Light` and `Dark` while Auto is chosen |
| `glass` | `false` | Whether the desktop shows faintly through the window, blurred (macOS). It is off while System Settings asks for Reduce transparency, and the edges of boxes and the dividers are firmer while it asks for Increase contrast (both are read when Cursio starts, so a switch turned later is taken up the next time) |
| `reduce_motion` | `"auto"` | Whether the window moves less: `auto` follows System Settings (Accessibility, Display, Reduce motion), `on` and `off` are Cursio's own word over it. Read when Cursio starts, and again when the file changes |
| `tabs` | `"horizontal"` | `horizontal` is a strip of tabs along the top, `vertical` the sidebar |
| `sidebar_swipe` | `"off"` | `off`, `option` or `always`: whether a swipe of two fingers across the trackpad puts the list of the vertical tabs away (across the list, to the left) and brings it back (from the left edge of the window, to the right). With `option` it counts only while ⌥ is held from the first touch to the lift. It reads a trackpad only (never a wheel with notches), never begins over a program that has the mouse or while a sheet or a menu is open, and does nothing with the tabs along the top or in a window under 480 points. The list moves as the layout button moves it, and is put away for that window only: `tabs` is not changed, the width it was dragged to is kept, and the layout button, the View menu and the palette bring it back first. Settings, Appearance has the row `Sidebar swipe` |
| `agent_icons` | `"plain"` | How an agent's mark is drawn: `plain`, `brand` or `colour` |
| `tab_facts` | branch and last message | What a tab says of itself under its name: any of `branch`, `ports`, `pr` and `last` |
| `activity_idle` | `false` | Whether the list of what goes on (the eye at the top of the vertical tabs) also keeps a tab where a program that is no agent has had the front of the shell for 3 seconds, for as long as it runs and however quiet it is, and a tab where such a program ended, until you have seen the tab: it was in front, with the window in front, for about a second, or you clicked its row. A program that ended while its tab was in front leaves nothing. What you have seen is kept by the window and not when it closes. Settings, Rail has the same switch, and the palette's `Enable idle processes in activity` (`Disable` while it is on) flips it |
| `activity_each_process` | `false` | Whether a tab of the list of what goes on (the eye at the top of the vertical tabs) where more than one pane is busy (an agent in it, a pane that rang, and with `activity_idle` a program that runs) is listed as its name on one line with one quiet line under it for each busy pane: a dot, what the pane is (the agent's name or the program) and how it stands in the words of the tab's second line. A press on a line picks the tab and gives that pane the keyboard. A tab with one busy pane, or none, is one row as ever, and so is every tab of the full list (the eye off). The arrow keys and Tab go over the tabs, not over the lines. Settings, Rail has the same switch, and the palette's `Enable each process in tabs` (`Disable` while it is on) flips it |
| `tab_icon_colour` | `"always"` | When the icon of a tab shows its colour, in the strip, the list of tabs and the overview: `always` (as `agent_icons` says), `active_panes` (only the icon of the pane that has the keyboard in the tab in front), `active_tabs` (every icon of the tab in front) or `never`. An icon that does not show its colour is the quiet tile with its picture in a muted grey; the dot that says how a tab stands keeps its colour. `agent_icons` says how colourful an icon is when it shows, so `plain` has no colour to take away and a mark that has none of its own is left as it is. Settings, Appearance, `Tab icon colour` |
| `tabs_fill` | `false` | Whether the tabs of the strip along the top stretch to share the room between its left end and the buttons, all of one width, from the least a tab has in a crowded strip (120 points) to its most (200 points). 24 points are kept free after the last tab, so that there is a place left to take the window by, and the plus stays after the last tab; a name keeps its size and no close button is taken away; a tab that is being renamed keeps its room (up to 260 points) out of what the others share; a strip with more tabs than fit at the least is in cells as it always was, and a tab that is carried leaves a gap as wide as the others are. Off: a tab is as wide as its name needs. The list of tabs at the side has no strip and is not changed by it. Settings, Rail, `Fill the strip` |
| `shell_icons` | `"drawn"` | How a pane that has no agent in it is drawn on its tab (the strip, the list of tabs and the overview) and at the head of the pane: `drawn` is the picture of the program that runs in it (cargo, node, git, an editor, tmux ...), as it was, and `plain` is one quiet prompt, the shell's, for every pane that has no agent. An agent's own icon, and a picture or a colour that a person chose for a pane, are left as they are by both; `tab_icon_colour` and `agent_icons` say how colourful the tile is. Settings, Appearance, `Shell icons` |
| `tab_numbers` | `false` | Whether holding Cmd for a moment (0.4 seconds, with no other key) shows a small number on the first nine tabs, in the strip and in the list at the side: the number is the key that goes to the tab, Cmd 1 to Cmd 9, counted as the keys count (down the list at the side; a tab folded away has none), so that where there are more than nine the first eight have 1 to 8 and the last tab has 9. The numbers go when Cmd is let go of, when another key or another modifier comes with it, or when the window loses the keyboard; they fade in where motion is wanted, and they hide no name and no close button. Off: nothing is drawn on a tab for Cmd. Settings, Rail, `Tab numbers` |
| `tab_bounce` | `false` | Whether the icon of a tab that is not in front hops once when an agent in it ends its turn or asks: it rises 3 points and settles over 0.3 seconds. A tab hops at most once in ten seconds; the tab in front never hops (it is being looked at), nor does a window that is not the one you are working in, nor does anything where motion is not wanted (Reduce motion, or the setting `reduce_motion`). A turn that fails does not hop. The strip along the top and the list at the side both hop, and the dots and the ring that say it for good are not changed. Off: the icons stay where they are. Settings, Rail, `Tab icon bounce` |
| `ui_scale` | `100` | How big the interface is, in per cent: 85 to 140, in steps of 5 |
| `density` | `"comfortable"` | "comfortable" or "compact": how tall the rows of the lists are (the sessions, the files, the changes, the tabs of the sidebar, the palette and the settings) |
| `pane_style` | `"comfortable"` | "comfortable" or "compact": how tall the head of a pane is and how much room it keeps round its pieces. Comfortable is 36 points high with 14 before the tile and 8 after the last button; compact is 32 with 10 and 6, and 6 between the pieces in place of 8. The words of the head and of the panes are the same size, and the rows of the lists are `density`'s. Settings, Appearance has the row `Pane style` beside Density, and the palette has `Use compact pane heads` |
| `builtin_agents` | `true` | The command palette (⇧⌘P) starts the usual coding agents in a new tab, or beside the current pane with ⌘Return; false lists only your own |
| `agent_programs` | not set | Programs that are agents though Cursio does not know them by name: the rail follows them |
| `acp_agents`, `own_screen_agents` | not set | The agents that are started over ACP, as a Thread, and the ones that are kept in their own screen (omp is a Thread unless `own_screen_agents` has it) |
| `default_chat_agent` | not set | The agent that New Thread starts; left out, it is the first that is ready |
| `chat_tools` | follows `[tools] set` | Whether the agent of a Thread is given Cursio's tools: `none`, `read`, `panes` or `all` |
| `terminal_command` | `""` | The program that a new Terminal pane runs in place of your login shell, with its words. They are split as a shell splits them (spaces, single and double quotes, a backslash, a `~` at the start of a word) and the program is started from them as they are, so no shell reads them and `$HOME`, `*`, `;` and `\|` are only letters. Empty is your login shell. It is read for New Terminal (⌥⌘T), the Terminal line of the plus menu, the Terminal button of the window with no tab, and New Tab where `new_tab` is `terminal`; a Thread, a pane of an agent, a split, a restored tab and a window on another computer start as they did. A program that is not found, a text of more than 4,096 letters or 256 words, and a quote that is never closed start your login shell and say so in one line. The program is looked for in the folders of the PATH and where tools install to. Settings, Terminal has the block `Terminal command` |
| `new_tab` | `"thread"` | What New Tab opens (the plus, ⌘T, the button of a window with no tab) and what a window with nothing saved opens with as its first tab: `thread`, a Thread with the agent that was used last in the project, else `default_chat_agent`, else the first that is ready; or `terminal`, a plain shell. The other kind has its own key (New Terminal ⌥⌘T, New Thread ⌥⌘N) and a line in the menu of the plus. In a scripted run (`CURSIO_SCRIPT`) a new tab is a Terminal unless the key says `thread`. Settings, Appearance, has it as the row `New tab opens` (Thread or Terminal), with the other kind's key under it |
| `show_thoughts`, `new_page` | `true` | Whether a Thread shows what the agent thought, folded in a line; and whether a message you send rises to the top of the list, like a new page |
| `diff_view`, `diff_kit` | `"unified"`, `false` | How a change shows its two versions (`unified` or `split`), and whether the kit's viewer, a prototype, draws it |
| `browser_panel` | `"auto"` | Whether the browser panel comes up by itself when an agent opens a page, or only when you ask (`manual`) |
| `clipboard_osc52` | `"write"` | Whether a program in a pane may put text on the clipboard (`write`, only while you are in its pane, or `off`); it can never read it |
| `checkpoints` | Threads keep them | Whether the files of a project are kept at the start and the end of each turn; an agent in a terminal pane only when this is true |
| `checkpoints_max_files`, `checkpoints_max_mib` | `50000`, `2048` | A project with more files or megabytes than these is given no checkpoints |
| `tsp_agents`, `tsp_native` | not set, `true` | Agents started as a terminal that speaks the Tern Surface Protocol (omp), and whether what they describe is drawn by the window |
| `project_roots` | not set | Folders whose folders that have a git repository in them are your projects before you have worked in them |
| `worktree_dir` | next to the project | Where a task is made: `<this>/<project>/<task>`; left out, in `<project>-worktrees/<task>` next to the project |
| `keymap_prefix` | not set | A key (`"ctrl-b"`) that is pressed first and followed, within a second and a half, by a second key that runs a command, as in tmux: `prefix c` in the list of a command in `[keys]` is the key `c` after it. Not set, nothing is listened for and no key changes. The prefix is heard in a terminal pane only (a Thread's field keeps its own keys); a key that is not one of the choices, or Esc, ends the wait and goes to nobody; the prefix pressed twice sends the prefix key itself to the program, and while a prefix is set a program in a pane no longer gets it by itself (⌃B is "back one character" in a shell). A small chip at the bottom of the window lists the choices while the second key is waited for. Settings, Keyboard has the row `Prefix` |
| `worktree_cow` | `true` on macOS | Whether a new task clones `.env` and the heavy caches (`target`, `node_modules`, `.venv`, `.next`) from the main worktree with APFS copy-on-write, falling back where the disk cannot |
| `next_waiting` | `""` | A key that works from anywhere and goes to the agent that has waited for you longest; empty is no key |
| `menubar_click` | `"bar"` | What a plain click on the menu bar icon opens: `bar` (the quick-entry bar) or `menu` |
| `rail_everywhere` | `true` | Whether the rail asks to be on every Space, and beside an app that has the whole screen; whether macOS shows it over such an app is for macOS to say (it is believed to allow that only to an app without a Dock icon, which `over_fullscreen` of `[hotkey]` makes Cursio) |
| `dock_badge` | `true` | Whether the number on the Dock icon says how many agents ask for you, while the window is not in front. It is the master of the four `*_badge` cells of `[notifications]` (the grid of Settings, Notifications): the number counts what the states whose badge cell is true hold (one for each ask, one for each tab; `dock_badge_counts` says more), and with this false there is no number at all |
| `dock_badge_counts` | `"waiting"` | What that number counts: `waiting` (the agents that ask for you) or `waiting_and_done`, which adds each tab whose agent finished or failed and that you have not looked at since, until you do. A tab you are looking at never counts. Needs `dock_badge` on. It is only the DEFAULT of the two cells `error_badge` and `done_badge` of `[notifications]`: where the file does not say those, `waiting` makes both false and `waiting_and_done` makes both true. A cell that the file says wins over this key, and the number follows the cells. Settings, Notifications has the same choice: its segment is lit only while the two cells are what the choice makes them, and while they differ (or a cell says otherwise) none is lit and the row says where to set them; a press on it writes this key and moves the two cells that the file already says, and writes no cell that it does not |
| `agents_may_focus` | `false` | Whether an agent may bring a tab to the front of the window (`cursio tab go`, `cursio tab new --focus`) |
| `remote_control` | `true` | The master switch of remote control: whether a program in a pane may reach into the window at all. On leaves `agents_may_focus`, `[orchestration] enabled` and `chat_tools` / `[tools] set` as you set them. Off shuts all of them together, whatever they say: no agent may bring a tab to the front or start agents (it is refused in the words used when that setting is off), and the agent of a Thread is given none of Cursio's tools. Your own words for those settings stay in the file, and turning this back on gives them back; Settings, Agents, More has the same switch |
| `resume_agents` | `true` | Whether agents that were running in the panes are resumed in their sessions when Cursio opens with a new session server |
| `tell_agents` | `false` | Whether Cursio's start-of-session hook tells an agent in a Cursio pane where it is and what it can do |
| `agents_name_tabs` | `false` | Whether the note at the start of a session and the built-in skill ask an agent to name its own tab with `cursio name` (two to four lowercase words joined by hyphens) while it handles the first request that names the work. With `tell_agents` off, the note is that one line alone. A name that a person typed in the strip is never replaced by an agent, on or off. Settings, Agents, More has the same switch |
| `tell_where` | `true` | One of the five lines of the note that `tell_agents` lets an agent be told at the start of a session: that it is in a Cursio pane, in a tab with other panes. Off takes only this line out; all five on is the note as it always was. Settings, Agents, More has a switch for each |
| `tell_act` | `true` | The line of the note about when an agent may start or message other agents, and the `cursio` commands for it |
| `tell_plugins` | `true` | The line of the note about writing a Cursio plugin (`cursio plugin new`) |
| `tell_pictures` | `true` | The line of the note that a question an agent asks may show a picture |
| `tell_sender` | `true` | The line of the note that text from another agent is not the user's word, and that an agent answers a helper's questions but never its permission asks |
| `check_updates` | `true` | Once a day, when Cursio starts, asks which version of Cursio and of each installed agent is the newest; nothing is downloaded or installed; false asks none of this (the adapters of Claude Code, Codex and pi are installed at the version Cursio pins and never looked past it, and this switch does not reach them; Settings, About has the same switch; [INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says what is asked) |
| `editor` | the first installed | The editor that Open in Editor uses: `cursor`, `zed` or `vscode` |
| `secure_keyboard_entry` | `false` | Secure Keyboard Entry (macOS): while the Cursio window is in front, no other program can read what you type into it. The item of that name in the Cursio menu and the switch in Settings write this key |
| `auto_secure_input` | `true` | Turns Secure Keyboard Entry on by itself while the pane you are in waits for a password (a program that has switched the echo off and reads a line: `sudo`, `ssh`, `read -s`), and off when the line is done. It does not reach into `tmux`: the pane's own terminal is tmux's, and a password asked in one of tmux's panes is not seen |
| `secure_input_indication` | `true` | A small lock in the corner of the pane in front while Secure Keyboard Entry is on; `false` hides the lock and changes nothing else |
| `autobalance_panes` | `false` | Makes the panes of a tab even whenever one opens or closes: a row of three becomes a third each, not a half and two quarters. A pane you dragged to a size keeps it through every change of focus, a zoom and a move, and loses it only when a pane opens or closes in its tab. Off, the shares are what a split gives and Equalize panes (⌃⌘=) is the way to make them even. Settings, Terminal has the switch `Keep panes even` |
| `fade_inactive` | `"none"` | Fades the panes that do not have the keyboard, so that the one that does stands out without a line round it: `"none"` draws every pane as it is, `"surface"` fades the pane's frame, its head and the tone it stands on, `"content"` fades what the program or the Thread shows, `"both"` does both. The fade is the pane's own colours drawn with less of themselves, never a grey laid over it. The pane in front never fades, and neither does a pane that asks you for something. Settings, Terminal has the row `Fade panes that are not in front` |
| `fade_amount` | `0.4` | How much of a faded pane is taken away, from `0.1` to `0.8` (a number outside that is held to it; Settings has `Light` 0.2, `Medium` 0.4 and `Strong` 0.6). It does nothing while `fade_inactive` is `"none"` and `fade_window_inactive` is `false` |
| `fade_window_inactive` | `false` | Fades EVERY pane, the one in front too, while the window is not the one in front (what is set in `fade_inactive` is used, and `"content"` when that is `"none"`), so that a window that you left is told apart at a glance. A pane that asks you for something does not fade. Settings, Terminal has the switch |
| `focus_border_color` | `"default"` | The colour of the line round the pane that has the keyboard (drawn when a tab has several panes): `"default"` is the theme's own faint line, as it has always been; `"accent"` and `"text"` are the theme's; `"red"`, `"green"`, `"yellow"`, `"blue"`, `"magenta"` and `"cyan"` are the colour scheme's own palette. Settings, Terminal has `Line round the pane in front` and `Palette colour for the line` |
| `focus_border_strength` | `"thin"` | How thick that line is: `"thin"` is the one point it has always been, `"normal"` is two points and `"strong"` is three. The thicker lines are drawn over the edge of the pane and take no room from what it holds |
| `focus_border_animation` | `"none"` | How that line goes from one pane to the next: `"none"` moves it at once, as it always did; `"fade"` lets it go out at the old pane while it comes in at the new one; `"glide"` slides it from the old pane's box to the new one's. Both take 0.18 s, and neither moves for someone who asked the system for less motion or has `reduce_motion = "on"` |
| `focus_follows_mouse` | `false` | A pane gets the keyboard when the pointer moves over it, without a click. It takes the keyboard only from another pane: never from a text field, a menu, a sheet or the palette, never while a menu, a sheet or a drag is open, never while the window is not in front, never from a pane that asks you for something, and never to a pane that is not drawn. A pane that moved under a pointer that did not (a split, a close) does not count; only the pointer's own move does. A float takes the keyboard by a click, as before. Settings, Terminal has the switch `Focus follows mouse` |

The rest are in tables of their own; a table is a section of the file (`[font]`), and a table in double brackets can be there more than once (`[[machine]]`):

| Section | Keys | What it is for |
| --- | --- | --- |
| `[font]` | `family`, `size`, `fallback`, `ligatures`, `line_height`, `weight`, `cell_width`, `thicken` | The font of the panes. `fallback` is the list of families that a glyph the font lacks is drawn from, in order: the names you give that are installed, and then, last, the Nerd Font symbols that Cursio carries itself (the arrows of Powerline and the icons that prompts draw, in "Symbols Nerd Font Mono", MIT licence, see [NOTICES.md](../NOTICES.md)), so that a prompt shows pictures and not empty boxes on a Mac with no patched font. Left out, it is the Nerd Font symbols that are installed, and Cursio's own after them. A list that names "Symbols Nerd Font Mono" keeps it where you put it, and `fallback = []` turns every fallback off, Cursio's own too. Emoji and Chinese, Japanese and Korean letters come from the system's own list, which follows yours; `cell_width` (`"110%"` or a bare `110`, or points as `"+1pt"`; 80 to 130 percent of the width the font gives a cell, `"100%"` as it always was) makes each cell wider or narrower, and the text stands in the middle of its cell; `thicken` (`off`, `light` or `strong`; `true` is `light`) lays a second stroke beside the text, a quarter or a half of a device pixel to its right, so that it is a little heavier (Ghostty's `adjust-cell-width` and `font-thicken`; `cursio import` reads both); `weight` is `"light"`, `"regular"` or `"medium"` (300, 400 and 500), or a number from 100 to 900 in steps of 10 (`weight = 350`: a number between two steps is made the nearest step, one outside is held to the range, and a word that is no weight is `"regular"`), asked of the font's own weight axis; a font that has none shows the same text whatever the number, and the log says so once. Settings has the three words, and a `Custom` step while the file says a number of its own |
| `[terminal]` | `scrollback`, `option_as_meta`, `swap_ctrl_cmd`, `visual_bell`, `copy_on_select`, `copy_flash`, `tab_title`, `force_palette`, `terminal_min_contrast`, `paste_confirm`, `history_at_once`, `history_file`, `suggest`, `tab_menu`, `shell_integration`, `command_blocks`, `transient_prompts`, `notify_commands`, `scrollback_saved`, `scroll_speed`, `smooth_scroll`, `overscroll`, `cursor_shape`, `cursor_blink`, `cursor_fade`, `cursor_blink_speed`, `cursor_blink_interval`, `remote_echo`, `padding`, `lens_json`, `lens_stacktrace`, `lens_long`, `scrollbar`, `match_program_background`, `padding_colour`, `selection_round`, `selection_bg`, `selection_fg`, `extended_palette` | What a pane does: its history, the Option key (`option_as_meta` says which Option key sends Alt, an Escape before the key: `true` or `"alt"` for both, as it always was; `false` or `"special"` for neither, so that Option types the characters of the layout; `"left"` or `"right"` for that one only, and the other types characters; `"auto"` for Alt except on a key that types a plain sign such as `@` or `|` under Option on the layout in use; `"on"`, `"off"`, `"both"` and `"none"` are read as before; a program on the alternate screen or one that asked for the kitty keyboard protocol gets the same bytes for an Alt key as ever), the bell, copy on select, zsh's history, suggestions, the Tab menu, shell integration, command blocks, the shape of the cursor (`auto` is what the program asks for; `block`, `rounded`, `bar` and `underline` stay whatever it asks) and whether it blinks (`off`, `on`, or `auto` when the program asks) and whether a blink fades or switches, and the wheel: `scroll_speed` is how far a turn of a wheel or a trackpad scrolls as a factor (1 as it always was, from 0.25 to 5; Settings offers 0.25, 0.5, 1, 2 and 4; Option held on a wheel makes it five times as far again, unless the program in the pane has the mouse: then Option is the program's, and Shift takes the wheel back for the pane), `smooth_scroll` (off unless asked for) moves a pane by the pixel under a trackpad, which settles on a row within 150 ms of the fingers' stopping, and glides the steps of a wheel that has notches over about 120 ms (a program that has the mouse or its own screen, a pane with a folded block and a window that is asked for less motion keep whole rows), `overscroll` (off unless asked for; it needs `smooth_scroll`) lets a trackpad pull a pane up to 24 points past the top of its history and past the live screen, which springs back within 250 ms (never over a program's own screen); `remote_echo` (on unless turned off) shows what is typed in a pane on another Computer at once, dim and underlined, while the link takes more than 80 ms to answer: at a shell prompt that says where it is (OSC 133), and in a program once it has echoed the first letter typed in it, and the host's own text takes its place on the next frame (nothing is shown for a key the program does not echo, for a password, for a control key or for a paste, and never in a pane on this Mac); `swap_ctrl_cmd` is for a PC keyboard on a Mac whose Control and Command keys the system has swapped (Karabiner): Cursio takes the swap back, so the key that arrives as Command is Control to a program in a pane (Control-C interrupts) and the shortcuts of the window move to the other key, read once when Cursio starts (the text fields of the controls keep what the system sends); `padding` is the room round the text of a pane in points (0 to 24, 12 as it always was, the bottom 2 less; a Thread keeps its own): the strip of a command block lives in that room and is not drawn under 6 points, and a program is told the new size once; `lens_json`, `lens_stacktrace` and `lens_long` (each on unless turned off) show or hide the line in the More list of a command block that formats JSON, folds the frames of a stack trace and folds a long output (the last also hides the palette's command): a lens starts only when asked for, so off hides only the door, and a lens that is at work on a block keeps the line that undoes it; `scrollbar` (`automatic`, `always` or `never`) says when the bar over a pane's history is drawn: `automatic` is as it always was (it shows while the history is moved or pointed at and fades after), `always` shows it whenever there is history to scroll, `never` draws none and the wheel and the keys still scroll; `match_program_background` (off unless asked for) makes a pane wear the colour of a program that paints its whole screen in one: while a program is on its alternate screen (an editor, a file manager) and every cell of the edge of that screen has the same background, the band round the screen and the pane's head are that colour, and the pane's own colour is back the moment the program leaves (a screen that is a gradient, or whose edge is not all one colour, changes nothing; a change from one colour to another waits 120 ms to stand, and a head whose words could not be read on the colour keeps the pane's own); `padding_colour` (`"background"` as it always was, or `"extend"`) says what the band round the cells is painted with: `"background"` is the pane's own colour, `"extend"` carries the colour of the cell at the edge of each row out into the band at the sides and the colour of each cell of the last row down into the band under it, so a status line or a coloured side panel of a program runs to the edge of the pane (where the cell at the edge has no colour of its own the band stays the pane's, so do the four corners of the band, and the cells of the terminal are never changed); `selection_round` (off unless asked for) rounds the corners of a selection where the outline of the whole selection turns, and leaves a corner square where one line lies on another; `selection_bg` and `selection_fg` (each `"#rrggbb"`, or `"#rgb"`; the look's own when they are left out) are the colour of the selection's fill and of the selected text, and a colour is used only where it reads: the fill has to be told from the pane's colour (1.5 to 1, as the look's own is) and the pane's text, or `selection_fg`, has to read on it (2.5 to 1), or the look's own is drawn and Settings says how the colour read, beside its field (a text that is no colour is a mistake of the file, with its line, and the cells of the terminal are never changed); `cursor_blink_speed` (`"slow"`, `"normal"`, `"fast"` or `"custom"`) says how quick a blinking cursor is: `"normal"` is the blink it always was (530 ms lit, then 530 ms dark, so a file that says nothing blinks as before), slow is 800 ms and fast 300 ms, and `cursor_blink_interval` (100 to 2000 milliseconds, read when the speed is `"custom"`) is the time itself; where motion is not wanted the cursor stays lit, whatever the speed; `copy_flash` (on unless turned off) lights the cells that were copied for a moment in the look's accent and lets them fade over 0.7 s, where motion is wanted: off, a copy is told (`Copied`) and nothing lights; `tab_title` (`"shell"` or `"generated"`) says what a tab and the head of a pane are called while a program in it sets a title of its own (`OSC 0` and `2`: a shell's prompt, ssh, vim and the agents do): `"shell"`, as it always was, is that title; `"generated"` is the running program and the folder it is in, whatever a program sets; a name that was typed for a tab, and one that an agent gave it (`cursio name`), win over both and a pane with no title and no program is called by its folder either way; `force_palette` (off unless turned on) draws the text that a program coloured with 24 bits or from the table of 256 in the nearest of the theme's sixteen colours (the nearest by distance in Oklab; a colour of the sixteen and the default text are the theme's already), and then lifts what is hard to read with the minimum contrast, which is applied after the mapping and is included while `force_palette` is on, whatever `terminal_min_contrast` says; a background, the cursor, the selection, an image and the colours of a Thread are never changed, and text drawn in the very colour of its ground stays hidden; `extended_palette` (off unless asked for) makes colours 16 to 255 of a program's 256-colour palette from the look in use in place of xterm's fixed ones, as Ghostty's `palette-generate` does: the 6 x 6 x 6 cube (16 to 231) is a blend, in Oklab, of eight corners (the look's background where the three levels are 0, its red, green, yellow, blue, magenta and cyan where xterm has them, and its text where all three are 5) and the 24 greys (232 to 255) go from the background to the text in equal steps, so on a light look colour 16 is light and colour 231 is dark; colours 0 to 15 are the look's own, the 24-bit colours of a program are never changed, and a colour that a program sets itself (OSC 4) wins over the table as it wins over xterm's; one switch is for the light and the dark looks, the table of a look is made when the look is put on (never in a frame) and a window that is put in the setting changes at once: Settings, Terminal, `Extended palette`, and the palette's `Enable extended palette` and `Disable extended palette` (an import from Ghostty carries its `palette-generate`; `palette-harmonious` has no switch here, because Cursio makes one palette for both families, and the import says so in a note) |
| `[window]` | `width`, `height` | The size the window opens at |
| `[hotkey]` | `enabled`, `key`, `style`, `height`, `hide_on_blur`, `over_fullscreen` | A key that shows Cursio from anywhere, and hides it again |
| `[menubar]` | `icon` | An icon in the menu bar |
| `[notifications]` | `enabled`, `bell`, `programs`, `finished_after`, `agent_idle`, `working_mark`, `working_banner`, `working_badge`, `working_sound`, `needs_mark`, `needs_banner`, `needs_badge`, `needs_sound`, `error_mark`, `error_banner`, `error_badge`, `error_sound`, `done_mark`, `done_banner`, `done_badge`, `done_sound` | Cursio speaks up through the system when something happens while you are somewhere else. The sixteen keys named for a state and a way are the grid of Settings, Notifications (`How each state is told`): the states are `working`, `needs` (the agent asks you for something), `error` and `done`, and the ways are `mark` (the dot or the ring on the tab, always drawn unless this is false), `banner` (a banner of the system; it also needs `enabled`), `badge` (the number on the Dock icon; it also needs `dock_badge`, and the number adds up what asks, once for each ask, and each tab that holds a state whose badge is true, once however many of its panes do: what failed and what finished and was not looked at, and what works) and `sound` (a short tone that Cursio makes itself, while the window is away, never in front of the pane you are in; there is no volume: the Mac's is the volume). What each is when the file says nothing is what Cursio did before the grid: every mark true; `needs_banner`, `error_banner` and `done_banner` true and `working_banner` false; `needs_badge` true and the other three false, except that `error_badge` and `done_badge`, where the file does not say them, are what `dock_badge_counts` makes them (both false with `waiting`, both true with `waiting_and_done`) and a cell that the file says wins; every sound false. `enabled` and `programs` also decide whether a banner that a program asked for with `cursio notify` is told to the system (the dot on the tab is not asked). A project may say `enabled` for itself, and no cell |
| `[voice]` | `enabled`, `key`, `mode`, `language`, `send`, `on_device` | Dictation. Hold the key, say what you want, let go |
| `[rail]` | `show`, `side`, `undo`, `key`, `outside` | The rail: a slim pill of glass at the edge of the screen with a circle for every coding agent that runs in Cursio, wherever it is |
| `[region]` | `enabled`, `key`, `talk` | Pointing at the screen |
| `[quick_entry]` | `key` | The quick-entry bar: a line that opens over whatever you are doing, to type a prompt for an agent |
| `[usage]` | `currency`, `claude`, `codex` | What the agents used, in the panel of the sessions |
| `[tools]` | `set` | What Cursio's tools may do for an agent that is given them: `panes`, `look` or `screen` (Settings, Agents, or `cursio mcp install AGENT`) |
| `[orchestration]` | `enabled`, `max_depth`, `max_children` | How far an agent in a pane may go when it starts other panes or agents; `max_children` counts the helpers at work, not the finished ones (four times as many may stay open, up to 64); the limits are the person's, and an agent that is refused is told that Cursio's own settings and `config.toml` are not its to change |
| `[prompts]` | `git_commit`, `git_commit_push`, `git_pull_request`, `git_review`, `git_fix_comments`, `git_conflicts` | The words of the asks of the Changes view, which are put on the agent's line for you to read and send |
| `[keys]` | one line for each command, by its id: `new-tab = ["cmd-t"]` | The keys of the window's commands (Settings, Keyboard writes it). A command that is not named keeps the keys Cursio gives it; a list of keys is `["cmd-shift-p", "cmd-p"]`, one key may be a bare string, and `[]` takes the keys away; a key after the prefix is written `"prefix c"` (it follows `keymap_prefix` where that is changed), and a modifier tapped twice is `"double-cmd"`, `"double-alt"`, `"double-ctrl"` or `"double-shift"`. The ids are listed under Shortcuts |
| `[plugins]`, `[plugin.ID]` | `enabled`, `catalogs`; `env`, `settings`, `watch` | Extensions in `~/.config/cursio/plugins/ID/plugin.toml`; each stays off until you enable and approve it |
| `[[agents]]` | `name`, `command` | Your own agents, or a known one started differently |
| `[[acp_agent]]` | `name`, `command`, `args`, `env`, `cwd` | Agents of your own that speak the Agent Client Protocol |
| `[[machine]]` | `name`, `host`, `command`, `ssh_args`, `watch` | Other computers, over ssh |
| `[[forward]]` | `machine`, `local`, `remote`, `label` | A port of that computer made a port of this one (over its own ssh, which is ended with the computer's tab), so that http://localhost:3000 here is what listens on 3000 there |
| `[[schedule]]` | `name`, `when`, `tz`, `agent`, `command`, `project`, `prompt`, `on_overlap`, `max_minutes`, `enabled`, `machine` | Automations: an agent or a command that starts by itself, on a time or on an event |

The session server keeps one more file, `lineage.json`, in its own folder (`~/Library/Application Support/Cursio` on a Mac; `CURSIO_HOME` moves it), beside its socket and the saved layout: who started whom, with each helper's name, its agent, its folder and the agent's own session id, how and when it ended and its last words (cut to 160 letters), for at most 200 helpers and 30 days. The Board lists a Manager's helpers that are over from it and starts one again in its session. There is no setting to turn it off; deleting the file starts it empty.

### A colour scheme of your own

A look of your own is one small file in `~/.config/cursio/schemes/`, named for the look: `midnight.toml` is the look `midnight`, and `theme = "midnight"` in `config.toml`, or Change Theme in the palette, puts it on. The name is lower-case letters, digits and dashes, up to 48. A file that is saved, made or taken away is taken up within about a second, and a window that wears the look is dressed again with its new colours: there is nothing to restart. A file taken away takes its look with it, and a window that wore it goes back to Cursio's own.

A look of your own is deleted in Change Theme: the bin at the end of its row, or ⌘⌫ with the row lit and nothing typed, asks once (`Delete the look Midnight? The file stays in the bin.`), Return deletes it and Esc keeps it. The file goes into the Mac's bin, so it can be put back; where the bin cannot take it, the window says why and asks again before it removes the file for good, and says the file's path. A look that was on, or that `theme`, `theme_light` or `theme_dark` named, gives way to Cursio's own look of the same family with one quiet line, and the config's word for it is written back. A look of Cursio's own is never deleted, and no file outside `schemes/` is; a file that is already gone is told once and is no mistake.

A file says only what it changes. What it leaves out is taken from the look it `extends`: any look that the picker has, a built-in one, one that came from another terminal, or another file of yours. With no `extends` it is Cursio Dark (Cursio Light when `family = "light"` is there). A colour is written `"#rrggbb"` or `"#rgb"`.

```toml
name = "Midnight"          # what the picker calls it; the file's name, as words, when left out
extends = "nord"           # the id of a look; every key below is optional
family = "dark"            # light or dark; left out, it follows the background you set, else the look's own
background = "#0b1020"
foreground = "#c8d3f5"
cursor = "#ffffff"
selection = "#2a3158"      # left out, it is worked out from the background and the text when you change either
accent = "#7aa2f7"         # the window's own accent: focus, links, buttons

[ansi]                     # or ansi = [ ...all sixteen colours, black to bright white... ]
red = "#ff757f"
bright_red = "#ff9aa2"
```

The names under `[ansi]` are `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` and `white`, and the same with `bright_` in front.

A mistake in a file is told in the picker, in the row of the look, with its line and its column as the mistakes of `config.toml` are (`line 3, column 14: "blue" is no colour for background`), and once in the window when the file is saved. A look that was good before keeps the colours it had until the file is mended. A name that is no name (capitals, a space) or that a look of Cursio has already (`nord.toml`) is told the same way and is no look. At most 64 files of up to 16 KiB are read. Your colours are not held to the contrast table that the built-in looks are tested against: the window works its own ink out from them, as it does for every look, and the rest is for you to judge.

## Shortcuts

Every key below can be changed in Settings, Keyboard (`⌘,`): press a key to record another in its place, `+` adds one, Esc leaves it as it is, and a key that another command has says which, and offers to take it from there. Reset puts one command back, Restore all defaults puts every one back. What is changed is written in the `[keys]` table of the config (the ids are listed at the end of this section), and the keys that are not changed stay as they are here. A key works by the character it types, not by where it is: ⇧⌘] is the key that types `]` with Shift, and on a keyboard that cannot type it as written (French, German, Turkish, Russian, Greek, Hebrew, Dvorak, Colemak) it is on the key that a Mac's own menus put it on.

**Windows and tabs**

| Action | Keys |
| --- | --- |
| New tab (a Thread; a Terminal where `new_tab` says `terminal`) | ⌘T |
| New Thread | ⌥⌘N |
| New Terminal | ⌥⌘T |
| Close pane | ⌘W |
| Close tab | ⇧⌘W |
| Reopen closed tab | ⇧⌘T |
| Pin tab | ⌥⌘P |
| Next tab | ⇧⌘] or ⌃Tab |
| Previous tab | ⇧⌘[ or ⌃⇧Tab |
| Show All Tabs | ⇧⌘\\ |
| Minimize | ⌘M |
| Quit | ⌘Q |
| Quit and end the sessions | ⌥⌘Q |

**Panes**

| Action | Keys |
| --- | --- |
| Split right | ⌘D |
| Split down | ⇧⌘D |
| Next pane | ⌘] |
| Previous pane | ⌘[ |
| Pane left, right, up, down | ⌥⌘ and an arrow |
| Equalize panes | ⌃⌘= |

**Find and go**

| Action | Keys |
| --- | --- |
| Command palette, the one search | ⌘P or ⇧⌘P |
| Projects | ⌘O |
| Tabs | ⇧⌘O |
| Sessions | ⇧⌘S |
| Files panel | ⌘B |
| Find a file | ⇧⌘B |
| Find in the pane | ⌘F |
| Next and previous match | ⌘G, ⇧⌘G |
| History | ⌘R |
| Ask Agent | ⇧⌘A |
| Next tab where an agent waits | ⌘J |
| Next and previous computer | ⌃⌘] and ⌃⌘[ |
| Settings | ⌘, |

**In a pane**

| Action | Keys |
| --- | --- |
| Copy, paste, select all | ⌘C, ⌘V, ⌘A |
| Clear the screen | ⌘K |
| Previous and next prompt | ⌘↑ and ⌘↓ |
| Select the last output | ⇧⌘↑ |
| Copy the last output | ⇧⌘C |
| Select the output of a block | ⇧⌘↓ |

**In a change you are reading**

| Action | Keys |
| --- | --- |
| Show twenty more lines on each side of the piece being read (also a line of the palette: Show more lines) | Z |
| Show every stretch whole | ⇧Z |
| Next and previous file | ] and [ |
| Put the change away | Esc |

Z and ⇧Z are for the usual view of a change; the kit's viewer (`diff_kit`, a prototype) keeps its own keys.

**Size and look**

| Action | Keys |
| --- | --- |
| Text bigger, smaller, back to its size | ⌘=, ⌘-, ⌘0 |
| Interface bigger, smaller, back to 100% | ⌥⌘=, ⌥⌘-, ⌥⌘0 |
| Light and dark | ⇧⌘L |

The keys that work from anywhere (show the window, answer agents, dictation, point at the screen, the quick-entry bar) are in `[hotkey]`, `[rail]`, `[voice]`, `[region]` and `[quick_entry]` of the config, and the [guide](GUIDE.md#from-anywhere) lists them.

**The ids of the commands** (the names that `[keys]` takes; `emoji-and-symbols`, `quote-selection` and `context-menu` are shown on the page and are not changed there)

- Tabs: `new-tab`, `new-thread`, `new-terminal`, `close-tab`, `reopen-closed-tab`, `pin-tab`, `next-tab`, `previous-tab`, `show-all-tabs`, `rename-tab`, `move-tab-left`, `move-tab-right`, `move-tab-up`, `move-tab-down`, `tab-1` to `tab-9`
- Panes: `close-pane`, `split-right`, `split-down`, `next-pane`, `previous-pane`, `focus-pane-left`, `focus-pane-right`, `focus-pane-up`, `focus-pane-down`, `equalize-panes`, `park-pane`, `parked-panes`, `resize-pane-left`, `resize-pane-right`, `resize-pane-up`, `resize-pane-down`, `move-pane-left`, `move-pane-right`, `move-pane-up`, `move-pane-down`, `zoom-pane`, `pop-out-pane`
- Terminal: `copy`, `paste`, `select-all`, `clear-screen`, `previous-prompt`, `next-prompt`, `select-last-output`, `copy-last-output`, `select-block-output`, `emoji-and-symbols`
- Go to: `next-attention`, `next-computer`, `previous-computer`, `command-palette`, `command-history`, `toggle-files`, `go-to-project`, `go-to-tab`, `go-to-session`, `ask-agent`, `focus-sessions`, `focus-files`, `focus-changes`, `ask-on-the-side`, `next-unviewed-file`, `go-back`, `go-forward`, `focus-next-area`, `focus-previous-area`
- Find: `find`, `find-next`, `find-previous`, `find-file`
- Look: `bigger-text`, `smaller-text`, `actual-text-size`, `bigger-interface`, `smaller-interface`, `reset-interface`, `toggle-appearance`
- Cursio: `quit`, `quit-and-end-sessions`, `hide`, `hide-others`, `minimize`, `quote-selection`, `open-settings`, `context-menu`

A key is written as GPUI writes it, the modifiers in the order `ctrl`, `alt`, `cmd`, `shift` and then the key: `cmd-shift-]`, `alt-cmd-left`, `ctrl-tab`, `f5`. A word that is no key, and an id that is no command, are told on the Keyboard page and left out; the rest of the table still works.

**Double tap** (Settings, Keyboard: press `+` on a command and tap ⌘, ⌥, ⌃ or ⇧ twice): a command can be run by a modifier tapped twice, written `double-cmd`, `double-alt`, `double-ctrl` or `double-shift` in its list of `[keys]`. The two taps are 300 ms apart at most, with no other key between them (a key, another modifier or a pause longer than that begins the count again), and a modifier pressed along with a key is not a tap. No command has one until you give it one. A double tap is heard in any window of Cursio, a terminal pane or not; a click made while the modifier is held counts as a tap, as it does in every window of this kind. It works inside Cursio's own windows only: the keys that work from anywhere (`[hotkey]`, `[quick_entry]`) stay chords, because a double tap of a modifier outside the app would need the system to hand Cursio every key (Accessibility or Input Monitoring), a permission that Cursio does not ask for.

**Presets** (Settings, Keyboard, Preset): the keys that Ghostty, kitty and tmux have for the commands that Cursio has too, as data in `src/keymap/presets.rs` with the place each was read from. A preset only adds: the keys a command has stay, and a key that another command has is not taken from it. The page says what would change ("12 commands change; 3 commands keep theirs because kitty has none for them") before anything is written; Apply writes the changed commands as rows of `[keys]`, and Back to Cursio takes the whole table out. A key that was not sure is not in a preset. tmux's keys are a prefix and a key after it, so choosing tmux sets `keymap_prefix = "ctrl-b"` and gives these commands a key after it (`c` new tab, `&` close tab, `n` and `p` next and previous tab, `,` rename tab, `%` split right, `"` split down, `x` close pane, `z` zoom pane, `o` next pane, the arrows move to the pane beside); the page says that the prefix is taken from the programs in the panes before anything is written, and Back to Cursio turns it off again. The digits that tmux has for a window, its resize keys (Control and the arrows are macOS's own) and `l` are not in the set.

**Moving in** (Settings, Appearance, Import, and `cursio import --keys`): the keys that another terminal or multiplexer left on this Mac (`~/.tmux.conf` or `~/.config/tmux/tmux.conf`, `~/.config/zellij/config.kdl`, `~/.config/kitty/kitty.conf`, `~/.config/herdr/config.toml`, and the key bindings in the files of WezTerm, Alacritty, Ghostty and iTerm2 that the look import reads too) are read when the dialog opens, in the background, and only read: no program is run. The dialog has a part for each terminal found, `Keys found in your tmux configuration`, with a row for each key that has a command of Cursio's (their key, then Cursio's command and the key it would be) and, apart and quiet, `No counterpart in Cursio` with the reason for each key that has none (a copy mode, a key table, a key that types text, a modifier that Cursio lacks such as `super` or `hyper`). A key is never mapped to a guess: where the other terminal's word does not say which command it is, the key is listed with that said. The button `Add these keys` is the only thing that writes: it adds each key to its command's row in `[keys]` (the list that is written has the keys the command has already), and for a key after a prefix (tmux's `C-a c` is `prefix c`) it also sets `keymap_prefix` when there is none, which the dialog says before the button is pressed. A command whose keys you set in `[keys]` already keeps them and its row says so, and a key that another command has is not given again (the row says which). The config is written whole or not at all through a link as well, and the file as it was is kept beside it the first time. Settings, Keyboard shows the keys at once. `cursio import --keys` prints the same plan as text, `--json` as data (`--from NAME` for one terminal, `--file PATH` with it to read a file from another place) and never writes.

**Let my agent finish this** (the same dialog): the keys that have no counterpart are not guessed by Cursio, but your own agent may know what you meant. The button opens a small choice of the agents that are installed and can be started with a first message (the one you used last first; Grok and dsh take none and are not offered); nothing starts until one is chosen, and the text that it will be given is shown under the choice. The agent starts in a new Terminal pane at the right of the one you are in, in the folder of Cursio's config, as if you had opened it yourself (it is not a helper, and a helper's power rules do not apply). The text holds the keys found, each as a ready line with the command it is for, the keys that have no counterpart and why, where Cursio's config is, and what is asked of the agent: read the config first and keep every line, write only lines of the `[keys]` table (and `keymap_prefix` where a key needs it), show you the whole file before it saves, wait for your answer, and say afterwards which keys it left out and why. A file of more than a hundred keys is cut, and the text says that the rest are in the files. Cursio writes nothing in this step: when the config changes it reads it again within a second and says in one line what it found (`Read 12 keys from your config, 3 left out`), or what is wrong with the file, with its line and column, and the settings in use stay as they were. With no agent installed the button says `No agent is installed` and `Set up agents` opens the card that shows how to install one. You are never asked to name a file.

## Working on the code

Cursio is one crate, `cursio`, that is also its own command line (`fn main` is in `src/main.rs`; it needs Rust 1.95 or newer). The window is drawn with GPUI, through the `gpui-kit` crate, and the terminal inside it is `alacritty_terminal`. It builds three ways, and each caches on its own, so give each its own `--target-dir` when you alternate:

| Build | What it is | Command |
| --- | --- | --- |
| the app | the window, for macOS | `cargo build --locked --release` |
| headless | no window: only the session server that a window on another computer talks to, which runs on remote Linux machines | `cargo build --locked --release --no-default-features` |
| offscreen | the app, and it can draw a frame straight to a PNG; scripts run on this one ([scripts.md](scripts.md)); not for release builds | `cargo build --locked --release --features offscreen` |

Always `--locked --release`: the release profile builds incrementally and keeps the dependencies fully optimised. `./sign-dev.sh` makes the certificate that signs the builds you run while you work on Cursio, so that macOS keeps what you allowed it (the screen, the microphone, speech) from one build to the next.

The loop, tight to wide (`import` stands for the name of what you touched):

```sh
cargo check --locked --release --features offscreen
cargo test --locked --release --features offscreen import
cargo check --locked --release --no-default-features
cargo clippy --locked --release --all-targets --features offscreen -- -D warnings
```

A change that crosses a `cfg(feature = "gui")` boundary is checked in the headless shape too. Never run `cargo fmt`: the code is not rustfmt-formatted (lines run to about 120). Doc comments are plain English and say why; no emoji, no commented-out code. Tests sit beside the code. Logic gets a unit test; interface behaviour gets a script ([scripts.md](scripts.md)).

Where things are:

- `src/workspace.rs` and `src/workspace/`: the window's model and its main parts: the rail, bars, panes, palette, the two panels beside the panes (`card`), tabs, settings, the sidebar, the overview (the Board), the looks.
- `src/shell.rs`: the window's root: it holds what each computer Cursio shows has, and puts the one in front into the window.
- `src/chat_ui.rs`, `src/chat_ui/`, `src/chat_states.rs`: the Thread view; `src/acp.rs` and `src/acp/`: the Agent Client Protocol client.
- `src/vendors/`: one table of facts for every coding agent Cursio knows, a file for each; a new fact about one agent goes into its file.
- `src/settings_ui.rs`, `src/welcome_ui.rs`, `src/import_ui.rs`, `src/controls.rs`: the settings window, the welcome, the import dialog and the controls they share.
- `src/server.rs`, `src/session.rs`, `src/remote.rs`, `src/stdio.rs`: the session server that keeps the programs, the client of it, and the way to other computers.
- `src/hooks.rs`, `src/tsp.rs`, `src/mcp.rs`: how agents say how they are, and the tools they are given.
- `src/notify.rs`, `src/notify_verb.rs`: the banners of the system, and the words and the count of five a minute of the ones that `cursio notify` asks for (the session server decides both, the window only shows what it let through).
- `src/update_check.rs`: the daily look for newer versions.
- `src/config.rs`, `src/config_edit.rs`, `src/import.rs`, `src/theme.rs`, `src/theme/`: the config and its writer, the import of other terminals' settings, the looks.
- `src/gitops.rs`, `src/worktree.rs`, `src/checkpoint.rs`, `src/scheduler.rs`: backends with a command line of their own.
- `src/session_notes.rs`: the short notes a person writes on a session of the Sessions panel (the row's menu, or Session note in the palette), kept in `session-notes.json` in Cursio's data folder; no agent, hook or tool is ever told one.
- `src/harness.rs`: the scripts that drive the offscreen app ([scripts.md](scripts.md)).
- `bundle.sh` makes `Cursio.app`; [RELEASE.md](RELEASE.md) says how a release is made.
