# Guide

Find what you want to do and follow the steps. Each chapter says what you get, gives the steps with their keys, and ends with where to go next. For one key, one setting or one command, [REFERENCE.md](REFERENCE.md) has them all.

The words are the app's own. A **Thread** is a conversation with an agent that Cursio draws. A **Terminal** is the agent's own screen. A **Task** is a git **Worktree** with an agent in it. A **Computer** is another machine, a **Manager** is an agent that leads others, and an **Automation** is a run that starts by itself.

- [Start your first Thread](#start-your-first-thread)
- [Run several agents at once](#run-several-agents-at-once)
- [Answer from the rail](#answer-from-the-rail)
- [Switch between the agent's own screen and a Thread](#switch-between-the-agents-own-screen-and-a-thread)
- [Take a turn back](#take-a-turn-back)
- [Run a team with a Manager and the Board](#run-a-team-with-a-manager-and-the-board)
- [Give a task its own Worktree, up to the pull request](#give-a-task-its-own-worktree-up-to-the-pull-request)
- [Find anything](#find-anything)
- [Work on another computer](#work-on-another-computer)
- [Run something on a schedule](#run-something-on-a-schedule)

How it works, in short: [The window](#the-window), [A Thread](#a-thread), [From anywhere](#from-anywhere), [Updates](#updates).

## Start your first Thread

You get a conversation with a coding agent in your project's folder, drawn as messages and rows instead of a screen of text. Nothing is sent until you write.

1. Open Cursio. The first time, a setup screen shows a mark for each agent it knows, with a dot that is green where the agent is on your Mac, amber where it said it has to sign in and grey where it is not installed. Press the mark of the agent your first Thread is with. Where only one agent is ready, the screen has chosen it for you, in sight, and a second press lets it go.
2. Under the marks, a short list says what **Continue** will change for that agent, before you press it: the folders and links it makes, the files that get its lines, the note it is given at the start of a session. One switch, *Set up my agents so Cursio can tell me when one needs me*, is on; turned off, nothing is changed. Only the chosen agent is set up, and only its adapter is fetched.
3. Only that agent's own settings folders change, and Settings, Agents undoes it. Other agents are set up later, in Settings, Agents, as they always were.
4. Press **Continue**. A second page, *Pick a folder to start in*, offers up to six folders where agents have worked before, newest first; on a Mac with no history it says so and offers **Choose a folder…**, the system's dialog. Pick one and press **Start**, and a Thread with the agent you chose opens in that folder. **Skip** opens it where a new Thread opens. Esc leaves with nothing started: the first tab is then the page of tiles with the agent that is ready lit, where Return starts it and typing starts it with your words in its field.
5. The Thread is empty and its field is ready: write what you want and press Return. Cursio types nothing for you and sends nothing until you do. If the agent you chose is not installed, the screen says how to get it and Continue waits; when you come back to the window it looks again and goes on once, with the same agent and folder.
6. While the agent works, one dim line under the last row says what it does now. When it asks, the question is a card over the field: **Allow**, **Reject** or **Always allow**. For a shell command the buttons say **Run**, **Skip** and **Always run**.
7. In the field, `@` names a file or one of the project's earlier Threads, so that the agent can read it. [A Thread](#a-thread) has the rest.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/thread-at-work-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/thread-at-work-light.png">
  <img alt="A Thread with Claude Code at work. A line says it explored 2 files and made 2 searches, a second says it is editing 2 files and has run 2 commands (+13 −1) and opens into the rows, and the last row, Running cargo test, is the one in progress." src="img/thread-at-work-light.png">
</picture>

Cursio never installs an agent. The Thread of an agent that is not installed has *Show how to install*, which lists the install line of each agent, and *Install in a terminal* beside a line types it into a new Terminal tab and leaves the Return to you. The palette's *Set up agents* shows the setup screen again, and [INSTALL.md](INSTALL.md#4-the-first-screen) goes through it step by step.

**Next:** [Run several agents at once](#run-several-agents-at-once).

## Run several agents at once

You get Claude Code, Codex, Antigravity and your other agents side by side, each in its own tab or pane, and a dot that tells you which one waits for you.

1. ⌘T opens a tab. It shows a page of tiles, one for each agent that is here. Return or a click starts the tile with the ring, and a digit starts that tile.
2. ⌘D splits the pane to the right, ⇧⌘D splits it down, and ⌘W closes it. The new pane of a Thread is the same page of tiles, so Return starts a second Thread of the same agent in the same folder.
3. ⌥⌘ and an arrow moves to the pane beside it. ⌘] and ⌘[ go to the next and the previous pane.
4. To start an agent by name, press ⌘P and type it. Return starts it in a new tab, ⌘Return beside the current pane, and ⌥⌘N starts a Thread.
5. Tabs run down the left as a list, or along the top: `tabs = "horizontal"` in the config.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/side-by-side-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/side-by-side-light.png">
  <img alt="Three Threads side by side, each with its agent's name over it. Claude Code has answered and offers a fix, Codex is running the tests, and Antigravity asks to edit docs/design.md with the change shown." src="img/side-by-side-light.png">
</picture>

Cursio knows by name Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok Build, dsh, Hermes Agent, Droid, Antigravity and Devin, and others such as Aider and Amp. A program of yours is an agent too: `[[agents]]` in the config names it ([REFERENCE.md](REFERENCE.md#settings)). Gemini CLI's own README says that free individual access and Google AI Pro and Ultra moved to Antigravity CLI on 18 June 2026, while Cursio still offers Gemini CLI's Google sign-in and Google's pages do not agree, so check what your account gets.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/new-tab-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/new-tab-light.png">
  <img alt="The page of a new tab: a tile for each of thirteen agents, the Browser and the Terminal, over a list of tabs and sessions at the left. Claude Code is lit and Return starts it." src="img/new-tab-light.png">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/settings-agents-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/settings-agents-light.png">
  <img alt="Settings, Agents: a row for each agent. Claude Code, Codex, Gemini CLI, OpenCode, Droid, Aider and Amp say Ready; Cursor Agent and omp say Needs setup and have a Set up button." src="img/settings-agents-light.png">
</picture>

**Next:** [Answer from the rail](#answer-from-the-rail).

## Answer from the rail

You get to answer an agent without going to its tab, or even to the window.

1. The rail is a thin sliver against the edge of the screen. It shows while agents run and the window is not in front, with one dot on it while an agent needs you. Point at it and it opens into a plate with a mark for every coding agent that runs in Cursio. Pull the plate away from the edge, far enough that the trackpad taps, and let go: it stays out when the pointer leaves. Pull it again and it goes back. When an agent finishes or asks while the window is behind, a small plate with its tile and name comes out of the sliver for a few seconds and goes back. A click on it opens the card, and `peeks = "never"` in `[rail]` turns it off.
2. A dot at the corner of each mark says how its agent is. A turning arc is working, and the colour of the dot says that it needs you, is done or has failed.
3. Click a mark. A card opens with what the agent was asked, what it said, its screen, the choices it offers and a field to answer in.
4. ⌃⌥I opens the card of the agent that wants you most, from anywhere.
5. In the window, ⌘J goes to the next pane that needs you, and a dot on a tab says that a pane wants a look.
6. ⇧⌘\\ shows the Board, which puts every tab that has an agent on one screen, in lanes by how it stands. An agent that asks has a card with the answers it offers, and a click on one answers it.

When the window is behind another app or hidden, Cursio speaks up through the system, and the number on the Dock icon is how many agents ask for you.

A right-click on the Cursio icon in the Dock (on Windows, on its button in the taskbar) lists New Thread and New Terminal, the agents that wait for you and your recent projects. A press on an agent that waits opens its Thread. On a Mac, Spotlight finds your Threads by their name and project, and Enter opens the Thread.

For Claude Code, Codex, Gemini CLI, Cursor Agent, Grok Build, Droid, Antigravity, Devin, pi, OpenCode, dsh and Hermes Agent, `cursio hooks install` puts a few lines in the agent's own settings, keeping what was there. The setup screen does it for you. An agent that is a Thread says exactly how it stands, and omp says it by itself. For any other program Cursio goes by its screen falling quiet.

[agents.md](agents.md) has each agent: what is changed, what is read, and how to take it back.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/board-cards-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/board-cards-light.png">
  <img alt="The Board with a card for each agent that is not done. Codex asks whether to drop the legacy table and its card has three answers to click. Gemini CLI failed its tests and has Open. Claude Code is working and OpenCode is done." src="img/board-cards-light.png">
</picture>

<img alt="Two agents wait for you, and the rail at the edge of the screen opens a card for each: a click on a choice is held a moment so that it can be taken back, then sent, and the other card opens." src="img/gif/rail-reply.gif">

**Next:** [Switch between the agent's own screen and a Thread](#switch-between-the-agents-own-screen-and-a-thread).

## Switch between the agent's own screen and a Thread

You get the same agent and the same conversation in either form: its own screen with all its keys, or a Thread that draws the messages, the files it changed and the questions it asks.

1. Press ⌃⌘T in a pane. The icon in the pane's head, *Show Thread* or *Show Terminal*, a line of the palette and a line of the pane's `...` menu do the same. A calm head leaves the icon out until Customize view turns it on.
2. The agent goes back to the session it is in, so what was said is there and the agent goes on from it.
3. If the agent is at work, the first press says so. Press again to break the turn off and go on from where it is.
4. A Terminal pane runs your login shell, or the program you name in `terminal_command`. The terminal inside it is Alacritty's engine, you choose the font, its size and its ligatures, and `keymap_prefix` gives you a prefix key, as in tmux.

An agent opens as a Thread unless you chose the Terminal for it, once for each agent: Settings, Agents, the agent's page, the row `Opens as` (kept as `open_in`). The new tab's page, the palette, the list of sessions and the one search all follow that choice. A tile of the page has a small button for the other form, this once, and ⌥Return in the palette starts the other form too. Configs that name an agent in `acp_agents` or `own_screen_agents` are read where `open_in` says nothing. Any agent that speaks the Agent Client Protocol can be talked to in a pane with `cursio acp -- AGENT...`, and it is on the rail like the others.

Claude Code and Codex are Threads through adapters that the registry of the Agent Client Protocol project names. A Thread of pi runs `pi --mode rpc` through Cursio's own bridge, with no adapter, unless you pick the adapter for pi. An adapter needs Node.js: Cursio puts each one on your Mac once, with `npm`, and starts it with `node`. An adapter is a program that other people wrote, and it uses the sign-in the agent already has. Whether a company accepts that is the company's to say, and [SECURITY.md](../SECURITY.md#will-i-be-banned) has what we know. [INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says what the adapters ask of the network.

<img alt="A click on the icon in a pane's head turns the agent's own screen into a Thread of the same conversation; a line opens into rows, a new message ends with the card of the file it changed, and the icon goes back." src="img/gif/terminal-thread.gif">

**Next:** [Take a turn back](#take-a-turn-back).

## Take a turn back

You get the files of a turn back as they were, with no git commands. Cursio keeps the files of a project at the start and at the end of each turn, and a Thread keeps them by default.

1. At the end of a turn that changed files, a line says `3 Files Changed` and offers **Review**, **Undo all** and **Keep all**. **Undo all** takes that turn's files back. **Keep all** leaves them, and the line says *Kept*.
2. Or point at one of your own messages and press its arrow, *Go back to here*. The conversation goes back to just before that message, your words are in the field again, and the files of the turns after it go back too.
3. Cursio first shows what going back would change and waits for you to press **Undo**. Where it kept no files, the conversation goes back at once.
4. Or press ⌘P and choose *Undo the last turn*. It is in the list while the Thread in front has a last turn that can be taken back.

If you changed a file since the turn ended, Cursio says which and asks before it writes over it.

A checkpoint is a git commit that no branch has, under `refs/cursio/checkpoints`. Taking one touches none of your files, your index or your branches. In a Terminal pane they are kept only with `checkpoints = true`, and a project with more than 50,000 files or 2,048 MiB gets none. On Windows, a project with more than 20,000 files is not checked for a file that was written again with as many bytes and had its old write time put back (some tools keep the times of what they copy). A checkpoint may still hold the old text of such a file, and Undo does not put it back.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/branch-ready-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/branch-ready-light.png">
  <img alt="A Thread at the end of a turn, with a line for what it did, its answer and a card of the three changed files with Undo all, Keep all and Review. At the right the Changes panel on its Branch view: pull request 12 is open and ready to merge, with a Merge button." src="img/branch-ready-light.png">
</picture>

**Next:** [Run a team with a Manager and the Board](#run-a-team-with-a-manager-and-the-board).

## Run a team with a Manager and the Board

You get one agent that starts and leads the others, and one screen that shows the whole family and tells you when a worker asks you something.

1. In the palette, choose *Make this agent a manager* while the agent's pane is in front, or choose *New Manager* to start a Thread that is one. It leads the panes it starts, and the Board has a card that counts them.
2. In the menu of its pane, choose *Brief this manager*. It puts the words that tell the agent where to read how (`cursio --skill`) on its line, and never presses Return. *New Manager* has put them there already.
3. The Manager starts workers with `cursio agent start`, `cursio tab new` or `cursio spawn`. A worker does not have to be of its own kind.
4. ⇧⌘\\ shows the Board: a card for each tab that has an agent, in the lanes Needs you, Working, Review and Done. A Manager's card has its workers under it.
5. When a worker asks, answer on its card.

The Manager keeps notes for the project. Cursio adds a line to them when a worker starts, finishes, fails or asks, and the Manager adds its own (`cursio project notes add`), so a Manager that comes back after a restart, or a new one, begins with `cursio project notes` and knows where the work was. They are one text file for each project in Cursio's data folder, `manager-notes`, for you alone to read, and yours to edit.

A tab lies in Needs you when an agent asks or has failed, or the checks of its pull request fail or a review of it asks for changes. It lies in Review when an agent finished and its folder has changes, or its pull request is open and waits to be looked at. Done also holds a pull request that was merged or closed.

A worker never starts with more power than its Manager: such a start is refused whole, with exit 5. An agent may answer a worker's question or refuse its ask, but allowing what a worker asks is yours. `[orchestration]` in the config limits how far a Manager may go ([REFERENCE.md](REFERENCE.md#a-manager-and-its-workers)).

A Manager can also put new workers on another Computer of yours. List the Computers it may use under `[[orchestration.computer]]` and it starts a worker with `cursio agent start --anywhere`: the worker goes to the first Computer (this one first) that holds the same Project at the same commit, has the agent signed in, and has room. When none has, the worker waits, the Manager's Thread says why, and it goes by itself, once; closing the Manager lets go of what still waits. Nothing is copied to the Computer and no right is carried to it. Without `--anywhere` a worker starts where it always did.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/board-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/board-light.png">
  <img alt="The Board with a Manager. The card of Claude Code, which leads the release, says it is working and has three workers under it: reviewer (Codex) needs you, docs (Antigravity) is done and builder (pi) is working. OpenCode works in a tab of its own." src="img/board-light.png">
</picture>

**Next:** [Give a task its own Worktree, up to the pull request](#give-a-task-its-own-worktree-up-to-the-pull-request).

## Give a task its own Worktree, up to the pull request

You get a checkout of its own for each job, so agents never trip over each other, and the way from the first message to a merged pull request without leaving the window.

1. Choose *New task…* in the palette, or press the button of that name in the bar when the bar shows it. A new Thread opens in the folder in front, with the chip over its field on *New worktree*. In a git folder every new Thread has that chip, on *This folder* until you choose the other.
2. Write the first message. Cursio makes the Worktree on a branch called `cursio/NAME`, next to the project (`~/Projects/app-worktrees/NAME` for a project called app, unless `worktree_dir` says another place). NAME is made from your words.
3. It copies the files a project keeps out of git (`.env` and the like), runs the project's setup, and the Thread goes on in the Worktree, in the same tab, with your message.
4. Open Changes (⌥⌘C). It shows what the agent changed as Uncommitted, Branch and Staged. Commit and push from there.
5. The Branch view says where the branch stands against its base: its pull request, whether it is ready to merge, the commits of its graph (six at most), and what the checks say when something is not green. It has one button: **Create pull request**, **Resolve conflicts** or **Merge**. Under the pull request's line, a quiet line says `Draft` with **Mark ready**, or `Ready for review` with **Back to draft**. Press a commit of the graph to see the files it changed, and a file of that page to see what the commit did to it; the arrow at the left of the page goes back. Where the branch has no pull request, `Into main` opens a menu of the other branches to compare it with.
6. **Merge** is the squash of the pull request, and never forced. **Resolve conflicts** only puts the ask on the agent's line, for you to read and send. The pull request and its checks come from `gh`, the GitHub command line program, signed in as you.
7. *Archive task* takes a Task away when nothing would be lost, and its branch with it when it is merged.
8. *Run task*, *Test task* and *Build task* (the palette, or the `…` menu of a pane in the Task) start the project's `dev`, `test` or `build` command in the Worktree, in a tab of its own. Run gives the Task a port of its own and opens the Browser on it when the server is up, so two Tasks can run side by side. *Stop task run* ends it.

A Worktree that cannot be made says why in the Thread and leaves your words in the field. Cancel, or Escape, stops the making and keeps what git had made. `cursio worktree` does the same from the command line, and `.cursio/worktree.toml` lets a project name more files to copy and a setup to run ([REFERENCE.md](REFERENCE.md#a-worktrees-own-setup)).

<img alt="The palette command New task opens a New Thread whose chip says New worktree; the first message makes the worktree, an agent changes three files in it, and they are committed, pushed and made into a pull request ready to merge." src="img/gif/new-task-pr.gif">

**Next:** [Find anything](#find-anything).

## Find anything

You get to any tab, command, file, session or word you said with a few letters, from one place.

1. Press ⌘P (or ⇧⌘P). Type a word. Return goes to the first row. The groups are Tabs, Sessions, Agents, Commands, Computers, Setup, Projects, Files, History and *In Threads*, the words that were said in your Threads.
2. Start with a character to narrow the list. `>` is for commands, `@` for agents and sessions, `#` for tabs and projects, `/` for the files of the project, `!` for commands you ran in the shell, and `"` for words said in Threads. `%` looks inside the files of the project for the words you type, and lists each file that has them with the lines that say them; once you pick one, F4 and ⇧F4 go to the next and the previous of those lines. `?` alone lists them. While the palette is open, ⌘] goes on to the next narrowing (all, commands, agents and sessions, tabs, files, history) and ⌘[ goes back to the one before, with the words you typed kept. Settings, Keyboard has a switch, *Keep palette text*, that opens it with what you typed last time, selected. A second switch there, *Panes in palette*, gives each pane of a tab that has several a row of its own, under `#` as well.
3. Or go straight to one kind: ⇧⌘O tabs, ⌘O projects, ⇧⌘S sessions, ⇧⌘B a file, ⇧⌘F the words in the files (with words selected in a pane, they are typed for you), ⌘R the history of your commands.
4. The sessions that agents had in a project are rows under that project's tabs in the list, the newest first, each with how long ago it was. Three show at first, and *More (N)* lists the rest of that project in place. *Show fewer* puts them back, and *Archive these N*, beside *More (N)*, puts the rest away at once. A row goes back to its session, and the menu of a row has *Open as Thread*. ⌥⌘S takes you to the rows of the project in front and to the filter at the foot of the list. With the tabs along the top the sessions are a card under the clock in the bar, where twelve show at first and *Show 8 more* at the foot lists the next ones. The switch *Past sessions* under *Keep in the list*, in the menu that a right press on the funnel at the foot of the list opens, puts the rows away, and *Show archived* there lists the sessions that were put away. ⇧⌘E puts the session of the pane in front away from the list (in a Terminal pane the same key is Copy mode's, and the palette's *Archive session* does it there), and the palette's *Unarchive session* takes it back.

<img alt="The one search with the word notes finds a tab, commands that were run, commands of Cursio and files; Return goes to the notes tab, and the menu of a session in the list has Open as Thread." src="img/gif/find-anything.gif">

**Next:** [Work on another computer](#work-on-another-computer).

## Work on another computer

You get the shells and agents of another machine, a Mac mini, a Linux server or a box in the cloud, in this window. They run there and keep running when you close the window or the network drops.

1. Check that `ssh` reaches the machine with the keys you already use. Nothing else is needed between the two.
2. Add it in Settings, Computers, or in `config.toml`: a `[[machine]]` with a `name` and a `host`. The names of your own `~/.ssh/config` hosts are offered in the palette.
3. Put Cursio there: Settings, Computers, *Install Cursio*. `cursio doctor --machines` says whether each computer can be reached and which Cursio it has.
4. Open the Computer from the palette. ⌃⌘] and ⌃⌘[ go to the next and the previous Computer.
5. When it drops, the chip says Reconnecting, its panes are veiled and typing is refused, never sent late. Cursio tries again by itself.

[remote.md](remote.md) has the details: what the login may print, forwarded ports, and what `--machine NAME` does to the commands of the command line.

**Next:** [Run something on a schedule](#run-something-on-a-schedule).

## Run something on a schedule

You get an agent or a command that starts by itself, at a time or when something happens, and goes on when the window is shut.

1. Open Settings, Automations and add one: a name, what it starts (an agent or a command), when, and where.
2. For *when*, pick a kind of time: every few minutes, hourly, daily, weekdays, some days, once, or on file change. A line under it says when it comes next.
3. Or write it in `config.toml`:

```toml
[[schedule]]
name = "build"
when = "weekdays 18:30"
command = "make"
project = "~/app"
```

4. `cursio schedule list` says when each Automation is next. The session server keeps them, so they run when the window is shut.

A `when` can also be `every 30m`, `daily 09:00`, a cron line, `on file_changed`, `on agent_done`, `on agent_failed` or `on github pr_opened`. `on agent_failed` is a rescuer for an agent that stopped because something went wrong: it starts once for each failure, and not again for an agent that fails straight after it, before it has finished a turn. `on github pr_opened` (also `review_requested` and `checks_failed`) asks the `gh` you are signed in with, in the entry's `project`, and each pull request that is news starts one run. [REFERENCE.md](REFERENCE.md#settings) has every key of `[[schedule]]`.

**Next:** [The window](#the-window), if you want to know how the parts fit together.

## The window

A **Tab** holds one or more **Panes**. A pane is a Terminal or a Thread, and ⌃⌘T goes from one to the other.

⌘T opens a tab, and a new tab is a page of tiles, one for each agent that is here, one for the Browser and a last one for the Terminal. The agent that was used last in the project is lit, else the one used last anywhere, else the one `default_chat_agent` names, else the first that is ready. The arrows move the ring, Return or a click starts the tile that has it, a digit starts that tile, and typing starts a Thread with what you type in its field. The tab becomes that agent's Thread, a Browser or a Terminal, in the same pane. Holding ⌥ while you choose opens it in a new tab and leaves the page.

⌥⌘T opens a Terminal, a plain shell. The `new_tab` key of the config swaps the two: `terminal` makes ⌘T, and the first tab of a window with nothing saved, a shell with no page. ⌘D splits the pane to the right and ⇧⌘D splits it down: beside a Thread the new pane is the same page of tiles, with that Thread's agent ringed, and beside a Terminal the new pane is a Terminal.

The Browser is a kind of tab as the Terminal is: its tile, or *New Browser tab* in the palette, makes one, with the address in its head. Beside a Thread it is a pane, and a link in a Thread (the preview of a local address) opens the page there when the pane has the room for both, and in a tab of its own when it has not. A page that an agent opens with its browser tools makes a Browser tab behind the one you are in and says so in a note with a way to it; that never takes the keyboard, and `browser_panel = "manual"` turns it off.

Tabs run along the top, or down the left as a sidebar: the `tabs` key of the config says `horizontal` or `vertical`.

One panel sits beside the panes: Files and Changes, at the right, with a switch between the two, and ⌘B opens it. It shows the project's files as git would list them, and what has changed in it since the last commit. The sessions that agents had in a project are rows of the tab list, under that project's tabs, and ⌥⌘S goes to those of the project in front. A Claude Code session that has been quiet for an hour or more is read whole again when a row goes back to it. The row's tip says so in one line (*Resuming reads the whole session again*), and so does the Thread under its words while the session loads. The sessions of other agents, and Claude Code's of the last hour, say nothing. ⌘P opens the palette, which is the one search.

## A Thread

A Thread draws the conversation: your messages, what the agent says, and what it does as rows. The rows say what it read, what it searched, what it edited with its lines added and taken out, and which command it ran. While it works, one dim line under the last row says what it does now. A picture that the agent took of a page with its browser tools stays in the row of the call. When the turn ends and the rows of its work are one line, the last picture is shown again under the answer, small, and a click opens it.

When the agent asks, the question is a card over the field: Allow, Reject or Always allow, with an edit shown as a diff. For a shell command the buttons say Run, Skip and Always run.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="img/thread-asks-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="img/thread-asks-light.png">
  <img alt="A Thread that asks before it edits: a card says Edit src/lib.rs? and shows the change as a diff, with Always allow, Reject and Allow. The pane has an amber edge while it waits for you." src="img/thread-asks-light.png">
</picture>

At the end of a turn that changed files, the Thread lists them with Review, Undo all and Keep all ([Take a turn back](#take-a-turn-back)).

⇧⌘' shows every picture that the Thread holds side by side in one sheet, the newest first, so that one that scrolled out of sight is a press from view. Return or a click shows a picture as large as the window goes, Escape comes back to the sheet, and a second Escape puts it away.

A program that the agent started and did not wait for (a dev server, a watcher, a build left in the background) is counted by the chip *Running 3* in the row over the message field for as long as it runs. The chip is not there when nothing runs. A press on it opens the list: a row for each command as the agent wrote it (a pipeline is one row), with how long it has run and a *Stop* that shows when the pointer or the keyboard is on the row. *Stop* ends that whole command with the program's own end signal, and never the agent or the program that started it. The row says *Stopping…* until the command is gone, then *Still running* with *Stop anyway* if it did not end, and says why when the system would not end it. The list shuts with Escape or a press outside it, and never opens by itself. The line *Processes* of the pane's menu, a row of the tab's card and *Show what is running* in the palette open the same list.

In the field, `@` names a file, or one of the project's earlier Threads. A chip `Thread: NAME` goes in the field, and under your words the agent is given that Thread's first message, its last answer and the files it changed, and no more. ⌘F finds in the Thread and ⌘L quotes a selection. A Thread can be given Cursio's own tools, the panes and the browser, with `chat_tools` ([REFERENCE.md](REFERENCE.md#tools-for-agents)).

*Ask on the side* (⌘;) opens a card over a Thread where you ask the agent a question in a read-only fork of the Thread's session, started in the Thread's own folder. In a Thread of omp the question goes to omp itself, over the program that holds the Thread, and it may be asked while the Thread is at work: nothing is forked. Neither your question nor the answer is added to the Thread by itself. *Add to the Thread*, beside Copy under a finished answer, quotes that answer into the Thread's field as a draft that you edit and send. It sends nothing, and it is offered only while the Thread is open and not at work.

Escape and the close button close the card. While an answer is on its way, closing only puts the card out of sight: the answer finishes, a *Side answer* chip over the Thread's field says how it stands, and pressing the chip or ⌘; brings the card back as it was. With no answer on its way, closing ends the side. Escape on the card never reaches the Thread under it, so it does not stop the agent that works there.

A Thread can go on with another agent from the list of agents, in the same pane. The old messages stay above a quiet divider that says `Continued with Codex`, and a card says what was carried.

## Look and feel

*Change theme...* in the palette lists the looks, `theme = "auto"` follows the system, and ⇧⌘L switches between light and dark. *Change light theme...* and *Change dark theme...* pick the look for each side of `auto` without putting the window in it. The window has two styles, Classic and Glass. Settings, Appearance shows each as a small picture, and `interface_style` says which. `ui_scale` sets how big the interface is (85 to 140 per cent), and the switch *Compact layout* in Settings, Appearance makes the rows of the lists and the heads of the panes lower (`density` and `pane_style`).

Settings, Appearance, *Import settings* (or `cursio import`) brings along the font, the colours and a few settings from Ghostty, WezTerm, iTerm2, Alacritty or Terminal.app. [REFERENCE.md](REFERENCE.md#import-from-another-terminal) says what comes along and how to undo it.

## From anywhere

These keys work whatever you are doing, and each is a setting that you can change or turn off:

| What | Key | Setting |
| --- | --- | --- |
| Show Cursio, and hide it again | ⌃⌥C | `[hotkey]` |
| Dictation: hold the key, say what you want, let go | ⌃⌥V | `[voice]` |
| Point at the screen: drag a frame, and its picture goes into the pane you are in | ⌃⌥P | `[region]` |
| The quick-entry bar: a line to type a prompt for an agent | ⌃⌥Q | `[quick_entry]` |
| The card of the agent that wants you most | ⌃⌥I | `[rail]` |
| The card of the first, second … ninth mark of the rail, in the order they are drawn | ⌃⌥1 to ⌃⌥9 | `[rail]`, `tile_keys` |
| Take a picture of the window in front, of any app, and put it on the line of the Thread you are in | ⌃⌥W | `[capture]`, off until *Capture the window in front* is on in Settings, macOS permissions |

On Windows the keys for Show Cursio, the card and the quick-entry bar (Ctrl+Alt+C, Ctrl+Alt+I and Ctrl+Alt+Q) are not set until the switch *Global keys* in Settings, Keyboard is on.

## Updates

Once a day, when Cursio starts, it asks which version of Cursio is the newest and which version of each installed agent is. When a newer Cursio is out it shows a card once and then a mark in the top bar (with the tabs down the side the mark stands at the foot of the list instead, before its `...` button). A window whose tab list is put away has no top bar and so no mark: Settings, General lists the newer versions, and *Show the tab list* in the palette brings the bar back. That look installs nothing.

Cursio downloads the new dmg in the background, checks it against the release's checksum and keeps it in its own folder. *Update* on the card opens it and checks the new build: on a Mac the app is copied out of the dmg into Cursio's own folder, and on Windows the new version is unpacked into a folder beside the one that runs. *Restart to update* puts it in the place of the old one on a Mac, or starts it on Windows, and closes the window. Cursio restarts by itself only through the step *Install updates* of *Update automatically*, which is on until you pick another step in Settings, Updates. Even then it waits until the window cannot be seen, nothing is running or waiting for you, and you have been away for a few minutes. A Mac whose Cursio cannot replace itself keeps an *Update* that opens the page and says why in one line. That is so when Cursio is not running from an app, when it runs from the disk image, or when its folder is one you may not write to. There you quit it, open the dmg and drag Cursio onto Applications. *Check for Updates*, in the Cursio menu and the palette, asks at once and says what it found in one line: that Cursio is up to date, that a newer version is out, that GitHub could not be reached, or that updates are off. Settings, Updates has the row *Update automatically*, with the steps *Off*, *Look for updates*, *Download updates* and *Install updates*.

[INSTALL.md](INSTALL.md#7-update) has the steps, and [INSTALL.md](INSTALL.md#6-what-leaves-your-mac) says what is asked, of whom, and what else leaves your Mac.

## When something is wrong

`cursio doctor` says what is set up for Cursio and what is not, and what to run for the rest. `cursio hooks look` says how each agent stands. Settings, Diagnostics says the same in the window (the agents and their hooks and versions, the session server, the logs and the plugins) and has one button, **Copy report**, that puts it on the clipboard for an issue. `cursio report` writes a file for you to read, with the secrets taken out, and sends nothing. [REFERENCE.md](REFERENCE.md#what-an-agent-and-cursio-said-to-each-other) shows how to keep a log of what an agent and Cursio said to each other. The README says where to report a fault.

## Where Cursio keeps things

Your settings and plugins are in `~/.config/cursio`, and the settings file is `config.toml` there: what you change by hand is taken up within a second. Cursio's state and logs are in `~/Library/Application Support/Cursio`. The first time, Cursio writes `config.toml` with most keys in it, commented out at their default, and for most of them a comment that says what it does. [INSTALL.md](INSTALL.md#8-remove) says how to take Cursio off.

## More

[agents.md](agents.md) says how each agent is connected. [remote.md](remote.md) is about other computers. [scripts.md](scripts.md) drives the app from a script. [REFERENCE.md](REFERENCE.md) has the shortcuts, the settings, the commands and how the code is put together. [RELEASE.md](RELEASE.md) says how a release is made.
