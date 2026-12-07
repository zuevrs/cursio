# Security

If you find a security problem in Cursio, tell the author in private. Do not open a public issue for it.

Use GitHub's private vulnerability reporting: open the Security tab of this repository and press **Report a vulnerability**. Please write what you saw, the steps to repeat it, and the version that `cursio --version` prints.

Cursio is an alpha and one person's project. Only the latest release gets fixes, and no time to answer is promised.

What counts as a security problem for this program: Cursio starts programs and agents on your machine, reads the agents' own session files, and talks to a session server on another computer over ssh. A way to make it run what you did not ask for, to read what it should not, or to send your data somewhere else is a security problem. Anything else is a fault for the [Issues page](https://github.com/zuevrs/cursio/issues).

What turning a plugin on pins: a plugin is a program that runs with your account's access, unless its kind is `luau`. Cursio's own commands keep an agent from turning one on (`cursio plugin enable` refuses in an agent pane and asks for a terminal, and the window asks on a card of its own). An agent runs as you, so that is a guard and not a wall: it can reach every file and socket that you can, and you should turn on only plugins that you wrote or trust. The same is true of where a plugin came from: Cursio writes `source.json` in the plugin's data folder when you install, update or roll one back. `cursio plugin build`, `dev` and `install --build` refuse in an agent pane for a plugin that has it, because a build runs that code. An agent runs as you, so it can delete `source.json` and then build: that too is a guard and not a wall. The approval keeps the hash of its `plugin.toml` and of the files that its `run` line names inside its folder (not what those files load). A change of either, by an update, an edit or a new build, makes the plugin `Needs approval` until you turn it on again. An approval that was written before the files were pinned holds the manifest's hash only and is not asked for again. Cursio takes the files as they are at its first look after the upgrade (trust on first use). Cursio does the same at the first look after the build for a plugin that was not built when you turned it on. What an agent changed before that look is trusted.

A plugin of kind `luau` has no `run` line and starts no program. Its approval keeps the hash of every `.luau` file of its folder, at any depth, and a change of one makes it `Needs approval` as a changed `plugin.toml` does. Its scripts run in a sandbox inside the window: they cannot open a file, a connection or a program, and `require` takes only the `.luau` files of their own folder. They reach the window only through the calls that any plugin makes, under the same permissions. A call that runs past 2 seconds (the load, past 5) or a script that grows past 64 MiB is stopped. A plugin that runs out of time or memory, or fails to load, three times within a minute stays down until you turn it off and on.

What Cursio keeps of your files: Undo all takes a turn back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder, secrets included unless a `.gitignore` lists them (`node_modules`, `target` and a few like them are never copied). That folder is your account's: on a Mac or a Linux computer only your account can open it. On Windows Cursio sets no access list on it, and the place it lies in, `%LOCALAPPDATA%`, with the list that place passes on, keeps other accounts out, while administrators and the system can enter. They are copied so that Undo all can put a `.env` back. A copy stays for as many turns as the store keeps, also after you delete the file (`checkpoints = false` in the config turns this off).

## Will I be banned?

Nobody can promise you that, and this page does not. A ban is the decision of the company whose agent you use. This page says what Cursio does with your logins, what it never does, what those companies have said, and what is still open.

What Cursio never does with an agent's login, for any agent below:

- It never calls a company's service, or an internal address of one, with your login.
- It never reads, copies, refreshes or sends what is inside a token, a keychain entry or a sign-in file. At most it asks whether such a file is there.
- It never says it is another program to an agent or to a company's service. To an agent it says `cursio`, and when it fetches a page it says `Cursio`. The browser in a tab is a browser: it tells the sites you open what a browser tells them. On a Mac that is Safari's words with `Cursio/` and the version of this build after them, and on Windows the web runtime's own.
- It never signs in for you. Each agent is your own program, run as you, and you sign in inside its own screen.

A test keeps these true. It reads Cursio's source and fails on a name, an address, a keychain call or a file that breaks one of them.

What Cursio does for each agent:

- **Claude Code.** A Thread reaches it through an adapter, `@agentclientprotocol/claude-agent-acp`, which uses your login. The adapter runs your own `claude` where Cursio finds one, and otherwise the copy of Claude Code that comes with Anthropic's SDK in the adapter's package. Cursio runs `claude auth status`, asks whether `~/.claude/.credentials.json` is there and whether `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN` is set, and opens no file of it.
- **Codex.** Runs your own `codex`, or its adapter `codex-acp`. It runs `codex login status` and asks whether `auth.json` is there, and opens no file of it. When you press refresh on the usage line, Cursio asks your own `codex app-server` for your limits, as `cursio`.
- **omp.** Runs your own `omp`. Sign-in stays in omp's own screen, and Cursio checks nothing of it.
- **Pi.** Runs your own `pi` as `pi --mode rpc`, which Cursio speaks to itself, with no third party's program in between. Where you choose `route = "acp"` for pi, or set `CURSIO_PI_ROUTE=acp`, it runs `pi` through a third party's adapter, `pi-acp`, which Cursio pins to one version. It asks whether `~/.pi/agent/auth.json` is there and never opens it.
- **Cursor Agent.** Runs your own `cursor-agent`. Cursio asks only whether `CURSOR_API_KEY` is set. It reads a few named settings from `cli-config.json`, a file that also holds account details, and takes none of those.
- **OpenCode.** Runs your own `opencode`. It asks whether `auth.json` is there and never opens it.
- **Gemini CLI.** Runs your own `gemini`. It asks whether `oauth_creds.json` is there and whether `GEMINI_API_KEY`, `GOOGLE_API_KEY` or `GOOGLE_GENAI_USE_VERTEXAI` is set, and opens no file of it.
- **Grok.** Runs your own `grok` with its self-update off, so a window does not change under you. It asks only whether `XAI_API_KEY` is set.
- **dsh.** Runs your own `dsh`. Sign-in stays in dsh's own screen, and Cursio checks nothing of it.
- **Droid.** Runs your own `droid`. Sign-in stays in Droid's own screen, and Cursio checks nothing of it.
- **Hermes.** Runs your own `hermes`. Set-up is Hermes's own `hermes acp --setup`, typed into a pane for you.
- **Antigravity.** Runs your own `agy` over ACP and says `cursio` to it. Cursio never calls Google's service itself. The limits button runs `agy -p /usage` when you press it, and the keyring where `agy` keeps its sign-in is never read.
- **Devin.** Runs your own `devin`. It asks whether `credentials.toml` is there and whether `WINDSURF_API_KEY` is set, and opens neither.

To tell you that a newer version is out, Cursio fetches one public file for an agent with `curl`, as `Cursio`, with no login and no cookie.

What the companies have said:

- **Google, in its terms.** The terms page of Gemini CLI ([geminicli.com/docs/resources/tos-privacy](https://geminicli.com/docs/resources/tos-privacy)) calls reaching Google's service through third-party software a violation, and the terms of Antigravity ([antigravity.google/terms](https://antigravity.google/terms)) call it a breach. Cursio runs Google's own `gemini` and `agy`, and calls no Google service with your login. Whether a program that drives them counts as third-party software is Google's to say.
- **Google, for Antigravity, as another app told it.** In November 2026 the makers of another app, T3 Code, wrote what Google had told them. Calling Antigravity's internal APIs can get an account flagged. Programs other than Google's own should use `agy` over ACP, as themselves ([pull request 43026](https://github.com/pingdotgg/t3code/pull/43026), [pull request 43087](https://github.com/pingdotgg/t3code/pull/43087)). They also wrote that version 1.5.0 of `agy` offers Claude and GPT models only to editors on Google's list. Google's own changelog for 1.5.1 and its page on ACP do not agree with that, so what is true of 1.5.0 is not settled. Cursio says its own name to `agy`. `agy update` moves to a newer version.
- **Anthropic, for Claude Code.** Anthropic's [terms for Claude Code](https://code.claude.com/docs/en/legal-and-compliance) say that products built on its Agent SDK should use API keys, and that a third party may not offer a Claude.ai login or route requests through your plan. They say that signing in to the unmodified Claude Code program with your own plan is not restricted. Whether the adapter that a Thread runs counts as such a product, and whether Cursio around it does, is Anthropic's to say.
- **The other agents**, all but Claude Code, Gemini CLI and Antigravity. For these we know of no statement of that kind from their companies. That is not a promise that there is none, so read the terms of each company whose agent you use.

What you can do:

- Sign in inside the agent's own screen, not through another app.
- Keep each agent up to date. The Agents page tells you when a newer version is out.
- Use one login for one person, and do not share a login.
- Leave the switch that moves to the next account at a limit off, unless you have read the company's terms and they allow it. Cursio does not check that for you.

## Known limits

These are known, and they are how Cursio works today. Each one says what you can do about it.

- **A forwarded port is open to the whole Mac.** A port that Cursio forwards from a Computer listens on `127.0.0.1` of this Mac, so every account on the Mac can connect to it while it is open. Do not forward a port that only you should reach.
- **A Thread's agent is given tools that act, unless you turn them off.** With the usual setting (`panes`) the agent can start a program, type into another pane and run a script in the page of Cursio's browser. These act through Cursio with your rights, outside the agent's own sandbox, and whether the agent asks you first is that agent's own setting. To turn them off, put `chat_tools = "none"` in the config file, or switch off "Threads in Cursio" on the Tools page of the settings.
- **The guard rails of those tools are not a boundary.** The refusal to type into the agent's own pane and the rule that a worker never starts with more power than its Manager take the asker from what it says about itself (`CURSIO_PANE`), and a program that can run a shell can say something else. The boundary is the agent's own sandbox and approvals.
- **The agent's browser tool can open `file:` and `data:` pages**, as well as `http`, `https` and `about`.
- **A terminal keeps an unfinished escape string.** A program that prints the start of an OSC string (`ESC ]`) and never ends it makes the pane hold everything it prints after that, with no limit, until the string ends or the pane is closed. It costs memory only.
- **A program that no folder has is still started by its name.** Cursio looks for the programs it runs in the folders of your PATH that are named from the root and in the usual places. Cursio runs what it finds by its whole way (git, codex, cursio and omp's tool servers too: where they are not found, nothing is started). The agent's own line, `curl`, `ssh`, `ps`, `sqlite3`, `zip` and `uname` are different: where nothing is found the bare name is started and the system looks it up on your PATH. On your PATH, an entry such as `.` or `bin` means the folder the program starts in, which can be a project's. Keep such entries out of your PATH, or install the program.
- **The adapter of a Codex Thread is started by the first word of its line** when it is not installed on this computer (`npx`, `codex-acp`), the same way: the system looks the word up on your PATH. The package runner fetches the adapter from its registry.
- **`gh` and the hooks of git run with your PATH as it stands**, with the usual places added after it, so that a hook that runs `npx` or `cargo` is found as it is from a terminal. An entry such as `.` or `bin` in it means the folder the command runs in, which can be a project's: keep such entries out of your PATH.
