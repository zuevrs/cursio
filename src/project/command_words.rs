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
/// a shell that was given a line is told by the line (`sh -c 'sleep 600'` is `sleep 600`), and the words after the program are kept
/// while they are plain words: a flag, a path or a number of flags ends them (`pytest tests/ -x` is `pytest`, `cargo build --release` is
/// `cargo build`). `fallback` is the name the system gave the process, for when its arguments cannot be read.
pub fn command_words(args: &[String], fallback: &str) -> String {
    let Some(program) = args.first().map(|arg| base(arg)).filter(|name| !name.is_empty()) else {
        return fallback.to_string();
    };
    let rest = &args[1..];
    if is_shell(program) {
        let line = rest.iter().position(|arg| arg == "-c").and_then(|at| rest.get(at + 1));
        let first: Vec<String> = line.map(|line| line.split_whitespace().take_while(|word| !ends_the_command(word)).map(str::to_string).collect()).unwrap_or_default();
        return if first.is_empty() { program.to_string() } else { command_words(&first, program) };
    }
    let lowered = program.to_ascii_lowercase();
    let interpreter = matches!(lowered.as_str(), "node" | "nodejs" | "bun" | "deno" | "ruby" | "perl" | "java") || lowered.starts_with("python");
    let (mut words, after) = if interpreter { script_of(program, rest) } else { (vec![program.to_string()], rest) };
    for arg in after {
        if words.len() >= WORDS || !is_word(arg) {
            break;
        }
        words.push(arg.clone());
    }
    words.join(" ")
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
/// agent and are no program of the person's.
pub fn is_cursio_helper(args: &[String]) -> bool {
    args.first().map(|arg| base(arg)).is_some_and(|program| program.eq_ignore_ascii_case("cursio"))
        && args.get(1).is_some_and(|verb| matches!(verb.as_str(), "acp" | "mcp" | "hooks"))
}
