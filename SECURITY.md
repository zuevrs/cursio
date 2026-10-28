# Security

If you find a security problem in Cursio, tell the author in private. Do not open a public issue for it.

Use GitHub's private vulnerability reporting: open the Security tab of this repository and press **Report a vulnerability**. Please write what you saw, the steps to repeat it, and the version that `cursio --version` prints.

Cursio is an alpha and one person's project. Only the latest release gets fixes, and no time to answer is promised.

What counts as a security problem for this program: Cursio starts programs and agents on your machine, reads the agents' own session files, and talks to a session server on another computer over ssh. A way to make it run what you did not ask for, to read what it should not, or to send your data somewhere else is a security problem. Anything else is a fault for the [Issues page](https://github.com/cursio-dev/cursio/issues).

What turning a plugin on pins: a plugin is a program that runs with your account's access, and Cursio's own commands keep an agent from turning one on (`cursio plugin enable` refuses in an agent pane and asks for a terminal, and the window asks on a card of its own). An agent runs as you, so that is a guard and not a wall: it can reach every file and socket that you can, and you should turn on only plugins that you wrote or trust. The approval keeps the hash of its `plugin.toml` and of the files that its `run` line names inside its folder (not what those files load). A change of either, by an update, an edit or a new build, makes the plugin `Needs approval` until you turn it on again. An approval that was written before the files were pinned holds the manifest's hash only and is not asked for again: Cursio takes the files as they are at its first look after the upgrade (trust on first use), and does the same at the first look after the build for a plugin that was not built when you turned it on. What an agent changed before that look is trusted.

What Cursio keeps of your files: Undo all takes a turn back from checkpoints, the files of a project as they were at the start and the end of each turn. In a folder with no git they are copied into Cursio's own data folder (a folder that only your account can open), secrets included, so that Undo all can put a `.env` back, and a copy stays for as many turns as the store keeps, also after you delete the file (`checkpoints = false` in the config turns this off).

## Known limits

These are known, and they are how Cursio works today. Each one says what you can do about it.

- **A forwarded port is open to the whole Mac.** A port that Cursio forwards from a Computer listens on `127.0.0.1` of this Mac, so every account on the Mac can connect to it while it is open. Do not forward a port that only you should reach.
- **A Thread's agent is given tools that act, unless you turn them off.** With the usual setting (`panes`) the agent can start a program, type into another pane and run a script in the page of Cursio's browser. These act through Cursio with your rights, outside the agent's own sandbox, and whether the agent asks you first is that agent's own setting. To turn them off, put `chat_tools = "none"` in the config file, or switch off "Threads in Cursio" on the Tools page of the settings.
- **The guard rails of those tools are not a boundary.** The refusal to type into the agent's own pane and the rule that a helper never starts with more power than its Manager take the asker from what it says about itself (`CURSIO_PANE`), and a program that can run a shell can say something else. The boundary is the agent's own sandbox and approvals.
- **The agent's browser tool can open `file:` and `data:` pages**, as well as `http`, `https` and `about`.
- **A terminal keeps an unfinished escape string.** A program that prints the start of an OSC string (`ESC ]`) and never ends it makes the pane hold everything it prints after that, with no limit, until the string ends or the pane is closed. It costs memory only.
- **A program that no folder has is still started by its name.** Cursio looks for the programs it runs in the folders of your PATH that are named from the root and in the usual places, and runs what it finds by its whole way (git, codex, cursio and omp's tool servers too: where they are not found, nothing is started). The agent's own line, `curl`, `ssh`, `ps`, `sqlite3`, `zip` and `uname` are different: where nothing is found the bare name is started and the system looks it up on your PATH, where an entry such as `.` or `bin` means the folder the program starts in, which can be a project's. Keep such entries out of your PATH, or install the program.
- **The adapter of a Codex Thread is started by the first word of its line** when it is not installed on this computer (`npx`, `codex-acp`), the same way: the system looks the word up on your PATH, and the package runner fetches the adapter from its registry.
