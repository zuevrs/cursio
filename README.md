# Cursio

**Run every coding agent side by side.**

Cursio is a terminal for Claude Code, Codex, Gemini CLI and the other coding agents you already use: it puts them in tabs and panes, and tells you when one needs an answer. It is an app for the Mac, and there is a first build for Windows 11. Gemini CLI's own README says that free individual access and Google AI Pro and Ultra moved to Antigravity CLI on 18 June 2026, while Cursio still offers Gemini CLI's Google sign-in and Google's pages do not agree, so check what your account gets.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/board-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/img/board-light.png">
  <img alt="The Board with a card for each tab that has an agent. The Manager claude says 1 needs you and 1 failed, and under it are the cards of its helpers: reviewer (Needs you) and fixer (Failed). gemini is at work on Refactoring src/main.rs, and opencode is done: Settings page written." src="docs/img/board-light.png">
</picture>

<!-- launch-video -->

## Install

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/zuevrs/cursio/releases), open it and double-click **Cursio**: it copies itself into Applications and opens the copy there. A version that is not signed is stopped by macOS the first time you open it: **Open Anyway** in System Settings, Privacy & Security lets it through once, and [docs/INSTALL.md](docs/INSTALL.md) has the steps. To copy it yourself instead, drag **Cursio** onto **Applications**. You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. On macOS 15 the tests of a release run with the window drawn offscreen.

There is a one-line installer too, `release/install.sh`. It fetches the release's own disk image, checks it against its checksum and puts **Cursio** in Applications. It asks for no password and changes no file of your shell. Nothing serves it from a web address yet, so for now it runs from a copy of this repository: `sh release/install.sh`.

<!-- intel-dmg -->
A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page, and that file is made when someone asks for it.
Intel Mac or Windows on ARM? Open an issue on the [Issues page](https://github.com/zuevrs/cursio/issues). Cursio has not been tried on either, so you would be the first, and how many people ask tells us whether to build for them.

This is an alpha (`0.1.0-alpha.7`), free under the [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) licence, as you choose, and [NOTICES.md](NOTICES.md) has the licences of the software inside the app. It is not signed with an Apple developer account yet: [docs/INSTALL.md](docs/INSTALL.md) has the checksum and the steps. The coding agents are not in the app: install the ones you use, and Cursio finds them on your Mac.

On a PC? There is a first build for 64-bit Windows 11, and the runs that are written down were on Windows 11: [what does not work yet](docs/WINDOWS.md#what-does-not-work-yet) has the steps and the list.

## Never miss a question

Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you. When Cursio is behind other windows, a thin rail at the edge of the screen shows a dot while an agent asks or has failed; point at it and it opens into a plate with a mark and a dot for every agent. Click one, answer on its card, and the agent goes on. What you start lives in a session server, so the programs keep running when you close the window, and opening it again brings them back.

## A Terminal or a Thread, your pick

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/thread-at-work-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/img/thread-at-work-light.png">
  <img alt="A Thread with Claude Code at work: rows for what it read, searched and edited (src/acp/wire.rs, 12 added and 1 taken out), a command running, and a dim line under the last row that says what it does now." src="docs/img/thread-at-work-light.png">
</picture>

Every agent keeps its own screen, a Terminal, and ⌃⌘T turns the same session into a Thread (press it again to go back to the agent's own screen, in the session it was in). A Thread shows what the agent reads, edits and runs as rows, and its questions as cards with Allow and Reject. At the end of a turn it lists what changed, with Review, Undo all and Keep all.

## One agent runs the others

*Show the board* in the palette (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, Review and Done. Mark an agent as a Manager and it starts helpers, who do not have to be of its own kind. The Board keeps the whole family on one card and tells you when a helper asks something, and you answer on the card.

The [guide](docs/GUIDE.md) goes task by task, the [reference](docs/REFERENCE.md) lists every key and setting, and [cursio.dev](https://cursio.dev) is the website. To report a fault or send a change, see [CONTRIBUTING.md](CONTRIBUTING.md); a security problem goes by [SECURITY.md](SECURITY.md).

## What stays on your Mac

Undo all takes a turn's files back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied), so that Undo all can put a `.env` back. A copy stays for as many turns as the store keeps, and `checkpoints = false` in the config turns them off.

By itself, Cursio asks the network for three things. The first is which versions of Cursio and of your agents are newest, once a day, with no version number of yours and no account in the request. The second is the small adapter that a Thread of Claude Code, Codex or pi speaks through, which Cursio puts on your Mac from npm. The third is a list of agent versions known not to work. **Update** on a card opens the new version: on a Mac the app is copied out of the disk image into Cursio's own folder, and on Windows it is unpacked into a folder beside the one that runs. **Restart to update** then puts it in the place of the old one on a Mac, or starts it on Windows, and closes the window, and nothing restarts by itself unless you turn on **Install updates automatically**. A Mac whose Cursio cannot replace itself keeps an **Update** that opens the page of the release. Settings, General, **Look for updates** turns the first one off. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included.
