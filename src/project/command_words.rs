//! What a person calls a program they started, read back from the arguments the system keeps of it: the words that were typed
//! (`npm run dev`, `cargo build`, `node server.js`, `pytest`), and not the name of the file that runs (`node` for npm, a version
//! number for an agent). The rows of what runs in a pane are named by these (`workspace/proc_rows.rs`), and the same words tell
//! Cursio's own helper programs (`cursio acp`, `cursio mcp`, `cursio hooks`) from the person's.

use crate::procinfo::is_shell;

/// The most words a name has: a program and what it was told to do (`npm run dev`, `docker compose up`).
const WORDS: usize = 3;
/// The longest a word is that goes into a name: a longer one is an argument of the program and not what it was told to do.
const WORD_LONGEST: usize = 24;

/// The last part of a path, with the dashes of a login shell (`-zsh`) taken off.
fn base(text: &str) -> &str {
    let text = text.trim_start_matches('-');
    crate::os_paths::last_part(text)
}

/// Whether an argument can be a part of a name: a plain word (`build`, `run`, `serve:dev`, `600`), and not a flag, a path or an
/// assignment.
fn is_word(arg: &str) -> bool {
    arg.chars().count() <= WORD_LONGEST
        && arg.starts_with(|ch: char| ch.is_alphanumeric())
        && arg.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':'))
}

/// Whether a word is what ends one command in a line of a shell: only what comes before it is the program.
fn ends_the_command(word: &str) -> bool {
    word.ends_with(';') || matches!(word, "&&" | "||" | "|" | "&")
}

/// The program and what it was told to do, in up to three words, as it would be typed. An interpreter that runs a script is told by the
/// script (`node server.js`; a tool that is installed as a script is its own name: `node /opt/homebrew/bin/npm run dev` is `npm run dev`),
/// a shell that was given a line is told by the line (`sh -c 'sleep 600'` is `sleep 600`), a shell that runs a script is told by the script
/// (`bash deploy.sh staging`; a script with no extension that sits in a folder is its own name, as a script that starts with `#!/bin/sh` is
/// seen by the system: `/bin/sh /app/bin/deploy staging` is `deploy staging`), and the words after the program are kept
/// while they are plain words: a flag, a path or a number of flags ends them (`pytest tests/ -x` is `pytest`, `cargo build --release` is
/// `cargo build`). `fallback` is the name the system gave the process, for when its arguments cannot be read.
pub fn command_words(args: &[String], fallback: &str) -> String {
    let Some(program) = args.first().map(|arg| base(arg)).filter(|name| !name.is_empty()) else {
        return fallback.to_string();
    };
    let rest = &args[1..];
    if is_shell(program) {
        if let Some(line) = rest.iter().position(|arg| arg == "-c").and_then(|at| rest.get(at + 1)) {
            let first = first_command(line);
            return if first.is_empty() { program.to_string() } else { command_words(&first, program) };
        }
        // A shell of the person's has no script (`zsh`, `bash -l`); one that runs a script is told by it.
        return match rest.iter().position(|arg| !arg.starts_with('-')) {
            Some(at) => {
                let (words, after) = script_of(program, &rest[at..]);
                with_plain_words(words, after)
            }
            None => program.to_string(),
        };
    }
    let lowered = program.to_ascii_lowercase();
    let interpreter = matches!(lowered.as_str(), "node" | "nodejs" | "bun" | "deno" | "ruby" | "perl" | "java") || lowered.starts_with("python");
    let (words, after) = if interpreter { script_of(program, rest) } else { (vec![program.to_string()], rest) };
    with_plain_words(words, after)
}

/// The words of a name, and what the program was told after them for as long as it is plain words (three words at most).
fn with_plain_words(mut words: Vec<String>, after: &[String]) -> String {
    for arg in after {
        if words.len() >= WORDS || !is_word(arg) {
            break;
        }
        words.push(arg.clone());
    }
    words.join(" ")
}

/// The first command of a line that a shell was given. A folder that the line goes into (`cd web && npm run dev`) or an `exec` that
/// replaces the shell is not the program: the command after it is.
fn first_command(line: &str) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    // A place that moves on and is not taken out of the list: a line that goes into a folder a hundred thousand times costs what its words cost.
    let mut from = 0;
    while let Some(&word) = words.get(from) {
        match word {
            "exec" => from += 1,
            "cd" => match words[from..].iter().position(|word| ends_the_command(word)) {
                Some(at) => from += at + 1,
                None => break,
            },
            _ => break,
        }
    }
    words[from..].iter().copied().take_while(|word| !ends_the_command(word)).map(str::to_string).collect()
}

/// What an interpreter was asked to run: the words that name it, and what is left of the arguments after it. A script that has an
/// extension is told with its interpreter (`node server.js`), one that has none and sits in a folder is a tool that is installed
/// (`npm`), a module is `python -m http.server`, and code given on the command line has no name but the interpreter's.
fn script_of<'a>(program: &str, rest: &'a [String]) -> (Vec<String>, &'a [String]) {
    let mut at = 0;
    while let Some(arg) = rest.get(at) {
        match arg.as_str() {
            "-c" | "-e" | "-p" | "--eval" | "--print" => return (vec![program.to_string()], &[]),
            "-m" => {
                return match rest.get(at + 1).filter(|module| !module.is_empty()) {
                    Some(module) => (vec![program.to_string(), "-m".to_string(), module.clone()], &rest[at + 2..]),
                    None => (vec![program.to_string()], &[]),
                };
            }
            flag if flag.starts_with('-') => at += 1,
            script => {
                let name = base(script);
                if name.contains('.') && !name.starts_with('.') {
                    return (vec![program.to_string(), name.to_string()], &rest[at + 1..]);
                }
                if script.contains('/') && !name.is_empty() {
                    return (vec![name.to_string()], &rest[at + 1..]);
                }
                // `bun run dev`: not a script, what the program was told to do.
                return (vec![program.to_string()], &rest[at..]);
            }
        }
    }
    (vec![program.to_string()], &[])
}

/// Whether these arguments start one of Cursio's own helper programs: the one that speaks an agent's protocol in a Thread's pane
/// (`cursio acp`), the tools it hands the agent (`cursio mcp`), what an agent's hooks call (`cursio hook`, and `cursio hooks`), and the status
/// line that Claude Code runs (`cursio statusline`), the relay that joins Codex's shared server (`cursio app-server`, which the Thread's start for Codex runs: the head's card listed it with a Stop, b716), and the shell that an agent runs a hook through, for as long as it stays (`fix179` t4, b697:
/// Codex's `notify` is `sh -c '... "$CURSIO_BIN" hook codex "$1"'`, and a look that fell on it listed `[` as a program of the person's, and `1
/// running` stood in the head for the seconds that the window keeps a look). They run beside an agent and are no program of the person's. The
/// program is Cursio by the rule that every place that has a path asks
/// (`remote_update::is_cursio_path`): `cursio`, in either case, or the file of a build, as a Computer that Cursio updated runs it on
/// Linux (`~/.cursio/bin/cursio-<build>`, which is what its panes are given as `CURSIO_BIN`), or the link `~/.cursio/bin/current`, which
/// is what they are given on a Mac (`current_exe` does not follow the link there); not any `cursio-...`, which may be a program of the
/// person's own or cargo's test binary, and not a program that is only called `current`. What a person or an agent runs of Cursio's
/// command line for itself (`cursio screen`, `cursio git`) is a program of theirs. The holder is Cursio's too: the one shell that keeps the group
/// of an agent's adapter from being given to another program while the adapter's helpers still run in it (`os_process::guard_group_gently`). It sits
/// beside the agent in every Thread, and the card of a Thread's programs listed it as a program of the person's, a row with a Stop under a Thread that
/// ran nothing, and a line `Processes` in the menu of one that was quiet.
pub fn is_cursio_helper(args: &[String]) -> bool {
    runs_a_helper_verb(args) || is_the_shell_of_a_hook(args) || crate::os_process::is_holder(args)
}

/// Whether a word is Cursio's own program by its path (the case is ignored, as every place that asks it does).
fn is_cursios_program(word: &str) -> bool {
    crate::remote_update::is_cursio_path(word.to_ascii_lowercase())
}

/// Cursio's program with a verb that is its own plumbing for an agent.
fn runs_a_helper_verb(args: &[String]) -> bool {
    args.first().is_some_and(|program| is_cursios_program(program.trim_start_matches('-')))
        && args.get(1).is_some_and(|verb| matches!(verb.as_str(), "acp" | "mcp" | "hooks" | "hook" | "statusline" | "app-server"))
}

/// A shell that was given the line of an agent's hook: `-c LINE` (or a cluster of flags that has the `c`: `-lc`) and the line RUNS Cursio's `hook` for an
/// agent, as the lines that Cursio writes into an agent's settings do (`hooks::run_for`): Cursio's program (the pane's `CURSIO_BIN`, or its path), then
/// `hook`, then the agent's name. A line that only speaks of a hook, or runs another command of Cursio's, is the person's, and so is a shell that runs a
/// script. On Windows the line is PowerShell's (`os_shell::hook_line`), and what runs it is `cmd /c`, a Git Bash with `-c`, or PowerShell itself with
/// `-Command`.
fn is_the_shell_of_a_hook(args: &[String]) -> bool {
    let Some(program) = args.first() else { return false };
    let name = shell_name(program);
    let rest = &args[1..];
    let line: Option<String> = if name.eq_ignore_ascii_case("powershell") || name.eq_ignore_ascii_case("pwsh") {
        // The flags before `-Command` are PowerShell's own, and a flag may be cut short and is read in any case.
        let is_command = |arg: &String| {
            let flag = arg.to_ascii_lowercase();
            flag.len() > 1 && "-command".starts_with(&flag)
        };
        rest.iter().position(is_command).and_then(|at| rest.get(at + 1)).cloned()
    } else if name.eq_ignore_ascii_case("cmd") {
        // `/c` takes everything after it for the line, which the system has already cut into words.
        rest.iter().position(|arg| arg.eq_ignore_ascii_case("/c")).map(|at| rest[at + 1..].join(" "))
    } else if is_shell(name) {
        let is_the_flag_of_a_line = |arg: &String| arg.len() > 1 && arg.starts_with('-') && !arg.starts_with("--") && arg.contains('c') && arg[1..].chars().all(|ch| ch.is_ascii_alphabetic());
        // Only the flags that come before a script or a line are the shell's: a `-c` after the name of a script is the script's own.
        rest.iter().take_while(|arg| arg.starts_with('-')).position(is_the_flag_of_a_line).and_then(|at| rest.get(at + 1)).cloned()
    } else {
        None
    };
    let Some(line) = line else { return false };
    let powershell_bin = format!("({})", crate::os_shell::HOOK_BIN);
    let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches(['"', '\''])).collect();
    words.windows(3).any(|at| at[1] == "hook" && (matches!(at[0], "$CURSIO_BIN" | "${CURSIO_BIN}") || at[0] == powershell_bin || is_cursios_program(at[0])))
}

/// The name of a program as a shell is told: the last part of its path with the dashes of a login shell taken off, and no `.exe` after it (a Windows
/// names its programs with it, and a person writes them without).
fn shell_name(program: &str) -> &str {
    let name = base(program);
    match name.len().checked_sub(4).and_then(|at| name.get(at..).map(|tail| (at, tail))) {
        Some((at, tail)) if tail.eq_ignore_ascii_case(".exe") => &name[..at],
        _ => name,
    }
}

/// Programs that an agent starts for its own tools and that a person does not run in a pane: language servers, by the name of the program.
pub(crate) const LANGUAGE_SERVERS: &[&str] =
    &["rust-analyzer", "gopls", "typescript-language-server", "pyright-langserver", "basedpyright-langserver", "pylsp", "clangd", "lua-language-server", "kavaten-langserver"];

/// How many of the first arguments of a process are looked at for the name of a tool's server: the package, the module or the script come first.
const MACHINERY_ARGS: usize = 12;

/// The longest argument that is looked at: the path of a package is far shorter, and one this long is data that a program was given.
const MACHINERY_ARG_LONGEST: usize = 2048;

/// Whether these arguments start a program that an agent keeps for ITSELF: the server of one of its tools (the servers of the Model Context Protocol,
/// which an agent starts from its own list, by the names that their packages and scripts have), a kernel for its code tool, or a language server. They
/// run below an agent while it is at rest and are no work that a person began or that a tool of the agent was asked to run, so the rows of a Thread's
/// pane do not count them (`workspace/proc_rows.rs`, b716). It is told by the NAMES in the arguments and no more: a server that is called by a name nobody
/// knows is a row, as is everything that a person or a tool ran, because a program that cannot be stopped from the list is worse than a row too many.
pub fn is_agent_machinery(args: &[String]) -> bool {
    let Some(program) = args.first().map(|arg| base(arg)) else { return false };
    if LANGUAGE_SERVERS.iter().any(|name| program.eq_ignore_ascii_case(name)) {
        return true;
    }
    args.iter().take(MACHINERY_ARGS).filter(|arg| arg.len() <= MACHINERY_ARG_LONGEST).any(|arg| names_a_tool_server(arg))
}

/// Whether one argument names a tool's server: a package of the protocol's own set, a package or script whose name says that it serves the protocol
/// (`mcp-server-git`, `exa-mcp-server`, `chrome-devtools-mcp@latest`, `@playwright/mcp`), the module of a kernel, or `node_repl`, the server that omp and Codex
/// keep for their code tool and that has no `mcp` in its name (b2646). It is told by its own name, the last part of a path, so that the folder of a project
/// that is called so, a longer name (`node_repl_demo`) and a script with an extension (`node_repl.js`) stay a person's row.
fn names_a_tool_server(arg: &str) -> bool {
    let low = arg.to_ascii_lowercase();
    if low.contains("@modelcontextprotocol/") || low.contains("ipykernel_launcher") || low.contains("kernel_gateway") {
        return true;
    }
    let parts: Vec<&str> = low.split('/').collect();
    parts.iter().enumerate().any(|(at, part)| {
        // A version after the name (`chrome-devtools-mcp@latest`) is no part of it; a scope (`@playwright`) is not cut.
        let name = if part.starts_with('@') { part } else { part.split('@').next().unwrap_or(part) };
        name.starts_with("mcp-server")
            || name.starts_with("mcp_server")
            || name == "mcp-remote"
            || name.ends_with("-mcp")
            || name.ends_with("_mcp")
            || name.ends_with("-mcp-server")
            || (name == "mcp" && at > 0 && parts[at - 1].starts_with('@'))
            || (name == "node_repl" && at + 1 == parts.len())
    })
}

#[cfg(test)]
#[path = "command_words_long_tests.rs"]
mod long_tests;
