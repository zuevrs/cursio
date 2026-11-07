# Agents, and how each one is connected

Cursio shows how every agent stands (working, waiting for you, done, failed) and lets you answer one without going to its tab.
For that the agent has to say how it is. There are three ways, and a program that uses none of them still gets a tab; Cursio
then guesses from the silence of its output.

Look at what is set up for each agent at any time, without changing anything:

```sh
cursio doctor
cursio hooks look
```

## Hooks: Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, pi, OpenCode

These agents can run a command at the start and end of a turn, when they ask for permission and so on. `cursio hooks install`
puts such commands in the agent's own settings; each one runs Cursio's own hook command, which reads the agent's report and
turns it into one word on the pane (`cursio status` says the same word by hand).

```sh
cursio hooks install claude --dry-run
cursio hooks install claude
cursio hooks status
cursio hooks uninstall claude
```

- `--dry-run` says which file would change and how, and writes nothing.
- What is already in the agent's settings stays where it was, and the file as it was is kept beside it
  (`settings.json.cursio-backup` for Claude Code, `config.toml.cursio-backup` for Codex). `uninstall` takes out only what
  `install` put in.
- Codex has to be told to trust the hooks; `install` does it, unless you say `--no-trust`.
- `cursio hooks install claude --usage` also has Cursio run the status line of Claude Code, to show how much of its 5-hour and
  weekly limits is used in the card and the rail. Yours is run inside it, and `uninstall` puts yours back as it was.
- With `--machine NAME` the same is done on another computer ([remote.md](remote.md)).

The welcome (which the palette's `Set up agents` shows again) does the same with its Continue, and `What exactly?` lists each
file first. Settings, Agents has a Set up for each agent, and `Take Cursio out of it` puts it back.

Where the agents' settings live is the agents' own business, and each has a variable that moves it: `CLAUDE_CONFIG_DIR`,
`CODEX_HOME`, `CURSOR_CONFIG_DIR`, `PI_CODING_AGENT_DIR`, `OPENCODE_CONFIG_DIR`, `GEMINI_CLI_HOME`, `GROK_HOME`. Cursio follows them.

## ACP: any agent that speaks the Agent Client Protocol

An agent that speaks ACP (Gemini CLI, Cursor Agent, OpenCode, and others) can be a thread in a pane instead of a
terminal screen: it has its tab, it is on the rail, it is driven from the command line, it keeps running when the window is
closed, and it may be on another computer. The pane's program is `cursio acp`, which starts the agent and speaks to it:

```sh
cursio acp --help
```

`acp_agents` in the config (a key of its own, not one of a table) lists the agents that the palette starts as a thread
(`["Cursor Agent", "Gemini CLI"]` in the template; Settings, Agents turns them on). The others start as they are, in their own screen; the other form is a key away (Alt-Enter in
the palette), and an agent in a pane can be switched to it. `cursio acp -- AGENT...` is the same by hand; it starts that agent,
so it is not shown with a real one here. `--approve ask|read|all` says what the agent may do without asking, and
`--prompt TEXT --once` sends one prompt and ends.

A thread is given Cursio's own tools (panes, browser, screen, through MCP) at the level of `[tools] set` (`panes` by default),
or at the level named by `chat_tools` (`none`, `read`, `panes` or `all`).

## TSP: omp

omp needs nothing: it says how it is by itself, and `cursio hooks` has no settings of its to change. It is a thread unless
`own_screen_agents` has it. Besides that, omp, when `TERM_PROGRAM` says `tern`, can describe its screen as a tree of
nodes in the Tern Surface Protocol instead of printing it. A pane that was started for that (`tsp_agents`) has the
messages cut out of the bytes before the emulator sees them, and what is not drawn natively is written into the pane as plain
text, so that a pane is never blank. That is off by default: it has only been tried against stand-ins.

## Telling the person: `cursio notify`

An agent that has something worth a look away from the screen (a long job is done, it is blocked) can say it with a banner of the window:

```sh
cursio notify "Build is done"
cursio notify --title "Tests" "3 failed, see the diff"
```

- The text is plain text of at most 200 letters (what is more is cut and ends with an ellipsis); nothing in it is read as markup, and control characters are taken out.
- From a pane (`$CURSIO_PANE`) the banner names that tab, or the title you gave and then the tab, and a click on it goes to the tab. `--pane N` names another pane. From a command that runs in no pane of Cursio the banner has no tab; with several windows open, the one that has the pane shows it.
- It is shown as every banner of Cursio is: through the system while Cursio is not in front (a dot on the tab when it is, and the pane is not in view), and only if notifications and `programs` are on in Settings, Notifications. The command says how many windows it told, not that a person saw it.
- A pane may ask for 5 banners in a minute. The next is dropped, and the command says so (a line that begins `refused:`, exit `5`): do not retry around it.
- With no window open (a session server that runs alone) there is nothing to show it: the command says so on standard error and exits `3`.
- `--json` prints what was shown (`told`, `windows`, `pane`, `title`, `text`); `--machine NAME` asks the windows that look at another computer's panes.
- It is a verb of the command line and not an MCP tool: an agent runs it as it runs `cursio send`.

## Tools the other way: MCP

Agents can use Cursio too. `cursio mcp` is a Model Context Protocol server with the panes, the browser and the screen as tools;
`cursio mcp install` adds it to the agents' own lists of servers, and `cursio mcp tools` lists the tools. `--read-only` leaves
out every tool that types into a pane. A tool never types into, answers or ends the pane of the agent that calls it.

`cursio actions` is the one list of what an agent can ask Cursio to do: every verb of the command line and every tool of the MCP
server. `cursio actions --json` is the same for a program to read: for each verb its name, one line, its flags, and whether it takes
`--json` (what it prints can be read by a program) and `--machine` (the Cursio of another computer does it); for each tool its name,
title, first sentence, group, level, effect and arguments. It is made of the tables that `--help` and the MCP server are made of, so a
verb or a tool that is added is in it by itself.

```sh
cursio actions
cursio actions --json
```

```sh
cursio mcp tools
cursio mcp status
```

One library of prompts, skills and MCP servers can serve every agent at once (`cursio library`): `install` gives a skill (a link
in the agent's own skills folder: `~/.claude/skills`, `~/.codex/skills`, `~/.cursor/skills`, `~/.config/opencode/skills`,
`~/.omp/agent/skills`, `~/.pi/agent/skills` or `~/.dsh/skills`) or a server (an entry in the agent's own list) to the agents
and takes back only what it gave, and `import` takes in what an agent already has.

```sh
cursio library list prompt
cursio library import --dry-run
```
