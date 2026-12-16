<div align="center">

<a href="https://cursio.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/mark-dark.png">
    <img alt="The Cursio mark, a rounded shape with two eyes." src="docs/readme/mark-light.png" width="112" height="112">
  </picture>
</a>

# Cursio

**Run every coding agent side by side.**

Cursio is an ADE for the agents you already use: Claude Code, Codex, Gemini CLI, Cursor Agent, Antigravity and eight more coding agents. Each has its Thread and its own terminal one key away, and you keep them side by side, in tabs or floating. It is fast and native, written in Rust, for the Mac and for Windows 11 (a first build).

[![Release](https://img.shields.io/github/v/release/zuevrs/cursio?include_prereleases&style=flat-square&labelColor=0e1b2b&color=c0561f)](https://github.com/zuevrs/cursio/releases/latest) ![Mac, macOS 15+, Apple silicon](https://img.shields.io/badge/Mac-macOS_15%2B_%C2%B7_Apple_silicon-0e1b2b?style=flat-square) ![Windows 11, first build](https://img.shields.io/badge/Windows-11_%C2%B7_first_build-0e1b2b?style=flat-square) [![Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-0e1b2b?style=flat-square)](LICENSE)

<a href="https://github.com/zuevrs/cursio/releases/latest"><img alt="Download for macOS" src="docs/readme/download-macos.svg" width="128" height="42"></a>&nbsp;
<a href="https://github.com/zuevrs/cursio/releases/latest"><img alt="Download for Windows" src="docs/readme/download-windows.svg" width="128" height="42"></a>

[**Download**](https://github.com/zuevrs/cursio/releases/latest) · [Website](https://cursio.dev) · [Guide](docs/GUIDE.md) · [Reference](docs/REFERENCE.md) · [Issues](https://github.com/zuevrs/cursio/issues)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.png">
  <img alt="Cursio with three Threads side by side. Claude Code has answered and offers a fix, Codex is running the tests, and Antigravity asks to edit docs/design.md, with the change shown and the buttons Always allow, Reject and Allow." src="docs/readme/hero-light.png" width="820">
</picture>

</div>

<!-- launch-video -->

## Install

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/zuevrs/cursio/releases), open it, drag Cursio onto Applications and open it from there. You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. On macOS 15 the tests of a release run with the window drawn offscreen.

<!-- intel-dmg -->
Intel Macs are not supported. A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page, and that file is made when someone asks for it.
Intel Mac or Windows on ARM? Open an issue on the [Issues page](https://github.com/zuevrs/cursio/issues). Cursio has not been tried on either, so you would be the first, and how many people ask tells us whether to build for them.

This is an alpha (`0.1.0-alpha.14`), free under the [Apache-2.0](LICENSE) licence, and [NOTICES.md](NOTICES.md) has the licences of the software inside the app. It is not signed with an Apple developer account yet, so macOS stops the first open once. The coding agents are not in the app: install the ones you use, and Cursio finds them on your Mac.

The [install guide](docs/INSTALL.md) has the steps that let the first open through. It also says what to do if you opened Cursio from the disk image, already have a copy, or have no agent installed yet.

On a PC? There is a first build for 64-bit Windows 11, a ZIP, and the runs that are written down were on Windows 11: the [install guide](https://cursio.dev/install/#windows) has the steps. A release page has the ZIP only when `cursio-<version>-windows-x64.zip` is among its files. A Windows installer is still in testing and is not offered yet.

## What it does

### Set up the agents you use

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/settings-agents-dark.png">
  <img alt="Settings, Agents: Claude Code, Codex, Gemini CLI, OpenCode, Droid, Aider and Amp are ready, and Cursor Agent and omp say that they need one step, each with a Set up button." src="docs/img/settings-agents-light.png" width="820">
</picture>

- Cursio finds the coding agents that are on your computer. The first screen asks which one your first Thread is with, shows what setting it up will change, and opens that Thread in the folder you pick. *Set up agents* (Settings, Agents, and the palette) puts Cursio's status and skill into each agent, shows the files first, and does it on one press.
- ⌘T opens a tab with a page of tiles, one for each agent that is here, the Browser and the Terminal.
- A program of yours is an agent too: `[[agents]]` in the config names it.

### A Thread for every agent, and its own terminal one key away

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/thread-dark.png">
  <img alt="A Thread with Claude Code. One line says what it read and searched, then its answer. After the next turn a line says it edited a file and ran a command, and a card says 1 file changed, with Undo all, Keep all and Review." src="docs/readme/thread-light.png" width="820">
</picture>

- A Thread draws what the agent says and does. The files it read and the commands it ran are one quiet line that opens into rows, and its questions are cards with Allow and Reject.
- Every agent keeps its own screen, a Terminal, and ⌃⌘T turns the same session into a Thread. Press it again to go back to the agent's own screen, in the session it was in.
- A Thread can go on with another agent from the list of agents, in the same pane. The old messages stay above a divider, and a card says what was carried.
- At the end of a turn the Thread lists what changed, with Review, Undo all and Keep all.

### Side by side, in tabs or floating

- ⌘D splits the pane and ⌘T opens a tab. Press ⌘P and type an agent's name to start it in a new tab, or beside the pane you are in with ⌘Return.
- ⌃⌘P pops a pane out of the split as a floating one over the others, and the same key docks it again. A float you do not need now can be put away to a strip at the foot of the panes.
- The list of tabs stands at the side or along the top, and each tab says whether its agent is working, needs you, has failed or is done.
- Ask an agent to start others and they are listed under it, each a tab of its own. *Beside* on a helper's card brings it next to its Manager, and one press sends it back to its tab.

### One agent runs the others

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/family-dark.png">
  <img alt="The Board with a Manager. Claude Code, which leads the release, has three workers under it: Codex needs you, Antigravity is done and pi is at work. OpenCode works in a tab of its own." src="docs/readme/family-light.png" width="820">
</picture>

- *Show the Board* in the palette (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, Review and Done.
- Mark an agent as a Manager and it starts workers, who do not have to be of its own kind.
- The Board keeps the whole family on one card and tells you when a worker asks something, and you answer on the card.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/board-dark.png">
  <img alt="The Board, which shows every tab that has an agent. Codex asks whether to drop the legacy table, and the answers are buttons on its card. Antigravity failed, Claude Code is at work, and OpenCode is done." src="docs/readme/board-light.png" width="820">
</picture>

### Never miss a question

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/rail-dark.png">
  <img alt="The card that the rail opens for Antigravity, which asks whether it may edit docs/design.md. It shows the words you asked and three answers to click, Allow once, Always allow and Reject, with a field to reply in." src="docs/readme/rail-light.png" width="466">
</picture>

- ⌘J goes to the next pane that needs you.
- On the Mac, when Cursio is behind other windows, a thin rail at the edge of the screen shows a dot while an agent asks or has failed. Point at it and it opens into a plate with a mark and a dot for every agent. Click one, answer on its card, and the agent goes on.
- What you start lives in a session server, so the programs keep running when you close the window, and opening it again brings them back.

### And around the agents

- The Browser is a kind of tab, as the Terminal is. Beside a Thread it is a pane, and a link in a Thread to a local address opens the page there.
- Automations start an agent or a command by the clock (every few minutes, hourly, daily, on weekdays, once, or when a file changes), in the project you name.
- Another computer shows in the same window over plain `ssh`, with its own tabs and agents.
- Settings, Appearance, has Cursio's own looks and others, one for the light side and one for the dark, and `theme = "auto"` follows the system.
- A Task is a git Worktree with an agent already in it, started by *New task...* in the palette (⌘P), so every job has a checkout of its own. You can look at what changed, create the pull request and squash it in without leaving the window; the pull request and its checks come from `gh`, signed in as you.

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
