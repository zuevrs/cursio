# Your agents, and how each one is connected

Cursio shows how every agent stands (working, waiting for you, done, failed) and lets you answer one without going to its tab. For that, the agent has to say how it is. There are three ways. A program that uses none of them still gets a tab, and Cursio guesses from the silence of its output.

To see what is set up for each agent, run these two commands. They change nothing:

```sh
cursio doctor
cursio hooks look
```

## The thirteen agents, one by one

These are the agents that Cursio has a card for, and what each card says.

| Agent | Program | Opens as | Hooks go in | Sessions come from | Signs in with |
| --- | --- | --- | --- | --- | --- |
| Claude Code | `claude` | Thread | `settings.json` in `~/.claude` | its files in `~/.claude/projects` | `claude auth login` |
| Codex | `codex` | Thread | `hooks.json` in `~/.codex`, and the trust in `config.toml` | its files in `~/.codex/sessions` | `codex login` |
| omp | `omp` | Thread | none: it says how it is by itself | its files in `~/.omp/agent/sessions` | `omp` |
| pi | `pi` | Thread | `cursio.ts` in `~/.pi/agent/extensions` | its files in `~/.pi/agent/sessions` | `pi` |
| Cursor Agent | `cursor-agent` | Thread | `hooks.json` in `~/.cursor` | the agent, asked | `cursor-agent login` |
| OpenCode | `opencode` | Thread | `cursio.js` in `~/.config/opencode/plugins`; OpenCode 2 gets a folder named `cursio` there instead, with `index.js` and `tui.js` in it | the agent, asked | `opencode auth login` |
| Gemini CLI | `gemini` | Thread | `settings.json` in `~/.gemini` | the agent, asked | `gemini` |
| Grok Build | `grok` | Thread | `hooks/cursio.json` in `~/.grok` | the agent, asked | `grok login` |
| dsh | `dsh` | Thread | a plugin in its patch file `cordis.patch.yml` | the agent, asked | `dsh` |
| Droid | `droid` | Thread | `hooks.json` in `~/.factory` | the agent, asked | `droid` |
| Hermes Agent | `hermes` | Thread | `config.yaml` in `~/.hermes` | the agent, asked | `hermes acp --setup` |
| Antigravity | `agy` | Thread | `hooks.json` in `~/.gemini/config` | the agent, asked | `agy` |
| Devin | `devin` | Thread | `config.json` in `~/.config/devin` | the agent, asked | `devin auth login` |

*Opens as* is where the new tab's page, the palette, the list of sessions and the one search open the agent: every agent opens as a Thread until you pick *Terminal* in the *Opens as* choice on the agent's page in Settings, Agents (the sections below say more). The choice holds on another computer too, judged by what that computer has: where a Thread needs Node.js and the computer has none, the agent opens in its Terminal and a line says so. The hooks column names the file that `cursio hooks install` writes. Cursio reads the session files of Claude Code, Codex, omp and pi. The others keep their sessions where only they can read them, so Cursio asks each one for the list of its own (`session/list` of the protocol below), in the background, when the Earlier list of the Sessions panel is shown.

Cursio never signs in for you. The last column is the agent's own program, and Settings runs the same line. For Gemini CLI, Grok Build, Antigravity and Devin the page that the sign-in opens ends in a code that you paste in a terminal, so a Thread's *Sign in* runs that line in a terminal of the pane; for the others the Thread asks the agent to sign in, and the page opens in your browser.

## Hooks: Claude Code, Codex, Gemini CLI, Cursor Agent, Grok Build, Droid, Antigravity, Devin, pi, OpenCode, dsh, Hermes Agent

You get the exact state of these agents on their tabs and on the rail, set up with one click. On the first screen, **Continue** sets up the agent you chose for your first Thread and no other. Later, the palette's `Set up agents` shows the screen again for every agent that is here, and `Set up` on the agent's page in Settings, Agents does one. `Take Cursio out of it` on that page puts everything back.

These agents can run a command at the start and end of a turn and when they ask for permission. `cursio hooks install` puts such commands in the agent's own settings; each one runs Cursio's own hook command, which turns the agent's report into one word on the pane (`cursio status` says the same word by hand).

```sh
cursio hooks install claude --dry-run
cursio hooks install claude
cursio hooks status
cursio hooks uninstall claude
```

- `--dry-run` says which file would change and how, and writes nothing.
- What is already in the agent's settings stays where it was, and the file as it was is kept beside it (`settings.json.cursio-backup` for Claude Code, `config.toml.cursio-backup` for Codex). `uninstall` takes out only what `install` put in.
- Codex has to be told to trust the hooks. `install` does it, unless you say `--no-trust`.
- Grok reads its hooks (`~/.grok/hooks/*.json`) only in a folder that you have trusted: in one that is not trusted yet it lists none, so Cursio's hook does not run there. Answer the question that Grok asks the first time it starts in a folder (`Do you trust the contents of this directory?`), or run `/hooks-trust` in it.
- `cursio hooks install claude --usage` has Cursio also run the status line of Claude Code, to show how much of its 5-hour and weekly limits is used in the card and the rail. Yours runs inside it, and `uninstall` puts it back.
- dsh has no hook that runs a command, so `cursio hooks install dsh` adds a small plugin to the patch file that dsh reads (`cordis.patch.yml`), and `uninstall` takes it out again.
- Droid reads `hooks.json` and `settings.json` in its `.factory` folder, and an event in `hooks.json` takes the place of the same event in `settings.json`. Cursio puts its commands in `hooks.json`; where your own `settings.json` already has hooks and `hooks.json` has none for an event, it puts that event's command in `settings.json`, so what you had keeps running.
- Antigravity reads its hooks from `hooks.json` in its `config` folder (`~/.gemini/config`), where each hook has a name of its own. Cursio adds one named `cursio`, leaves yours alone, and `uninstall` takes out only that one. Its hooks were seen at work in a Thread; how they run in a terminal pane is not seen yet.
- Devin keeps its hooks in `config.json` in its own folder (`~/.config/devin`, and `%APPDATA%\devin` on Windows), in the shape that Claude Code's have. Cursio does not make that file: Devin makes it the first time it runs, so start Devin once and then set it up. A `config.json` that has a comment in it is left as it is, because Cursio reads plain JSON. Devin also runs the hooks that are in Claude Code's settings, so Cursio tells one Devin session once, by Devin's own entry, and not a second time by that copy.
- Hermes Agent keeps its hooks in the `hooks:` block of `config.yaml` in its home folder (`~/.hermes`, or where `HERMES_HOME` says). Cursio writes its block there and adds its own pairs of event and command to `shell-hooks-allowlist.json` beside it, because Hermes runs a hook only when that file lists it; Cursio never turns on `hooks_auto_accept` or `--accept-hooks` for you, and `uninstall` takes out only what it put in. The command is the full path of the Cursio that installed it, so after the app is moved, set it up again. Hermes runs a hook in a background gateway, not in the screen's own process, so Cursio finds the pane by the `Session:` line that the screen printed.

Most agents have a variable that moves their settings, and Cursio follows it: `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `CURSOR_CONFIG_DIR`, `OMP_CODING_AGENT_DIR` (omp also reads `PI_CODING_AGENT_DIR`, as pi does), `OPENCODE_CONFIG_DIR`, `GEMINI_CLI_HOME`, `GROK_HOME`, `HERMES_HOME`, `FACTORY_HOME_OVERRIDE` (Gemini CLI's and Droid's name the home folder that holds `.gemini` or `.factory`, not that folder itself). Antigravity and Devin follow none. dsh's card looks in `~/.dsh` only: its `DSH_HOME` moves the sessions and the plugin that Cursio reads, and not its card.

For its hooks, Cursor Agent is the exception. It reads `hooks.json` from the `.cursor` folder of your home folder and from nowhere else, so that is where Cursio puts them, whatever `CURSOR_CONFIG_DIR` says. The variable still moves the rest of what Cursor Agent keeps, its sessions among it.

## ACP: any agent that speaks the Agent Client Protocol

You get an agent as a Thread in a pane instead of a terminal screen, with its tab and its place on the rail. It keeps running when the window is closed, and it may be on another computer. This works for Gemini CLI, Cursor Agent, OpenCode and others that speak ACP. The pane's program is `cursio acp`, which starts the agent and speaks to it:

```sh
cursio acp --help
```

`open_in` of `[agent_start.NAME]` says where an agent opens when the door that opens it names no form: `"thread"` (not set) or `"terminal"`. Settings, Agents has it as `Opens as` on the agent's page. A tile of the new tab's page also has a small button for the other form, this once, and ⌥Return in the palette starts the other form. An agent in a pane can be switched to it. `acp_agents` and `own_screen_agents` are the older lists (the template had `["Cursor Agent", "Gemini CLI"]`) and are read where `open_in` says nothing. Gemini CLI's own README says that free individual access and Google AI Pro and Ultra moved to Antigravity CLI on 18 June 2026, while Cursio still offers Gemini CLI's Google sign-in and Google's pages do not agree, so check what your account gets.

`cursio acp -- AGENT...` is the same by hand. It starts that agent, so it is not shown with a real one here. `--approve ask|read|all` says what the agent may do without asking, and `--prompt TEXT --once` sends one prompt and ends.

A Thread is given Cursio's own tools (panes, browser, screen, through MCP) at the level of `[tools] set`, which is `panes` by default. `chat_tools` names another level: `none`, `read`, `panes` or `all`.

## More folders for a Project's Threads

A Thread works in one folder, its Project's. A Project of two or three repositories (an app and the service behind it) can keep folders beside its own: Settings, Projects, `Add folder…` under the Project. A Thread of that Project that you start afterwards, whose agent takes more than one folder, works in all of them as ONE Thread of ONE agent. Cursio hides no text in your messages and starts no second session.

- Before a folder is kept the page shows where it really is (a link is followed) and what adding it does. The Project's own folder or one inside it, a folder that holds it, your home folder and a whole disk are refused with the reason. Cursio never looks beside a folder to find others: only the ones that you added are given.
- Each folder keeps an id. The start line of the Thread has the ids and never the places, and the Thread reads the list and the disk again each time a session begins or goes back. A folder that is gone, is another folder now, cannot be read or does not answer in time is left out and named in the Thread, and the Thread goes on in the others.
- The Thread says what its agent has. Its head names the folders that the agent was confirmed to have, and its tip says why another was not given. A setting alone is never shown as access, and an agent that works in one folder says so and what takes more.
- `Remove` takes a folder off the list and never deletes a file. A Thread that runs now keeps what it was given until it restarts, and says so. Changing the list changes no Thread that runs, no other Project and no other computer.
- Only a Thread that you start in a Project of this computer is given folders. A Thread of another computer, in a Worktree, from an Automation, a helper or a link from outside, one that goes back to an older session, and the first tab of a window are not. Another agent in the same Thread keeps the folders only if it takes them and the Thread stays in the same Project.
- Files and Changes follow the folder of the Thread. With more than one repository a row of their names turns them to one at a time, with its branch, and a commit or a push there is of that repository only. A file named in a Thread's answer opens when it is in the Thread's folder or in one that its agent was confirmed to have. The `@` list of the composer offers the Thread's own folder first. Once something is typed, the best files of the other folders that the agent has follow, each told by its place from the Thread's folder (`../web/src/main.rs`), so that two files of one name are two rows; a folder that the agent was not given is never read for it.

| Agent | How it is given the folders | Checked here |
| --- | --- | --- |
| Claude Code | `additionalDirectories` of `session/new`, where its `initialize` lists it | its recorded handshake, and a stand-in that answers as it does, in unit tests and in a run of the app |
| Codex | the same | the same |
| Devin, Antigravity | the same, as their cards say | their cards, and the same stand-in |
| omp | `--add-dir` on its start line, once for each folder | the start line; no run of omp |
| pi, Cursor Agent, OpenCode, Gemini CLI, Grok Build, dsh, Droid, Hermes Agent | not given: one folder, and the Thread says so | a stand-in that lists none, in unit tests and in a run of the app (a switch to it, and a new Thread of it) |

The checks start no real agent and call no vendor: stand-ins that speak the protocol answer by rule, in disposable repositories with files of the same name, with a folder that the disk will not open, one that is renamed and one that is swapped for another after it was added. A run of the app on a Mac (macOS 15) did this with the stand-ins: it added two folders, started a Thread, wrote in all three, read each repository's own changes, took one folder out, switched the Thread to the stand-in that takes one folder, started a new Thread and started the app again. It was also run with a renamed folder and with one that cannot be read, in the dark and the light look and at a larger text. What a real agent does with a folder (its own prompts, what it will write) was not checked, and none of it was run on Windows.

## TSP: omp

omp needs no hooks. It says how it is by itself, and `cursio hooks` has no settings of its to change. It is a Thread unless `own_screen_agents` has it.

One optional extension is its own: it hands a Thread omp's count of what the context is made of (omp 19.4.9 or newer; an older omp gives an extension no breakdown). Nothing puts it in unless you ask: the line `Context breakdown` of omp's page in Settings, Agents shows what it would write, and a second press writes it; `cursio hooks install omp --context` does the same from a terminal (`--dry-run` says first what it would write, `status` says whether it is in, `uninstall` takes it out). It is one file in omp's folder, `extensions/cursio-context.ts`; a file that is somebody else's, or that was changed after Cursio put it there, is left as it is, and where the environment selects a named profile of omp nothing is put in. omp reads its extensions when a session starts, so a Thread that is already running does not have it.

Besides that, when `TERM_PROGRAM` says `tern`, omp can describe its screen as a tree of nodes in the Tern Surface Protocol instead of printing it. A pane started for that (`tsp_agents`) has those messages cut out of the bytes before the emulator sees them, and what is not drawn natively is written as plain text, so that a pane is never blank. That is off by default. Its tests feed it the messages as omp's source describes them, and not from a run of omp.

## Telling you: `cursio notify`

You get a banner of the window from an agent that has something worth a look away from the screen, such as a long job that is done or a block:

```sh
cursio notify "Build is done"
cursio notify --title "Tests" "3 failed, see the diff"
```

- The text is plain text of at most 200 letters; what is more is cut and ends with an ellipsis. Nothing in it is read as markup, and control characters are taken out.
- From a pane (`$CURSIO_PANE`) the banner begins with the project and the tab (the title you gave is the first of the words under them), and a click on it opens that Thread, or the project's tab where the Thread has gone. `--pane N` names another pane. A command that runs in no pane of Cursio gets a banner with no tab.
- It is shown only if notifications and `programs` are on in Settings, Notifications: through the system while Cursio is not in front, and as a dot on the tab when it is in front and the pane is not in view. The command says how many windows it told, not that a person saw it.
- A pane may ask for 5 banners in a minute. The next is dropped, and the command says so (a line that begins `refused:`, exit `5`): do not retry around it.
- With no window open (a session server that runs alone) there is nothing to show it: the command says so on standard error and exits `3`.
- `--json` prints what was shown (`told`, `windows`, `pane`, `title`, `text`), and `--machine NAME` asks the windows that look at another computer's panes. It is a verb of the command line and not an MCP tool: an agent runs it as it runs `cursio send`.

## Arranging the window: `cursio pane`

A script, or a Manager that started some panes, can lay them out in the window that shows them:

```sh
cursio pane split --right --run "npm test" --name tests
cursio pane split 4 --down --share 30
cursio pane focus tests
cursio pane zoom --on
cursio pane move tests --beside 4 --edge up
cursio pane swap 4 tests
cursio pane resize tests --toward left --steps 2
cursio pane equalize
cursio pane float tests --on
cursio tab rename Build and test
cursio tab move --right
cursio tab pin
```

- `split` puts a new pane against a side of a pane (its own pane when none is named, `--right` unless another side is said) and prints the new pane's number; `--run` gives the command it runs in place of a shell, `--cwd` its folder, `--share` how much of the room it takes (5 to 95, half by default). It prints the number alone, with the notes (what the window said, where a worker's Worktree is) on standard error as `note:` lines; `--json` prints one document instead, for a script that reads standard output: `pane`, `windows`, `said`, where the pane works and why (`folder`, `worktree`, `shares_folder` and `why`, the words that `spawn --json` uses) and `notes`. `move` takes a pane to a side of another one, in whatever tab that is in, or into a tab of its own with `--alone`; `swap` changes the places of two panes; `resize` moves a divider by `--steps` (a twentieth of the room each) or gives a pane a share of its tab with `--width` or `--height`; `tab rename` names the tab that holds a pane. `equalize` gives the splits of a pane's tab even shares, `park` puts a pane aside (it keeps running), `float` pops a pane out of its split or, with `--off`, puts it back (a tab keeps one pane in its split and at most three floating, and the Browser stays in its tab), and `tab move`, `tab pin` and `tab unpin` move a tab along the row or pin it (`unpin` is refused where the person asked to be asked first). Each of these and of the verbs above takes `--json` for one short document: `verb`, `pane`, `windows` and `said`.
- The window carries each of them out and answers, so the command says what happened and not only that it was asked. The person's view stays: the keyboard stays where it was, the tab in front stays in front, and a zoomed tab stays zoomed, even when a pane is made or moved.
- `focus`, and a `zoom` that would hide the pane the person types in, move the person's view, so they act only when `agents_may_focus` is on. Otherwise nothing moves, the window shows a note with a Go button, and the command says that the person was asked (exit `0`): asking again changes nothing.
- `focus` with a way (`--next`, `--previous`, `--left`, `--right`, `--up`, `--down`) and `tab reopen` are the person's own commands: an agent that gives them is refused (exit `5`, a line that begins `refused:`). An agent that wants to hand the keyboard on names the pane (`cursio pane focus tests`), and a tab that a person closed is theirs to bring back.
- A person's command may arrange any pane. An agent arranges its own pane and the workers it started, and theirs in their turn, never a pane that a person started, nor its Manager's (a line that begins `refused:`, exit `5`). A `--run` is judged as `spawn --run` is: one that asks for more power than its Manager has is refused whole, and one that may write gets a Worktree of its own unless `--same-folder` says the Folder.
- A tab with no room says so (each pane keeps 140 points) and makes nothing (exit `2`), and a pane that is parked, floating or in a window of its own has no tab to arrange. With no window open (a session server that runs alone) there is nothing to arrange: the command says so on standard error and exits `3`.
- The MCP tools are `pane_split`, `pane_focus`, `pane_zoom`, `pane_move`, `pane_swap`, `pane_resize`, `pane_equalize`, `pane_park`, `pane_float`, `tab_rename`, `tab_move`, `tab_pin` and `tab_unpin`, with the same words and the same rules for an agent; `pane focus` with a way and `tab reopen` are the person's own commands and have no tool (an agent that gives them is refused). `--machine` is not one of their arguments: another computer's server does not know which pane an agent runs in, so it refuses what an agent asks of it there.

## Tools the other way: MCP

You get Cursio's panes, its browser and the screen as tools for the agents themselves. `cursio mcp` is a Model Context Protocol server with them. `cursio mcp install` adds it to the agents' own lists of servers. `--read-only` leaves out every tool that types into a pane. A tool never types into, answers or ends the pane of the agent that calls it.

```sh
cursio mcp tools
cursio mcp status
```

`cursio actions` is the one list of what an agent can ask Cursio to do: every verb of the command line and every tool of the MCP server. `cursio actions --json` is the same for a program to read. For each verb it has the name, one line, the flags, and whether it takes `--json` and `--machine` (the Cursio of another computer does it); for each tool, the name, title, group, level, effect and arguments.

```sh
cursio actions
cursio actions --json
```

One library of prompts, skills and MCP servers can serve every agent at once (`cursio library`). `install` gives a skill or a server to the agents and takes back only what it gave. A skill is a link in the agent's own skills folder (`~/.claude/skills`, `~/.codex/skills`, `~/.cursor/skills`, `~/.config/opencode/skills`, `~/.omp/agent/skills`, `~/.pi/agent/skills` or `~/.dsh/skills`), a server is an entry in the agent's own list, and `import` lists what an agent already has and takes in only what you pick.

```sh
cursio library list prompt
cursio library import --dry-run
```

**Next:** [scripts.md](scripts.md) drives the window from a file, [remote.md](remote.md) puts another computer in it, and [REFERENCE.md](REFERENCE.md) has every command and setting.
