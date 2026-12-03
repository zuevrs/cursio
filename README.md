<div align="center">

<a href="https://cursio.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/mark-dark.png">
    <img alt="The Cursio mark, a rounded shape with two eyes." src="docs/readme/mark-light.png" width="112" height="112">
  </picture>
</a>

# Cursio

**Run every coding agent side by side.**

Cursio is a terminal for Claude Code, Codex, Antigravity and the other coding agents you already use: it puts them in tabs and panes, and tells you when one needs an answer. It is an app for the Mac, and there is a first build for Windows 11.

[![Release](https://img.shields.io/github/v/release/zuevrs/cursio?include_prereleases&style=flat-square&labelColor=0e1b2b&color=c0561f)](https://github.com/zuevrs/cursio/releases/latest) ![Mac, macOS 15+, Apple silicon](https://img.shields.io/badge/Mac-macOS_15%2B_%C2%B7_Apple_silicon-0e1b2b?style=flat-square) ![Windows 11, first build](https://img.shields.io/badge/Windows-11_%C2%B7_first_build-0e1b2b?style=flat-square) [![Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-0e1b2b?style=flat-square)](LICENSE)

[**Download**](https://github.com/zuevrs/cursio/releases/latest) · [Website](https://cursio.dev) · [Guide](docs/GUIDE.md) · [Reference](docs/REFERENCE.md) · [Issues](https://github.com/zuevrs/cursio/issues)

<img alt="A drawing of the Cursio window on glass over a painting. A list of tabs is at the left, and three agents work side by side: Claude Code and Codex in their own screens, and Antigravity as a Thread. A note says Antigravity joins right beside them." src="docs/readme/hero.jpg" width="820">

</div>

<!-- launch-video -->

## Install

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/zuevrs/cursio/releases) and open it. You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. On macOS 15 the tests of a release run with the window drawn offscreen.

<!-- intel-dmg -->
A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page, and that file is made when someone asks for it.
Intel Mac or Windows on ARM? Open an issue on the [Issues page](https://github.com/zuevrs/cursio/issues). Cursio has not been tried on either, so you would be the first, and how many people ask tells us whether to build for them.

This is an alpha (`0.1.0-alpha.8`), free under the [Apache-2.0](LICENSE) licence, and [NOTICES.md](NOTICES.md) has the licences of the software inside the app. It is not signed with an Apple developer account yet. The coding agents are not in the app: install the ones you use, and Cursio finds them on your Mac.

On a PC? There is a first build for 64-bit Windows 11, and the runs that are written down were on Windows 11: [what does not work yet](docs/WINDOWS.md#what-does-not-work-yet) has the steps and the list.

## What it does

### Every agent in one window

- Claude Code, Codex, Antigravity and the others run side by side, each in its own tab or pane.
- ⌘T opens a tab with a page of tiles, one for each agent that is here, and ⌘D splits the pane.
- Press ⌘P and type an agent's name to start it in a new tab, or beside the pane you are in with ⌘Return.
- A program of yours is an agent too: `[[agents]]` in the config names it.

### Never miss a question

<img alt="A drawing of a program called Launch plan in front, with Cursio behind it. At the edge of the screen a rail shows a mark and a dot for each agent, and a card from Codex asks whether to run cargo test, with three answers to click. A note says to answer right there." src="docs/readme/rail.jpg" width="820">

- Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you.
- When Cursio is behind other windows, a thin rail at the edge of the screen shows a dot while an agent asks or has failed. Point at it and it opens into a plate with a mark and a dot for every agent.
- Click one, answer on its card, and the agent goes on.
- What you start lives in a session server, so the programs keep running when you close the window, and opening it again brings them back.

### A Terminal or a Thread, your pick

<img alt="A drawing of a Thread with Claude Code, with the keys Control, Command and T lit over it. It lists what the agent read, searched, ran and edited as rows, and at the end of the turn it says 2 Files Changed, with the buttons Review, Undo all and Keep all." src="docs/readme/thread.jpg" width="820">

- Every agent keeps its own screen, a Terminal, and ⌃⌘T turns the same session into a Thread. Press it again to go back to the agent's own screen, in the session it was in.
- A Thread shows what the agent reads, edits and runs as rows, and its questions as cards with Allow and Reject.
- At the end of a turn it lists what changed, with Review, Undo all and Keep all.

### One agent runs the others

<img alt="A drawing of the Board in three lanes: Needs you, Working and Done. A Manager, Ship the release, has three helpers under it, Codex, Antigravity and OpenCode, and OpenCode asks to allow cargo test, with the buttons Allow once, Always allow and Reject." src="docs/readme/board.jpg" width="820">

- *Show the board* in the palette (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, Review and Done.
- Mark an agent as a Manager and it starts helpers, who do not have to be of its own kind.
- The Board keeps the whole family on one card and tells you when a helper asks something, and you answer on the card.

### From a task to a pull request

<img alt="A drawing of a Task in its own Worktree: the Thread of Claude Code in the middle, with 3 files changed, and at the right the Branch view, which says that pull request 12 is ready to merge and has a Merge button." src="docs/readme/task.jpg" width="820">

- A Task is a git Worktree with an agent already in it, so every job has a checkout of its own and agents never trip over each other.
- Look at what changed, create the pull request and squash it in, without leaving the window.
- The pull request and its checks come from `gh`, the GitHub command line program, signed in as you.

## Works with

<img alt="A painted hall with thirteen easels and a plate for each agent: Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok, dsh, Hermes Agent, Droid, Antigravity and Devin." src="docs/readme/agents.jpg" width="880">

Cursio has a card for each of thirteen agents: Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok, dsh, Hermes Agent, Droid, Antigravity and Devin. It starts others too, such as Aider and Amp, and a program you name in the config is an agent as well.

Gemini CLI's own README says that free individual access and Google AI Pro and Ultra moved to Antigravity CLI on 18 June 2026, while Cursio still offers Gemini CLI's Google sign-in and Google's pages do not agree, so check what your account gets.

## Read more

- The [guide](docs/GUIDE.md) goes task by task.
- The [reference](docs/REFERENCE.md) lists every key and setting.
- [cursio.dev](https://cursio.dev) is the website.
- To report a fault or send a change, see [CONTRIBUTING.md](CONTRIBUTING.md). A security problem goes by [SECURITY.md](SECURITY.md).

## What stays on your Mac

Undo all takes a turn's files back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied), so that Undo all can put a `.env` back. A copy stays for as many turns as the store keeps, and `checkpoints = false` in the config turns them off.

By itself, Cursio asks the network for three things. The first is which versions of Cursio and of your agents are newest, once a day, with no version number of yours and no account in the request. The second is the small adapter that a Thread of Claude Code, Codex or pi speaks through, which Cursio puts on your Mac from npm. The third is a list of agent versions known not to work. **Update** on a card opens the new version: on a Mac the app is copied out of the disk image into Cursio's own folder, and on Windows it is unpacked into a folder beside the one that runs. **Restart to update** then puts it in the place of the old one on a Mac, or starts it on Windows, and closes the window, and nothing restarts by itself unless you turn on **Install updates automatically**. A Mac whose Cursio cannot replace itself keeps an **Update** that opens the page of the release. Settings, General, **Look for updates** turns the first one off. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included.
