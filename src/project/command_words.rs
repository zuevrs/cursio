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
    text.rsplit('/').next().unwrap_or(text)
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
    let mut words: Vec<&str> = line.split_whitespace().collect();
    loop {
        match words.first().copied() {
            Some("exec") => words.remove(0),
            Some("cd") => match words.iter().position(|word| ends_the_command(word)) {
                Some(at) => {
                    words.drain(..=at);
                    ""
                }
                None => break,
            },
            _ => break,
        };
    }
    words.into_iter().take_while(|word| !ends_the_command(word)).map(str::to_string).collect()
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
/// (`cursio acp`), the tools it hands the agent (`cursio mcp`) and what an agent's hooks call (`cursio hooks`). They run beside an
/// agent and are no program of the person's. The program is Cursio by the rule that every place that has a path asks
/// (`remote_update::is_cursio_path`): `cursio`, in either case, or the file of a build, as a Computer that Cursio updated runs it on
/// Linux (`~/.cursio/bin/cursio-<build>`, which is what its panes are given as `CURSIO_BIN`), or the link `~/.cursio/bin/current`, which
/// is what they are given on a Mac (`current_exe` does not follow the link there); not any `cursio-...`, which may be a program of the
/// person's own or cargo's test binary, and not a program that is only called `current`.
pub fn is_cursio_helper(args: &[String]) -> bool {
    args.first().is_some_and(|program| crate::remote_update::is_cursio_path(program.trim_start_matches('-').to_ascii_lowercase()))
        && args.get(1).is_some_and(|verb| matches!(verb.as_str(), "acp" | "mcp" | "hooks"))
}
