# Cursio

Cursio is a terminal workspace for coding agents, written in Rust on [GPUI](https://www.gpui.rs) (through `gpui-kit`). It is
made for macOS first. You run Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, pi, omp, or any agent that speaks the
Agent Client Protocol, each in a tab of its own, and Cursio tells you which of them is working, which waits for you, and which
is done, without you reading the screens. The programs run in a session server that outlives the window: close the window
and they keep running; open it and they are back.

It is also its own command line (`cursio hooks`, `cursio git`, `cursio worktree`, `cursio mcp`, ...), so that scripts and the
agents themselves can drive what the window shows.

## What it is, and what it is not

- A terminal (the emulator is `alacritty_terminal`), with tabs, splits, a command palette, search, history, a sessions panel,
  a files tree and a changes list beside the panes.
- A cockpit for agents: a rail that shows every agent's state, a card to answer one without going to its tab, a thread view for
  agents that speak ACP, one library of prompts, skills and MCP servers for all of them, and tools (panes, browser, screen) that
  agents can use through MCP.
- Computers other than this one: the panes of a Mac mini or a Linux box are in the same window, over plain `ssh`.
- It is not an editor, an IDE or a hosted service. Nothing is sent anywhere by Cursio itself; the agents talk to their own
  providers as they always did.
- It is not a replacement for the agents. It does not install them (it shows the command), and it never runs an agent you
  did not ask for.
- The window is macOS only. The part without a window (the session server) runs on Linux too.

## Pictures

They are drawn by the scripted app ([docs/scripts.md](docs/scripts.md)), in a throwaway home, so that nothing of anyone's own is
in them. A picture that is only a frame and a cross has not been drawn yet.

![The window: tabs, panes, and the rail](docs/img/window.png)

![A thread with an agent that speaks ACP](docs/img/chat.png)

![The rail: every agent and how it stands](docs/img/rail.png)

![Show All Tabs: every tab as a live miniature](docs/img/overview.png)

![Settings](docs/img/settings.png)

![Import from another terminal](docs/img/import.png)

## Install

You need a Mac (the app) and Rust 1.95 or newer. There is no package yet: build it.

```sh
git clone <this repository> cursio && cd cursio
./bundle.sh
open target/Cursio.app
```

`./bundle.sh` builds the release binary and wraps it as `target/Cursio.app`, so that macOS shows the right name in the menu bar
and the Dock. It also builds, when the two Rust targets are there (`rustup target add x86_64-unknown-linux-musl
aarch64-unknown-linux-musl`), the programs that "Install there" puts on a Linux server. `CURSIO_LINUX=0 ./bundle.sh` leaves them
out. `./sign-dev.sh` makes the certificate that signs your own builds, so that macOS keeps what you allowed (screen, microphone,
speech) from one build to the next.

The crate builds three ways, and each has its own cache, so give each its own `--target-dir` when you alternate:

| Shape | Command | What it is |
| --- | --- | --- |
| default (`gui`) | `cargo build --locked --release` | the app |
| headless | `cargo build --locked --release --no-default-features` | only the session server, which a window on another computer talks to; runs on remote Linux computers |
| offscreen | `cargo build --locked --release --features offscreen` | the app plus PNG rendering and test support; scripts run on this one |

Always `--locked --release`: the dependencies are only worth building optimised.

## First run

The first time, a welcome opens over the window with three steps, each of which can be skipped:

1. **Your agents.** The coding agents found on this Mac, how each one stands (found, needs sign-in, ready) and one button each:
   Install shows the command and copies it (Cursio never runs an installer), Sign in goes to a tab of its own, Set up status shows
   what would change in the agent's settings and changes it only when you agree. Take out puts it back.
2. **Your first tab.** A folder and an agent to start in it.
3. **From anywhere.** The keys that work whatever you are doing (show the window, answer an agent, dictation, point at the
   screen).

When another terminal (Ghostty, WezTerm, iTerm2, Alacritty, Terminal.app) left its settings on this Mac, there is a step
between the first and the second: **Bring your look along**. It lists the terminals by their files being there and reads nothing
until you click one (see "Bring your look from another terminal" below).

The welcome comes back from the palette (`Set Up Agents`) and from the settings. `cursio doctor` says, at any time, what is set
up for Cursio and what is not.

## Agents, and how each one is connected

An agent says how it is in one of three ways, and Cursio guesses from the silence of its output when it is told nothing.

| Way | Which agents | How |
| --- | --- | --- |
| Hooks | Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, pi, OpenCode | `cursio hooks install [AGENT]` puts a few lines in the agent's own settings, keeping what was there and a copy beside it |
| ACP | any agent that speaks the Agent Client Protocol | `cursio acp -- AGENT...` is a thread in a pane, with its tab and its place on the rail |
| Itself | omp | it says how it is by itself, nothing to install; with `tsp_agents` it can also describe its screen (the Tern Surface Protocol, off by default) |

[docs/agents.md](docs/agents.md) has each one: what is changed, what is read, and how to take it back.

## Command line

`cursio` with no word opens the window. The verbs are below; each one has `--help`. `cursio completions install` puts the
completions of the whole command line where your shell looks.

| Verb | What it does |
| --- | --- |
| `cursio status` | say how the agent in this pane is |
| `cursio hooks` | how to have Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, pi or OpenCode say it by themselves |
| `cursio statusline` | what the status line of Claude Code runs: reads what Claude Code says on standard input, keeps the limits, prints a short line |
| `cursio acp` | talk with an agent that speaks the Agent Client Protocol |
| `cursio doctor` | what is set up for Cursio and what is not, and what to run for the rest |
| `cursio browser` | a browser of its own for agents |
| `cursio mcp` | Cursio's panes and browser as tools for any agent that speaks the Model Context Protocol |
| `cursio screen` | look at windows and use the mouse and keyboard, as a person would, where macOS has been told to allow it |
| `cursio git` | what a person does with git before the work leaves this computer, and the pull request of the branch through gh |
| `cursio project` | the folders and files of the project that a pane is in, and the text of one |
| `cursio checkpoint` | the files of a project as they were at the start and the end of each turn of an agent, what a turn changed, and a turn's edits taken back |
| `cursio schedule` | automations: runs that start by themselves, on a time or an event, kept by the session server |
| `cursio tmux` | a session of tmux as tabs, one for each of its windows; closing the tabs lets go of the session, which goes on where it is |
| `cursio library` | one library of prompts, skills and MCP servers for every agent |
| `cursio sessions` | the sessions that agents had before, a project's or all of Codex's, newest first |
| `cursio account` | named account profiles and quota status for Claude Code, Codex, Cursor Agent, OpenCode and omp |
| `cursio manager` | the team presets (`presets`), and the seats of one (`plan NAME`; it starts nothing) |
| `cursio rail` | what the rail's windows are as the system has them |
| `cursio completions` | the completions of this whole command line for your shell, printed, or put where the shell looks |
| `cursio report` | a file to read, and to send yourself if you want |
| `cursio import` | bring along what you set up in another terminal |
| `cursio worktree` | a task is a git worktree and an agent in it: make one, list them, and take one away when nothing would be lost |
| `cursio ps` | the panes, and how the agents in them are |
| `cursio whoami` | which pane this is, its parent and children, and what is left of the caps |
| `cursio spawn` | start a pane (prints its number) |
| `cursio read` | what a pane shows (with `-n`, its last lines) |
| `cursio send` | type text into a pane and press Return |
| `cursio keys` | press keys: enter esc tab up down left right backspace space ctrl-c alt-x f1 |
| `cursio answer` | what the agent in a pane is asking |
| `cursio wait` | wait until the agent is done, waiting for you or has failed |
| `cursio name` | name a pane, or take its name away |
| `cursio close` | end a pane |
| `cursio tab` | open one tab with a pane for each command (`new`), list tab groups (`ls`), or end one (`close`) |
| `cursio agent` | start an agent in a new pane and give it work (`start`), or give work to the agent in a pane (`prompt`) |
| `cursio rig` | agents started together (the [[rig]] tables of the config file) |
| `cursio plugin` | plugins kept by the session server: list, enable, disable, reload, logs and doctor |

And the flags that are not verbs: `cursio --safe`, `--list`, `--kill-server`, `--daemon`, `--stdio`, `--far`, `--version`,
`--build` and `--voice`. `cursio --help` has everything, with each verb's options.

## Settings

The window's settings are on `⌘,` and write `~/.config/cursio/config.toml`, keeping your comments; what you change by hand
there is taken up within a second. A new config file lists every key, commented out, at its default, most with a comment that
says what it does. The keys that stand alone:

| Key | Default | What it does |
| --- | --- | --- |
| `theme` | `"auto"` | "auto" follows the system |
| `glass` | `false` | Whether the desktop shows faintly through the window, blurred (macOS) |
| `ui_scale` | `100` | How big the interface is, in per cent: 85 to 140, in steps of 5 |
| `density` | `"comfortable"` | "comfortable" or "compact": how tall the rows of the lists are (the sessions, the files, the changes, the tabs of the sidebar, the palette and the settings) |
| `builtin_agents` | `true` | The command palette (Shift-Command-P) starts coding agents in a new tab, or beside the current pane with Command-Return |

The rest are in tables of their own; a table is a section of the file (`[font]`), and a table in double brackets can be there
more than once (`[[machine]]`):

| Section | Keys | What it is for |
| --- | --- | --- |
| `[font]` | `family`, `size`, `fallback`, `ligatures`, `line_height`, `weight` | The font of the panes |
| `[terminal]` | `scrollback`, `option_as_meta`, `visual_bell`, `copy_on_select`, `history_at_once`, `history_file`, `suggest`, `tab_menu`, `shell_integration`, `command_blocks`, `notify_commands`, `scrollback_saved` | What a pane does: its history, the Option key, the bell, copy on select, zsh's history, suggestions, the Tab menu, shell integration, command blocks |
| `[window]` | `width`, `height` | The size the window opens at |
| `[hotkey]` | `enabled`, `key`, `style`, `height`, `hide_on_blur`, `over_fullscreen` | A key that shows Cursio from anywhere, and hides it again |
| `[menubar]` | `icon` | An icon in the menu bar |
| `[notifications]` | `enabled`, `bell`, `programs`, `finished_after`, `agent_idle` | Cursio speaks up through the system when something happens while you are somewhere else |
| `[voice]` | `enabled`, `key`, `mode`, `language`, `send`, `on_device` | Dictation. Hold the key, say what you want, let go |
| `[rail]` | `show`, `side`, `undo`, `key`, `outside` | The rail: a slim pill of glass at the edge of the screen with a circle for every coding agent that runs in Cursio, wherever it is |
| `[region]` | `enabled`, `key`, `talk` | Pointing at the screen |
| `[usage]` | `currency`, `claude`, `codex` | What the agents used, in the panel of the sessions |
| `[tools]` | `set`, `agent_programs`, `acp_agents`, `own_screen_agents`, `chat_tools`, `diff_view`, `diff_kit`, `browser_panel`, `checkpoints`, `checkpoints_max_files`, `checkpoints_max_mib`, `tsp_agents`, `project_roots`, `worktree_dir`, `next_waiting`, `rail_everywhere`, `editor` | What Cursio's tools may do for an agent that is given them (Settings, Agents, or `cursio mcp install AGENT`) |
| `[[agents]]` | `name`, `command` | Your own agents, or a known one started differently |
| `[[machine]]` | `name`, `host`, `command`, `ssh_args`, `watch` | Other computers, over ssh |
| `[[forward]]` | `machine`, `local`, `remote`, `label` | A port of that computer made a port of this one (over its own ssh, which is ended with the computer's tab), so that http://localhost:3000 here is what listens on 3000 there |
| `[[rig]]` | `name`, `cwd` | Rigs: agents that are started together with `cursio rig up review`, and ended together with `cursio rig down review` |
| `[[rig.seat]]` | `name`, `run`, `prompt`, `worktree` | One agent of a rig (a `[[rig]]` has as many as it needs) |
| `[[schedule]]` | `name`, `when`, `rig`, `prompt`, `on_overlap`, `max_minutes`, `enabled` | Automations: a rig that starts by itself, on a time or on an event |

## Shortcuts

**Windows and tabs**

| Action | Keys |
| --- | --- |
| New tab | ⌘T |
| Close pane | ⌘W |
| Close tab | ⇧⌘W |
| Reopen closed tab | ⇧⌘T |
| Pin tab | ⌥⌘P |
| Next tab | ⇧⌘] or ⌃Tab |
| Previous tab | ⇧⌘[ or ⌃⇧Tab |
| Show All Tabs | ⇧⌘\ |
| Minimize | ⌘M |
| Quit | ⌘Q |
| Quit and end the sessions | ⌥⌘Q |

**Panes**

| Action | Keys |
| --- | --- |
| Split right | ⌘D |
| Split down | ⇧⌘D |
| Next pane | ⌘] |
| Previous pane | ⌘[ |
| Pane left, right, up, down | ⌥⌘ and an arrow |
| Equalize panes | ⌃⌘= |

**Find and go**

| Action | Keys |
| --- | --- |
| Command palette, the one search | ⌘P or ⇧⌘P |
| Projects | ⌘O |
| Tabs | ⇧⌘O |
| Sessions | ⇧⌘S |
| Files panel | ⌘B |
| Find a file | ⇧⌘B |
| Find in the pane | ⌘F |
| Next and previous match | ⌘G, ⇧⌘G |
| History | ⌘R |
| Ask an agent | ⇧⌘A |
| Next tab where an agent waits | ⌘J |
| Next and previous computer | ⌃⌘] and ⌃⌘[ |
| Settings | ⌘, |

**In a pane**

| Action | Keys |
| --- | --- |
| Copy, paste, select all | ⌘C, ⌘V, ⌘A |
| Clear the screen | ⌘K |
| Previous and next prompt | ⌘↑ and ⌘↓ |
| Select the last output | ⇧⌘↑ |
| Copy the last output | ⇧⌘C |
| Select the output of a block | ⇧⌘↓ |

**Size and look**

| Action | Keys |
| --- | --- |
| Text bigger, smaller, back to its size | ⌘=, ⌘-, ⌘0 |
| Interface bigger, smaller, back to 100% | ⌥⌘=, ⌥⌘-, ⌥⌘0 |
| Light and dark | ⇧⌘L |

The keys that work from anywhere (show the window, answer agents, dictation, point at the screen) are in `[hotkey]`, `[rail]`,
`[voice]` and `[region]` of the config.

## Other computers

Cursio reaches another computer by running `cursio --stdio` there over `ssh`; nothing but `ssh` is needed between the two, and
`ssh` does the login with your keys and settings. A computer that drops comes back by itself. [docs/remote.md](docs/remote.md)
has how to add one (Settings, Computers, or `[[machine]]` in the config), how "Install there" works, forwarded ports, and what
`--machine NAME` does to the commands of the command line.

## Tools for agents (MCP)

`cursio mcp` is a Model Context Protocol server: the panes, the browser and (when macOS lets it) the screen as tools for any
agent that speaks MCP. `cursio mcp install` adds it to the agents' own lists, `cursio mcp tools` lists the tools, and
`--read-only` leaves out every tool that types into a pane. A thread in the window can be given the same tools with `chat_tools`
in `[tools]`. What an agent may do through them is the same as what the command line does, and the tools that would type into,
answer or end the agent's own pane are refused.

## Bring your look from another terminal

Settings, Appearance, "Import from another terminal..." (or the welcome step, or `cursio import`) brings along, from Ghostty,
WezTerm, iTerm2, Alacritty or Terminal.app, the font and its size, the colours, how much is kept above the screen, the Option
key and copy on select. The colours become a look of Cursio's own, called "Imported: ...", chosen at once, kept as a file in
`schemes/` beside the config. What does not come (the cursor's shape, the shell, key bindings, window opacity) is listed with the
reason. Before anything is written the config is copied to `config.toml.cursio-backup-TIME`, and Undo import puts it back.

```sh
cursio import
cursio import --from ghostty --dry-run
cursio import --from ghostty
cursio import --undo
```

Nothing is read until you name the terminal. A WezTerm file is read as text and never run. The files of another terminal are
only read, never changed.

## When something is wrong

```sh
cursio doctor
cursio report
```

`cursio doctor` says what is set up and what is not, and what to run for the rest; it changes nothing. `cursio report` writes a
zip you can read and send yourself if you want to: the version, your config without its keys and passwords, what doctor says,
the end of the logs and the names and states of the panes. Nothing is sent. The palette has both (`Check Setup`,
`Report a Problem`).

## How it is put together

One crate, about 135,000 lines, that is also its own command line (`fn main` is in `src/main.rs`).

- `src/workspace.rs` and `src/workspace/`: the window's model, the rail, bars, panes, palette, the two panels beside the panes
  (`card`), tabs, settings, the sidebar, the overview, the looks.
- `src/shell.rs`: the window, hosting the settings, the welcome and the import dialog over it.
- `src/chat_ui.rs`, `src/chat_states.rs`: the thread view; `src/acp.rs` and `src/acp/`: the Agent Client Protocol client.
- `src/settings_ui.rs`, `src/welcome_ui.rs`, `src/import_ui.rs`, `src/controls.rs`: the settings window, the welcome, the import
  dialog and the controls they share.
- `src/server.rs`, `src/session.rs`, `src/remote.rs`, `src/stdio.rs`: the session server that keeps the programs, the client of
  it, and the way to other computers.
- `src/hooks.rs`, `src/tsp.rs`, `src/mcp.rs`: how agents say how they are, and the tools they are given.
- `src/config.rs`, `src/config_edit.rs`, `src/import.rs`, `src/theme.rs`, `src/theme/`: the config and its writer, the import of
  other terminals' settings, the looks.
- `src/gitops.rs`, `src/worktree.rs`, `src/checkpoint.rs`, `src/scheduler.rs`: backends with a command line of their own.
- `src/harness.rs`: the scripts that drive the offscreen app ([docs/scripts.md](docs/scripts.md)).

## Contributing

The loop, tight to wide (`import` stands for the name of what you touched):

```sh
cargo check --locked --release --features offscreen
cargo test --locked --release --features offscreen import
cargo check --locked --release --no-default-features
cargo clippy --locked --release --all-targets --features offscreen -- -D warnings
```

Each shape caches on its own: give the headless one its own `--target-dir`. A change that crosses a `cfg(feature = "gui")`
boundary is checked in the headless shape too.

Never run `cargo fmt`: the code is not rustfmt-formatted (lines run to about 120). Doc comments are plain English and say why;
no emoji, no commented-out code. Tests sit beside the code. Logic gets a unit test; interface behaviour gets a script
([docs/scripts.md](docs/scripts.md)).

## Licence

Cursio is dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option, as `Cargo.toml`
says (`MIT OR Apache-2.0`).
