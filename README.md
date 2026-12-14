<div align="center">

<a href="https://cursio.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/mark-dark.png">
    <img alt="The Cursio mark, a rounded shape with two eyes." src="docs/readme/mark-light.png" width="112" height="112">
  </picture>
</a>

# Cursio

**The agentic development environment for the agents you already use.**

Cursio is a native app where Claude Code, Codex, Gemini CLI, Cursor Agent, Antigravity and eight more coding agents do their work: a Thread for each task, your files and changes beside it, a git Worktree for every job up to the pull request, and any turn one click from undone. Each agent's own terminal is one key away. It is an app for the Mac, and there is a first build for Windows 11.

[![Release](https://img.shields.io/github/v/release/zuevrs/cursio?include_prereleases&style=flat-square&labelColor=0e1b2b&color=c0561f)](https://github.com/zuevrs/cursio/releases/latest) ![Mac, macOS 15+, Apple silicon](https://img.shields.io/badge/Mac-macOS_15%2B_%C2%B7_Apple_silicon-0e1b2b?style=flat-square) ![Windows 11, first build](https://img.shields.io/badge/Windows-11_%C2%B7_first_build-0e1b2b?style=flat-square) [![Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-0e1b2b?style=flat-square)](LICENSE)

<a href="https://github.com/zuevrs/cursio/releases/latest"><img alt="Download for macOS" src="docs/readme/download-macos.svg" width="128" height="42"></a>&nbsp;
<a href="https://github.com/zuevrs/cursio/releases/latest"><img alt="Download for Windows" src="docs/readme/download-windows.svg" width="128" height="42"></a>

[**Download**](https://github.com/zuevrs/cursio/releases/latest) · [Website](https://cursio.dev) · [Guide](docs/GUIDE.md) · [Reference](docs/REFERENCE.md) · [Issues](https://github.com/zuevrs/cursio/issues)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/task-dark.png">
  <img alt="A Task in its own Worktree. The Thread of Claude Code ends with the three files it changed, and at the right the Branch view says that pull request 12 is ready to merge and has a Merge button." src="docs/readme/task-light.png" width="820">
</picture>

</div>

<!-- launch-video -->

## Install

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/zuevrs/cursio/releases) and open it. You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. On macOS 15 the tests of a release run with the window drawn offscreen.

<!-- intel-dmg -->
A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page, and that file is made when someone asks for it.
Intel Mac or Windows on ARM? Open an issue on the [Issues page](https://github.com/zuevrs/cursio/issues). Cursio has not been tried on either, so you would be the first, and how many people ask tells us whether to build for them.

This is an alpha (`0.1.0-alpha.13`), free under the [Apache-2.0](LICENSE) licence, and [NOTICES.md](NOTICES.md) has the licences of the software inside the app. It is not signed with an Apple developer account yet. The coding agents are not in the app: install the ones you use, and Cursio finds them on your Mac.

On a PC? There is a first build for 64-bit Windows 11, and the runs that are written down were on Windows 11: the [install guide](https://cursio.dev/install/#windows) has the steps.

## What it does

### From a task to a pull request

- *New task...* in the palette (⌘P) opens a Thread, and its first message makes the Worktree and goes on in it.
- A Task is a git Worktree with an agent already in it, so every job has a checkout of its own and agents never trip over each other.
- Look at what changed, create the pull request and squash it in, without leaving the window.
- The pull request and its checks come from `gh`, the GitHub command line program, signed in as you.

### Every agent in one window

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.png">
  <img alt="Cursio with three Threads side by side. Claude Code has answered and offers a fix, Codex is running the tests, and Antigravity asks to edit docs/design.md, with the change shown and the buttons Always allow, Reject and Allow." src="docs/readme/hero-light.png" width="820">
</picture>

- Claude Code, Codex, Antigravity and the others run side by side, each in its own tab or pane.
- ⌘T opens a tab with a page of tiles, one for each agent that is here, and ⌘D splits the pane.
- Press ⌘P and type an agent's name to start it in a new tab, or beside the pane you are in with ⌘Return.
- A program of yours is an agent too: `[[agents]]` in the config names it.

### A Thread to review, a Terminal when you want it

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/thread-dark.png">
  <img alt="A Thread with Claude Code. One line says what it read and searched, then its answer. After the next turn a line says it edited a file and ran a command, and a card says 1 file changed, with Undo all, Keep all and Review." src="docs/readme/thread-light.png" width="820">
</picture>

- A Thread draws what the agent says and does. The files it read and the commands it ran are one quiet line that opens into rows, and its questions are cards with Allow and Reject.
- At the end of a turn it lists what changed, with Review, Undo all and Keep all.
- Every agent keeps its own screen, a Terminal, and ⌃⌘T turns the same session into a Thread. Press it again to go back to the agent's own screen, in the session it was in.

### One agent runs the others

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/family-dark.png">
  <img alt="The Board with a Manager. Claude Code, which leads the release, has three workers under it: Codex needs you, Antigravity is done and pi is at work. OpenCode works in a tab of its own." src="docs/readme/family-light.png" width="820">
</picture>

- *Show the Board* in the palette (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, Review and Done.
- Mark an agent as a Manager and it starts workers, who do not have to be of its own kind.
- The Board keeps the whole family on one card and tells you when a worker asks something, and you answer on the card.

### Never miss a question

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/board-dark.png">
  <img alt="The Board, which shows every tab that has an agent. Codex asks whether to drop the legacy table, and the answers are buttons on its card. Antigravity failed, Claude Code is at work, and OpenCode is done." src="docs/readme/board-light.png" width="820">
</picture>

- Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you.
- The Board puts every tab that has an agent on one screen. An agent that asks has a card with its answers to click.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/rail-dark.png">
  <img alt="The card that the rail opens for Antigravity, which asks whether it may edit docs/design.md. It shows the words you asked and three answers to click, Allow once, Always allow and Reject, with a field to reply in." src="docs/readme/rail-light.png" width="466">
</picture>

- When Cursio is behind other windows, a thin rail at the edge of the screen shows a dot while an agent asks or has failed. Point at it and it opens into a plate with a mark and a dot for every agent. Click one, answer on its card, and the agent goes on.
- What you start lives in a session server, so the programs keep running when you close the window, and opening it again brings them back.

## Works with

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/agents-dark.png">
  <img alt="The page of a new tab, with a tile for each of thirteen agents, the Browser and the Terminal: Claude Code, Codex, omp, pi, OpenCode, dsh, Gemini CLI, Cursor Agent, Devin, Grok Build, Hermes Agent, Droid and Antigravity." src="docs/readme/agents-light.png" width="820">
</picture>

Cursio has a card for each of thirteen agents: Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok Build, dsh, Hermes Agent, Droid, Antigravity and Devin. It starts others too, such as Aider and Amp, and a program you name in the config is an agent as well.

Gemini CLI's own README says that free individual access and Google AI Pro and Ultra moved to Antigravity CLI on 18 June 2026, while Cursio still offers Gemini CLI's Google sign-in and Google's pages do not agree, so check what your account gets.

## Read more

- The [guide](docs/GUIDE.md) goes task by task.
- The [reference](docs/REFERENCE.md) lists every key and setting.
- [cursio.dev](https://cursio.dev) is the website.
- To report a fault or send a change, see [CONTRIBUTING.md](CONTRIBUTING.md). A security problem goes by [SECURITY.md](SECURITY.md).

## What stays on your Mac

Undo all takes a turn's files back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied), so that Undo all can put a `.env` back. A copy stays for as many turns as the store keeps, and `checkpoints = false` in the config turns them off.

By itself, Cursio asks the network for three things. The first is which versions of Cursio and of your agents are newest, once a day, with no version number of yours and no account in the request. The second is the small adapter that a Thread of Claude Code or Codex speaks through, and a Thread of pi where you pick its adapter, which Cursio puts on your Mac from npm. The third is a list of agent versions known not to work. **Update** on a card opens the new version: on a Mac the app is copied out of the disk image into Cursio's own folder, and on Windows it is unpacked into a folder beside the one that runs. **Restart to update** then puts it in the place of the old one on a Mac, or starts it on Windows, and closes the window. Cursio restarts by itself only through the step **Install updates** of **Update automatically** (Settings, Updates, under More), which is on until you pick another step. Even then it waits until the window cannot be seen, nothing is running or waiting for you, and you have been away for a few minutes. A Mac whose Cursio cannot replace itself keeps an **Update** that opens the page of the release. Settings, Updates, **Update automatically** set to **Off** turns the first one off. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included.
