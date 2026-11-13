# Cursio

Cursio is a Mac terminal for coding agents that works as a multiplexer: run several agents side by side, see which one needs you, answer it from the rail, switch an agent between its own screen and a Thread with one click, orchestrate agents with a Manager and a Board, and give each Task a Worktree of its own.

<img alt="Three panes side by side: claude is working, codex asks to run a command and says Needs you, gemini is done. The rail at the edge of the screen has a circle for each agent, and its marks change with them." src="docs/img/gif/hero.gif">

[Download](#download) · [Guide](docs/GUIDE.md) · [Reference](docs/REFERENCE.md)

## Run agents side by side

A tab holds one or more panes: ⌘T opens a tab, ⌘D splits the pane to the right and ⇧⌘D splits it down. The palette (⌘P) lists the coding agents that are installed and starts one in a new tab, or beside the current pane with ⌘Return. Cursio knows by name Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp, pi, Grok and dsh, and others such as Aider, Amp and Droid, and a program of yours is an agent too: `[[agents]]` in the config names it.

## See who needs you, and answer from the rail

<img alt="Two agents wait for you, and the rail has a card for each. The first is answered with a click on one of its choices, which is held for a moment so that it can be taken back; the second is answered by writing in its field. Both go on working." src="docs/img/gif/rail-reply.gif">

Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you. When Cursio is behind other windows, a small pill at the edge of the screen, the rail, has a circle for each agent that runs. A click on a circle opens a card with what the agent was asked, what it said, the choices it offers and a field: pick a choice or write the answer there, and it reaches the agent without you going to its pane. Show the Board (⇧⌘\\) puts every tab that has an agent on one screen, in lanes by how it stands: Needs you, Working, and Done with what is to review first.

## A Terminal or a Thread, one click

<img alt="One pane: claude on its own screen after a job; a click on the icon in the pane's head makes it a Thread of the same conversation, with its rows, its answer and the model Sonnet 4.5 under the field; a click on the icon again brings the agent's own screen back." src="docs/img/gif/terminal-thread.gif">

A pane is a Terminal, which is the agent's own screen, or a Thread, which Cursio draws: what the agent reads, edits and runs as rows, its questions as cards with Allow and Reject, and at the end of a turn what changed, with Review, Undo all and Keep all. The key ⌃⌘T switches between the two (so do a line of the palette, a line of the pane's `...` menu and the icon of the pane's head, Show Thread or Show Terminal, which the calm head leaves out until Customize view turns it on), and the agent goes back to the session it is in, so what was said is there. *New Thread* in the palette (⌥⌘N) starts a Thread.

Undo all works from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied), so that Undo all can put a `.env` back, and a copy stays for as many turns as the store keeps (`checkpoints = false` in the config turns them off).

## Orchestrate with a Manager and a Board

An agent you mark as a Manager can start helpers, and the Board shows what needs you, what runs, what is ready to review and what is done.

<img alt="A Manager Thread starts two helpers that open beside it in the tab. One helper asks to run a command: on the Board the family's card is in Needs you with the answers Allow once, Always allow and Reject. Allow once moves the card to Running, and when both helpers are done it ends in Done." src="docs/img/gif/manager-board.gif">

A Manager starts helpers with `cursio agent start`; the first two open beside it in the same tab and the rest open as tabs of their own, and the Board keeps the whole family on one card that waits in Needs you while a helper asks (you answer on the card), then runs, then lands in Done.

## A Task is a Worktree, up to the pull request

A Task is a git Worktree with an agent started in it, so each Task has a checkout of its own, and the Branch view takes its branch to a pull request and its squash merge.

<img alt="A New task card with the words Fix the failing parser test and the Worktree named fix-parser. Start task opens a tab in ~/projects/alpha-worktrees/fix-parser where an agent changes three files; the Changes panel lists them, they are committed and pushed, and Create pull request in the Branch view makes pull request #12, which says Ready to merge." src="docs/img/gif/new-task-pr.gif">

New Task opens a Thread with the chip over its field on New worktree: the first message makes a Worktree on a branch of its own and the Thread goes on in it; the Changes panel commits and pushes what the agent changed, and the Branch view makes the pull request and says when it is ready to merge.

## Find anything

<img alt="The one search with the word notes finds a tab, commands that were run, files and a session, and Return goes to the notes tab. The Sessions panel lists the sessions that agents had in the project; the menu of the first row has Open as Thread, and the session opens in a tab of its own with what was said in it." src="docs/img/gif/find-anything.gif">

The one search (⌘P) finds a tab, a command that was run, a file or a session by a word of it and Return goes to the first row, and the Sessions panel lists what agents did in the project, where the menu of a row opens a session again as a Thread.

## Download

Take `Cursio-<version>-arm64.dmg` from the [Releases page](https://github.com/cursio-dev/cursio/releases). You need a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. The window itself has been looked at on macOS 26; on macOS 15 the checks ran without a window (offscreen).

<!-- intel-dmg -->
A release has a build for Macs with an Intel processor only when `Cursio-<version>-x86_64.dmg` is on its page. That file is made when someone asks for it and is put there by hand, after the Apple silicon one, and only once it has been opened on an Intel Mac; when it is there, take it in place of the arm64 one and the rest of this page is the same.

This is an alpha (`0.1.0-alpha.4`) and it is not signed with an Apple developer account yet, so macOS stops it the first time and you allow it once. [docs/INSTALL.md](docs/INSTALL.md) has the checksum, the steps, what macOS asks for later, and how to take Cursio off again.

The coding agents are not in the app. Install the ones you use, such as Claude Code or Codex; Cursio finds them on your Mac.

## On Windows

There is a first build for 64-bit Windows 10 (version 1809 or newer) and Windows 11. It is unsigned and it is a rough first look: what does not work yet is listed below. A release has a Windows build only when `cursio-<version>-windows-x64.zip` is on its page (the Windows files are put there by hand, after the Mac ones).

1. Take the zip from the [Releases page](https://github.com/cursio-dev/cursio/releases) and check it against its `.sha256` file: in PowerShell, `(Get-FileHash .\cursio-<version>-windows-x64.zip).Hash` is the number that the file holds. Unpack it.
2. Double-click `cursio-launch.exe` (in a terminal, `cursio.cmd` starts it too). The first time, Windows stops it with "Windows protected your PC" (SmartScreen), because the build is not signed: click **More info**, then **Run anyway**. It asks once for each build.
3. Install [Git for Windows](https://git-scm.com/download/win) if you have not: Worktrees and Changes need it, and Cursio says so, with this address, when it starts without it. A Thread of Claude Code, Codex or pi needs [Node.js](https://nodejs.org) too, because it starts the adapter with `node`: when one of them is offered and `node` is not found, the first screen says so, with this address. Nothing else has to be installed to start Cursio (no Visual C++ redistributable, no WebView2). The coding agents are not in the app, as on a Mac.

Cursio keeps its logs in `%LOCALAPPDATA%\cursio\logs`: `window.log` (when the window started, ended or panicked) and `server.log`, and for a crash one file, `crash-<date>-<time>-<number>.txt`, with the version and the first words of the panic and never a path of yours. Nothing is sent anywhere. `cursio doctor` says where they are and what is missing; [release/windows/README.md](release/windows/README.md) says how the zip is made, what a clean PC needs and what was measured.

A Stop that you press ends the commands that the turn started, a closed pane ends the programs under it, and a command that an agent runs for itself is ended with Cursio however Cursio ends: the Stop was tried on one PC with omp, pi, OpenCode and Claude Code (the command was gone within a second), the rest with stand-in programs, and no person has seen it in a real window.

What does not work on Windows yet:

- The window has not been looked at by a person on a PC: the caption buttons, dragging, the Windows keys (Ctrl-C and Ctrl-V in a pane), the font of a pane, the taskbar and the picture at 125, 150 and 200 percent are written and tested without a screen, not seen.
- `cursio screen`, `cursio rail`, `cursio --voice` and the shared Codex server (`app-server`) are not there. A shell other than PowerShell, cmd, Git Bash and bash in WSL gets no command blocks, and a picture sent through shared memory is refused.
- The browser of the agents (`cursio browser`, and the browser tools of `cursio mcp`) runs in the Chrome, Edge, Brave, Chromium or Vivaldi that the PC has, with no window of its own unless you ask (`--headed`). It was run on one PC with Edge and with Chrome, from the command line and through MCP: a page opened and read, a picture of it, tabs, and a browser that ended when its host was ended by force. The Browser pane that shows the page in the window has not been seen by a person (it is written and tested without a screen), `--headed` was not tried, and Settings does not list the browsers by name there yet.
- On the one PC that was tried, with the agents installed by npm and a model behind a router of ours, a Thread of omp, pi, OpenCode and Claude Code answered and stopped, and Codex's Thread started and stopped with a made-up model. The cards of Claude Code, Codex and OpenCode offer their `npm` line there, and Cursor Agent's card names its page and no line, since no line for it is known to work on Windows; Cursor Agent, Gemini, Grok and dsh are not set up there. The line that an agent's hooks run, the line that starts an agent in a pane, and the `npx.cmd` that npm makes are written for Windows and tested with stand-in programs, not with the agents. The files that tell the state of pi and OpenCode send it through standard output on Windows, and on that PC the two showed no state yet.
- No `cursio` is put on your PATH: run `cursio.cmd`, or add its folder to your PATH. The installer for one person, `release/windows/cursio.iss`, is written and has not been built.
- Updates: when a newer build is out, a card says so. **Update** on it downloads the zip, checks it against the release's checksum and opens it in a folder beside the one that runs; **Restart to update** then opens the new build and closes the window, and nothing restarts by itself. This is written and tested against a stand-in release on the same computer, and has not been tried on a real release: the page of the releases has to be open to Cursio for the card to come, and the steps by hand are in [docs/INSTALL.md](docs/INSTALL.md#7-update).
- Reveal, Open and Open in Editor are written for Windows and tested without a screen, not seen on a PC: Reveal shows the file selected in Explorer, Open gives a file that does not run to the app that Windows has for it and shows a program, a script or a shortcut as text in Notepad, and Open in Editor starts Cursor, Zed or VS Code, found on your PATH.
- Some words still say "this Mac" where a PC is meant (the Changes view, the Computers page, Tailscale's).
- Where Cursio makes a symbolic link, Windows allows it only with Developer Mode on; the tests of those places were not run there.
- PowerShell, cmd, Git Bash and bash in WSL mark their prompts, but cmd cannot say where a command starts or ends, and the marks of Git Bash and of WSL are written and tested without those shells, not seen; a line can be lost at the top of a pane that is resized while it prints.
- Taking a custom look away puts its file in the Recycle Bin: written and tested without the Recycle Bin, not seen.
- Nothing on GitHub checks Windows (the Windows job waits for a machine), and the whole test suite has never run to the end on Windows: some tests need Unix and fail there.

## It keeps running

What you start lives in a session server, so the programs keep running when the window is closed, and opening it again brings them back. Other Computers show in the same window over plain `ssh`.

## A command line, for people and for agents

`cursio` is also its own command line. `cursio ps`, `cursio send`, `cursio read`, `cursio wait` and `cursio answer` drive the panes; `cursio git`, `cursio worktree` and `cursio checkpoint` have a command line of their own; `cursio mcp` gives any agent that speaks the Model Context Protocol the panes and a browser as tools. Automations start an agent or a command by themselves, on a time or on an event.

## What it is not

- Not an editor or an IDE. Cursio reads files; Open in Editor hands one to Cursor, Zed or VS Code.
- Not a hosted service. There is no account and no Cursio server, and Cursio sends no analytics and no crash reports. Once a day, when it starts (and when you press Check for Updates), it asks which versions of Cursio and of the agents you have installed are the newest, with no version number of yours and no account in the request; that look installs nothing. When a newer Cursio is out, Cursio also downloads that release's disk image from GitHub in the background, checks it against the release's checksum and keeps it in its own folder for you to open: it never installs or replaces itself (on Windows it is the zip, and **Update** on the card opens it beside the build that runs when you press it). Settings, About, Look for updates turns the look off, and Download updates turns off the download alone. For Claude Code, Codex and pi, Cursio also puts a small adapter from npm on your Mac once, at the version Cursio names, and never looks for a newer one. [docs/INSTALL.md, section 6](docs/INSTALL.md#6-what-leaves-your-mac) lists everything that leaves your Mac, the programs you already have included (the agents, `npm`, `gh`, `git`, `ssh`, `curl`).
- Not the agents. Cursio does not install them (an agent's Update types the agent's own update line into a new tab and waits for you to press Return, unless you switch on the setting that presses it for you, and then says whether the agent's version changed), and each agent talks to its own provider as it always did.
- Not for other systems. The window is for macOS, with a first, unsigned build for Windows (On Windows, above); the part without a window, the session server, also runs on Linux.

## Build it

You need a Mac and Rust 1.99.1 or newer.

```sh
git clone https://github.com/cursio-dev/cursio.git
cd cursio
./bundle.sh
open target/Cursio.app
```

`./bundle.sh` builds the release binary and wraps it as `target/Cursio.app`; with the two Linux Rust targets added (`rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`) it also builds the programs that "Install there" puts on a Linux server (`CURSIO_LINUX=0 ./bundle.sh` leaves them out). `CURSIO_MAC_ARCH=x86_64 ./bundle.sh`, with `rustup target add x86_64-apple-darwin` done first, makes the app for a Mac with an Intel processor, and stops if the program it made is not for that processor. [docs/REFERENCE.md](docs/REFERENCE.md#working-on-the-code) says how the crate builds three ways and how it is tested.

## When something is wrong

```sh
cursio doctor
cursio report
```

`cursio doctor` says what is set up for Cursio and what is not; it changes nothing. `cursio report` writes a file for you to read, with the secrets taken out, and sends nothing: you send it yourself, if you want to. Found a fault? Open an issue on the [Issues page](https://github.com/cursio-dev/cursio/issues) and attach that file after you have read it. A security problem is not for a public issue: [SECURITY.md](SECURITY.md) says where to send it.

## Licence

Cursio is dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option, as `Cargo.toml` says (`MIT OR Apache-2.0`). The licences of the software inside the app are in `THIRD-PARTY-LICENSES.txt`, which is on the release page and inside the app; [NOTICES.md](NOTICES.md) says more, including whose names and logos are shown and why.

The app icon and the corner creature were made by the author of Cursio and are covered by the same licence as the code.
