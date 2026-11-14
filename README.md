# Cursio

**Run every coding agent side by side, and see which one is waiting for you.**

Cursio is a Mac terminal for Claude Code, Codex, Gemini CLI and the other coding agents you already use. It puts them in tabs and panes, and tells you when one needs an answer.

<img alt="Three panes side by side: claude is working, codex asks to run a command and says Needs you, gemini is done. The rail at the edge of the screen has a mark for each agent, and the marks change with them." src="docs/img/gif/hero.gif">

[Download](#download) · [Start in two minutes](#start-in-two-minutes) · [Guide](docs/GUIDE.md) · [Reference](docs/REFERENCE.md)

## Every agent in one window

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/settings-agents-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/img/settings-agents-light.png">
  <img alt="Settings, Agents: a row for each agent. Claude Code, Codex, Gemini CLI, OpenCode, Droid, Aider and Amp say Ready; Cursor Agent and omp say Needs one step and have a Set up button." src="docs/img/settings-agents-light.png">
</picture>

Claude Code, Codex, Gemini CLI and more run in tabs and panes, side by side. ⌘T opens a tab, ⌘D splits the pane, and the palette (⌘P) starts any agent you have installed. Cursio knows nine by name (Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok and dsh) and others such as Aider, Amp and Droid, and `[[agents]]` in the config adds a program of your own.

## Never miss a question

<img alt="Two agents wait for you, and the rail has a card for each. The first is answered with a click on one of its choices, which is held for a moment so that it can be taken back; the second is answered by writing in its field. Both go on working." src="docs/img/gif/rail-reply.gif">

Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you. When Cursio is behind other windows, a small rail at the edge of the screen has a mark for every agent: click one, answer on its card, and the agent goes on. *Show the board* in the palette (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, Review and Done.

## A Terminal or a Thread, your pick

<img alt="One pane shows claude on its own screen after a job. A click on the icon in the pane's head makes it a Thread of the same conversation, with its rows, its answer and the model Sonnet 4.5 under the field. A second click brings the agent's own screen back." src="docs/img/gif/terminal-thread.gif">

Every agent keeps its own screen, a Terminal, and ⌃⌘T turns the same session into a Thread (press it again to go back to the agent's own screen, in the session it was in). A Thread shows what the agent reads, edits and runs as rows, and its questions as cards with Allow and Reject. At the end of a turn it lists what changed, with Review, Undo all and Keep all.

## One agent runs the others

<img alt="A Manager Thread starts two helpers, which open as tabs beside it. One helper asks to run a command, and on the Board the family's card waits in Needs you with the answers Allow once, Always allow and Reject. Allow once sends it on, and when both helpers are done the card ends in Done." src="docs/img/gif/manager-board.gif">

Mark an agent as a Manager and it starts helpers, who do not have to be of its own kind. The Board keeps the whole family on one card and tells you when a helper asks something. You answer on the card.

## From a task to a pull request

<img alt="A task from words to a pull request. In a New Thread whose chip says New worktree, the words Fix the failing parser test make the worktree fix-the-failing-parser-test, and the Thread goes on in it. An agent changes three files, and the Changes panel lists them. They are committed and pushed, and Create pull request in the Branch view makes pull request #12, which says Ready to merge." src="docs/img/gif/new-task-pr.gif">

A Task is a git Worktree with an agent already in it, so every job has a checkout of its own. Look at what changed, create the pull request and squash it in, without leaving the window.

## Start in two minutes

1. Install a coding agent if you have none, such as Claude Code or Codex. Cursio runs the ones you have and never installs one for you.
2. Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/cursio-dev/cursio/releases), open it and drag **Cursio** onto **Applications**. The first time, macOS stops this alpha because it is not signed yet: [docs/INSTALL.md](docs/INSTALL.md) has the three steps.
3. The first screen shows a mark for each agent Cursio knows, with a dot: green is ready, amber has to sign in, grey is not on your Mac. Press **Continue**.
4. If your agents have worked in folders before, pick one and press **Start**. A Thread opens in it with an agent that is ready, and nothing is sent until you write.
5. Write what you want done. Press ⌘D to open a pane beside it and pick a second agent: now two run side by side.

## Why Cursio

- It is not an agent. It runs the ones you have, and each of them talks to its own provider, as it always did.
- It is not an editor. Cursio reads files, and Open in Editor hands one to Cursor, Zed or VS Code.
- It is not a service. There is no account and no Cursio server, and it sends no analytics and no crash reports.
- It keeps your agents going. What you start lives in a session server, so the programs keep running when you close the window, and opening it again brings them back. Other computers show in the same window over plain `ssh`.

## Download

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/cursio-dev/cursio/releases). You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. The window itself has been looked at on macOS 26; on macOS 15 the checks ran without a window (offscreen).

<!-- intel-dmg -->
A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page. That file is made when someone asks for it. It is put there by hand, after the Apple silicon one, and only once it has been opened on an Intel Mac. When it is there, take it in place of the arm64 one; the rest of this page is the same.

Intel Mac or Windows on ARM? Open an issue on the [Issues page](https://github.com/cursio-dev/cursio/issues). Cursio has not been tried on either, so you would be the first, and how many people ask tells us whether to build for them.

This is an alpha (`0.1.0-alpha.4`) that is not signed with an Apple developer account yet, so macOS stops it once: [docs/INSTALL.md](docs/INSTALL.md) has the checksum and the steps.

The coding agents are not in the app: install the ones you use, and Cursio finds them on your Mac.

On a PC? There is a first build for 64-bit Windows 11, and it has been run on no other Windows. It is unsigned and rough: [On Windows](#on-windows) has the steps and a list of what does not work yet.

## On Windows

There is a first build for 64-bit Windows 11. It is unsigned and it is a rough first look: what does not work yet is listed below. It has been run on Windows 11 and on no other Windows. The program asks for Windows 10 version 1809 or newer, the first with the pseudo-console that a pane runs its shell on, and `cursio doctor` says so when that is missing. Nobody has run it on Windows 10, so 1809 is the lowest version the code allows and not a promise that it works there. A release has a Windows build only when `cursio-<version>-windows-x64.zip` is on its page (the Windows files are put there by hand, after the Mac ones).

1. Take the zip from the [Releases page](https://github.com/cursio-dev/cursio/releases) and check it against its `.sha256` file: in PowerShell, `(Get-FileHash .\cursio-<version>-windows-x64.zip).Hash` is the number that the file holds. Unpack it.
2. Double-click `cursio-launch.exe` (in a terminal, `cursio.cmd` starts it too). The first time, Windows stops it with "Windows protected your PC" (SmartScreen), because the build is not signed: click **More info**, then **Run anyway**. It asks once for each build.
3. Install [Git for Windows](https://git-scm.com/download/win) if you have not: Worktrees and Changes need it, and Cursio says so, with this address, when it starts without it. A Thread of Claude Code, Codex or pi needs [Node.js](https://nodejs.org) too, because it starts the adapter with `node`: when one of them is offered and `node` is not found, the first screen says so, with this address. Nothing else has to be installed to start Cursio (no Visual C++ redistributable, no WebView2). The coding agents are not in the app, as on a Mac.

Cursio keeps its logs in `%LOCALAPPDATA%\cursio\logs`: `window.log` (when the window started, ended or panicked) and `server.log`, and for a crash one file, `crash-<date>-<time>-<number>.txt`, with the version and the first words of the panic and never a path of yours. Nothing is sent anywhere. `cursio doctor` says where they are and what is missing; [release/windows/README.md](release/windows/README.md) says how the zip is made, what a clean PC needs and what was measured.

A Stop that you press ends the commands that the turn started, and a closed pane ends the programs under it. A command that an agent runs for itself ends with Cursio, however Cursio ends. This was tried on one PC with omp, pi, OpenCode and Claude Code, where the command was gone within a second, and otherwise only with stand-in programs. No person has seen it in a real window.

What does not work on Windows yet:

- No person has looked at the window on a PC yet. The caption buttons, dragging, the Windows keys (Ctrl-C and Ctrl-V in a pane), the font of a pane, the taskbar and the picture at 125, 150 and 200 percent are written and tested without a screen, not seen.
- `cursio screen`, `cursio rail`, `cursio --voice` and the shared Codex server (`app-server`) are not there. A shell other than PowerShell, cmd, Git Bash and bash in WSL gets no command blocks, and a picture sent through shared memory is refused.
- The browser of the agents (`cursio browser`, and the browser tools of `cursio mcp`) runs in the Chrome, Edge, Brave, Chromium or Vivaldi that the PC has, with no window of its own unless you ask (`--headed`). It was run on one PC with Edge and with Chrome, from the command line and through MCP: a page opened and read, a picture of it, tabs, and a browser that ended when its host was ended by force. The Browser pane that shows the page in the window has not been seen by a person (it is written and tested without a screen), `--headed` was not tried, and Settings does not list the browsers by name there yet.
- On the one PC that was tried, with the agents installed by npm and a model behind a router of ours, a Thread of omp, pi, OpenCode and Claude Code answered and stopped, and Codex's Thread started and stopped with a made-up model. The cards of Claude Code, Codex, Gemini CLI and OpenCode offer their `npm` line there, and Cursor Agent's card names its page and no line, since no line for it is known to work on Windows. Cursor Agent, Grok and dsh are not set up there, and of Gemini CLI the card knows its `npm` line and nothing else for a PC. The line that an agent's hooks run, the line that starts an agent in a pane, and the `npx.cmd` that npm makes are written for Windows and tested with stand-in programs, not with the agents. The files that tell the state of pi and OpenCode send it through standard output on Windows, and on that PC the two showed no state yet.
- No `cursio` is put on your PATH: run `cursio.cmd`, or add its folder to your PATH. The installer for one person, `release/windows/cursio.iss`, is written and has not been built.
- Updates: when a newer build is out, a card says so. **Update** on it downloads the zip, checks it against the release's checksum and opens it in a folder beside the one that runs; **Restart to update** then opens the new build and closes the window, and nothing restarts by itself. This is written and tested against a stand-in release on the same computer, and has not been tried on a real release. The page of the releases has to be open to Cursio for the card to come, and the steps by hand are in [docs/INSTALL.md](docs/INSTALL.md#7-update).
- Reveal, Open and Open in Editor are written for Windows and tested without a screen, not seen on a PC. Reveal shows the file selected in Explorer. Open gives a file that does not run to the app that Windows has for it, and shows a program, a script or a shortcut as text in Notepad. Open in Editor starts Cursor, Zed or VS Code, found on your PATH.
- Some words still say "this Mac" where a PC is meant (the Changes view, the Computers page, Tailscale's).
- Where Cursio makes a symbolic link, Windows allows it only with Developer Mode on; the tests of those places were not run there.
- PowerShell, cmd, Git Bash and bash in WSL mark their prompts, but cmd cannot say where a command starts or ends. The marks of Git Bash and of WSL are written and tested without those shells, not seen. A line can be lost at the top of a pane that is resized while it prints.
- Taking a custom look away puts its file in the Recycle Bin: written and tested without the Recycle Bin, not seen.
- Nothing on GitHub checks Windows (the Windows job waits for a machine), and the whole test suite has never run to the end on Windows: some tests need Unix and fail there.

## Other systems

Cursio is not for other systems. The window is for macOS, with a first, unsigned build for Windows (On Windows, above); the part without a window, the session server, also runs on Linux.

## What stays on your Mac

Undo all takes a turn's files back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied), so that Undo all can put a `.env` back. A copy stays for as many turns as the store keeps, and `checkpoints = false` in the config turns them off.

By itself, Cursio asks the network for three things. The first is which versions of Cursio and of your agents are newest, once a day, with no version number of yours and no account in the request. The second is the small adapter that a Thread of Claude Code, Codex or pi speaks through, which Cursio puts on your Mac from npm. The third is a list of agent versions known not to work. Cursio never installs or replaces itself. Settings, About, **Look for updates** turns the first one off. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included.

## Read on

- [I want to start](docs/GUIDE.md): the guide, task by task.
- [I want my agents to tell me, and to use Cursio](docs/agents.md): how each agent is connected, and what Cursio changes for it.
- [I want to script it](docs/scripts.md): `cursio run`, and driving the window from a file.
- [I want it on another computer](docs/remote.md): a Mac mini or a Linux server in the same window.
- [I want the exact keys and settings](docs/REFERENCE.md): the command line, the settings and the shortcuts.
- [I want to build it or help](docs/README.md): the other pages of `docs/`.

## Build it

You need a Mac and Rust 1.99.1 or newer.

```sh
git clone https://github.com/cursio-dev/cursio.git
cd cursio
./bundle.sh
open target/Cursio.app
```

`./bundle.sh` builds the release binary and wraps it as `target/Cursio.app`. With the two Linux Rust targets added (`rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`) it also builds the programs that "Install there" puts on a Linux server; `CURSIO_LINUX=0 ./bundle.sh` leaves them out. `CURSIO_MAC_ARCH=x86_64 ./bundle.sh`, with `rustup target add x86_64-apple-darwin` done first, makes the app for a Mac with an Intel processor, and stops if the program it made is not for that processor. [docs/REFERENCE.md](docs/REFERENCE.md#working-on-the-code) says how the code builds three ways and how it is tested.

## When something is wrong

```sh
cursio doctor
cursio report
```

`cursio doctor` says what is set up for Cursio and what is not; it changes nothing. `cursio report` writes a file for you to read, with the secrets taken out, and sends nothing: you send it yourself, if you want to. Found a fault? Open an issue on the [Issues page](https://github.com/cursio-dev/cursio/issues) and attach that file after you have read it. A security problem is not for a public issue: [SECURITY.md](SECURITY.md) says where to send it.

## Licence

Cursio is dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option, as `Cargo.toml` says (`MIT OR Apache-2.0`). The licences of the software inside the app are in `THIRD-PARTY-LICENSES.txt`, which is on the release page and inside the app; [NOTICES.md](NOTICES.md) says more, including whose names and logos are shown and why.

The app icon and the corner creature were made by the author of Cursio and are covered by the same licence as the code.
