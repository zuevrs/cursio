//! Shell completions for the `cursio` command line: ONE list of the verbs, the words that may follow each and the flags it
//! takes, from which the scripts for zsh, bash, fish and PowerShell are made. The usage text (`help` in main.rs) says the same in words;
//! a test in main.rs holds the two together, so that a verb that is added to one and not to the other is caught.
//!
//! `cursio completions install` writes the script where the shell looks. It never edits a person's rc file without
//! printing the line first and asking (`--yes` answers for them).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod names;
pub use names::{At, Names, flag_names, pointing_of};

/// What may follow a verb besides its own words and flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Nothing the shell can offer: whatever is typed is the person's.
    Nothing,
    /// These words (the agents `adapters` is told of).
    Words(&'static [&'static str]),
    /// The agents that have hooks, as the cards say it (`hook_agents`).
    Hooked,
    /// The agents that can have Cursio's tools put on their list, as the cards say it, and `all` (`mcp_agents`).
    Mcp,
    /// Files and folders.
    Paths,
}

impl More {
    /// The words that this offers after a verb: none where it offers files or nothing.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            More::Words(list) => list,
            More::Hooked => hook_agents(),
            More::Mcp => mcp_agents(),
            More::Nothing | More::Paths => &[],
        }
    }
}

/// One verb of the command line.
#[derive(Debug)]
pub struct Verb {
    pub name: &'static str,
    /// What it does, in a line: the menus of zsh and fish show it.
    pub about: &'static str,
    /// The words that may come first after it (`install` of `hooks`).
    pub then: &'static [&'static str],
    /// The flags it takes, as they are typed.
    pub flags: &'static [&'static str],
    pub more: More,
}

/// The cards that have hooks, first as `cursio hooks` names them in its usage (`install::hooked_cards`), then any other, in the order of the registry.
const HOOK_ORDER: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "dsh"];

/// The agents `cursio hooks install` knows by name: the keys of the cards that have hooks, so that a card that gains them is offered with no edit here.
pub fn hook_agents() -> &'static [&'static str] {
    static LIST: crate::vendors::views::Derived<&'static str> = crate::vendors::views::Derived::new();
    LIST.get(|cards| crate::vendors::views::ordered(cards, HOOK_ORDER, |card| card.hooks.is_some(), |vendor| vendor.spec().key))
}

/// The agents `cursio mcp install` knows by name: the keys of the cards that can have Cursio's tools put on their list (`mcp_setup::Agent`), in the order that
/// `cursio mcp` names them, and `all`.
pub fn mcp_agents() -> &'static [&'static str] {
    static LIST: crate::vendors::views::Derived<&'static str> = crate::vendors::views::Derived::new();
    LIST.get(|_| {
        let mut words: Vec<&'static str> = crate::mcp_setup::Agent::all().iter().map(|agent| agent.spec().key).collect();
        words.push("all");
        words
    })
}

/// The agents that speak ACP through an npm package, which `cursio adapters` keeps (`adapters::known`, pinned by a test there).
pub const ADAPTER_NAMES: &[&str] = &["claude", "codex", "pi"];

const fn verb(
    name: &'static str,
    about: &'static str,
    then: &'static [&'static str],
    flags: &'static [&'static str],
    more: More,
) -> Verb {
    Verb { name, about, then, flags, more }
}

/// Every verb the usage text names, in the order it names them.
pub const VERBS: &[Verb] = &[
    verb("open", "open a folder as a tab, or a file in the viewer", &[], &["--machine", "--focus"], More::Paths),
    verb("-e", "run a command in a new tab, in the folder you are in", &[], &["--name", "--wait", "--timeout", "--close"], More::Nothing),
    verb("--safe", "open the window or run the server with all plugins off", &[], &[], More::Nothing),
    verb("--list", "list the panes the session server is running", &[], &[], More::Nothing),
    verb("--kill-server", "end the session server and everything it runs", &[], &[], More::Nothing),
    verb("server", "whether the session server runs, start it, end it, and its log", &["status", "start", "stop", "logs"], &["-n", "--lines", "--follow", "--help"], More::Nothing),
    verb("--daemon", "run the session server in this terminal", &[], &[], More::Nothing),
    verb("--stdio", "join this computer's session server to standard input and output", &[], &[], More::Nothing),
    verb("--far", "answer a window on another computer about this one's disk", &[], &[], More::Nothing),
    verb("--version", "the version", &[], &[], More::Nothing),
    verb("--build", "which build this is, the commit it was made from", &[], &[], More::Nothing),
    verb("--wire", "the number of the language a window and a session server speak to each other", &[], &[], More::Nothing),
    verb("--skill", "print the Markdown skill guide for coding agents", &[], &[], More::Nothing),
    verb("voice", "check local voice files and backend", &["health"], &["--json"], More::Nothing),
    verb("--voice", "whether dictation can work", &[], &[], More::Nothing),
    verb("status", "say how the agent in this pane is", &["working", "waiting", "done", "error"], &[], More::Nothing),
    verb(
        "hooks",
        "have agents say how they are by themselves",
        &["install", "uninstall", "status", "look"],
        &["--dry-run", "--no-trust", "--machine", "--usage"],
        More::Hooked,
    ),
    verb("statusline", "what Claude Code's status line runs", &[], &[], More::Nothing),
    verb(
        "acp",
        "talk with an agent that speaks the Agent Client Protocol",
        &[],
        &[
            "--approve", "--prompt", "--once", "--cwd", "--auth", "--name", "--thoughts", "--resume", "--fork",
            "--tools", "--list", "--omp-rpc", "--no-color", "--help",
        ],
        More::Paths,
    ),
    verb("doctor", "what is set up for Cursio and what is not", &[], &["--machines", "--machine", "--agents", "--json", "--session", "--cwd", "--file", "--help"], More::Nothing),
    verb(
        "adapters",
        "the adapters that Claude Code, Codex and pi speak through, kept on this computer",
        &["list", "install", "update", "path"],
        &["--json", "--help"],
        More::Words(ADAPTER_NAMES),
    ),
    verb("report", "a file of what is needed to look into a problem, with the secrets out", &[], &["--out", "--help"], More::Paths),
    verb(
        "import",
        "bring along the font, colours and scrollback of another terminal",
        &[],
        &["--from", "--file", "--keys", "--dry-run", "--json", "--undo", "--help"],
        More::Paths,
    ),
    verb("browser", "a browser of its own for agents", &["open", "snapshot", "click", "type", "shot"], &["--help"], More::Nothing),
    verb(
        "mcp",
        "Cursio's panes and browser as tools for any agent",
        &["install", "status", "tools", "config"],
        &["--read-only", "--all", "--help"],
        More::Mcp,
    ),
    verb(
        "screen",
        "look at windows and use the mouse and keyboard",
        &["windows", "shot", "click", "type", "key", "check"],
        &["--only", "--out", "--help"],
        More::Nothing,
    ),
    verb(
        "git",
        "what a person does with git before the work leaves the machine",
        &[
            "status", "branch-status", "diff", "stage", "unstage", "stage-hunk", "unstage-hunk", "revert-hunk", "discard", "commit", "push", "pull",
            "branches", "switch", "log", "undo-commit", "stash", "tag", "pr", "issue", "base", "remotes", "checks", "check-log", "ci-report", "pr-comments", "author", "message",
            "graph", "probe", "halfway", "clone",
        ],
        &["--root", "--pane", "--json", "--machine", "--help"],
        More::Paths,
    ),
    verb(
        "project",
        "the folders and files of the project that a pane is in, and the text of one",
        &["root", "files", "read", "thread", "notes", "services"],
        &["--pane", "--find", "--limit", "--from", "--to", "--tail", "--json", "--machine", "--help"],
        More::Paths,
    ),
    verb(
        "checkpoint",
        "the files of a project at the start and end of each turn of an agent",
        &["save", "list", "diff", "undo", "prune"],
        &["--scope", "--root", "--machine", "--json", "--help"],
        More::Nothing,
    ),
    verb(
        "schedule",
        "runs that start by themselves, on a time or an event",
        &["list", "run", "history", "add", "edit", "remove", "enable", "disable", "check"],
        &["--machine", "--json", "--help", "--when", "--agent", "--prompt", "--command", "--project", "--queue"],
        More::Nothing,
    ),
    verb(
        "assistant",
        "what an assistant's tools ask of the window: work to hand to another agent, and where a task stands",
        &["hand", "status"],
        &["--title", "--statement", "--access", "--folder", "--file", "--passage", "--press", "--json", "--help"],
        More::Nothing,
    ),
    verb(
        "library",
        "one library of prompts, skills and MCP servers for every agent",
        &["list", "show", "add", "remove", "install", "uninstall", "import"],
        &[
            "--agent", "--give", "--json", "--dry-run", "--text", "--file", "--from", "--url", "--command", "--arg", "--env", "--header",
            "--description", "--off", "--replace", "--help",
        ],
        More::Nothing,
    ),
    verb(
        "worktree",
        "a git worktree of its own for a task",
        &["new", "list", "archive", "clear-build"],
        &["--agent", "--prompt", "--wait", "--timeout", "--terminal", "--base", "--branch", "--on", "--setup", "--no-setup", "--cow", "--no-cow", "--repo", "--pane", "--json", "--force", "--machine"],
        More::Nothing,
    ),
    verb(
        "sessions",
        "the sessions that agents had before, a project's or all of Codex's",
        &[],
        &["--root", "--product", "--within", "--limit", "--all", "--archived", "--find", "--json", "--machine", "--help"],
        More::Nothing,
    ),
    verb(
        "account",
        "named account profiles and quota status for coding agents",
        &["list", "add", "use", "status", "rotate", "auto-rotate"],
        &["--json", "--help"],
        More::Nothing,
    ),
    verb("rail", "what the rail's windows are as the system has them", &["status"], &["--json"], More::Nothing),
    verb("ps", "the panes, and how the agents in them are", &[], &["--json"], More::Nothing),
    verb("whoami", "which pane this is, its parent and children, and what is left of the caps", &[], &["--json"], More::Nothing),
    verb("spawn", "start a pane", &[], &["--name", "--cwd", "--run", "--idem", "--same-folder", "--json"], More::Nothing),
    verb("run", "run a command in a pane of its own and say what it wrote", &[], &["--timeout", "--cwd", "--same-folder", "--json"], More::Nothing),
    verb("read", "what a pane shows", &[], &["-n", "--lines", "--at"], More::Nothing),
    verb("send", "type text into a pane and press Return", &[], &["--no-enter", "--when", "--force", "--said", "--intent"], More::Nothing),
    verb("keys", "press keys in a pane", &[], &["--when", "--force"], More::Nothing),
    verb("answer", "what the agent in a pane is asking, or answer it", &[], &["--label", "--said", "--intent"], More::Nothing),
    verb(
        "wait",
        "wait until the agent in a pane is done, waiting or has failed",
        &[],
        &["--for", "--state", "--any", "--stalled-after", "--timeout", "--json"],
        More::Nothing,
    ),
    verb("name", "name a pane, or take its name away", &[], &[], More::Nothing),
    verb("close", "end a pane", &[], &["--subtree"], More::Nothing),
    verb("restart", "end the shell of a pane and start a fresh one in its place", &[], &["--json"], More::Nothing),
    verb("notify", "show a banner of the window with some text", &[], &["--title", "--pane", "--json"], More::Nothing),
    verb(
        "workflow",
        "keep where a run of several steps stands, across a restart of Cursio",
        &["start", "phase", "done", "fail", "stop", "resume", "status", "list"],
        &["--phase", "--pane", "--id", "--json"],
        More::Nothing,
    ),
    verb("events", "print what happens in the panes, a line each, until stopped", &[], &["--json", "--pane", "--kind"], More::Nothing),
    verb(
        "pane",
        "arrange the panes of a window: split one, give one the keyboard, zoom, move, swap, resize, equalize, park or float",
        &["split", "focus", "zoom", "move", "swap", "resize", "equalize", "park", "float"],
        &[
            "--right", "--left", "--up", "--down", "--run", "--name", "--cwd", "--share", "--same-folder", "--json", "--on", "--off", "--beside", "--edge", "--alone",
            "--toward", "--steps", "--width", "--height", "--next", "--previous",
        ],
        More::Nothing,
    ),
    verb(
        "tab",
        "open one tab with a pane for each command, list tab groups, bring one forward, rename, move, pin or reopen one, or end one",
        &["new", "ls", "go", "rename", "move", "pin", "unpin", "reopen", "close"],
        &["--name", "--cwd", "--layout", "--ratio", "--idem", "--json", "--subtree", "--focus", "--same-folder", "--pane", "--clear", "--left", "--right", "--up", "--down"],
        More::Paths,
    ),
    verb(
        "agent",
        "start an agent in a new pane, or give the one in a pane work",
        &["list", "start", "prompt", "stop", "explain", "dispatch"],
        &["--name", "--cwd", "--model", "--profile", "--prompt", "--idem", "--wait", "--timeout", "--notify", "--json", "--same-folder", "--terminal", "--anywhere", "--once", "--interrupt", "--when", "--force", "--stalled-after"],
        More::Paths,
    ),
    // build145 t7: `list` and `--probe` are new, and the usage text in `control.rs` says them, so the completions do too.
    verb(
        "machine",
        "list the Computers that are set up, or put this build of Cursio on one",
        &["list", "update"],
        &["--json", "--probe"],
        More::Nothing,
    ),
    verb(
        "plugin",
        "plugins kept by the session server",
        &["list", "enable", "disable", "reload", "logs", "doctor", "new", "build", "dev", "run", "install", "update", "rollback", "outdated", "search", "remove", "check", "theme"],
        &["--json", "--machine", "--help", "--skill", "--call", "--with", "--rust", "--python", "--node", "--luau", "--description", "--release", "--ref", "--build", "--all", "--refresh", "--scene", "--name", "--out", "--force", "--yes"],
        More::Nothing,
    ),
    verb(
        "completions",
        "a completion script for zsh, bash, fish or PowerShell, or put in place, or taken out again",
        &["zsh", "bash", "fish", "powershell", "install", "uninstall"],
        &["--yes", "--dir", "--dry-run", "--help"],
        More::Nothing,
    ),
    verb(
        "uninstall",
        "take Cursio out of your agents, shells and login items, and say what stays",
        &[],
        &["--dry-run", "--yes", "--help"],
        More::Nothing,
    ),
    verb(
        "omp-config",
        "read, set and reset the settings of omp",
        &["list", "get", "set", "reset"],
        &["--machine", "--profile", "--json", "--tab", "--help"],
        More::Nothing,
    ),
    verb(
        "setting",
        "every setting of the settings file by its id: list, get, set and reset",
        &["list", "get", "set", "reset"],
        &["--json", "--changed", "--help"],
        More::Nothing,
    ),
    verb("actions", "every verb and every MCP tool, as one list that a program can read", &[], &["--json", "--help"], More::Nothing),
];

/// The shells there are scripts for. `PowerShell` is written as the shell writes itself, as in `history::Kind` and `os_shell::Dialect`, so it keeps its
/// "Shell" where `clippy::enum_variant_names` would have it dropped.
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
    PowerShell,
}

impl Shell {
    pub fn of_word(word: &str) -> Option<Shell> {
        match word {
            "zsh" => Some(Shell::Zsh),
            "bash" => Some(Shell::Bash),
            "fish" => Some(Shell::Fish),
            // `pwsh` is what PowerShell 7 is called on every system, and what `$SHELL` says where a person has set it.
            "powershell" | "pwsh" => Some(Shell::PowerShell),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Shell::Zsh => "zsh",
            Shell::Bash => "bash",
            Shell::Fish => "fish",
            Shell::PowerShell => "powershell",
        }
    }

    /// The shell this person uses, from `$SHELL`.
    pub fn of_environment() -> Option<Shell> {
        let shell = std::env::var_os("SHELL")?;
        let name = Path::new(&shell).file_name()?.to_str()?;
        // A program on Windows has its ending in its name (`C:\Program Files\Git\bin\bash.exe`).
        Shell::of_word(if cfg!(windows) { name.strip_suffix(".exe").unwrap_or(name) } else { name })
    }
}

fn words(list: &[&str]) -> String {
    list.join(" ")
}

/// A word in single quotes, for a shell that takes the quotes of `sh`.
pub(crate) fn single_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// A word in single quotes for fish, where only a quote and a backslash need a backslash.
fn fish_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// A word in single quotes for PowerShell, where a quote is written twice. PowerShell takes the four typographic single quotes (the two that curl, the
/// low one and the reversed one) for quotes as well, so each of those is written twice too.
pub(crate) fn powershell_quoted(text: &str) -> String {
    let mut quoted = String::from("'");
    for letter in text.chars() {
        quoted.push(letter);
        if matches!(letter, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            quoted.push(letter);
        }
    }
    quoted.push('\'');
    quoted
}

/// `@('a', 'b')`: the words of a table of the PowerShell script.
fn powershell_list(list: &[&str]) -> String {
    format!("@({})", list.iter().map(|word| powershell_quoted(word)).collect::<Vec<_>>().join(", "))
}

/// What a verb that is a flag (`--list`) is called as a flag of fish's `complete`: `list`.
fn flag_name(flag: &str) -> &str {
    flag.trim_start_matches('-')
}

/// The verbs that are offered on the system that `windows` says (`win_help::runs`): every one on a Mac and on Linux, and on Windows the ones that `main` does not refuse. A script that named `cursio screen`
/// there would offer a word that ends in "not available on Windows yet", and `cursio actions` would list it.
pub fn offered(windows: bool) -> Vec<&'static Verb> {
    VERBS.iter().filter(|verb| crate::win_help::runs(verb.name, windows)).collect()
}

/// What the script of a shell says, for every verb that is offered here.
pub fn script(shell: Shell) -> String {
    script_for(shell, crate::win_help::here())
}

/// `script` for the system that `windows` says, so that a test reads the script of Windows on any system (`win_help::here` is never Windows in a test).
fn script_for(shell: Shell, windows: bool) -> String {
    let verbs = offered(windows);
    match shell {
        Shell::Zsh => zsh(&verbs),
        Shell::Bash => bash(&verbs),
        Shell::Fish => fish(&verbs),
        Shell::PowerShell => powershell(&verbs),
    }
}

fn bash(verbs: &[&Verb]) -> String {
    let mut text = String::from(
        "# bash completion for cursio.\n\
         # Made by `cursio completions bash`; `cursio completions install bash` puts it where bash can find it.\n\
         # The names of panes, tabs and machines are asked of `cursio completions names` while you type, and are nothing on any failure.\n\
         _cursio_names() {\n\
         \x20   local word\n\
         \x20   if [ \"$1\" != machines ]; then\n\
         \x20       for word in \"${COMP_WORDS[@]}\"; do\n\
         \x20           case \"$word\" in --machine|--machine=*) return 0 ;; esac\n\
         \x20       done\n\
         \x20   fi\n\
         \x20   cursio completions names \"$1\" --shell bash 2>/dev/null\n\
         }\n\
         _cursio_first() {\n\
         \x20   local i start=2\n\
         \x20   if [ -n \"$1\" ]; then\n\
         \x20       [ \"$COMP_CWORD\" -ge 3 ] && [ \"${COMP_WORDS[2]}\" = \"$1\" ] || return 1\n\
         \x20       start=3\n\
         \x20   fi\n\
         \x20   for (( i = start; i < COMP_CWORD; i++ )); do\n\
         \x20       [[ \"${COMP_WORDS[i]}\" == -* ]] || return 1\n\
         \x20   done\n\
         \x20   return 0\n\
         }\n\
         _cursio() {\n\
         \x20   local cur verb\n\
         \x20   cur=\"${COMP_WORDS[COMP_CWORD]}\"\n\
         \x20   COMPREPLY=()\n\
         \x20   if [ \"$COMP_CWORD\" -eq 1 ]; then\n",
    );
    let names: Vec<&str> = verbs.iter().map(|verb| verb.name).collect();
    text.push_str(&format!("        COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") )\n        return 0\n    fi\n", words(&names)));
    // What follows a flag that takes a name is that name, for every verb.
    text.push_str("    case \"${COMP_WORDS[COMP_CWORD-1]}\" in\n");
    for (flag, kind) in [("--machine", Names::Machines), ("--pane", Names::Panes)] {
        debug_assert_eq!(flag_names(flag), Some(kind));
        text.push_str(&format!("        {flag}) COMPREPLY=( $(compgen -W \"$(_cursio_names {})\" -- \"$cur\") ); return 0 ;;\n", kind.word()));
    }
    text.push_str("    esac\n");
    text.push_str("    verb=\"${COMP_WORDS[1]}\"\n    case \"$verb\" in\n");
    for verb in verbs
        .iter()
        .filter(|verb| !verb.flags.is_empty() || !verb.then.is_empty() || !verb.more.words().is_empty() || pointing_of(verb.name).next().is_some())
    {
        text.push_str(&format!("        {})\n", verb.name));
        text.push_str("            if [[ \"$cur\" == -* ]]; then\n");
        text.push_str(&format!("                COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") )\n", words(verb.flags)));
        let later: &[&str] = verb.more.words();
        // A name after a word of the verb (`tab go TAB`): the word is told, and what stands before the name is flags only.
        for place in pointing_of(verb.name) {
            if let At::After(word) = place.at {
                text.push_str(&format!("            elif _cursio_first {word}; then\n"));
                text.push_str(&format!("                COMPREPLY=( $(compgen -W \"$(_cursio_names {})\" -- \"$cur\") )\n", place.names.word()));
            }
        }
        // A name that is the first word after the verb: with the words that come first, where there are any.
        let first_names = pointing_of(verb.name).find(|place| place.at == At::First).map(|place| place.names);
        if let Some(names) = first_names.filter(|_| verb.then.is_empty()) {
            text.push_str("            elif _cursio_first; then\n");
            text.push_str(&format!("                COMPREPLY=( $(compgen -W \"$(_cursio_names {})\" -- \"$cur\") )\n", names.word()));
        }
        if !verb.then.is_empty() {
            let mut first: Vec<&str> = verb.then.to_vec();
            first.extend(later);
            let more = first_names.map(|names| format!(" $(_cursio_names {})", names.word())).unwrap_or_default();
            text.push_str("            elif [ \"$COMP_CWORD\" -eq 2 ]; then\n");
            text.push_str(&format!("                COMPREPLY=( $(compgen -W \"{}{more}\" -- \"$cur\") )\n", words(&first)));
        }
        if !later.is_empty() {
            text.push_str("            else\n");
            text.push_str(&format!("                COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") )\n", words(later)));
        }
        text.push_str("            fi\n            ;;\n");
    }
    text.push_str("    esac\n    return 0\n}\n");
    // Where nothing is offered, the shell goes on to complete files, as it does for any command.
    text.push_str("complete -o default -F _cursio cursio\n");
    text
}

fn zsh(verbs: &[&Verb]) -> String {
    let mut text = String::from(
        "#compdef cursio\n\
         # zsh completion for cursio.\n\
         # Made by `cursio completions zsh`; `cursio completions install zsh` puts it where zsh can find it.\n\
         # The names of panes, tabs and machines are asked of `cursio completions names` while you type, and are nothing on any failure.\n\
         _cursio_names() {\n\
         \x20   local word\n\
         \x20   if [ \"$1\" != machines ]; then\n\
         \x20       for word in \"${words[@]}\"; do\n\
         \x20           case \"$word\" in --machine|--machine=*) return 0 ;; esac\n\
         \x20       done\n\
         \x20   fi\n\
         \x20   cursio completions names \"$1\" --shell zsh 2>/dev/null\n\
         }\n\
         _cursio_first() {\n\
         \x20   local i start=3\n\
         \x20   if [ -n \"$1\" ]; then\n\
         \x20       (( CURRENT >= 4 )) && [ \"${words[3]}\" = \"$1\" ] || return 1\n\
         \x20       start=4\n\
         \x20   fi\n\
         \x20   for (( i = start; i < CURRENT; i++ )); do\n\
         \x20       [[ \"${words[i]}\" == -* ]] || return 1\n\
         \x20   done\n\
         \x20   return 0\n\
         }\n\
         _cursio_offer() {\n\
         \x20   local -a found\n\
         \x20   found=( ${(f)\"$(_cursio_names \"$1\")\"} )\n\
         \x20   (( ${#found} )) && compadd -- $found\n\
         \x20   return 0\n\
         }\n\
         _cursio() {\n\
         \x20   local cur=\"${words[CURRENT]}\"\n\
         \x20   if (( CURRENT == 2 )); then\n\
         \x20       local -a verbs\n\
         \x20       verbs=(\n",
    );
    for verb in verbs {
        text.push_str(&format!("            {}\n", single_quoted(&format!("{}:{}", verb.name, verb.about))));
    }
    text.push_str("        )\n        _describe -t commands 'cursio command' verbs\n        return\n    fi\n");
    // What follows a flag that takes a name is that name, for every verb.
    text.push_str("    case \"${words[CURRENT-1]}\" in\n");
    for (flag, kind) in [("--machine", Names::Machines), ("--pane", Names::Panes)] {
        debug_assert_eq!(flag_names(flag), Some(kind));
        text.push_str(&format!("        {flag}) _cursio_offer {}; return ;;\n", kind.word()));
    }
    text.push_str("    esac\n");
    text.push_str("    case \"${words[2]}\" in\n");
    for verb in verbs
        .iter()
        .filter(|verb| !verb.flags.is_empty() || !verb.then.is_empty() || verb.more != More::Nothing || pointing_of(verb.name).next().is_some())
    {
        text.push_str(&format!("        {})\n", verb.name));
        let later: &[&str] = verb.more.words();
        text.push_str("            if [[ \"$cur\" == -* ]]; then\n");
        text.push_str(&format!("                compadd -- {}\n", words(verb.flags)));
        // A name after a word of the verb (`tab go TAB`): the word is told, and what stands before the name is flags only.
        for place in pointing_of(verb.name) {
            if let At::After(word) = place.at {
                text.push_str(&format!("            elif _cursio_first {word}; then\n"));
                text.push_str(&format!("                _cursio_offer {}\n", place.names.word()));
            }
        }
        // A name that is the first word after the verb: with the words that come first, where there are any.
        let first_names = pointing_of(verb.name).find(|place| place.at == At::First).map(|place| place.names);
        if let Some(names) = first_names.filter(|_| verb.then.is_empty()) {
            text.push_str("            elif _cursio_first; then\n");
            text.push_str(&format!("                _cursio_offer {}\n", names.word()));
        }
        if !verb.then.is_empty() {
            let mut first: Vec<&str> = verb.then.to_vec();
            first.extend(later);
            text.push_str("            elif (( CURRENT == 3 )); then\n");
            text.push_str(&format!("                compadd -- {}\n", words(&first)));
            if let Some(names) = first_names {
                text.push_str(&format!("                _cursio_offer {}\n", names.word()));
            }
        }
        if !later.is_empty() {
            text.push_str("            else\n");
            text.push_str(&format!("                compadd -- {}\n", words(later)));
        } else if verb.more == More::Paths {
            text.push_str("            else\n                _files\n");
        }
        text.push_str("            fi\n            ;;\n");
    }
    text.push_str("    esac\n}\n");
    // Loaded as a file of the fpath, the file is the function and runs it; read by `source`, it tells zsh about it.
    text.push_str(
        "if [ \"$funcstack[1]\" = \"_cursio\" ]; then\n\
         \x20   _cursio \"$@\"\n\
         elif (( $+functions[compdef] )); then\n\
         \x20   compdef _cursio cursio\n\
         fi\n",
    );
    text
}

fn fish(verbs: &[&Verb]) -> String {
    let mut text = String::from(
        "# fish completion for cursio.\n\
         # Made by `cursio completions fish`; `cursio completions install fish` puts it where fish can find it.\n\
         # The names of panes, tabs and machines are asked of `cursio completions names` while you type, and are nothing on any failure.\n\
         function __cursio_names\n\
         \x20   if test \"$argv[1]\" != machines\n\
         \x20       for word in (commandline -opc)\n\
         \x20           switch $word\n\
         \x20               case --machine '--machine=*'\n\
         \x20                   return\n\
         \x20           end\n\
         \x20       end\n\
         \x20   end\n\
         \x20   cursio completions names $argv[1] --described --shell fish 2>/dev/null\n\
         end\n\
         function __cursio_first\n\
         \x20   set -l tokens (commandline -opc)\n\
         \x20   set -l at 3\n\
         \x20   if test (count $argv) -ge 1\n\
         \x20       test \"$tokens[3]\" = \"$argv[1]\"; or return 1\n\
         \x20       set at 4\n\
         \x20   end\n\
         \x20   while test $at -le (count $tokens)\n\
         \x20       string match -q -- '-*' $tokens[$at]; or return 1\n\
         \x20       set at (math $at + 1)\n\
         \x20   end\n\
         \x20   return 0\n\
         end\n\
         complete -c cursio -f\n",
    );
    for verb in verbs {
        if verb.name.starts_with("--") {
            text.push_str(&format!(
                "complete -c cursio -n '__fish_use_subcommand' -l {} -d {}\n",
                flag_name(verb.name),
                fish_quoted(verb.about)
            ));
        } else if verb.name.starts_with('-') {
            // A verb of one dash (`-e`) is a short option of fish's `complete`, and not a word that follows `-a`.
            text.push_str(&format!(
                "complete -c cursio -n '__fish_use_subcommand' -s {} -d {}\n",
                flag_name(verb.name),
                fish_quoted(verb.about)
            ));
        } else {
            text.push_str(&format!(
                "complete -c cursio -n '__fish_use_subcommand' -a {} -d {}\n",
                verb.name,
                fish_quoted(verb.about)
            ));
        }
    }
    for verb in verbs.iter().filter(|verb| !verb.name.starts_with("--")) {
        let here = format!("__fish_seen_subcommand_from {}", verb.name);
        if !verb.then.is_empty() {
            text.push_str(&format!(
                "complete -c cursio -n '{here}; and not __fish_seen_subcommand_from {}' -a '{}'\n",
                words(verb.then),
                words(verb.then)
            ));
        }
        let list = verb.more.words();
        if !list.is_empty() {
            let after = if verb.then.is_empty() { here.clone() } else { format!("{here}; and __fish_seen_subcommand_from {}", words(verb.then)) };
            text.push_str(&format!("complete -c cursio -n '{after}' -a '{}'\n", words(list)));
        }
        for flag in verb.flags {
            let option = match flag.strip_prefix("--") {
                Some(long) => format!("-l {long}"),
                None => format!("-s {}", flag.trim_start_matches('-')),
            };
            text.push_str(&format!("complete -c cursio -n '{here}' {option}\n"));
            // What follows a flag that takes a name is that name.
            if let Some(names) = flag_names(flag) {
                text.push_str(&format!("complete -c cursio -n '{here}; and __fish_prev_arg_in {flag}' -a '(__cursio_names {})'\n", names.word()));
            }
        }
        for place in pointing_of(verb.name) {
            let at = match place.at {
                At::First => String::new(),
                At::After(word) => format!(" {word}"),
            };
            text.push_str(&format!("complete -c cursio -n '{here}; and __cursio_first{at}' -a '(__cursio_names {})'\n", place.names.word()));
        }
        if verb.more == More::Paths {
            text.push_str(&format!("complete -c cursio -n '{here}' -F\n"));
        }
    }
    text
}

/// What PowerShell's completer does with the tables that come before it in the script (`$verbs`, `$table`): the same as bash does, a word at a time. It
/// gives back nothing where there is nothing to offer, and PowerShell then completes files, as it does for any command. Plain ASCII, as the script
/// is read as the code page of the computer when it is a file without a mark (`powershell_script_is_ascii`).
const POWERSHELL_ENGINE: &str = r#"    # A word that was begun in quotes comes with the quote that closes it ('b comes as 'b') and a quote alone as two: a name is matched against what is inside them, plain or curled.
    $wordToComplete = $wordToComplete.Trim([char[]]@(39, 34, 0x2018, 0x2019, 0x201A, 0x201B, 0x201C, 0x201D, 0x201E))
    $found = New-Object 'System.Collections.Generic.List[System.Management.Automation.CompletionResult]'
    $add = {
        param([string]$text, [string]$tip)
        if (-not $text.StartsWith($wordToComplete, [System.StringComparison]::OrdinalIgnoreCase)) { return }
        $shown = $text
        # Bare only where PowerShell reads the word as that word: a leading @ is a splat, a comma makes a list, and -x:y is a parameter with a value.
        if ($text -notmatch '^(?!@)(?!-[^:]*:)[\w.:@%+=/\\-]+$') {
            $text = "'" + ($text -replace '[\u0027\u2018\u2019\u201a\u201b]', '$0$0') + "'"
        }
        if (-not $tip) { $tip = $shown }
        $found.Add([System.Management.Automation.CompletionResult]::new($text, $shown, 'ParameterValue', $tip))
    }
    $names = {
        param([string]$kind)
        # What follows --machine is about another computer: the panes and tabs of this one are not its.
        if ($kind -ne 'machines') {
            foreach ($typedWord in $typed) {
                if ($typedWord -eq '--machine' -or $typedWord.StartsWith('--machine=')) { return }
            }
        }
        # `cursio` prints UTF-8, and PowerShell reads what a program prints as the code page of the console, which in a window of a PC is the OEM one (437, 866): a name with a letter
        # outside ASCII would come back as other letters. The console has it back as it was after the answer.
        $console = $null
        try { $console = [Console]::OutputEncoding; [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }
        try {
            foreach ($line in @(& $program completions names $kind --described --shell powershell 2>$null)) {
                $name, $about = ([string]$line) -split "`t", 2
                if ($name) { & $add $name $about }
            }
        } catch { } finally {
            if ($console) { try { [Console]::OutputEncoding = $console } catch { } }
        }
    }
    $textOf = {
        param($element)
        if ($element -is [System.Management.Automation.Language.StringConstantExpressionAst]) { $element.Value } else { $element.Extent.Text }
    }
    $flagsOnly = {
        param([string[]]$words)
        foreach ($each in $words) { if (-not $each.StartsWith('-')) { return $false } }
        $true
    }
    # The words before the one that is being typed, as the person wrote them.
    $elements = @($commandAst.CommandElements)
    $program = & $textOf $elements[0]
    $typed = @()
    foreach ($element in @($elements | Select-Object -Skip 1)) {
        if ($element.Extent.EndOffset -ge $cursorPosition) { break }
        $typed += & $textOf $element
    }
    $after = @($typed | Select-Object -Skip 1)
    $beyond = @($after | Select-Object -Skip 1)
    $previous = if ($typed.Count -gt 0) { $typed[$typed.Count - 1] } else { '' }
    if ($typed.Count -eq 0) {
        foreach ($verb in $verbs) { & $add $verb[0] $verb[1] }
    } elseif ($previous -eq '--machine') {
        & $names 'machines'
    } elseif ($previous -eq '--pane') {
        & $names 'panes'
    } elseif ($table.ContainsKey($typed[0])) {
        $info = $table[$typed[0]]
        if ($wordToComplete.StartsWith('-')) {
            foreach ($flag in $info['flags']) { & $add $flag $flag }
        } else {
            # A name where the verb takes one: after a word of the verb (`tab go TAB`) or as the first word, with only flags before it.
            $named = $false
            foreach ($place in $info['names']) {
                $at, $kind = $place -split ':', 2
                $here = $false
                if ($at -ne '') { $here = $after.Count -ge 1 -and $after[0] -eq $at -and (& $flagsOnly $beyond) }
                elseif ($info['then'].Count -eq 0) { $here = & $flagsOnly $after }
                if ($here) { & $names $kind; $named = $true; break }
            }
            if (-not $named) {
                $head = $typed.Count -eq 1 -and $info['then'].Count -gt 0
                if ($head) { foreach ($word in $info['then']) { & $add $word $word } }
                foreach ($word in $info['words']) { & $add $word $word }
                if ($head) {
                    foreach ($place in $info['names']) {
                        $at, $kind = $place -split ':', 2
                        if ($at -eq '') { & $names $kind }
                    }
                }
            }
        }
    }
    $found
}
"#;

fn powershell(verbs: &[&Verb]) -> String {
    let mut text = String::from(
        "# PowerShell completion for cursio.\n\
         # Made by `cursio completions powershell`; `cursio completions install powershell` writes it to a file and says the line for your profile that loads it.\n\
         # The names of panes, tabs and machines are asked of `cursio completions names` while you type, and are nothing on any failure.\n\
         Register-ArgumentCompleter -Native -CommandName cursio, cursio.exe -ScriptBlock {\n\
         \x20   param($wordToComplete, $commandAst, $cursorPosition)\n\
         \x20   $verbs = @(\n",
    );
    for verb in verbs {
        text.push_str(&format!("        ,@({}, {})\n", powershell_quoted(verb.name), powershell_quoted(verb.about)));
    }
    text.push_str("    )\n    $table = @{\n");
    for verb in verbs
        .iter()
        .filter(|verb| !verb.flags.is_empty() || !verb.then.is_empty() || !verb.more.words().is_empty() || pointing_of(verb.name).next().is_some())
    {
        let later: &[&str] = verb.more.words();
        // A place of a name is `after:kind`, with nothing before the colon where the name is the first word.
        let places: Vec<String> = pointing_of(verb.name)
            .map(|place| match place.at {
                At::First => format!(":{}", place.names.word()),
                At::After(word) => format!("{word}:{}", place.names.word()),
            })
            .collect();
        let places: Vec<&str> = places.iter().map(String::as_str).collect();
        text.push_str(&format!(
            "        {} = @{{ 'then' = {}; 'words' = {}; 'flags' = {}; 'names' = {} }}\n",
            powershell_quoted(verb.name),
            powershell_list(verb.then),
            powershell_list(later),
            powershell_list(verb.flags),
            powershell_list(&places)
        ));
    }
    text.push_str("    }\n");
    text.push_str(POWERSHELL_ENGINE);
    text
}

// ---- putting it in place ---------------------------------------------------------------------

/// A line that has to be in a shell's rc file for the script to be found, and the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RcLines {
    pub file: PathBuf,
    pub lines: Vec<String>,
}

/// Where a script goes, and what the shell has to be told for it to be found there (nothing, when it looks there by itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub file: PathBuf,
    pub rc: Option<RcLines>,
}

fn under(home: &Path, path: &str) -> String {
    match Path::new(path).strip_prefix(home) {
        Ok(rest) => crate::os_paths::tilde_form(rest),
        Err(_) => path.to_string(),
    }
}

/// The folder of zsh's `fpath` that the script is to go in: one of the person's own that they can write to, else
/// Homebrew's `site-functions` where it is in the `fpath` and theirs. None when there is no such folder.
pub fn zsh_folder(home: &Path, fpath: &[PathBuf], writable: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let mine = fpath.iter().find(|dir| dir.starts_with(home) && writable(dir));
    // /usr/share is the system's own, never a place to put things, writable by chance or not.
    let brews =
        || fpath.iter().find(|dir| dir.ends_with("share/zsh/site-functions") && !dir.starts_with("/usr/share") && writable(dir));
    mine.or_else(brews).cloned()
}

/// Where the script of a shell goes for this person, from what is known of the machine: their home folder, the folders of
/// zsh's `fpath` when it was asked, and whether a folder can be written to. A folder that was asked for goes first and
/// leaves the rc files alone: the line is only said.
pub fn plan(
    shell: Shell,
    home: &Path,
    folder: Option<&Path>,
    fpath: &[PathBuf],
    writable: &dyn Fn(&Path) -> bool,
) -> Plan {
    let data = crate::os_paths::xdg_folder(std::env::var_os("XDG_DATA_HOME")).unwrap_or_else(|| home.join(".local").join("share"));
    let config = crate::os_paths::xdg_folder(std::env::var_os("XDG_CONFIG_HOME")).unwrap_or_else(|| home.join(".config"));
    match shell {
        Shell::Zsh => {
            let asked = folder.is_some();
            let dir = match folder {
                Some(dir) => dir.to_path_buf(),
                None => zsh_folder(home, fpath, writable).unwrap_or_else(|| home.join(".zsh").join("completions")),
            };
            let known = fpath.contains(&dir);
            let file = dir.join("_cursio");
            let rc = (!asked && !known).then(|| RcLines {
                file: home.join(".zshrc"),
                lines: vec![
                    format!("fpath=({} $fpath)", under(home, &dir.display().to_string())),
                    "autoload -Uz compinit && compinit".to_string(),
                ],
            });
            Plan { file, rc }
        }
        Shell::Bash => {
            let file = folder.map(Path::to_path_buf).unwrap_or_else(|| data.join("bash-completion").join("completions")).join("cursio");
            let shown = under(home, &file.display().to_string());
            // Terminal.app opens a login shell, which reads .bash_profile and not .bashrc.
            let rc_file = home.join(if cfg!(target_os = "macos") { ".bash_profile" } else { ".bashrc" });
            let rc = folder.is_none().then(|| RcLines {
                file: rc_file,
                lines: vec![format!("[ -f {shown} ] && . {shown}")],
            });
            Plan { file, rc }
        }
        Shell::Fish => {
            // fish loads what is in this folder by itself.
            let file = folder.map(Path::to_path_buf).unwrap_or_else(|| config.join("fish").join("completions")).join("cursio.fish");
            Plan { file, rc: None }
        }
        Shell::PowerShell => {
            // PowerShell reads no folder of completions, and its profile is the person's own: the file is kept beside the settings of Cursio and
            // `put_in_place` says the line that loads it, which is not written anywhere.
            let dir = folder.map(Path::to_path_buf).unwrap_or_else(|| crate::os_paths::config_dir().join("cursio"));
            Plan { file: dir.join("cursio-completions.ps1"), rc: None }
        }
    }
}

/// Whether the folder can be written to by this person.
fn can_write(dir: &Path) -> bool {
    crate::os_fs::can_write_into(dir, false)
}

/// The folders of zsh's `fpath` as this person's zsh has them (its rc files are read: that is where they add to it).
/// Slow, as any shell that is started for its rc files is; anything that is not a folder is left out.
pub(crate) fn ask_zsh_fpath() -> Vec<PathBuf> {
    let Some(shell) = crate::os_paths::login_shell_path().filter(|shell| shell.ends_with("zsh")) else {
        return Vec::new();
    };
    crate::agents::login_shell_output(&shell, "print -rl -- $fpath", Duration::from_secs(8))
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('/'))
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir())
        .collect()
}

/// Whether a file already has this line (as a line of its own).
fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|have| have.trim() == line)
}

/// Adds `bytes` to the end of a file that is open for appending, or nothing: a write that the disk cuts half way (a full disk, a size
/// limit) is cut back to the length that the file had, because half of a line in the person's own rc file is a syntax error in every
/// shell that they open. `write` is what puts the bytes in (a test makes it fail half way, which a disk does not do on demand).
fn append_whole(
    file: &mut std::fs::File,
    bytes: &[u8],
    write: &mut dyn FnMut(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let before = file.metadata()?.len();
    write(file, bytes).inspect_err(|_| {
        let _ = file.set_len(before);
    })
}

/// The comment that `install` writes above the lines it adds to a person's own rc file, so that `uninstall` can tell its own block from the person's lines.
pub const MARKER: &str = "# Added by `cursio completions install`";

/// What is said and done to put the script in place: the file is written, and if the shell has to be told where to look,
/// the lines are said first and added to its rc file only after a yes (or `yes`). Says what it did.
pub fn put_in_place(
    shell: Shell,
    plan: &Plan,
    yes: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<(), String> {
    let to = |error: std::io::Error| crate::io_words::why(&error);
    if let Some(dir) = plan.file.parent() {
        std::fs::create_dir_all(dir).map_err(|error| crate::io_words::cannot("make", dir.display(), &crate::atomic_file::folder_cause(dir, error)))?;
    }
    // Whole or not at all: the shell reads this file every time it starts, and half of a script is an error in every window.
    crate::atomic_file::write(&plan.file, script(shell).as_bytes(), crate::atomic_file::Mode::Usual)
        .map_err(|error| crate::io_words::cannot("write", plan.file.display(), &error))?;
    writeln!(out, "Wrote the {} completions to {}", shell.word(), plan.file.display()).map_err(to)?;
    let Some(rc) = &plan.rc else {
        if shell == Shell::PowerShell {
            writeln!(out, "PowerShell loads them when your profile does (`$PROFILE` is its path; Cursio does not change it). Add this line to it:").map_err(to)?;
            writeln!(out, "    . {}", powershell_quoted(&plan.file.display().to_string())).map_err(to)?;
        } else {
            writeln!(out, "{} looks there by itself: open a new terminal to use them.", shell.word()).map_err(to)?;
        }
        return Ok(());
    };
    // Bytes, and added to rather than written over: an rc file with a letter in Latin-1 in a comment is not UTF-8, and is
    // still the person's whole shell. A file that cannot be read is said so and left alone.
    let read_rc = || match crate::os_fs::read_their_bytes(&rc.file) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(crate::io_words::cannot_at("read", &rc.file, &error)),
    };
    let old = read_rc()?;
    let seen = String::from_utf8_lossy(&old);
    if rc.lines.iter().all(|line| has_line(&seen, line)) {
        writeln!(out, "{} already has the lines that find them: open a new terminal to use them.", rc.file.display())
            .map_err(to)?;
        return Ok(());
    }
    writeln!(out, "{} needs to be told where they are. This is added at the end of {}:", shell.word(), rc.file.display())
        .map_err(to)?;
    for line in &rc.lines {
        writeln!(out, "    {line}").map_err(to)?;
    }
    let answer = if yes {
        true
    } else {
        write!(out, "Add it? [y/N] ").map_err(to)?;
        out.flush().map_err(to)?;
        let reply = crate::os_fs::read_piped_line(input).map_err(to)?;
        matches!(reply.trim().to_ascii_lowercase().as_str(), "y" | "yes")
    };
    if !answer {
        writeln!(out, "{} was not changed. Add those lines when you like.", rc.file.display()).map_err(to)?;
        return Ok(());
    }
    // The turn for the folder, and the file read again under it: a second Cursio that was told the same at this moment (`cursio completions
    // install` in two windows) has added the lines while this one looked or waited for its yes, and they are not put in twice.
    let _turn = crate::install::hold(&rc.file);
    let old = read_rc()?;
    if rc.lines.iter().all(|line| has_line(&String::from_utf8_lossy(&old), line)) {
        writeln!(out, "{} already has the lines that find them: open a new terminal to use them.", rc.file.display())
            .map_err(to)?;
        return Ok(());
    }
    let mut added = String::new();
    if !old.is_empty() && !old.ends_with(b"\n") {
        added.push('\n');
    }
    added.push('\n');
    added.push_str(MARKER);
    added.push('\n');
    for line in &rc.lines {
        added.push_str(line);
        added.push('\n');
    }
    let wrote = |error: std::io::Error| crate::io_words::cannot("write", rc.file.display(), &error);
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open(&rc.file).map_err(wrote)?;
    append_whole(&mut file, added.as_bytes(), &mut |file, bytes| file.write_all(bytes)).map_err(wrote)?;
    writeln!(out, "Added to {}: open a new terminal to use the completions.", rc.file.display()).map_err(to)?;
    Ok(())
}

pub const USAGE: &str = "usage: cursio completions zsh|bash|fish|powershell
       cursio completions install [zsh|bash|fish|powershell] [--yes] [--dir DIR]
       the completions of the whole command line for a shell, printed; or put where
       the shell looks (zsh: a folder of your fpath that you can write to; bash and
       fish: their usual folders). A line that has to go into ~/.zshrc or
       ~/.bash_profile is shown first and added only if you say yes (--yes says it).
       PowerShell (pwsh is the same) reads no folder: its file is kept beside the
       settings of Cursio, and the line for your profile ($PROFILE) that loads it is
       only said, never written
       --dir puts the file in that folder and leaves the rc files alone
       cursio completions uninstall [zsh|bash|fish|powershell] [--dry-run] [--dir DIR]
       the way back of install, and of nothing else: takes out the script that install
       wrote, and the comment with the lines under it that it added to ~/.zshrc or
       ~/.bash_profile (every other line of yours stays as it is); with no shell named
       it looks at all four. --dry-run says what it would take out and takes nothing;
       --dir looks in that folder only and leaves the rc files alone. A second run
       says that there is nothing to take out
       The scripts complete the numbers of panes and tabs and the names of machines
       (after --machine, and where a verb takes one) by asking, while you type,
       cursio completions names panes|tabs|machines [--described] [--shell SHELL]
       one to a line, from the session server of this computer (never started for
       it) and from the config; nothing after 300 ms or on any failure. A name that
       the shell the script is for would run or change is left out (--shell says
       which: PowerShell quotes every name, so it is given more). It is for the
       scripts, not for you to type
";

/// `cursio completions ...`.
pub fn command(args: &[String]) -> i32 {
    let mut free: Vec<&str> = Vec::new();
    let (mut yes, mut folder, mut described, mut dry, mut asking) = (false, None, false, false, None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return 0;
            }
            "--yes" | "-y" => yes = true,
            "--dry-run" => dry = true,
            "--described" => described = true,
            "--shell" => match rest.next().and_then(|word| Shell::of_word(word)) {
                Some(shell) => asking = Some(shell),
                None => {
                    eprintln!("cursio: completions: --shell needs zsh, bash, fish or powershell\n{USAGE}");
                    return 2;
                }
            },
            "--dir" => match rest.next() {
                Some(dir) => folder = Some(PathBuf::from(dir)),
                None => {
                    eprintln!("cursio: completions: --dir needs a folder\n{USAGE}");
                    return 2;
                }
            },
            other if other.starts_with('-') => {
                eprintln!("cursio: completions: {other}?\n{USAGE}");
                return 2;
            }
            other => free.push(other),
        }
    }
    match free.as_slice() {
        [word] if Shell::of_word(word).is_some() && folder.is_none() && !yes && !dry => {
            print!("{}", script(Shell::of_word(word).unwrap_or(Shell::Zsh)));
            0
        }
        ["names", kind] => match Names::of_word(kind) {
            Some(kind) => names::command(kind, described, asking, &mut std::io::stdout()),
            None => {
                eprintln!("cursio: completions: names of what? panes, tabs or machines");
                2
            }
        },
        ["install", ..] if dry => {
            eprintln!("cursio: completions: --dry-run is for `uninstall`; `install` shows the lines it would add to your rc file and asks first\n{USAGE}");
            2
        }
        ["uninstall", rest @ ..] if rest.len() <= 1 => uninstall_verb(rest.first().copied(), folder.as_deref(), dry),
        ["install", rest @ ..] if rest.len() <= 1 => {
            let shell = match rest.first() {
                Some(word) => Shell::of_word(word),
                None => Shell::of_environment(),
            };
            let Some(shell) = shell else {
                eprintln!("cursio: completions: which shell? zsh, bash, fish or powershell ($SHELL says {})\n{USAGE}",
                    std::env::var("SHELL").unwrap_or_default());
                return 2;
            };
            let home = crate::procinfo::home().unwrap_or_else(|| PathBuf::from("/"));
            let fpath = if shell == Shell::Zsh && folder.is_none() { ask_zsh_fpath() } else { Vec::new() };
            let plan = plan(shell, &home, folder.as_deref(), &fpath, &can_write);
            let stdin = std::io::stdin();
            match put_in_place(shell, &plan, yes, &mut stdin.lock(), &mut std::io::stdout()) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("cursio: completions: {error}");
                    1
                }
            }
        }
        _ => {
            eprint!("{USAGE}");
            2
        }
    }
}

/// `cursio completions uninstall [SHELL] [--dry-run] [--dir DIR]`: the way back of `install`, for the shell named or for all four.
fn uninstall_verb(named: Option<&str>, folder: Option<&Path>, dry: bool) -> i32 {
    let shells: Vec<Shell> = match named {
        Some(word) => match Shell::of_word(word) {
            Some(shell) => vec![shell],
            None => {
                eprintln!("cursio: completions: which shell? zsh, bash, fish or powershell\n{USAGE}");
                return 2;
            }
        },
        None => uninstall::SHELLS.to_vec(),
    };
    let home = crate::procinfo::home().unwrap_or_else(|| PathBuf::from("/"));
    // Only zsh has a folder of its own to ask for (its `fpath`), as `install` asks, and only when no folder was named.
    let fpath = if shells.contains(&Shell::Zsh) && folder.is_none() { ask_zsh_fpath() } else { Vec::new() };
    let ask = uninstall::Ask { shells: &shells, named: named.is_some(), folder, dry, summary: true };
    let outcome = uninstall::run(&ask, &home, &fpath, &mut std::io::stdout());
    if outcome.failed.is_empty() {
        0
    } else {
        eprintln!("cursio: completions: not everything was taken out; the lines above say what, and why");
        1
    }
}

pub mod uninstall;

#[cfg(test)]
mod new_verbs_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod names_shell_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(test)]
mod powershell_tests;
#[cfg(test)]
mod parser_flags_tests;
#[cfg(test)]
mod agents_tests;
#[cfg(test)]
mod long_flags_tests;
#[cfg(test)]
mod windows_screen_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-completions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn every_script_names_every_verb_and_the_words_and_flags_after_it() {
        for shell in [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell] {
            let text = script(shell);
            for verb in VERBS {
                assert!(text.contains(verb.name) || text.contains(flag_name(verb.name)), "{shell:?}: {}", verb.name);
                for word in verb.then.iter().chain(verb.flags) {
                    assert!(text.contains(flag_name(word)), "{shell:?}: {} {word}", verb.name);
                }
            }
        }
    }

    #[test]
    fn a_verb_is_listed_once() {
        let mut names: Vec<&str> = VERBS.iter().map(|verb| verb.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn what_the_scripts_say_of_a_quote_is_safe() {
        assert_eq!(single_quoted("a'b"), "'a'\\''b'");
        assert_eq!(fish_quoted("a'b\\c"), "'a\\'b\\\\c'");
        // The menus of zsh split a line at its first colon: no verb has one in its name.
        assert!(VERBS.iter().all(|verb| !verb.name.contains(':')));
    }

    #[test]
    fn zsh_is_given_a_folder_of_its_own_before_homebrews() {
        let home = PathBuf::from("/Users/me");
        let fpath: Vec<PathBuf> = ["/usr/share/zsh/site-functions", "/opt/homebrew/share/zsh/site-functions", "/Users/me/.zfunc"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let all = |_: &Path| true;
        assert_eq!(zsh_folder(&home, &fpath, &all), Some(PathBuf::from("/Users/me/.zfunc")));
        let only_brew = |dir: &Path| dir.starts_with("/opt/homebrew");
        assert_eq!(zsh_folder(&home, &fpath, &only_brew), Some(PathBuf::from("/opt/homebrew/share/zsh/site-functions")));
        let none = |_: &Path| false;
        assert_eq!(zsh_folder(&home, &fpath, &none), None);
        // A folder of the system that is writable by chance is not taken.
        let system = vec![PathBuf::from("/usr/share/zsh/site-functions")];
        assert_eq!(zsh_folder(&home, &system, &all), None);
    }

    #[test]
    fn a_folder_the_fpath_has_needs_no_line_and_one_it_does_not_have_says_what_to_add() {
        let home = PathBuf::from("/Users/me");
        let all = |_: &Path| true;
        let fpath = vec![PathBuf::from("/Users/me/.zfunc")];
        let known = plan(Shell::Zsh, &home, None, &fpath, &all);
        assert_eq!(known, Plan { file: PathBuf::from("/Users/me/.zfunc/_cursio"), rc: None });
        let fresh = plan(Shell::Zsh, &home, None, &[], &all);
        assert_eq!(fresh.file, PathBuf::from("/Users/me/.zsh/completions/_cursio"));
        let rc = fresh.rc.unwrap();
        assert_eq!(rc.file, PathBuf::from("/Users/me/.zshrc"));
        assert_eq!(rc.lines, ["fpath=(~/.zsh/completions $fpath)", "autoload -Uz compinit && compinit"]);
        // A folder that was asked for is where it goes, and no rc file is spoken of.
        let asked = plan(Shell::Zsh, &home, Some(Path::new("/tmp/x")), &[], &all);
        assert_eq!((asked.file, asked.rc), (PathBuf::from("/tmp/x/_cursio"), None));
    }

    #[test]
    fn bash_and_fish_have_their_usual_places() {
        let home = PathBuf::from("/Users/me");
        let all = |_: &Path| true;
        // These two read the environment, which a test does not change: what follows holds for a person who has not either.
        if std::env::var_os("XDG_DATA_HOME").is_none() {
            let bash = plan(Shell::Bash, &home, None, &[], &all);
            assert_eq!(bash.file, PathBuf::from("/Users/me/.local/share/bash-completion/completions/cursio"));
            let line = &bash.rc.unwrap().lines[0];
            assert_eq!(line, "[ -f ~/.local/share/bash-completion/completions/cursio ] && . ~/.local/share/bash-completion/completions/cursio");
        }
        if std::env::var_os("XDG_CONFIG_HOME").is_none() {
            let fish = plan(Shell::Fish, &home, None, &[], &all);
            assert_eq!((fish.file, fish.rc), (PathBuf::from("/Users/me/.config/fish/completions/cursio.fish"), None));
        }
    }

    #[test]
    fn the_rc_file_is_not_touched_without_a_yes_and_is_not_touched_twice() {
        let home = temp("rc");
        let plan = Plan {
            file: home.join("comp/_cursio"),
            rc: Some(RcLines { file: home.join(".zshrc"), lines: vec!["fpath=(~/comp $fpath)".into()] }),
        };
        std::fs::write(home.join(".zshrc"), "# mine\nexport A=1").unwrap();

        // No answer, or no: the script is written, and the rc file is as it was.
        let mut said = Vec::new();
        put_in_place(Shell::Zsh, &plan, false, &mut "n\n".as_bytes(), &mut said).unwrap();
        let said = String::from_utf8(said).unwrap();
        assert!(said.contains("    fpath=(~/comp $fpath)") && said.contains("Add it? [y/N]"), "{said}");
        assert_eq!(std::fs::read_to_string(home.join(".zshrc")).unwrap(), "# mine\nexport A=1");
        assert_eq!(std::fs::read_to_string(home.join("comp/_cursio")).unwrap(), script(Shell::Zsh));
        put_in_place(Shell::Zsh, &plan, false, &mut "".as_bytes(), &mut Vec::new()).unwrap();
        assert_eq!(std::fs::read_to_string(home.join(".zshrc")).unwrap(), "# mine\nexport A=1");

        // A yes: the line is added at the end, after what was there, with a note of where it came from.
        put_in_place(Shell::Zsh, &plan, false, &mut "Y\n".as_bytes(), &mut Vec::new()).unwrap();
        let rc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
        assert!(rc.starts_with("# mine\nexport A=1\n"), "{rc}");
        assert!(rc.ends_with("# Added by `cursio completions install`\nfpath=(~/comp $fpath)\n"), "{rc}");

        // It is there now: nothing is asked and nothing is added again.
        let mut said = Vec::new();
        put_in_place(Shell::Zsh, &plan, true, &mut "".as_bytes(), &mut said).unwrap();
        assert!(String::from_utf8(said).unwrap().contains("already has the lines"));
        assert_eq!(std::fs::read_to_string(home.join(".zshrc")).unwrap(), rc);

        // --yes says yes for a person who has not got the line yet.
        let other = Plan { rc: Some(RcLines { file: home.join(".other"), lines: vec!["x".into()] }), ..plan };
        put_in_place(Shell::Zsh, &other, true, &mut "".as_bytes(), &mut Vec::new()).unwrap();
        assert!(std::fs::read_to_string(home.join(".other")).unwrap().contains("\nx\n"));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Windows PowerShell 5.1 puts the mark of UTF-8 in front of what it pipes (`'y' | cursio completions install zsh`), and an answer that began with it was no yes: the rc file stayed as it
    /// was and the person read `was not changed`. A Unix reads the line as it comes (`drop_text_mark`).
    #[test]
    fn a_yes_that_comes_with_the_mark_of_windows_powershell_is_a_yes() {
        let home = temp("rc-mark");
        let plan = Plan {
            file: home.join("comp/_cursio"),
            rc: Some(RcLines { file: home.join(".zshrc"), lines: vec!["fpath=(~/comp $fpath)".into()] }),
        };
        std::fs::write(home.join(".zshrc"), "# mine\n").unwrap();
        let mut said = Vec::new();
        put_in_place(Shell::Zsh, &plan, false, &mut "\u{feff}y\r\n".as_bytes(), &mut said).unwrap();
        let rc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
        assert_eq!(rc.contains("fpath=(~/comp $fpath)"), cfg!(windows), "a yes with the mark in front of it: {rc} / {}", String::from_utf8_lossy(&said));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn an_rc_file_that_is_not_utf8_is_added_to_and_never_replaced() {
        let home = temp("latin1");
        let plan = Plan {
            file: home.join("comp/_cursio"),
            rc: Some(RcLines { file: home.join(".zshrc"), lines: vec!["fpath=(~/comp $fpath)".into()] }),
        };
        // A comment written in Latin-1 (an \xe9), and no newline at the end.
        let mine: &[u8] = b"# caf\xe9 au lait\nexport A=1";
        std::fs::write(home.join(".zshrc"), mine).unwrap();
        put_in_place(Shell::Zsh, &plan, true, &mut "".as_bytes(), &mut Vec::new()).unwrap();
        let rc = std::fs::read(home.join(".zshrc")).unwrap();
        assert!(rc.starts_with(mine), "what the person had is kept, byte for byte: {:?}", String::from_utf8_lossy(&rc));
        assert!(rc.ends_with(b"\n# Added by `cursio completions install`\nfpath=(~/comp $fpath)\n"));
        // And it is told what is there, so that it is not added twice.
        let mut said = Vec::new();
        put_in_place(Shell::Zsh, &plan, true, &mut "".as_bytes(), &mut said).unwrap();
        assert!(String::from_utf8(said).unwrap().contains("already has the lines"));
        assert_eq!(std::fs::read(home.join(".zshrc")).unwrap(), rc);
        // What cannot be read (here, a folder where the file should be) is said, and nothing is made of it. The words are `io_words`'
        // (it said `Is a directory (os error 21)` before: the system's own text, with the number, as the other lines had been mended).
        let folder = Plan { rc: Some(RcLines { file: home.join("comp"), lines: vec!["x".into()] }), ..plan };
        let error = put_in_place(Shell::Zsh, &folder, true, &mut "".as_bytes(), &mut Vec::new()).unwrap_err();
        assert_eq!(error, format!("cannot read {}: it is a folder, not a file", home.join("comp").display()));
        assert!(home.join("comp").is_dir(), "the folder is as it was");
        let _ = std::fs::remove_dir_all(home);
    }

    /// The scripts are for real shells: each one reads its own, where there is one on this computer.
    #[test]
    fn the_shells_that_are_here_read_their_scripts() {
        let dir = temp("syntax");
        for (shell, program, check) in [(Shell::Zsh, "zsh", "-n"), (Shell::Bash, "bash", "-n"), (Shell::Fish, "fish", "--no-execute")] {
            let file = dir.join(format!("script.{}", shell.word()));
            std::fs::write(&file, script(shell)).unwrap();
            match std::process::Command::new(program).arg(check).arg(&file).output() {
                Ok(done) => assert!(done.status.success(), "{program}: {}", String::from_utf8_lossy(&done.stderr)),
                Err(_) => eprintln!("SKIPPED: no {program} here to read its script"),
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What bash would offer, asked as bash asks: the words typed so far, and which of them is being typed.
    #[cfg(unix)]
    fn bash_offers(typed: &[&str]) -> Option<Vec<String>> {
        let dir = temp(&format!("bash{}", typed.join("_").replace(['-', '/'], "")));
        let file = dir.join("cursio.bash");
        std::fs::write(&file, script(Shell::Bash)).unwrap();
        let line = format!(
            "source {}; COMP_WORDS=({}); COMP_CWORD={}; _cursio; printf '%s\\n' \"${{COMPREPLY[@]}}\"",
            file.display(),
            typed.join(" "),
            typed.len() - 1
        );
        let done = std::process::Command::new("bash").arg("-c").arg(line).output().ok()?;
        let _ = std::fs::remove_dir_all(dir);
        // An empty COMPREPLY still prints its one empty line.
        Some(String::from_utf8_lossy(&done.stdout).lines().filter(|line| !line.is_empty()).map(str::to_string).collect())
    }

    #[cfg(unix)]
    #[test]
    fn bash_offers_the_verbs_then_the_words_then_the_flags() {
        let Some(verbs) = bash_offers(&["cursio", "ho"]) else {
            eprintln!("SKIPPED: no bash here");
            return;
        };
        assert_eq!(verbs, ["hooks"]);
        // The verbs, then the agents whose cards have hooks (`hook_agents`): a card that gets hooks later is offered without this line changing.
        let mut with_hooks = vec!["install", "uninstall", "status", "look"];
        with_hooks.extend(hook_agents());
        assert_eq!(bash_offers(&["cursio", "hooks", ""]).unwrap(), with_hooks);
        assert_eq!(bash_offers(&["cursio", "hooks", "install", "c"]).unwrap(), ["claude", "codex", "cursor"]);
        assert_eq!(bash_offers(&["cursio", "hooks", "install", "claude", "--d"]).unwrap(), ["--dry-run"]);
        assert_eq!(bash_offers(&["cursio", "worktree", "n"]).unwrap(), ["new"]);
        // `uninstall` is offered after `install` (the way back of it); the line was `...install"]` before it was added.
        assert_eq!(bash_offers(&["cursio", "completions", ""]).unwrap(), ["zsh", "bash", "fish", "powershell", "install", "uninstall"]);
        // Where there is nothing to offer, nothing is: the shell then offers files.
        assert!(bash_offers(&["cursio", "ps", ""]).unwrap().is_empty());
    }
}
