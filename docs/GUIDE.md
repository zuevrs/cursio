# A guide to Cursio

This guide goes through what Cursio does, in the order you meet it. The [README](../README.md) is the short version, [REFERENCE.md](REFERENCE.md) has the shortcuts, the settings and every command of the command line, and [INSTALL.md](INSTALL.md) is for the app you download.

The words are the app's own. A **Thread** is a conversation with an agent that Cursio draws, a **Terminal** is the agent's own screen, a **Task** is a git **Worktree** with an agent in it, a **Folder** is where a project lives, a **Computer** is another machine, a **Manager** is an agent that leads others, and an **Automation** is a run that starts by itself. The pictures are drawn by the scripted app ([scripts.md](scripts.md)), which never starts a real agent.

## The first time

Cursio opens a setup screen: a mark for each agent it knows, with a dot that says whether it is ready, has to sign in or is not installed; one sentence; one switch, *Let Cursio watch and teach my agents*, which is on; a dim line that says Cursio asks once a day which versions are newest and that Settings, About turns that off; and *Continue*. Continue gives each agent that is ready hooks, which tell Cursio when the agent works, waits or asks you, and a short skill that tells the agent how to use Cursio. It changes only the agents' own settings folders, *What exactly?* lists each file, and Settings, Agents undoes it. When your agents have worked in folders before, a second page, *Pick a folder to start in*, offers up to six of them for the first tab. The first tab is an empty Thread with the agent that is ready, in which no word is sent until you write, or a plain shell where `new_tab` says `terminal`. Cursio never installs an agent: with none found, *Show how to install* types the install line into a new tab and leaves the Return to you. The palette's *Set up agents* shows the screen again, and [INSTALL.md](INSTALL.md#4-the-first-screen) goes through it step by step.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/settings-agents-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/settings-agents-light.png">
  <img alt="Settings, Agents: a row for each agent. Claude Code, Codex, Gemini CLI, OpenCode, Droid, Aider and Amp say Ready; Cursor Agent and omp say Needs one step and have a Set up button." src="img/settings-agents-light.png">
</picture>

## The window

A **Tab** holds one or more **Panes**. ⌘T opens a tab, and a new tab is a page of tiles, one for each agent that is here and a last one for the Terminal, with the agent that was used last in the project lit (else the one `default_chat_agent` names, else the first that is ready): the arrows move the ring, Return or a click starts the tile that has it, a digit starts that tile, and typing starts a Thread with what you type in its field. The tab becomes that agent's Thread (or a Terminal) in the same pane, and holding ⌥ while you choose opens it in a new tab and leaves the page. ⌥⌘T opens a Terminal, a plain shell, and the `new_tab` key of the config swaps the two (`terminal` makes ⌘T, and the first tab of a window with nothing saved, the shell, with no page). ⌘D splits the pane to the right, ⇧⌘D splits it down and ⌘W closes it: beside a Thread the new pane is the same page, with that Thread's agent ringed, so Return is a second Thread of it in the same folder and the Terminal is one tile away, and beside a Terminal the new pane is a Terminal. A pane is a Terminal or a Thread, and ⌃⌘T goes from one to the other (so does a line of the palette and of the pane's `...` menu, and the icon of the pane's head, *Show Thread* or *Show Terminal*, which the calm head leaves out until Customize view turns it on). Tabs run along the top, or down the left as a sidebar: the `tabs` key of the config says `horizontal` or `vertical`.

Two panels sit beside the panes. Sessions, at the left (⇧⌘S), lists the sessions that agents had in the project of the pane in front, and a row goes back to one. Files and Changes, at the right, are one panel with a switch between the two, and ⌘B opens it: the project's files as git would list them, and what has changed in it since the last commit. ⌘P (or ⇧⌘P) opens the palette, which is the one search: for tabs, projects, sessions, files, agents, Computers and commands.

## Starting an agent

The palette lists the coding agents that are installed and starts one in a new tab, or beside the current pane with ⌘Return; *New Thread* (⌥⌘N) starts a Thread. Cursio knows by name Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok, dsh, Aider, Amp, Droid and many more, and a program of yours is an agent too: `[[agents]]` in the config names it (see [REFERENCE.md](REFERENCE.md#settings)).

An agent starts as a Thread when Settings, Agents says so (`acp_agents`), and omp and dsh do unless `own_screen_agents` names them; Alt-Enter in the palette starts the other form. Any agent that speaks the Agent Client Protocol can be talked to in a pane with `cursio acp -- AGENT...`, and it is on the rail like the others. Claude Code, Codex and pi are Threads through the adapters that the ACP registry names: they need Node.js (Cursio puts each adapter on your Mac once, with `npm`, and starts it with `node`; [INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says what that asks of the network) and use the sign-in the agent already has.

## Knowing who needs you

For Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, pi and OpenCode, `cursio hooks install` puts a few lines in the agent's own settings, keeping what was there; the setup screen does it for you. An agent that is a Thread says exactly how it stands, omp says it by itself (and with `tsp_agents`, which is off, it can describe its screen in the Tern Surface Protocol), and for any other program Cursio goes by its screen falling quiet. [agents.md](agents.md) has each agent: what is changed, what is read, and how to take it back.

Show the Board (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands. ⌘J goes to the next pane that needs you. While you are somewhere else, Cursio speaks up through the system when something happens: the window is behind another app, or hidden, and a dot on the tab of a pane that wants a look says it in the window. While the window is not in front, the number on the Dock icon is how many agents ask for you.

The rail is a slim pill of glass at the edge of the screen with a circle for every coding agent that runs in Cursio. It is there while agents run and Cursio's window is not in front. A ring says how an agent is: turning is working, breathing is that it needs you, still is done or failed. A click opens a card with what the agent was asked, what it said, its screen, the choices it offers and a field to answer it without going to the window.

## A Thread

A Thread draws the conversation: your messages, what the agent says, and what it does as rows: what it read, what it searched, what it edited with its lines added and taken out, which command it ran. While it works, one dim line under the last row says what it does now.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/thread-at-work-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/thread-at-work-light.png">
  <img alt="A Thread with Claude Code at work: rows for what it read, searched and edited (src/acp/wire.rs, 12 added and 1 taken out), a command running, and a dim line under the last row that says what it does now." src="img/thread-at-work-light.png">
</picture>

When the agent asks, the question is a card over the field: Allow, Reject or Always allow, with an edit shown as a diff.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/thread-asks-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/thread-asks-light.png">
  <img alt="A Thread that asks before it edits: a card says Edit src/lib.rs? and shows the change as a diff, with Always allow, Reject and Allow." src="img/thread-asks-light.png">
</picture>

At the end of a turn the Thread lists the files the turn changed, with Review, Undo all and Keep all. Undo all takes the turn back from a checkpoint: the files of the project kept at the start and the end of each turn as a git commit that no branch has, under `refs/cursio/checkpoints`. Taking a checkpoint touches none of your files, your index or your branches. A Thread keeps checkpoints unless `checkpoints` is false, within 50,000 files and 2,048 MiB. In the field, `@` names a file, or one of the project's earlier Threads (a chip `Thread: NAME` goes in the field, and under your words the agent is given that Thread's first message, its last answer and the files it changed, and no more); ⌘F finds in the Thread; ⌘L quotes a selection. A Thread can be given Cursio's own tools, the panes and the browser, with `chat_tools`.

*Ask on the side* opens a card over a Thread where you ask the agent a question in a read-only fork of the Thread's session, started in the Thread's own folder, so that neither the question nor the answer is added to the Thread.

A Thread can go on with another agent from the list of agents, in the same pane: the old messages stay above a quiet divider that says `Continued with Codex`, and a card says what was carried.

## Tasks and Worktrees

A Task is a git Worktree with an agent working in it. New Task (the palette, and the button of that name in the bar when the bar shows it) opens a new Thread in the folder in front with the chip over its field on *New worktree*; in a git folder every new Thread has that chip before its first message, on *This folder* until you choose the other. The first message makes the Worktree on a branch called `cursio/NAME` (NAME is made from the words, and *from* names the branch to start from) next to the project (`~/Projects/app-worktrees/NAME` for a project called app, unless `worktree_dir` says another place), copies the files a project keeps out of git (`.env` and the like), runs the project's setup, and the Thread goes on in the Worktree, in the same tab, with that message. A Worktree that cannot be made says why in the Thread and leaves your words in the field; Cancel (or Escape) stops the making and keeps what git had made. A project can say more in `.cursio/worktree.toml`: `copy`, files to copy as `.env` is, and `setup`, what to run in the new folder once before the agent starts. Archive Task takes a Task away when nothing would be lost, and its branch with it when it is merged. The Board's blue button says New Thread and does what the New Tab key does. `cursio worktree` does the same from the command line.

## Changes, the Branch view and pull requests

Changes shows what has changed in three ways: Uncommitted, Branch and Staged. The Branch view says where the branch the agent works on stands against its base: its pull request, whether it is ready to merge, the commits of its graph (six at most), what the checks say when something is not green, and one button. The button is Create pull request, Resolve conflicts (which only puts the ask on the agent's line, for you to read and send) or Merge, which is the squash of the pull request and never forced. The pull request and its checks come from `gh`, the GitHub command line program, signed in as you ([INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says when it is asked).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/branch-ready-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/branch-ready-light.png">
  <img alt="A Thread at the end of a turn, with the three changed files and Review, Undo all and Keep all, and at the right the Changes panel on its Branch view: pull request 12, ready to merge, with a Merge button." src="img/branch-ready-light.png">
</picture>

## A Manager and the Board

An agent becomes a Manager when you choose *Make this agent a Manager* in the menu of its pane: it is the lead of the panes it started, and the Board has a card that counts them. *Brief this Manager* puts the words that say where to read how (`cursio --skill`) on its line and never presses Return. A Manager starts helpers with `cursio agent start`, `cursio tab new` or `cursio spawn`, and `[orchestration]` limits how far it may go (`max_depth` 1 and `max_children` 6 unless you say more; `max_children` counts the helpers that are at work, and the ones that have finished are not counted, though a Manager may keep only four times that many open, and never more than 64). These limits are yours: an agent that is refused waits, closes a helper, does the work itself or tells you, and it is told that Cursio's own settings and `config.toml` are not its to change.

The Board has a card for each tab that has an agent in it. A tab lies in the column Needs you (an agent asks or has failed, or the checks of its pull request fail or a review of it asks for changes), Working, Review (an agent finished and its folder has changes, or its pull request is open and waits to be looked at) or Done (also a pull request that was merged or closed), and a Manager's card has its helpers under it. [REFERENCE.md](REFERENCE.md) has the order.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/board-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/board-light.png">
  <img alt="The Board with the columns Needs you, Running and Done. In Needs you, which says 2 of 3, is a card for the Manager claude, which says 1 needs you, 1 failed, and under it the cards of its helpers: reviewer (Needs you) and fixer (Failed). Running has gemini, at work on Refactoring src/main.rs, and Done has opencode, Settings page written." src="img/board-light.png">
</picture>

A helper never starts with more power than its Manager: such a start is refused whole, with exit 5. An agent may answer a helper's question or refuse its ask, but allowing what a helper asks is yours.

## Other Computers and Automations

A Computer that is not this one can be in the same window: its shells and agents run there, in its own session server, and keep running when the window closes or the network drops. Cursio reaches it by running `cursio --stdio` over `ssh`, and a Computer that drops comes back by itself. [remote.md](remote.md) has how to add one, "Install there", forwarded ports, and what `--machine NAME` does to the commands of the command line.

An Automation is an agent or a command that starts by itself, on a time or on an event: `every 30m`, `daily 09:00`, `weekdays 18:30`, a cron line, `on file_changed` or `on agent_done`. The session server keeps them, so they go on when the window is shut. They are under Settings, Automations or `[[schedule]]` in the config, and `cursio schedule list` says when each is next.

## Tools for agents

`cursio mcp` is a Model Context Protocol server: Cursio's panes and its browser, and with your leave the screen, as tools for any agent that speaks MCP. `cursio mcp install` gives it to an agent, `cursio mcp tools` lists the tools, and `--read-only` leaves only the tools that look and do not touch. The browser is one of Cursio's own, with nothing of yours in it. The tools that would type into, answer or end the agent's own pane are refused. `thread_read` gives the last rows of an earlier Thread of the project of the pane that runs it, by the session id that the block of an `@` Thread names; never that pane's own Thread, and never another project's. `cursio screen` looks at windows and uses the mouse and keyboard where macOS has been told to allow it.

## Look and feel

Change Theme in the palette lists the looks, `theme` in the config follows the system with `"auto"`, and ⇧⌘L switches between light and dark. The window has two styles: Classic, solid as it always was, and Glass, which lets the desktop show faintly through the window. Settings, Appearance shows each as a small picture, Change interface style in the palette picks one, and `interface_style` in the config says which (the older key `glass` still works). `ui_scale` sets how big the interface is (85 to 140 per cent) and `density` how tall the rows of the lists are.

Settings, Terminal, *Import from another terminal* (or `cursio import`) brings along, from Ghostty, WezTerm, iTerm2, Alacritty or Terminal.app, the font and its size, the colours, how much is kept above the screen, the Option key and copy on select. The colours become a look of Cursio's own, called "Imported: ...", chosen at once and kept as a file in `schemes/` beside the config. What does not come, such as key bindings, is listed with the reason. Before anything is written the config is copied to `config.toml.cursio-backup-TIME`, and *Undo import* (or `cursio import --undo`) puts it back.

```sh
cursio import
cursio import --from ghostty --dry-run
cursio import --from ghostty
cursio import --undo
```

Nothing is read until you name the terminal. A WezTerm file is read as text and never run, and the files of another terminal are only read, never changed.

## From anywhere

These keys work whatever you are doing, and each is a setting that you can change or turn off:

| What | Key | Setting |
| --- | --- | --- |
| Show Cursio, and hide it again | ⌃⌥C | `[hotkey]` |
| Dictation: hold the key, say what you want, let go | ⌃⌥V | `[voice]` |
| Point at the screen: drag a frame, and its picture goes into the pane you are in | ⌃⌥P | `[region]` |
| The quick-entry bar: a line to type a prompt for an agent | ⌃⌥Q | `[quick_entry]` |
| The card of the agent that wants you most | ⌃⌥I | `[rail]` |

## Updates

Once a day, when Cursio starts, it asks which version of Cursio is the newest and which version of each installed agent is. *Check for Updates* (in the Cursio menu and the palette, and *Check now* in Settings, About) asks at once, at most once a minute and not while an agent is at work, and says what it found in one line: `Cursio is up to date`, `0.1.0-alpha.4 is out`, `Could not reach GitHub` or `Updates are off`. When a newer one is out it shows a card once and then a mark in the top bar (a window whose tab list is put away has no top bar and so no mark: Settings, About and Settings, Agents list the newer versions, and *Show the tab list* in the palette brings the bar back); that look installs nothing. Cursio then downloads the new dmg from GitHub in the background (never while an agent is at work), checks it against the release's checksum and keeps it in its own folder; Settings, About says `Downloading`, `Downloaded and checked` or why it failed, the list of updates says it in one word, and *Show in Finder* shows the file. Cursio never opens, installs or replaces itself: you quit it, open the dmg and drag Cursio onto Applications. *Update* on Cursio opens the download page (on Windows it downloads the zip, opens it beside the version that runs and checks it, and then the card has *Restart to update*, which opens the new version and closes the window; the programs in your panes keep running, and nothing restarts by itself: [INSTALL.md](INSTALL.md#7-update), section 7). *Update* on an agent types the agent's own update line into a new Terminal tab and waits there for you to press Return (the switch *Press Return for me when I update an agent* in Settings, About, presses it for you, in that tab only). The row then follows the tab: it says `Updating…` while the line runs and, when the line has ended, asks the agent for its version once more and says `Now on 2.1.9`, `Still on 2.1.3: it did not take` or `The version could not be read`; `The tab was closed` if you closed the tab first. Settings, About has the switches *Look for updates* (`check_updates = false` in the config does the same) and *Download updates* (`download_updates = false`), and the choice *Update channel* (`update_channel = "preview"` also takes a pre-release as the newest). [INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says what is asked, of whom, and what else leaves your Mac.

## When something is wrong

`cursio doctor` says what is set up for Cursio and what is not, and what to run for the rest. `cursio hooks look` says how each agent stands. `cursio report` writes a file for you to read, with the secrets taken out, and sends nothing. To show what an agent and Cursio said to each other, give Cursio the environment variable `CURSIO_ACP_LOG=/path/to/file` and start a new Thread: each line that went either way is added to that file as one JSON object, with keys, tokens and your home folder taken out, cut at 16 KiB a line and 16 MiB for the file; only you can read the file, nothing sends it, and `cursio report` neither reads nor attaches it. The README says where to report a fault.

## Where Cursio keeps things

Your settings and plugins are in `~/.config/cursio` and the settings file is `config.toml` there: what you change by hand is taken up within a second. Cursio's state and logs are in `~/Library/Application Support/Cursio`. The first time, Cursio writes `config.toml` with most keys in it, commented out at their default, and for most of them a comment that says what it does. [INSTALL.md](INSTALL.md#8-remove) says how to take Cursio off.

## More

[agents.md](agents.md) says how each agent is connected. [remote.md](remote.md) is about other computers. [scripts.md](scripts.md) drives the app from a script. [RELEASE.md](RELEASE.md) says how a release is made. [REFERENCE.md](REFERENCE.md) has the shortcuts, the settings, the commands and how the code is put together.
