# Cursio

Cursio is a Mac terminal for coding agents: run Claude Code, Codex, Gemini CLI and others side by side, and see at a glance which one is working, which one waits for you and which one is done.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/all-tabs-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/img/all-tabs-light.png">
  <img alt="Show All Tabs in Cursio: a card with a live miniature for each tab. The card of claude says Working, the card of codex says Needs you and the card of gemini says Failed." src="docs/img/all-tabs-light.png">
</picture>

## Download

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/cursio-dev/cursio/releases). You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer.

This is an alpha (`0.1.0-alpha.1`) and it is not signed with an Apple developer account yet, so macOS stops it the first time and you allow it once. [docs/INSTALL.md](docs/INSTALL.md) has the checksum, the steps, what macOS asks for later, and how to take Cursio off again.

The coding agents are not in the app. Install the ones you use, such as Claude Code or Codex; Cursio finds them on your Mac.

## Five things

**1. Who needs you.** Each tab says whether its agent is working, needs you, has failed or is done. Show All Tabs (⇧⌘\\) puts every tab on one screen as a live miniature, and ⌘J goes to the next pane that needs you. When Cursio is behind other windows it speaks up through the system, and a small pill at the edge of the screen has a ring for each agent and a card to answer it from.

**2. A Thread, or the agent's own screen.** A pane is a Terminal, which is the agent's own screen, or a Thread, which Cursio draws: what the agent reads, edits and runs as rows, its questions as cards with Allow and Reject, and at the end of a turn what changed, with Review, Undo all and Keep all. One icon in the pane's head switches between the two.

**3. Tasks, Worktrees and a Board.** A Task is a git Worktree with an agent started in it, so each task has a checkout of its own. An agent you mark as a Manager can start helpers, and the Board shows what needs you, what runs, what is ready to review and what is done. The Branch view says where a branch stands against its base, and takes it to a pull request and its squash merge.

**4. It keeps running.** What you start lives in a session server, so the programs keep running when the window is closed, and opening it again brings them back. Other Computers show in the same window over plain `ssh`.

**5. A command line, for people and for agents.** `cursio` is also its own command line. `cursio ps`, `cursio send`, `cursio read`, `cursio wait` and `cursio answer` drive the panes; `cursio git`, `cursio worktree` and `cursio checkpoint` have a command line of their own; `cursio mcp` gives any agent that speaks the Model Context Protocol the panes and a browser as tools. Automations start an agent or a command by themselves, on a time or on an event.

[docs/GUIDE.md](docs/GUIDE.md) goes through all of it, and [docs/REFERENCE.md](docs/REFERENCE.md) has the shortcuts, the settings and every command.

## What it is not

- Not an editor or an IDE. Cursio reads files; Open in Editor hands one to Cursor, Zed or VS Code.
- Not a hosted service. There is no account and no Cursio server, and Cursio sends no analytics and no crash reports. Once a day, when it starts, Cursio asks GitHub which version of Cursio is the newest (one request, with no version number of yours and no account in it), and the one place where each agent you have installed publishes its newest version (npm, GitHub or the agent's own download page); to learn which version of an agent you have, it runs that agent's own `--version`. When a newer one is out it shows a card once and then a mark in the top bar. It downloads and installs nothing, and Settings, About, Look for updates turns all of it off. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included (the agents, `gh`, `git`, `ssh`, `curl`).
- Not the agents. Cursio does not install them (an agent's Update types the agent's own update line into a new tab and waits for you to press Return), and each agent talks to its own provider as it always did.
- Not for other systems. The window is for macOS; the part without a window, the session server, also runs on Linux.

## Build it

You need a Mac and Rust 1.95 or newer.

```sh
git clone https://github.com/cursio-dev/cursio.git
cd cursio
./bundle.sh
open target/Cursio.app
```

`./bundle.sh` builds the release binary and wraps it as `target/Cursio.app`. When the two Rust targets are there (`rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`) it also builds the programs that "Install there" puts on a Linux server; `CURSIO_LINUX=0 ./bundle.sh` leaves them out. A build from the source does not ask which versions are the newest: the address it would ask is put in only by a release. [docs/REFERENCE.md](docs/REFERENCE.md#working-on-the-code) says how the crate builds three ways and how it is tested.

## When something is wrong

```sh
cursio doctor
cursio report
```

`cursio doctor` says what is set up for Cursio and what is not, and what to run for the rest; it changes nothing. `cursio report` writes a file for you to read, with the secrets taken out: what Cursio keeps (its config and its log), what doctor says, and the names and states of the panes. Nothing is sent: you send the file yourself, if you want to. The palette (⇧⌘P) has both: Report a problem... and Check setup.

Found a fault, or something that does not behave as this page says? Open an issue on the [Issues page](https://github.com/cursio-dev/cursio/issues), and attach the file that cursio report wrote after you have read it. A security problem is not for a public issue: [SECURITY.md](SECURITY.md) says where to send it.

## Licence

Cursio is dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option, as `Cargo.toml` says (`MIT OR Apache-2.0`). The licences of the software inside the app are in `THIRD-PARTY-LICENSES.txt`, which is on the release page and inside the app; [NOTICES.md](NOTICES.md) says more, including whose names and logos are shown and why.

The app icon and the corner creature were made by the author of Cursio and are covered by the same licence as the code.
