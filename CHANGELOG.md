# Changelog

Cursio is in alpha, so a version can change how something works. These notes list what a person gets in each version, in the words of the window; what only the code can see is left out.

## 0.1.0-alpha.2 - TBD

### Thread

- A new tab, the plus button, ⌘T and the empty window now open a Thread with the agent you used last in the project instead of a shell; New Terminal is ⌥⌘T, New Thread is ⌥⌘N, and `new_tab = "terminal"` in the config file gives ⌘T back to the Terminal.
- The agent is chosen inside the Thread (the `Agent` row of the model menu, the agent's name in the pane's head, or the line over the field of an empty Thread), and a Thread that has already begun goes on in the same pane with the new agent: the old messages stay above a `Continued with Codex` divider with a folded card of what was carried over, and ⌥ while choosing opens a new tab as before.
- In the model list of an agent that offers models of many companies (omp, OpenCode, Pi, Cursor Agent or a router), each model wears the mark of its company, and Claude Code, Codex and Gemini CLI, whose models are all of one company, show none.
- A Thread opened on an earlier session of Claude Code, Codex, omp or pi shows the last eight exchanges of the conversation at once, read from the agent's own file, and the agent's replay takes their place when it arrives.
- A turn that fails before the agent has said anything is sent again by itself, after 8, 16 and 32 seconds at most (the working line says `Retrying in 8s` and `Retry 1 of 3`, with a Stop); `Retry when the server fails` in Settings, Agents, More (`retry_failed_turns`, on by default) turns it off.
- A Thread that has been quiet for 30 minutes lets its agent's program go to save memory and shows an `Asleep` chip; your next message, or a press on the chip, brings it back in the same session, and `Let idle Threads sleep` in Settings, Agents, More (`thread_sleep`: `off`, `10m` or `30m`, the default) sets the time.
- `Ask on the side` (⌘;, the palette and the pane's menu) opens a card over a Thread where you ask a question in a read-only fork of its session, so that the question and its answer are not added to the Thread; it is there for every agent but pi and Grok.
- Typing `@` in a Thread's field also offers the project's earlier Threads (`@thread:` lists only them); the one you pick becomes a `Thread: NAME` chip and the agent gets a bounded excerpt of it, and an agent that is given Cursio's tools can read the last rows of an earlier Thread with `thread_read`.
- A Thread that did not open gets a `Continue from a summary` button (and a palette command) that starts a new session of the same agent in the same pane with a summary in the field, not sent; `Switch account` on a limit's line now does the same on the other account, where it used to repeat the failed turn.
- The card of an agent's question has an Attach button and takes a pasted picture or dropped files, at most 5 files of 10 MB for the answer, and the agent is told their paths once; a paged set of questions takes files for each question.
- When an agent is at work and has said nothing for a minute, the line under the Thread now says so (`no word from Claude Code for 1m 5s`), so a turn that has gone quiet no longer looks the same as one that is busy.
- A Thread that cannot load its session says why in plain words for each agent, and a session that omp does not have is told as that and no longer opens as an empty Thread that looks like the old one.

### Terminal

- Settings, Terminal, Cursor sets the cursor's Shape (`cursor_shape`: auto, block, rounded, bar or underline), Blink (`cursor_blink`, off by default) and Fade (`cursor_fade`, on), and the importers bring the cursor from Ghostty, Alacritty, iTerm2, Terminal and WezTerm.
- Settings, Terminal, Scrolling has `Scroll speed` (`scroll_speed`, a quarter to five times), `Smooth scrolling` (`smooth_scroll`, off by default: a trackpad moves a pane by the pixel and the notches of a wheel glide) and `Overscroll` (`overscroll`, off, only with smooth scrolling), and Option on the wheel scrolls five times as far.
- Secure Keyboard Entry (the Cursio menu, the palette and Settings, Terminal; `secure_keyboard_entry`, off by default) keeps other programs from reading what you type, and `Protect password prompts` (`auto_secure_input`, on by default) turns it on by itself while a pane waits for a password, though not inside tmux.
- A program that reports its progress with the standard escape code (`OSC 9;4`) now shows it as a bar on its pane's head and as a percent in the rail.
- `Fold or unfold long output` in the palette folds a finished block of output that is longer than two screens to its first and last eight rows with one row that says how many are left out, and copy, find and the selection still see every row.
- `Restart shell` (the pane's menu, the palette and `cursio restart`) ends a Terminal pane's shell and starts a fresh one in the same folder, place and name, with the old screen kept above a dim `Shell restarted` line; a pane that runs an agent or a command, and a Thread, are refused in words.
- `Open scrollback in editor` (the palette and the pane's menu) writes what a Terminal pane shows, with what has scrolled off, to a file and opens it in your editor, and a pane that looks into its history has a round button at its lower right that brings the live screen back.
- A program that was killed in the middle of the kitty keyboard protocol no longer leaves the next shell typing `9;5u` for Control-C: the end of each command lets go of the keyboard flags it left on.

### Sessions and the one search

- The one search also finds a message by the words that were said in a Thread (the prefix `"`, under `In Threads`) and opens that Thread at the message, lit for 2.5 seconds; `Search the words of Threads` in Settings, Agents, More (`search_threads_mb`, 0 is off) bounds the index.
- A session can carry a note of your own (`Session note` in the palette), shown on its row in Sessions and found by the one search; it is kept in a file of Cursio's own and no agent is ever told it.
- A Thread opened from the one search puts the message that was found a third of the way down the pane, and the foot of the search drops its key hints in order of worth when the card is narrow.

### Files and Changes

- A CSV or TSV file opens in the viewer as a table and a PDF as its pages, and the Files tree has an icon for each; a long name in the Files panel is cut in the middle and keeps its extension.
- In the diff of a change, `z` opens twenty more lines on each side of the piece you are reading and ⇧`z` opens every stretch whole, as far as there is room (`Show more lines` in the palette does the first), at most 600 lines open, and `cursio git diff --context N` does the same on the command line.
- The Changes panel has a picker of the Thread's turns (`Turn 3 of 7`, with arrows and a menu): an older turn shows what that turn changed, read only, and the newest shows what is changed now.
- A file in Changes can be ticked as viewed: its row goes quiet, the head says `n of m viewed`, a file that changed since it was viewed counts as not viewed again, and ⌥⌘V goes to the next file that is not viewed.
- The viewer's Open button no longer runs a `.command`, `.app`, `.pkg` or other program file when it is pressed: such a file is opened as text or shown in Finder.

### Branch and pull requests

- A pull request can look after itself with two switches of its own, both off until you turn them on: `Fix failing checks and comments` asks the Thread of the branch to mend what is red or what reviewers wrote, and `Merge when green` squash-merges it when every check has passed and nothing is open.
- The sheet that commits or opens a pull request has `Write it for me`, which asks an agent for the message, or the title and description, from what the branch adds, in a hidden session that is thrown away and left out of the agent's own list.
- `Clean up branches` (the palette and a button in the Branch view) lists the local branches that are merged or whose upstream is gone and takes the ticked ones away after a second question; one call brings them back, and `cursio git branches --gone --merged` only shows them until `--yes`.
- The dot of a pull request now follows one rule in the chip over the field, the Branch view and the Changes panel, set by the loudest thing that holds it back: a failed check is red; running checks, a conflict, a review waited for or changes asked for are waiting; a merged one is done; and a draft, a closed one, one with no checks and one whose checks are not known are a quiet grey.
- A diff is read right whatever `diff.noprefix` or `diff.mnemonicPrefix` says, Unstage all no longer ends a merge that waits for its message, and a file whose name begins with a dash can be discarded or staged.
- Switching, making a branch and pulling say that git is busy before they move anything when a lock stands, and a push that a hook or the remote declined says what it said.

### Tasks and Worktrees

- A helper that may write, started by a Manager in a folder that is a git repository, now works in a Worktree of its own (a Task on the Board with its own diff) so that two agents no longer overwrite each other; a helper that only reads shares the folder, and where no Worktree can be made it shares it too and says why in one line.
- A helper never starts with more power than its Manager has now: the limit follows the current mode of the Manager's Thread where the agent's card knows it, and a refusal names the mode.
- The cap on helpers counts only the ones at work (starting, working or waiting) and a second ceiling of four times the cap, never over 64, bounds the ones kept open; an agent that ended before it ever spoke takes no place, and both refusals say so in words.
- Under a Manager's card the Board lists its helpers that are over, the newest six, each with its agent, how it ended and how long ago and a `Bring back` button that starts it again in the session it was in; a small file remembers who started whom, so a restart does not forget the family.

### Settings

- Settings has a Keyboard page: every command is a row whose keys you record by pressing them, and add, take away or put back (a key that another command has says which and offers to take it), presets bring the keys of Ghostty, kitty or tmux after showing what would change, and `keymap_prefix` makes a prefix key and the key after it a command, as in tmux.
- A command's key can also be a modifier tapped twice (`double-cmd`, `double-alt`, `double-ctrl` or `double-shift` in `[keys]`, which the Keyboard page records when you tap it twice): the two taps are 300 ms apart at most, no command has one until you give it, and it works in Cursio's own windows only.
- Some settings can differ for one Project: the Notifications, Agents and Tools pages offer `All projects | This project: NAME` for eight of them (the default agent of a new Thread, Cursio's tools for Threads, checkpoints and five notification settings), kept under `[projects."/folder"]` in the config file, and a Project can lower Cursio's tools but not raise them.
- Cursio follows the system's Reduce transparency (it turns the window's glass off) and Increase contrast (firmer edges and dividers), and `reduce_motion = "auto"`, `"on"` or `"off"` in the config file says what to do about motion over what the system asks.
- `Keep the Mac awake` in Settings, Appearance (`keep_awake`, off by default) stops the Mac's idle sleep while any agent is working; closing the lid still sleeps it.
- The effort slider takes up to eight levels instead of six, so it now also appears for an agent whose top level stands above `max` (Codex's `ultra`), and Claude's handle is a small pixel creature with its own show at the top stop.
- A banner for an agent that waits has buttons: Open, and Allow and Deny where the ask is a short permission; `Buttons on banners` in Settings, Notifications (`notifications.banner_buttons`, on by default) turns them off.
- When a Thread stopped because the agent's limit was reached and the agent said when it resets, Cursio tells you once, when it has reset, with `Continue` and `Open`, and keeps the wait across a restart; `Tell me when a limit resets` in Settings, Notifications (`notifications.limit_reset`, on by default) turns it off.

### Agents

- In an omp Thread, `/resume`, `/model` and `/settings` open sheets of omp's own windows over the Thread (sessions to go back to, models with their facts, its settings), a session picked there opens in the same Thread, and 28 other commands of omp's screen that its protocol cannot run are held with a note instead of going to the model.
- In an omp Thread, `/history` (or Control-R in the field) lists every prompt typed in any of its sessions, newest first, to put one back in the field without sending it, and `/session`, `/usage`, `/jobs` and `/hotkeys` open small windows that say what the Thread knows of each.
- In an omp Thread, `/tree`, `/branch` and Escape twice on an empty field open one list of the session's turns, titled `Session tree` for the first and `Rewind` for the other two, and Return on a turn takes the Thread back to just before it and puts that turn's words in the field; a turn that cannot be gone back to says why and the list stays open.
- A Thread of dsh now gets Cursio's tools at an address, which its profile takes where it refused a program, and an agent that has no question tool of its own can ask you through Cursio's `ask_user_question`, as a card like any other question.
- When a helper is refused because of the cap on helpers or because it would start with more power than its Manager, the refusal is one plain sentence that names the limit and where to change it, and what goes to an agent never tells it to change a limit.

### Computers

- A Computer that does not answer says so in the pane's head, quietly, three seconds after a key that has no word back (`No answer for a few seconds`), and its chip says `No answer` with a `Retry now` button, before the 25 second cut-off.
- What you type on a Computer's pane shows at once, dim and underlined, while the link is slow, and the host's reply replaces it; `Echo at once on remote panes` in Settings, Terminal (`remote_echo`) is on by default.
- A Thread that runs on another Computer is no longer offered `Switch account` on the line of a limit, where the new account could not reach it.

### Tools, plugins and Automations

- A plugin you approved needs approving again when a program file it runs changes, not only its manifest.
- Turning a plugin on says how it builds and where it came from, and an agent in a pane can no longer build or develop a plugin that has a source.
- The first Thread in a folder whose `.mcp.json` or `.cursor/mcp.json` names tool programs shows one card before the agent starts, with `Not now` and `Allow`, because such a program runs with your rights; until you allow it the agent is not handed them.
- The address field of the browser panel searches the web for what is not an address (DuckDuckGo), a bare address of your own computer or network is opened as http and every other name as https, and the back and forward buttons of a mouse go back and forward.
- `cursio plugin new` makes a plugin that builds (Rust edition 2024, Rust 1.88 or newer), `cursio plugin list` says `build failed` for a plugin whose last build did not work and `cursio plugin doctor` names the log to read; the shell completions offer every subcommand of `cursio plugin`.

### The window

- `Park pane` (⌃⇧↓, or dropping a pane on the pile) takes a pane out of its tab and leaves its program running: it stands as a card in a pile in the corner (the six newest and a count), a click on a card, or ⌃⇧↑ to fan the pile and Up to deal one, brings it back, and the pile is kept across a restart.
- `Picture in picture` (⌃⌘P, a button in the pane's head and a line of the pane's menu; `Pop out pane` in the palette) lets a pane stand over the others in a corner of its tab, in its own frame, still running and taking keys, and the same key, `Return to split`, puts it back.
- A pane can be resized with ⌃⌘ and an arrow and moved with ⌥⇧⌘ and an arrow, and a pane carried by its head shows the half it would take, swaps places when dropped on the middle of another, and merges a tab's only pane into the tab it is dropped on.
- A right click on a pane's screen or on its head opens one menu with a small picture on each line and its key where it has one (for a Terminal pane: Copy and Ask agent when text is selected, Paste, Select all, Split right, Split down, Picture in picture, Zoom pane, `Move to…`, Find, Open scrollback in editor, Clear screen, Restart shell and Close pane), and the head's menu has all of them plus the lines that only the head has.
- Closing the last tab no longer quits Cursio: the window stays open and says `No tabs open`, with New Thread (⌘T) and New Terminal (⌥⌘T) beside it, and Quit still ends the app.
- The menu of a tab has a Color row of eight colours, Rename Tab has a key (⇧⌘R), and a tab moves along the strip with ⌃⇧, to the left and ⌃⇧. to the right.
- `Lock tabs` in the menu of a Project's name (a right click on its chip in the bar or its group in the sidebar), and `Lock project tabs` in the palette, make its tabs close like a pinned tab does, after one ask; a small padlock shows it and the lock is kept for the folder.
- A split grows the new pane out of the old one and a closed pane melts into its neighbour in about 0.2 seconds, and a pane whose agent finished out of sight wears a ring in its dot's colour until you come to it (neither moves with reduced motion).
- ⌘1 to ⌘9 select a tab on a French AZERTY keyboard without Shift.
- The pulse, the turning ring and the grid of dots that show an agent at work are drawn 24, 24 and 12 times a second on a timer instead of at every refresh of the display (a test window measured 60 or 120 frames a second before and 23.5 and 11.5 after).
- A window with many tabs no longer lets its tab strip flicker between showing and hiding the list of all tabs when the width is a few points short for both; the strip decides once, from the room without the list, and a window that is at rest asks for no more frames.

### The first run and the update

- The first start after an update to a newer version shows one card that says `Cursio updated to` and the version, with `What's new`, which opens that version's page in the browser, and `Close`; `Release Notes` in the Help menu and the palette opens the same page at any time.
- `Continue` on the first screen puts the adapters of Claude Code, Codex and pi on your Mac in the background, and a Thread started before that says `Getting Claude Code ready (first time only)` with the seconds that have gone by, instead of looking stuck.

### The command line

- `cursio .`, `cursio PATH`, `cursio open` and a `cursio` typed alone in a terminal open a folder as a new tab with a Terminal in it, or show a file in the viewer, in the window of this Mac and start Cursio when it is not running, and `cursio -e COMMAND` runs the command in a new tab in the folder you are in, named by the command, with `--wait` to end with its exit code.
- A `Command line` row in Settings and a palette command put the `cursio` command on your PATH, and `Open in Cursio` appears in the Services menu of Finder for a folder.
- `cursio git` can wait for the checks of a pull request (`checks --wait`, with `--timeout SECONDS`, ending at once when a check fails), show more lines around a change (`diff --context N`) and clean up branches (`branches --gone --merged`, a dry run until `--yes`, and `restore`).
- Every `cursio` command answers `--help`, says in words when no server answers, ends quietly on a closed pipe, refuses an option it does not have, and prints `--json` with one set of keys.
- `cursio restart PANE` restarts a pane's shell, and `cursio adapters` lists and puts on this Mac the adapters of Claude Code, Codex and pi.
- `cursio agent list` asks every agent at the same time, so nine agents that each take 0.3 s answer in about 0.4 s, and in 0.04 s when it was asked a moment before.
- A file, a folder or a program that cannot be opened is told in words (`no such file`, `permission denied`) and never as `(os error 2)`; the same words stand in the plugin, hook, worktree and Computer commands.
- When the network is down the commands that talk to GitHub say that GitHub could not be reached, and the loop that watches a pull request waits for the connection to come back instead of giving up; `cursio checkpoint` says what it did in plain words for each of its verbs, with the same exit codes.

## 0.1.0-alpha.1 - 2026-10-26

- Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp and other agents run side by side in one window, each in a pane of its own, and a tab says whether its agent is working, needs you, failed or is done.
- Show All Tabs (⇧⌘\) puts every tab on one screen as a live miniature, in four views: Board, List, Grid and Timeline; ⌘J goes to the next pane that needs you, and Cursio speaks up through the system when the window is behind another app.
- A pane is a Terminal or a Thread: the same agent drawn as messages and rows of what it read, edited and ran, with its questions as cards and, at the end of a turn, the files it changed with Review, Undo all and Keep all.
- A Task is a git Worktree with an agent started in it, a Manager can start helpers, and the Board lays the tabs out in the columns Needs you, Running, Review and Done.
- Sessions, at the left (⇧⌘S), lists the sessions that agents had in the project; Files and Changes, at the right (⌘B), show the project's files and what has changed in them, including a Branch view with its pull request, checks and one button.
- Programs keep running when the window is closed, because a session server holds them, and a Computer reached over plain `ssh` can be in the same window and comes back by itself when the connection drops.
- An Automation starts an agent or a command on a time or an event, such as `every 30m`, `daily 09:00` or `on agent_done`.
- A command line drives it all: `cursio ps`, `send`, `read`, `wait` and `answer` for panes and agents, `cursio git`, `cursio worktree` and `cursio checkpoint`, and `cursio mcp` gives agents Cursio's panes and browser as tools.
- The first screen sets up each agent (a dot says whether it is ready, has to sign in or is not installed), Settings holds the rest, and `cursio import` brings a look from Ghostty, WezTerm, iTerm2, Alacritty or Terminal.
- Keys that work from anywhere: ⌃⌥C shows or hides Cursio, ⌃⌥V is dictation, ⌃⌥P points at the screen, ⌃⌥Q is a quick-entry bar and ⌃⌥I opens the card of the agent that wants you most.
- Once a day Cursio asks which versions of itself and of the agents are the newest and shows a mark when one is out; it installs nothing by itself, and `cursio doctor` and `cursio report` say what is set up and write a file you can send with a bug report.
