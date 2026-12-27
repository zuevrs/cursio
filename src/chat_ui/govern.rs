//! What the window keeps to itself of the agent's asks and of what its turns did: a permission that the user chose to give for the rest of
//! the session ("Always allow"), and the drift of a turn from its plan.
//!
//! A permission is remembered by the kind of call it was, and for a command by its program, never as "everything": a call that names a
//! private file, goes outside the project, or is a command line that does more than one thing is asked about every time, and so is a
//! command that is not on the short list of those that only look or build. What is decided is a plain function with a test; the button,
//! the chip and the banner are thin.

use super::*;
use crate::acp::plan::Phase;
use crate::design::{Form, Shaped};

/// The most of a command line that can be remembered. The agent cuts what it shows of one at 160 characters, and a cut line is not the
/// command that would run.
const MOST_COMMAND: usize = 150;

/// The programs that only look, whatever they are given (a command that redirects or chains is turned away before this is asked).
const LOOKS: &[&str] =
    &["ls", "cat", "head", "tail", "wc", "pwd", "echo", "which", "file", "stat", "diff", "date", "uname", "whoami", "grep", "basename", "dirname"];

/// The programs with subcommands, and the subcommands of each that only look or build in the project. A command is remembered as the
/// program and its subcommand: `cargo test` is not `cargo publish`.
const SUBCOMMANDS: &[(&str, &[&str])] = &[
    ("git", &["status", "diff", "log", "show", "blame", "ls-files", "rev-parse", "describe", "shortlog"]),
    ("cargo", &["check", "test", "build", "clippy", "doc", "tree", "metadata", "bench", "fmt"]),
    ("npm", &["test"]),
    ("pnpm", &["test"]),
    ("yarn", &["test"]),
    ("bun", &["test"]),
    ("go", &["build", "test", "vet", "fmt", "list"]),
];

/// Words in a path or a command that make it private: keys, credentials, the settings of a shell, what runs by itself (hooks, CI), and
/// the folder of git itself. A call that has one of them is asked about each time.
const PRIVATE: &[&str] = &[
    ".ssh",
    ".aws",
    ".gnupg",
    ".env",
    "id_rsa",
    "id_ed25519",
    "authorized_keys",
    ".netrc",
    ".npmrc",
    ".pypirc",
    "credential",
    "secret",
    "password",
    "keychain",
    ".zshrc",
    ".zprofile",
    ".bashrc",
    ".bash_profile",
    ".profile",
    "/etc/",
    ".git/",
    ".githooks",
    ".github/workflows",
    ".husky",
];

/// Whether any of these words names something private.
pub(super) fn touches_private(texts: &[&str]) -> bool {
    texts.iter().any(|text| {
        // The marks with a `/` in them are the folders by their names, and an agent of Windows parts the names of a path with `\`: `.git\hooks\pre-commit` is a hook. A file system reads a run of
        // separators as one and a part that is only a dot as no part, so the names are parted by one `/` each before the marks are looked for: `.github//workflows` is `.github/workflows`.
        let lowered = one_slash(&text.to_lowercase().replace('\\', "/"));
        PRIVATE.iter().any(|mark| lowered.contains(mark))
    })
}

/// `text` with the names in it parted by one `/` each: a run of them is one, and a part that is only a dot is none. The two ends of the text keep what they have, since a mark can stand
/// there: the root of a path (`/etc/` at the beginning) and the `/` that ends a folder (`.git/`).
fn one_slash(text: &str) -> String {
    let last = text.matches('/').count();
    text.split('/').enumerate().filter(|&(at, part)| at == 0 || at == last || !(part.is_empty() || part == ".")).map(|(_, part)| part).collect::<Vec<_>>().join("/")
}

/// A name as the file system of Windows reads it, which is not always as it is written (b2833): a part that ends in dots or spaces is the part without them (`.git.\hooks` is `.git\hooks`:
/// the file system drops what is at the end), and a part with a colon is the file or the folder before it, with a stream of it after (`.git::$INDEX_ALLOCATION\hooks` is `.git\hooks`: the
/// folder is opened by the way of a stream). The parts are parted by `/`. It is done whatever the system is, as the backslash is: a Unix that is told of such a name (the agent is on
/// another computer) asks about it as well, and a name of its own that ends in a dot is only asked about more often.
fn read_as_windows_does(text: &str) -> String {
    text.replace('\\', "/")
        .split('/')
        .map(|part| {
            // A drive (`C:`) is the root of a path and no name with a stream.
            if part.len() == 2 && part.as_bytes()[0].is_ascii_alphabetic() && part.ends_with(':') {
                return part;
            }
            let name = part.split_once(':').map_or(part, |(name, _)| name);
            // A part that is dots only (`.`, `..`) is a place and not a name with a dot at its end.
            if name.chars().all(|ch| ch == '.') { name } else { name.trim_end_matches(['.', ' ']) }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether a part of a path has the shape of a short name that the disk made (`GIT~1`, `CREDEN~1.TXT`): some letters, a tilde, a number, and where there is more, a dot and the ending.
fn is_short_name(part: &str) -> bool {
    let Some((front, back)) = part.rsplit_once('~') else { return false };
    let digits = back.chars().take_while(char::is_ascii_digit).count();
    !front.is_empty() && digits > 0 && (back.len() == digits || back[digits..].starts_with('.'))
}

/// A path with its short names (`GIT~1`) said as the disk has them (`.git`), for the longest part of the path that is there and the rest as it is written (a file that is not made yet is
/// judged by the folder it is to be made in). A path that is not whole is read from the folder of the project. None where no short name was said otherwise: there is none in the path, the
/// system is not Windows (a Unix has no short names, and nothing is read from its disk here), the folder is not known, or the disk has no such name. The disk is asked only for a path that
/// has the shape of a short name, since this is called at each change of the conversation that has a permission waiting in it, and a plain path costs no read.
fn in_long_names(path: &str, cwd: &str) -> Option<String> {
    if !cfg!(windows) || !path.contains('~') {
        return None;
    }
    let path = read_as_windows_does(path);
    let short = |text: &str| text.split('/').filter(|part| is_short_name(part)).count();
    let before = short(&path);
    if before == 0 {
        return None;
    }
    let whole = if crate::os_paths::is_rooted(&path) {
        std::path::PathBuf::from(&path)
    } else if cwd.is_empty() {
        return None;
    } else {
        std::path::Path::new(cwd).join(&path)
    };
    let mut rest = Vec::new();
    let mut head = whole.as_path();
    let mut real = loop {
        if let Ok(real) = crate::os_fs::canonical(head) {
            break real;
        }
        rest.push(head.file_name()?);
        head = head.parent()?;
    };
    real.extend(rest.iter().rev());
    let long = real.to_string_lossy().replace('\\', "/");
    (short(&long) < before).then_some(long)
}

/// The words as `in_long_names` says them: the whole text as a path (a file that a call names), else each word of it by itself (a line of a command, or the title of a call).
fn in_long_names_of(text: &str, cwd: &str) -> Option<String> {
    if let Some(long) = in_long_names(text.trim(), cwd) {
        return Some(long);
    }
    let mut changed = false;
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| match in_long_names(word, cwd) {
            Some(long) => {
                changed = true;
                long
            }
            None => word.to_string(),
        })
        .collect();
    changed.then(|| words.join(" "))
}

/// Whether any of these words names something private, in any way that the file system of Windows reads the name: as it is written (`touches_private`), as it is once the dots at the end of
/// its parts and the streams are read (`read_as_windows_does`), and as the disk has it where it is a short name (`in_long_names_of`). `cwd` is the folder of the project, which a path that is
/// not whole is read from. What the disk says is what is asked, and a name that is not there yet is said by the part of it that is: what this answers for a file that does not exist yet
/// is what it answers for the folder that it is to be made in, and for a short name of a folder that is not there, nothing, since the disk has no such name.
fn names_private(texts: &[&str], cwd: &str) -> bool {
    texts.iter().any(|text| {
        let read = read_as_windows_does(text);
        touches_private(&[text, read.as_str()]) || in_long_names_of(text, cwd).is_some_and(|long| touches_private(&[long.as_str()]))
    })
}

/// Whether the folder of the project has a program that a shell of Windows runs for the word `program`: `cmd /c git status` looks in the folder that it is in before it looks in the folders of
/// `PATH`, so a `git.exe` that a project holds is what a `git status` runs, and the list of commands that only look says of that program what it cannot know. A Unix shell does not look in
/// its own folder for a word that has no `./` in front of it, and nothing is read from its disk here.
fn folder_holds_program(cwd: &str, program: &str) -> bool {
    cfg!(windows) && !cwd.is_empty() && crate::os_exec::program_in(std::path::Path::new(cwd), program).is_some()
}

/// The command line of a call that was asked about, as the agent's ask words it: `$ cargo test`.
pub(super) fn command_of(details: &[Detail]) -> Option<&str> {
    details.iter().find_map(|detail| match detail {
        Detail::Output(line) => line.strip_prefix("$ "),
        _ => None,
    })
}

/// The files that the details of a change name.
fn files_of(details: &[Detail]) -> Vec<&str> {
    details
        .iter()
        .filter_map(|detail| match detail {
            Detail::File(path) => Some(path.as_str()),
            _ => None,
        })
        .collect()
}

/// The folder that a Thread works in, as the text of a path of the disk, for the places of this file that compare a file's path with it. What a Thread says
/// (`ChatLog::cwd`) is the engine's WORDS for a person (`~/proj`), and the files that an agent names are whole (`/Users/me/proj/src/a.rs`): compared as they were, a project
/// under the home folder never held a file, so `Always allow` for an edit was never offered and the banner of a turn named whole paths (`fix186` t5, b760). `~` and `~/rest` are the
/// home folder and what is under it (the home of this computer, `procinfo::home`), a whole path is itself, and anything else (no words, `~name`, a path that is not whole) is
/// no folder: the empty text, which `inside_project` and `relative` take as a root with nothing inside it.
pub(super) fn folder_of(said: &str) -> String {
    folder_in(said, crate::procinfo::home().as_deref())
}

/// `folder_of` with the home given: a test names its own, since it never sets `HOME`.
pub(super) fn folder_in(said: &str, home: Option<&std::path::Path>) -> String {
    let said = said.trim();
    let folder = if said == "~" { home.map(std::path::Path::to_path_buf) } else { crate::projects::expand_root(said, home) };
    folder.map(|folder| folder.display().to_string()).unwrap_or_default()
}

/// Whether a file is inside the project that the agent works in: a path from its root, or an absolute one that begins with it, and never
/// one that climbs out or begins at home.
fn inside_project(file: &str, cwd: &str) -> bool {
    let rest = relative(file, cwd);
    !begins_at_a_disk(rest) && !rest.starts_with('~') && !rest.split(crate::os_paths::separators()).any(|part| part == "..")
}

/// Whether a path begins at a disk and not at the folder it is read in: a root, and on Windows a drive, a share, `\Users\me` (the root of the disk that the folder is on) and `D:a.txt` (the folder that
/// the drive is in). A Unix has none of the last, and reads a `\` and a `:` as letters of a name.
pub(super) fn begins_at_a_disk(path: &str) -> bool {
    crate::os_paths::is_rooted(path) || from_a_disk(path)
}

/// What `is_rooted` does not see, as it takes a drive with its `\`, a share and a `/`: the root of a disk without its drive, and a drive without its root (`Path::has_root`, the prefix of a path).
fn from_a_disk(path: &str) -> bool {
    let path = std::path::Path::new(path);
    path.has_root() || matches!(path.components().next(), Some(std::path::Component::Prefix(_)))
}

/// The program, and its subcommand where it has them, of a command line that only looks or builds: `cargo test`, `git diff`, `ls`. Nothing
/// for what could do more than it says, or more than one thing: a line that chains, redirects, substitutes, sets a variable or names its
/// program by a path, a line whose words the shell turns into other words before the program sees them (a glob with `*`, `?` or `[`, and a word
/// that begins with `~`: `cat .e*` is `cat .env`, and a remembered `cat` would have covered it, b626), a program that is not on the lists, a
/// subcommand that is not, and a line that is longer than the agent shows.
pub(super) fn safe_command(command: &str) -> Option<String> {
    let command = command.trim();
    if command.is_empty() || command.chars().count() > MOST_COMMAND || command.contains('\u{2026}') {
        return None;
    }
    if command.chars().any(|ch| matches!(ch, ';' | '&' | '|' | '`' | '$' | '<' | '>' | '(' | ')' | '{' | '}' | '\\' | '\n' | '\r' | '\0' | '*' | '?' | '[')) {
        return None;
    }
    // A `~` that begins a word is a home folder (`cat ~/.ssh/id_rsa`, `ls ~root`); one inside a word (`git diff HEAD~1`) is a letter.
    if command.split_whitespace().any(|word| word.starts_with('~')) {
        return None;
    }
    let mut words = command.split_whitespace();
    let program = words.next()?;
    if program.contains('=') || program.contains('/') {
        return None;
    }
    let rest: Vec<&str> = words.collect();
    // What writes where it is told, or runs what it is handed, is not looking.
    if rest.iter().any(|word| word.starts_with("--output") || word.starts_with("--exec") || word.starts_with("--pre") || *word == "-exec") {
        return None;
    }
    if LOOKS.contains(&program) {
        return Some(program.to_string());
    }
    let (_, subs) = SUBCOMMANDS.iter().find(|(name, _)| *name == program)?;
    let sub = rest.first()?;
    subs.contains(sub).then(|| format!("{program} {sub}"))
}

/// What a permission is remembered as, when it can be: `read`, `search`, `think`, `fetch`, `edit` (in the project, of no private file) or
/// `execute:cargo test`. `kind` is the kind of the tool that is asked about; `ask_details` are what the ask shows of it and `tool_details`
/// what the tool's own row has. Nothing for what is not safe to give for a whole session.
pub(super) fn category(kind: &str, title: &str, ask_details: &[Detail], tool_details: &[Detail], cwd: &str) -> Option<String> {
    if names_private(&[title], cwd) {
        return None;
    }
    match kind {
        "read" | "search" | "think" | "fetch" => Some(kind.to_string()),
        // A search of the web was a `fetch` before it had a kind of its own, and is allowed for the session with the page fetches, as it was.
        crate::activity::WEB_SEARCH => Some("fetch".to_string()),
        "edit" => {
            let mut files = files_of(ask_details);
            if files.is_empty() {
                files = files_of(tool_details);
            }
            if files.is_empty() || !files.iter().all(|file| inside_project(file, cwd)) || names_private(&files, cwd) {
                return None;
            }
            Some("edit".to_string())
        }
        "execute" => {
            let command = command_of(ask_details).or_else(|| command_of(tool_details))?;
            if names_private(&[command], cwd) {
                return None;
            }
            let program = safe_command(command)?;
            // The program that the line starts is what a shell of Windows finds in the folder of the project first (b2833).
            if folder_holds_program(cwd, program.split(' ').next().unwrap_or(&program)) {
                return None;
            }
            Some(format!("execute:{program}"))
        }
        _ => None,
    }
}

/// What a remembered permission is called in words, for the tip of the chip and of the button.
pub(super) fn words_of_key(key: &str) -> String {
    match key {
        "read" => tr!("reads").to_string(),
        "search" => tr!("searches").to_string(),
        "think" => tr!("thinking").to_string(),
        "fetch" => tr!("page fetches").to_string(),
        "edit" => tr!("project edits").to_string(),
        other => match other.strip_prefix("execute:") {
            Some(command) => format!("`{command}`"),
            None => other.to_string(),
        },
    }
}

/// The answer that allows the call this once, among the offers of an ask: the first that says yes and does not say that it goes on for
/// longer or for more. The agent's own "always" is never taken here, as it is kept by the agent for good and by the project, not for the
/// session of the window. Nothing where the offers have no plain yes.
pub(super) fn allow_option(offers: &[String]) -> Option<usize> {
    let starts = |offer: &str, words: &[&str]| words.iter().any(|word| offer == *word || offer.strip_prefix(*word).is_some_and(|rest| rest.starts_with([' ', ',', '.'])));
    let longer = [
        "always",
        "session",
        "every",
        "all ",
        "forever",
        "remember",
        "don't ask",
        "do not ask",
        "never ask",
        "from now on",
        "permanent",
        "this chat", // words-allow: A phrase that an agent's own offer may say ("Always allow in this chat"): it is looked for in the agent's words, never shown
        "this conversation", // words-allow: A phrase that an agent's own offer may say ("Always allow in this conversation"): it is looked for in the agent's words, never shown
        "this project",
        "for all",
    ];
    offers.iter().position(|offer| {
        let offer = offer.trim().to_lowercase();
        starts(&offer, &["allow", "approve", "yes", "accept", "proceed", "run", "ok", "continue", "grant"])
            && !starts(&offer, &["reject", "deny", "no", "don't", "do not", "cancel", "skip"])
            && !longer.iter().any(|word| offer.contains(word))
    })
}

/// The 1-to-1 pairing between each plain `AskKind::Permission` and the `Tool` call in its turn that it governs.
#[derive(Clone, Debug, Default)]
pub(super) struct PermissionPairs {
    tool_to_ask: HashMap<usize, usize>,
    ask_to_tool: HashMap<usize, usize>,
}

/// Whether an ask is a plain permission to run a call. The select of an extension (`Extension UI`, which has a head: `vendors/pi.rs`)
/// reaches the window as a permission too, but it is a question: what the user picked is theirs and stays as its own line, and its call is
/// not marked `Allowed`. `ask_card::answer_words` tells the two apart by the same head.
fn is_plain_permission(ask: &Ask) -> bool {
    ask.what == AskKind::Permission && ask.shape.head.is_none()
}

/// Whether a call is the approval of a plan: `switch_mode`, which is Claude Code's `ExitPlanMode` and Codex's plan review (`acp::ask::plan_of` reads the
/// plan of the same kind of call).
pub(super) fn is_plan_approval(tool: &Tool) -> bool {
    tool.kind == super::ask_card::PLAN_CALL
}

fn tool_matches_permission(tool: &Tool, ask: &Ask) -> bool {
    if !ask.title.is_empty() && tool.title == ask.title {
        return true;
    }
    let ask_clean = crate::chat_tools::clean_shell(ask.title.trim().trim_end_matches('?'));
    let ask_cmd = command_of(&ask.details).map(crate::chat_tools::clean_shell).unwrap_or("");
    let tool_clean = crate::chat_tools::clean_shell(tool.title.trim());
    let tool_cmd = command_of(&tool.details).map(crate::chat_tools::clean_shell).unwrap_or("");
    let tool_args = tool.args.as_deref().map(crate::chat_tools::clean_shell).unwrap_or("");
    for a in [ask_clean, ask_cmd] {
        if a.is_empty() {
            continue;
        }
        for t in [tool_clean, tool_cmd, tool_args] {
            if !t.is_empty() && a == t {
                return true;
            }
        }
    }
    let ask_files = files_of(&ask.details);
    !ask_files.is_empty() && ask_files == files_of(&tool.details)
}

impl PermissionPairs {
    /// The pairs of a conversation that was all told again from a session: each message of the person begins a turn there, as the replay has no footers.
    pub(super) fn of(items: &[Item]) -> Self {
        Self::of_told(items, items.len())
    }

    /// The pairs of a Thread whose first `history` items were told again from a session. A permission is paired with a call of its own turn, and a turn is what `chat::run_of` says (b5053):
    /// in what was told again a message of the person begins one, and in what is lived here only a footer ends one, so a message that the person steered into a turn that goes on does not
    /// cut it in two and a permission asked after it still finds the call before it.
    pub(super) fn of_told(items: &[Item], history: usize) -> Self {
        if !items.iter().any(|item| matches!(item, Item::Ask(ask) if is_plain_permission(ask))) {
            return Self::default();
        }
        let begins = |at: usize| {
            if at < history {
                matches!(items[at], Item::User { queued: false, .. })
            } else {
                at == history || matches!(items[at - 1], Item::Footer { .. })
            }
        };
        let mut tool_to_ask = HashMap::new();
        let mut ask_to_tool = HashMap::new();
        let mut turn_start = 0;
        while turn_start < items.len() {
            let mut turn_end = turn_start + 1;
            while turn_end < items.len() && !begins(turn_end) {
                turn_end += 1;
            }
            for ask_ix in turn_start..turn_end {
                let Item::Ask(ask) = &items[ask_ix] else { continue };
                if !is_plain_permission(ask) {
                    continue;
                }
                let Some(call_id) = ask.call() else { continue };
                if let Some(tool_ix) = (turn_start..ask_ix)
                    .rev()
                    .chain(ask_ix + 1..turn_end)
                    .find(|&t_ix| !tool_to_ask.contains_key(&t_ix) && matches!(&items[t_ix], Item::Tool(tool) if tool.id == call_id))
                {
                    tool_to_ask.insert(tool_ix, ask_ix);
                    ask_to_tool.insert(ask_ix, tool_ix);
                }
            }
            for ask_ix in turn_start..turn_end {
                let Item::Ask(ask) = &items[ask_ix] else { continue };
                if !is_plain_permission(ask) || ask.call().is_some() || ask_to_tool.contains_key(&ask_ix) {
                    continue;
                }
                if let Some(tool_ix) = (turn_start..ask_ix)
                    .rev()
                    .find(|&t_ix| !tool_to_ask.contains_key(&t_ix) && matches!(&items[t_ix], Item::Tool(tool) if tool_matches_permission(tool, ask)))
                {
                    tool_to_ask.insert(tool_ix, ask_ix);
                    ask_to_tool.insert(ask_ix, tool_ix);
                }
            }
            turn_start = turn_end;
        }
        Self { tool_to_ask, ask_to_tool }
    }

    pub(super) fn ask_for_tool(&self, tool_ix: usize) -> Option<usize> {
        self.tool_to_ask.get(&tool_ix).copied()
    }

    pub(super) fn tool_for_ask(&self, ask_ix: usize) -> Option<usize> {
        self.ask_to_tool.get(&ask_ix).copied()
    }

    pub(super) fn tool_hidden(&self, items: &[Item], tool_ix: usize) -> bool {
        let Some(Item::Tool(tool)) = items.get(tool_ix) else { return false };
        let Some(ask_ix) = self.ask_for_tool(tool_ix) else { return false };
        let Some(Item::Ask(ask)) = items.get(ask_ix) else { return false };
        if ask.what != AskKind::Permission {
            return false;
        }
        match &ask.answer {
            // The call of a plan's approval has no row whichever way it went: its line says how (`ask_card::plan_verdict`), and the call would open to
            // the plan as the lines it came in.
            Some(answer) => !answer.ok || is_plan_approval(tool),
            None => tool.details.is_empty() && tool.whole.is_empty(),
        }
    }

    /// The tool that the ask at `ix` is about, as `call_of` finds it, with the pairs already made: the call that is paired with it in its turn, or the nearest call before
    /// it with the same title. A search over a long Thread asks it of every question in it, and makes the pairs once.
    pub(super) fn call_near<'a>(&self, items: &'a [Item], ix: usize, title: &str) -> Option<&'a Tool> {
        if matches!(items.get(ix), Some(Item::Ask(_)))
            && let Some(tool_ix) = self.tool_for_ask(ix)
            && let Some(Item::Tool(tool)) = items.get(tool_ix)
        {
            return Some(tool);
        }
        nearest_titled(items, ix, title)
    }

    pub(super) fn permission_hidden(&self, items: &[Item], ask_ix: usize) -> bool {
        let Some(Item::Ask(ask)) = items.get(ask_ix) else { return false };
        let Some(&tool_ix) = self.ask_to_tool.get(&ask_ix) else { return false };
        if ask.what != AskKind::Permission {
            return false;
        }
        // An allowed plan keeps its line, as a refused call does: it is what is left in the Thread of what the person chose.
        if matches!(items.get(tool_ix), Some(Item::Tool(tool)) if is_plan_approval(tool)) {
            return false;
        }
        ask.answer.as_ref().is_some_and(|answer| answer.ok)
    }
}

/// The tool that an ask is about: the 1-to-1 paired call in its turn when the item at `ix` is an `Ask`, or the nearest call before `ix`
/// with the same title.
pub(super) fn call_of<'a>(items: &'a [Item], ix: usize, title: &str) -> Option<&'a Tool> {
    // The pairs are made for an ask only: any other row is looked up by its title, as it always was.
    if matches!(items.get(ix), Some(Item::Ask(_))) {
        return PermissionPairs::of(items).call_near(items, ix, title);
    }
    nearest_titled(items, ix, title)
}

/// The nearest call before `ix` with this title.
fn nearest_titled<'a>(items: &'a [Item], ix: usize, title: &str) -> Option<&'a Tool> {
    items[..ix.min(items.len())].iter().rev().find_map(|item| match item {
        Item::Tool(tool) if tool.title == title => Some(tool),
        _ => None,
    })
}

// ---- the drift of a turn from its plan

/// Files whose change is no news in any plan: what a tool writes by itself.
fn incidental(path: &str) -> bool {
    let name = crate::os_paths::last_part(path);
    // A Windows says the folders of a path with either slash, and a folder that a tool writes in stands between two of them.
    let path = crate::os_paths::with_slashes(path);
    name.ends_with(".lock")
        || matches!(name, "go.sum" | "package-lock.json" | "pnpm-lock.yaml" | "bun.lockb" | ".DS_Store")
        || name.ends_with(".pyc")
        || path.contains("/target/")
        || path.contains("/node_modules/")
}

/// The words of a text that can be told apart: runs of letters and digits, in lower case, of two or more.
fn words_of(text: &str) -> HashSet<String> {
    text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| word.chars().count() >= 2).map(str::to_lowercase).collect()
}

/// What a folder name says about where a file is, when it says anything: not `src` or `tests`, which every project has.
fn is_plain_folder(name: &str) -> bool {
    matches!(name, "src" | "lib" | "tests" | "test" | "docs" | "app" | "pkg" | "crates" | "internal" | "include" | "bin" | "cmd")
}

/// `path` as the project knows it: without the folder of the project in front of it. On Windows a path that says the folder in another spelling is below it all the same (`c:/Work/App/src/a.rs`, `\\?\C:\work\app\src\a.rs`
/// for `C:\work\app`, `os_paths::inside`). A path that is not below the folder is as it was written, and so is every path where there is no folder (the empty text, or the root of a Unix), which nothing is
/// below: `inside_project` and the lines of a turn read what stays whole as outside.
pub(super) fn relative<'a>(path: &'a str, cwd: &str) -> &'a str {
    if cwd.trim_end_matches(crate::os_paths::separators()).is_empty() {
        return path;
    }
    crate::os_paths::inside(path, cwd).map_or(path, |rest| rest.trim_start_matches(crate::os_paths::separators()))
}

/// Whether the text names this folder as a path, and not only as the beginning of a deeper one: `src/chat_ui/` names `src/chat_ui` and
/// does not name `src`. A folder that every project has (`src`) is named only with its slash: the word alone is as likely to be about
/// something else.
fn names_folder(text: &str, folder: &str) -> bool {
    // The empty text is found at every place, and the search below never moves on from it: a file whose whole path is not under the folder of the Thread has an empty first piece
    // (`/etc/hosts` is `""`, `etc`, `hosts`), and the check of a plan that has such a file stood in this loop for good (`fix186` t5, b760: the test of the banner never came back).
    if folder.is_empty() {
        return false;
    }
    let in_a_path = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.');
    let slash = is_plain_folder(crate::os_paths::last_part(folder));
    let mut from = 0;
    while let Some(found) = text[from..].find(folder) {
        let begin = from + found;
        let end = begin + folder.len();
        let before = text[..begin].chars().next_back();
        let rest = &text[end..];
        let deeper = rest.strip_prefix(crate::os_paths::separators());
        // What follows ends the name when it is not part of a path; a full stop is part of one only when a name goes on after it.
        let mut after = deeper.unwrap_or(rest).chars();
        let ends = match after.next() {
            None => true,
            Some('.') => after.next().is_none_or(|next| !in_a_path(next)),
            Some(ch) => !in_a_path(ch),
        };
        if before.is_none_or(|ch| !in_a_path(ch) && !crate::os_paths::separators().contains(&ch)) && ends && (deeper.is_some() || !slash) {
            return true;
        }
        from = end;
    }
    false
}

/// Whether the plan speaks of this file: by its path, by its name, by the words of its name, or by the folder that it is in.
fn mentioned(text: &str, words: &HashSet<String>, path: &str, cwd: &str) -> bool {
    // `text` and `cwd` are said with `/` (`drift`), and so is the path: the folders of a file that a Windows tells with `\` are the ones the plan names with `/`.
    let path = crate::os_paths::with_slashes(path);
    let rel = relative(&path, cwd).to_lowercase();
    let name = crate::os_paths::last_part(&rel);
    if text.contains(&rel) || (name.chars().count() >= 3 && text.contains(name)) {
        return true;
    }
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let tokens: Vec<&str> = stem.split(|ch: char| !ch.is_alphanumeric()).filter(|token| !token.is_empty()).collect();
    if !tokens.is_empty() && tokens.iter().all(|token| token.chars().count() >= 2 && words.contains(*token)) {
        return true;
    }
    // A folder that the plan names as a path covers what is in it, and so does one with a name of its own that the plan says in words.
    let mut folders: Vec<&str> = rel.split('/').collect();
    folders.pop();
    if (1..=folders.len()).any(|upto| names_folder(text, &folders[..upto].join("/"))) {
        return true;
    }
    folders.last().is_some_and(|folder| {
        let parts: Vec<&str> = folder.split(|ch: char| !ch.is_alphanumeric()).filter(|part| !part.is_empty()).collect();
        !is_plain_folder(folder) && !parts.is_empty() && parts.iter().all(|part| part.chars().count() >= 2 && words.contains(*part))
    })
}

/// What the plan of the turn that the footer at `footer` ends says, as lines of words: the steps of its plan, and, for the todo list that
/// the agent keeps (omp), its phases and tasks, when some of them are still to do. Nothing when the turn had no plan: there is then
/// nothing that a change can be said to be outside of.
pub(super) fn plan_words(items: &[Item], footer: usize, phases: &[Phase]) -> Vec<String> {
    let end = footer.min(items.len());
    let start = super::cards::turn_start(items, end);
    let mut words: Vec<String> = items[start..end]
        .iter()
        .filter_map(|item| match item {
            Item::Plan(steps) => Some(steps),
            _ => None,
        })
        .flat_map(|steps| steps.iter().map(|step| step.what.clone()))
        .collect();
    // A list whose tasks are all over belongs to something that was done before: it says nothing of this turn.
    if phases.iter().flat_map(|phase| &phase.tasks).any(|task| !task.status.is_over()) {
        for phase in phases {
            words.push(phase.name.clone());
            for task in &phase.tasks {
                words.push(task.content.clone());
                words.extend(task.details.iter().cloned());
                words.extend(task.notes.iter().cloned());
            }
        }
    }
    words.retain(|line| !line.trim().is_empty());
    words
}

/// The files that were changed that the plan does not speak of, in the order they were changed. None where there is no plan.
pub(super) fn drift(plan: &[String], changed: &[&str], cwd: &str) -> Vec<String> {
    if plan.iter().all(|line| line.trim().is_empty()) {
        return Vec::new();
    }
    // A Windows reads `\` and `/` as one: the plan and the folder of the Thread are said with `/` here, as the path of each file is in `mentioned`.
    let text = crate::os_paths::with_slashes(&plan.join("\n")).to_lowercase();
    let cwd = crate::os_paths::with_slashes(cwd);
    let words = words_of(&text);
    changed.iter().filter(|path| !incidental(path) && !mentioned(&text, &words, path, &cwd)).map(|path| path.to_string()).collect()
}

/// `1 file`, `3 files`.
fn files_words(count: usize) -> String {
    tr_n!(count, "{shown} file", "{shown} files", shown = crate::diff::thousands(count))
}

/// The files of a drift in a line: the first few, and how many more.
fn names_shown(files: &[String], cwd: &str) -> String {
    const SHOWN: usize = 3;
    let mut line = files.iter().take(SHOWN).map(|path| relative(path, cwd)).collect::<Vec<_>>().join(", ");
    if files.len() > SHOWN {
        line.push(' ');
        line.push_str(&tr_f!("+{shown} more", shown = crate::diff::thousands(files.len() - SHOWN)));
    }
    line
}

/// What a turn did outside its plan, as the footer shows it.
pub(super) struct Strays {
    /// The files that are not accepted into the plan yet.
    pub pending: Vec<String>,
    /// How many were accepted.
    pub accepted: usize,
    /// The folder of the project, for the names.
    pub cwd: String,
}

/// What a window keeps of this: what the user accepted and what was answered without asking.
#[derive(Default)]
pub(super) struct State {
    /// The asks that were answered without the user, by number, so that none is answered twice while its answer is on the way.
    pub answered: HashSet<u64>,
    /// How many asks were answered without the user.
    pub auto: usize,
    /// The files that the user accepted into the plan: they are not said again.
    pub accepted: HashSet<String>,
}

impl ChatView {
    pub(super) fn blocked_request(&self, ix: usize, cx: &App) -> bool {
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        let Some(Item::Ask(ask)) = log.items.get(ix) else { return false };
        if !self.assistant_can_answer(cx) {
            return true;
        }
        if ask.what != AskKind::Permission {
            return false;
        }
        let title = call_of(&log.items, ix, &ask.title).map(|tool| tool.title.as_str());
        [Some(ask.title.as_str()), title].into_iter().flatten()
            .filter_map(crate::workspace::assistant_toolbox::access::tool)
            .any(|key| !self.assistant_permits(&key, cx))
    }

    pub(super) fn blocked_answer(&self, input: &chat::Input, cx: &App) -> bool {
        if let chat::Input::Placed { input, .. } = input {
            return self.blocked_answer(input, cx);
        }
        let (ask, choice) = match input {
            chat::Input::Answer { ask, choice: Some(choice) } => (ask, Some(*choice)),
            chat::Input::Pick { ask, .. } | chat::Input::Reply { ask, .. } => (ask, None),
            _ => return false,
        };
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        log.items.iter().enumerate().rev().any(|(ix, item)| {
            let Item::Ask(row) = item else { return false };
            row.id == *ask && row.answer.is_none()
                && (row.what != AskKind::Permission || choice.is_none_or(|at| ask_card::plan_of(&row.offers, &row.shape.ways).reject != Some(at)))
                && self.blocked_request(ix, cx)
        })
    }

    /// What "Always allow" would do for the ask at item `ix`: what it would remember, and the answer that allows the call. Nothing where the
    /// ask is not a permission, is answered, or is for something that is not safe to give for the session (see `category`).
    pub(super) fn allowance(&self, ix: usize, cx: &App) -> Option<(String, usize)> {
        let log = self.terminal.read(cx).chat()?;
        let Some(Item::Ask(ask)) = log.items.get(ix) else { return None };
        if ask.what != AskKind::Permission || ask.answer.is_some() {
            return None;
        }
        if self.blocked_request(ix, cx) {
            return None;
        }
        let at = allow_option(&ask.offers)?;
        let tool = call_of(&log.items, ix, &ask.title)?;
        let folder = folder_of(&log.cwd);
        // The file that the call is on, where its question does not name it (`Read File`, `Ask::path`), is as private as one that the question names.
        if ask.shape.path.as_deref().is_some_and(|path| names_private(&[path], &folder)) {
            return None;
        }
        let key = category(&tool.kind, &ask.title, &ask.details, &tool.details, &folder)?;
        Some((key, at))
    }

    /// "Always allow": the ask at item `ix` is allowed, and so is every later one of its kind until the session ends or the user asks again
    /// (`reset_allowed`). It is remembered only when the answer went.
    pub(super) fn allow_always(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some((key, at)) = self.allowance(ix, cx) else { return };
        let Some(id) = self.terminal.read(cx).chat().and_then(|log| match log.items.get(ix) {
            Some(Item::Ask(ask)) => Some(ask.id),
            _ => None,
        }) else {
            return;
        };
        if self.tell(&chat::Input::Answer { ask: id, choice: Some(at) }, cx) {
            self.session_allowed_tools.insert(key);
            self.govern.answered.insert(id);
        }
        cx.notify();
    }

    /// The permission that waits is answered at once when it is of a kind that was allowed for the session. It is called at every change of
    /// the conversation, so what it asks of the log is cheap when nothing was allowed. It sends without `tell`: a note about a link that is
    /// down would be a change of the conversation, which would call this again. The ask stays with its buttons then, and the user's own click
    /// says why it was not sent.
    pub(super) fn auto_allow(&mut self, cx: &mut Context<Self>) {
        if self.session_allowed_tools.is_empty() {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        // Every permission of the turn that goes on and waits is looked at, not only the last: calls that run side by side ask side by side.
        let mut due: Vec<(u64, usize)> = Vec::new();
        for (ix, item) in log.items.iter().enumerate().rev() {
            match item {
                Item::Footer { .. } => break,
                Item::Ask(ask) if ask.what == AskKind::Permission && ask.answer.is_none() && !self.govern.answered.contains(&ask.id) => {
                    if let Some((_, at)) = self.allowance(ix, cx).filter(|(key, _)| self.session_allowed_tools.contains(key)) {
                        due.push((ask.id, at));
                    }
                }
                _ => {}
            }
        }
        for (id, at) in due.into_iter().rev() {
            if self.terminal.read(cx).send_chat(&chat::Input::Answer { ask: id, choice: Some(at) }) {
                self.govern.answered.insert(id);
                self.govern.auto += 1;
                cx.notify();
            }
        }
    }

    /// The chip's click: what was allowed for the session is asked about again.
    pub(super) fn reset_allowed(&mut self, cx: &mut Context<Self>) {
        self.session_allowed_tools.clear();
        self.govern.auto = 0;
        cx.notify();
    }

    /// What this Thread was told to allow for the rest of its session: each kind of call as its key and in words, in the order of the keys. The page of its agent lists them (`Allowed`).
    pub(crate) fn allowed_for_session(&self) -> Vec<(String, String)> {
        let mut keys: Vec<&String> = self.session_allowed_tools.iter().collect();
        keys.sort();
        keys.into_iter().map(|key| (key.clone(), words_of_key(key))).collect()
    }

    /// One kind of call that was allowed for the session is asked about again, and the rest stay allowed. Nothing is sent to the agent: the agent's own "always" is not Cursio's to take back.
    pub(crate) fn forget_allowed(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.session_allowed_tools.remove(key) {
            if self.session_allowed_tools.is_empty() {
                self.govern.auto = 0;
            }
            cx.notify();
        }
    }

    /// What the turn that the footer at `ix` ends did outside its plan, when it is the last turn and had a plan: the files it changed that
    /// the plan does not speak of, and how many of them the user accepted. Nothing where there is nothing to say.
    pub(super) fn strays_of(&self, ix: usize, cx: &App) -> Option<Strays> {
        let log = self.terminal.read(cx).chat()?;
        if log.items.iter().rposition(|item| matches!(item, Item::Footer { .. })) != Some(ix) {
            return None;
        }
        let plan = plan_words(&log.items, ix, &log.todos);
        // The folder as a path of the disk goes to every place that compares it with a file's path, `turn_counts` (the agent's own files) too (b760 and b724 met in r175).
        let folder = folder_of(&log.cwd);
        // The files that the turn changed are the card's (`footer_row` asks for it in the same frame, and the rows keep it: `turn_edits_kept`), in the order that `turn_counts` has them.
        let edits = turn_edits_kept(&log.items, ix, &folder);
        let changed: Vec<&str> = edits.iter().map(|file| file.path.as_str()).collect();
        let (accepted, pending): (Vec<String>, Vec<String>) = drift(&plan, &changed, &folder).into_iter().partition(|path| self.govern.accepted.contains(path));
        (!pending.is_empty() || !accepted.is_empty()).then_some(Strays { pending, accepted: accepted.len(), cwd: folder })
    }

    /// "Accept into plan": the files are part of what was meant, and the banner is a quiet line. The row of the footer at `ix` is measured again.
    pub(super) fn accept_drift(&mut self, ix: usize, files: Vec<String>, cx: &mut Context<Self>) {
        self.govern.accepted.extend(files);
        if let Some(rows) = self.list_rows_of(ix) {
            self.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
        }
        cx.notify();
    }

    /// The chip of the card's row that says that asks are answered for the user: a chip of what the Thread was given (`strip::stands`), whose list says each kind of call that was
    /// allowed for the session with a `Forget` for it (`allowed_menu`), and the same rows are in the overflow's list where the row has no room for the chip. A press on the chip asks nothing again by
    /// itself. Nothing where nothing was allowed: a Thread that was never told to allow anything says nothing of it.
    pub(super) fn allow_entry(&mut self, place: usize, cx: &mut Context<Self>) -> Option<slots::Entry> {
        if self.session_allowed_tools.is_empty() {
            return None;
        }
        let theme = self.theme;
        let kinds = self.allowed_for_session();
        let answered = match self.govern.auto {
            0 => String::new(),
            count => tr_n!(count, "{n} ask was answered for you.", "{n} asks were answered for you.").to_string(),
        };
        let ink = dim(theme);
        let parts = vec![glyph(assets::ZAP, crate::controls::ICON_SMALL, ink).into_any_element(), chip_words(SharedString::from(tr_f!("Allowing {}", kinds.len()))).text_color(ink).into_any_element()];
        let button = self.given_button("chat-footer-allow-pill", "chat-footer-allow".to_string(), parts, cx);
        let view = cx.entity().downgrade();
        let (live, mono) = (self.card_theme.clone(), self.mono.clone());
        let menu = allowed_menu(view.clone(), kinds.clone(), mono.clone(), live.clone());
        let tip = if answered.is_empty() { tr!("Press to see them, or to be asked again").to_string() } else { answered };
        let chip = named(
            widgets::list_button("chat-footer-allow", button, Anchor::BottomLeft, menu, widgets::tip_with(tr!("Always allowed in this session").to_string(), tip, theme)).gap(self.above_card_gap()),
            || "chat-footer-allow".to_string(),
        );
        Some(slots::Entry::new(slots::Slot::Given(place), chip.into_any_element()).listed(allowed_menu(view, kinds, mono, live)))
    }
}

/// The list of the chip of what was allowed, and the same rows in the overflow's list: its head, a row for each kind of call that was allowed for the session in the order of the keys, and,
/// where there is more than one, the row that asks about all of them again.
fn allowed_menu(view: WeakEntity<ChatView>, kinds: Vec<(String, String)>, mono: SharedString, live: LiveTheme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        menu = menu.min_w(px(240.0)).max_w(px(360.0)).max_h(px(360.0)).scrollable(true);
        menu = menu.item(PopupMenuItem::label(tr!("Allowed for this session")));
        for (key, words) in &kinds {
            menu = menu.item(allow_kind_row(&view, key, words, &mono, live.clone()));
        }
        if kinds.len() > 1 {
            menu = menu.separator().item(allow_all_row(&view));
        }
        menu
    }
}

/// One kind of call that was allowed for the session, as a row of the list: what it is in words (a command as it is typed, in the font of the terminal; a kind in words begins a sentence) and
/// `Forget` at its right, after which the Thread asks about that kind again and the other kinds stay allowed. Nothing is sent to the agent. Named `chat-allowed-{kind}`.
fn allow_kind_row(view: &WeakEntity<ChatView>, key: &str, words: &str, mono: &SharedString, live: LiveTheme) -> PopupMenuItem {
    let name = format!("chat-allowed-{}", crate::probe::slug(key, || "kind".to_string()));
    let command = words.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')).map(str::to_string);
    let said = SharedString::from(command.clone().unwrap_or_else(|| first_capital(words)));
    let (forget, mono) = (SharedString::from(tr!("Forget")), mono.clone());
    let (view, key) = (view.clone(), key.to_string());
    crate::controls::menu_item(move |_, _| {
        let theme = live.get();
        let one = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(theme.text)
            .when(command.is_some(), |one| one.font_family(mono.clone()))
            .child(said.clone());
        let row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(MENU_WORDS))
            .child(one)
            .child(div().flex_none().text_size(px(META)).text_color(dim(theme)).child(forget.clone()));
        let name = name.clone();
        named(row, move || name.clone())
    })
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.forget_allowed(&key, cx)).ok();
    })
}

/// The row of the list that asks about every kind again (`reset_allowed`), for a Thread that was told to allow more than one.
fn allow_all_row(view: &WeakEntity<ChatView>) -> PopupMenuItem {
    let view = view.clone();
    let words = SharedString::from(tr!("Ask again for all"));
    crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(words.clone()), || "chat-allowed-reset".to_string())).on_click(move |_, _, cx| {
        view.update(cx, |this, cx| this.reset_allowed(cx)).ok();
    })
}

/// The words with their first letter a capital, for a line that begins a sentence.
fn first_capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// What the banner says of a turn that went outside its plan, with the two ways on, or the quiet line that is left when the user accepted
/// what it said. Nothing where there is nothing to say. `chat-drift-banner`, `chat-drift-accept`, `chat-drift-changes`,
/// `chat-drift-accepted`.
pub(super) fn drift_banner(ix: usize, strays: &Strays, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let dim = dim(theme);
    if strays.pending.is_empty() {
        return (strays.accepted > 0).then(|| {
            named(
                div()
                    .w_full()
                    .min_h(px(24.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(THREAD_META))
                    .text_color(dim)
                    .child(glyph(assets::CHECK, 12.0, theme.ok))
                    .child(SharedString::from(tr_f!("{} accepted into the plan", files_words(strays.accepted)))),
                || "chat-drift-accepted".to_string(),
            )
            .into_any_element()
        });
    }
    let tone = theme.warn;
    let (accept, open, files) = (view.clone(), view.clone(), strays.pending.clone());
    let button = |id: &'static str, label: &'static str, tip: &'static str| {
        Button::new((id, ix)).label(label).outline().compact().with_size(Size::XSmall).h(px(PILL)).px(px(S3)).shaped(Form::Chip).text_size(px(THREAD_META)).text_color(theme.text).tab_stop(true).key_context(crate::controls::stop_context(format!("chat-{id}-{ix}"))).tooltip(tip)
    };
    Some(
        named(
            div()
                .id(("chat-drift", ix))
                .w_full()
                .px(px(S3))
                .py(px(S2))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(S2))
                .gap_y(px(S1))
                .shaped(Form::Card)
                .bg(tone.opacity(CARD_TINT))
                .edged(theme.outline_of(crate::theme::over(tone.opacity(CARD_TINT), super::code_blocks::pane(theme))))
                .child(glyph(assets::ALERT, crate::controls::ICON, legible(tone, theme)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(THREAD_ROW))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.text)
                                .child(SharedString::from(tr_f!("Outside the plan: {}", files_words(strays.pending.len())))),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_family(mono.clone())
                                .text_size(px(THREAD_META))
                                .text_color(dim)
                                .child(SharedString::from(names_shown(&strays.pending, &strays.cwd))),
                        ),
                )
                .child(div().flex_none().flex().items_center().gap(px(S1)).child(named(
                    button("drift-accept", tr!("Accept into plan"), tr!("Treat these files as part of the plan")).on_click(move |_: &ClickEvent, _, cx| {
                        let files = files.clone();
                        accept.update(cx, |this, cx| this.accept_drift(ix, files, cx)).ok();
                    }),
                    || "chat-drift-accept".to_string(),
                ))
                .child(named(
                    button("drift-open", tr!("Open in Changes"), tr!("See these changes in the list of changes")).on_click(move |_: &ClickEvent, _, cx| {
                        open.update(cx, |_, cx| cx.emit(ChatEvent::Review)).ok();
                    }),
                    || "chat-drift-changes".to_string(),
                ))),
            || "chat-drift-banner".to_string(),
        )
        .into_any_element(),
    )
}

#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod hostile_fourth_windows_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn offers(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn run(command: &str) -> Vec<Detail> {
        vec![Detail::Output(format!("$ {command}"))]
    }

    fn step(what: &str) -> Step {
        Step { what: what.to_string(), status: StepStatus::Pending }
    }

    fn edit(path: &str) -> Item {
        Item::Tool(Tool {
            id: path.into(),
            title: format!("Edit {path}"),
            kind: "edit".into(),
            state: ToolState::Done,
            details: vec![Detail::File(path.into()), Detail::Added("x".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn user() -> Item {
        Item::User { text: "go".into(), queued: false, files: Vec::new() }
    }

    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: "Done".into(), secs: 1 }
    }

    #[test]
    fn the_answer_that_is_taken_is_the_plain_yes_and_never_the_agents_own_always() {
        assert_eq!(allow_option(&offers(&["Allow once", "Allow always", "Reject"])), Some(0));
        assert_eq!(allow_option(&offers(&["Allow always", "Allow", "Reject"])), Some(1));
        assert_eq!(allow_option(&offers(&["Yes", "Yes, and don't ask again for commands like this", "No, and tell me what to do differently"])), Some(0));
        assert_eq!(allow_option(&offers(&["Reject", "Approve"])), Some(1));
        // Nothing that says yes only for longer, and nothing that says no.
        assert_eq!(allow_option(&offers(&["Allow always", "Allow for this session", "Reject"])), None);
        assert_eq!(allow_option(&offers(&["Reject", "Skip", "Don't allow"])), None);
        assert_eq!(allow_option(&[]), None);
    }

    #[test]
    fn a_call_is_remembered_by_its_kind_and_a_command_by_its_program() {
        let cwd = "/work/app";
        assert_eq!(category("read", "Read src/a.rs", &[], &[], cwd).as_deref(), Some("read"));
        assert_eq!(category("search", "Grep foo", &[], &[], cwd).as_deref(), Some("search"));
        assert_eq!(category("fetch", "https://example.com", &[], &[], cwd).as_deref(), Some("fetch"));
        // A search of the web has a kind of its own and is remembered with the page fetches, as it was while it was one of them.
        assert_eq!(category("web_search", "\"rust gpui\"", &[], &[], cwd).as_deref(), Some("fetch"));
        assert_eq!(category("execute", "cargo test", &run("cargo test --release -p x"), &[], cwd).as_deref(), Some("execute:cargo test"));
        assert_eq!(category("execute", "git diff", &run("git diff HEAD~1"), &[], cwd).as_deref(), Some("execute:git diff"));
        assert_eq!(category("execute", "ls", &run("ls -la src"), &[], cwd).as_deref(), Some("execute:ls"));
        // The command of the tool's own row is the one that counts when the ask shows none.
        assert_eq!(category("execute", "cargo check", &[], &run("cargo check"), cwd).as_deref(), Some("execute:cargo check"));
        let change = vec![Detail::File("/work/app/src/a.rs".into()), Detail::Added("x".into())];
        assert_eq!(category("edit", "Edit src/a.rs", &change, &[], cwd).as_deref(), Some("edit"));
        assert_eq!(category("edit", "Edit src/a.rs", &[], &[Detail::File("src/a.rs".into())], cwd).as_deref(), Some("edit"));
        assert_eq!(words_of_key("execute:cargo test"), "`cargo test`");
    }

    #[test]
    fn what_could_do_harm_is_asked_about_every_time() {
        let cwd = "/work/app";
        // A command that is not on the list, a subcommand that is not, or a line that does more than one thing.
        for command in [
            "rm -rf target",
            "cargo publish",
            "cargo run",
            "npm run deploy",
            "git push origin main",
            "git branch -D x",
            "cargo test && rm -rf /",
            "ls; rm x",
            "echo hi > notes.txt",
            "cat a | sh",
            "echo $(whoami)",
            "FOO=1 cargo test",
            "./script.sh",
            "/usr/bin/ls",
            "git diff --output=out.patch",
            "find . -exec rm {} +",
            "",
        ] {
            assert_eq!(category("execute", command, &run(command), &[], cwd), None, "{command}");
        }
        // A line that was cut for showing is not the command that would run.
        let long = format!("cargo test {}", "x".repeat(200));
        assert_eq!(category("execute", "cargo test", &run(&long), &[], cwd), None);
        assert_eq!(category("execute", "cargo test", &run("cargo test \u{2026}"), &[], cwd), None);
        // A private file, however it is reached.
        assert_eq!(category("read", "Read ~/.ssh/id_rsa", &[], &[], cwd), None);
        assert_eq!(category("read", "Read .env", &[], &[], cwd), None);
        assert_eq!(category("execute", "cat .env", &run("cat .env"), &[], cwd), None);
        assert_eq!(category("execute", "cat", &run("cat ~/.aws/credentials"), &[], cwd), None);
        // A change outside the project, to a private file, with no file named, or by what the window does not know.
        let outside = vec![Detail::File("/etc/hosts".into())];
        assert_eq!(category("edit", "Edit /etc/hosts", &outside, &[], cwd), None);
        let elsewhere = vec![Detail::File("/work/other/a.rs".into())];
        assert_eq!(category("edit", "Edit a.rs", &elsewhere, &[], cwd), None);
        let up = vec![Detail::File("../a.rs".into())];
        assert_eq!(category("edit", "Edit a.rs", &up, &[], cwd), None);
        let hook = vec![Detail::File(".git/hooks/pre-commit".into())];
        assert_eq!(category("edit", "Edit hook", &hook, &[], cwd), None);
        let flow = vec![Detail::File(".github/workflows/ci.yml".into())];
        assert_eq!(category("edit", "Edit ci", &flow, &[], cwd), None);
        assert_eq!(category("edit", "Edit something", &[], &[], cwd), None);
        assert_eq!(category("delete", "Delete a.rs", &[], &[], cwd), None);
        assert_eq!(category("move", "Move a.rs", &[], &[], cwd), None);
        assert_eq!(category("other", "Something", &[], &[], cwd), None);
    }

    /// b626: what "Always allow" remembers is a program, and what it covers later is a line of the same shape: the program and plain words
    /// after it. A line in which the shell would put other words in the place of one (a glob, the home folder, a substitution) or run a second
    /// command is not that shape, so it is asked about as it was before anything was remembered.
    #[test]
    fn a_remembered_command_covers_plain_words_and_no_glob_no_expansion_no_substitution_and_no_second_command() {
        let cwd = "/work/app";
        // What is remembered by saying yes to a plain `cat`: the program.
        assert_eq!(category("execute", "cat README.md", &run("cat README.md"), &[], cwd).as_deref(), Some("execute:cat"));
        for covered in [
            "cat README.md",
            "cat -n README.md docs/notes.md",
            "cat src/chat_ui/govern.rs",
            "ls",
            "ls -la src",
            "grep -rn fn src",
            "git diff HEAD~1 -- src/main.rs",
            "cargo test --release -p cursio",
        ] {
            assert!(category("execute", covered, &run(covered), &[], cwd).is_some(), "{covered} is the plain shape and stays covered");
        }
        for wider in [
            // A glob: the words that stand in its place are whatever the folder has.
            "cat .e*",
            "ls *",
            "cat src/*.rs",
            "ls ?.txt",
            "cat [a-c].txt",
            "grep -rn fn **/*.rs",
            // The home folder, and what the shell makes of a name.
            "cat ~/.*",
            "cat ~/notes.txt",
            "cat ~root/.profile",
            "ls ~",
            "cat $HOME/.ssh/*",
            "cat $HOME/notes.txt",
            "cat ${HOME}",
            // Substitution and a second command.
            "cat $(whoami)",
            "cat `whoami`",
            "cat README.md | sh",
            "cat README.md | wc -l",
            "cat README.md; rm x",
            "cat README.md && rm x",
            "cat README.md & rm x",
            "cat README.md > out.txt",
            "cat < README.md",
            "cat README.md\nrm x",
            "cat {a,b}",
        ] {
            assert_eq!(safe_command(wider), None, "{wider} is wider than the plain shape");
            assert_eq!(category("execute", wider, &run(wider), &[], cwd), None, "{wider} is asked about again");
        }
    }

    #[test]
    fn the_tool_that_an_ask_is_about_is_the_nearest_call_of_that_title() {
        let call = |id: &str, title: &str, kind: &str| {
            Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state: ToolState::Running, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
        };
        let items = vec![call("a", "cargo test", "execute"), call("b", "Read x", "read"), call("c", "cargo test", "other"), user()];
        assert_eq!(call_of(&items, 3, "cargo test").map(|tool| tool.id.as_str()), Some("c"));
        assert_eq!(call_of(&items, 2, "cargo test").map(|tool| tool.id.as_str()), Some("a"));
        assert!(call_of(&items, 3, "nothing").is_none());
        assert!(call_of(&items, 99, "Read x").is_some());
    }

    #[test]
    fn a_change_the_plan_does_not_speak_of_is_drift_and_one_it_does_is_not() {
        let cwd = "/work/app";
        let plan = vec!["Rewrite the chat_offer module".to_string(), "Add tests in src/chat_ui/".to_string(), "Update Cargo.toml".to_string()];
        let changed = ["/work/app/src/chat_offer.rs", "/work/app/src/chat_ui/govern.rs", "/work/app/Cargo.toml", "/work/app/src/handoff.rs", "/work/app/README.md"];
        // The module is named by the words of its file, the folder by its path, the manifest by its name.
        assert_eq!(drift(&plan, &changed, cwd), vec!["/work/app/src/handoff.rs".to_string(), "/work/app/README.md".to_string()]);
        // Where there is no plan, or only blank lines of one, there is nothing to drift from.
        assert!(drift(&[], &changed, cwd).is_empty());
        assert!(drift(&["   ".to_string()], &changed, cwd).is_empty());
    }

    #[test]
    fn a_folder_that_the_plan_names_covers_what_is_in_it_and_not_the_folder_around_it() {
        assert!(names_folder("add tests in src/chat_ui/\nmore", "src/chat_ui"));
        assert!(names_folder("add tests in src/chat_ui", "src/chat_ui"));
        assert!(names_folder("look at src/ and tests/.", "src"));
        assert!(names_folder("look at src/ and tests/.", "tests"));
        assert!(!names_folder("add tests in src/chat_ui/", "src"));
        // The name of a folder that every project has is not enough without its slash.
        assert!(!names_folder("edit the src", "src"));
        assert!(names_folder("edit the handoff", "handoff"));
        assert!(!names_folder("see mysrc/ now", "src"));
        assert!(!names_folder("a/src/ b", "src"));
    }

    #[test]
    fn what_a_tool_writes_by_itself_is_no_drift() {
        let plan = vec!["Add a dependency on serde".to_string()];
        let changed = ["/work/app/Cargo.lock", "/work/app/package-lock.json", "/work/app/target/debug/x", "/work/app/web/node_modules/x/index.js", "/work/app/.DS_Store"];
        assert!(drift(&plan, &changed, "/work/app").is_empty());
    }

    #[test]
    fn a_folder_with_a_name_of_its_own_covers_what_is_in_it_and_src_does_not() {
        let cwd = "/work/app";
        // The folder `handoff` has a name of its own that the plan says in words: what is in it is covered.
        let plan = vec!["Work on the handoff flow".to_string()];
        assert!(drift(&plan, &["/work/app/src/handoff/modes.rs"], cwd).is_empty());
        // `src` is in every project: a plan that says "src" in words does not cover all of it.
        let words = vec!["Edit the src".to_string()];
        assert_eq!(drift(&words, &["/work/app/src/other.rs"], cwd), vec!["/work/app/src/other.rs".to_string()]);
        // A file is named by the words of its name.
        let plan = vec!["Fix the parser".to_string()];
        assert!(drift(&plan, &["/work/app/src/parser.rs"], cwd).is_empty());
        assert_eq!(drift(&plan, &["/work/app/src/lexer.rs"], cwd), vec!["/work/app/src/lexer.rs".to_string()]);
    }

    #[test]
    fn the_plan_of_a_turn_is_its_steps_and_the_todos_that_are_still_to_do() {
        use crate::acp::plan::{Todo, TodoStatus};
        let phases = |status| {
            vec![Phase { name: "Phase one".into(), tasks: vec![Todo { content: "Wire the button".into(), status, blocker: None, notes: vec!["in govern".into()], details: Some("the footer chip".into()) }] }]
        };
        let items = vec![
            Item::Plan(vec![step("Old plan of an earlier turn")]),
            user(),
            Item::Plan(vec![step("Parse the file"), step("Print it")]),
            edit("src/a.rs"),
            footer(),
        ];
        assert_eq!(plan_words(&items, 4, &[]), vec!["Parse the file".to_string(), "Print it".to_string()]);
        let all = plan_words(&items, 4, &phases(TodoStatus::InProgress));
        assert!(all.contains(&"Wire the button".to_string()) && all.contains(&"the footer chip".to_string()) && all.contains(&"Phase one".to_string()), "{all:?}");
        // A list that is all done is of something that came before.
        assert_eq!(plan_words(&items, 4, &phases(TodoStatus::Completed)).len(), 2);
        // No plan in the turn and no list: nothing.
        assert!(plan_words(&[user(), edit("src/a.rs"), footer()], 2, &[]).is_empty());
    }

    #[test]
    fn the_names_of_a_drift_are_shown_a_few_at_a_time_and_from_the_project() {
        let files: Vec<String> = ["/w/a.rs", "/w/b.rs", "/w/c.rs", "/w/d.rs", "/w/e.rs"].iter().map(|path| path.to_string()).collect();
        assert_eq!(names_shown(&files, "/w"), "a.rs, b.rs, c.rs +2 more");
        assert_eq!(names_shown(&files[..2], "/w"), "a.rs, b.rs");
        assert_eq!(files_words(1), "1 file");
        assert_eq!(files_words(3), "3 files");
        assert_eq!(relative("/w/src/a.rs", "/w"), "src/a.rs");
        assert_eq!(relative("/other/a.rs", "/w"), "/other/a.rs");
    }

    #[test]
    fn a_file_is_inside_the_project_when_it_is_below_its_folder_and_never_when_it_climbs_out_or_begins_at_home() {
        assert!(inside_project("src/a.rs", "/w"));
        assert!(inside_project("/w/src/a.rs", "/w"));
        assert!(inside_project("/w/src/a.rs", "/w/"));
        assert!(!inside_project("/etc/hosts", "/w"));
        assert!(!inside_project("../a.rs", "/w"));
        assert!(!inside_project("/w/../etc/hosts", "/w"));
        assert!(!inside_project("~/a.rs", "/w"));
    }

    #[test]
    #[cfg(windows)]
    fn a_windows_file_is_inside_the_project_when_it_is_below_its_folder_and_never_when_it_climbs_out_or_begins_at_home() {
        assert!(inside_project(r"src\a.rs", r"C:\w"));
        assert!(inside_project(r"C:\w\src\a.rs", r"C:\w"));
        assert!(inside_project(r"C:\w\src\a.rs", r"C:\w\"));
        assert!(!inside_project(r"C:\Windows\System32\x.dll", r"C:\w"));
        assert!(!inside_project(r"..\a.rs", r"C:\w"));
        assert!(!inside_project(r"C:\w\..\Windows\x.dll", r"C:\w"));
        assert!(!inside_project(r"~\a.rs", r"C:\w"));
        assert_eq!(relative(r"C:\w\src\a.rs", r"C:\w"), r"src\a.rs");
        assert_eq!(relative(r"D:\other\a.rs", r"C:\w"), r"D:\other\a.rs");
        // A folder that every project has is named with its slash, and a Windows says that slash as `\`.
        assert!(names_folder(r"look at src\ and tests\.", "src"));
        assert!(!names_folder("edit src and more", "src"));
        assert!(names_folder("changed src\\ui\\\nmore", r"src\ui"));
        // A path that goes deeper names the file below the folder, and not the folder, as `src/chat_ui/` does not name `src` above.
        assert!(!names_folder(r"changed src\ui\a.rs", "src"));
        assert!(!names_folder(r"changed src\uix\ now", r"src\ui"));
    }

    /// A Unix reads a `\` as a letter of a name, so the paths of this test are other names there and the same files with `/` are the tests of `drift` above.
    #[test]
    #[cfg(windows)]
    fn a_windows_file_is_covered_by_the_folder_that_the_plan_names_with_either_slash_and_what_a_tool_writes_by_itself_is_no_drift_with_either() {
        let cwd = r"C:\work\app";
        // The folder is named with `/` and the file is told with `\`, and the other way round: a Windows has one slash for both.
        let plan = vec!["Add tests in src/chat_ui/ and fix the card".to_string()];
        assert!(drift(&plan, &[r"C:\work\app\src\chat_ui\a.rs", "C:/work/app/src/chat_ui/b.rs"], cwd).is_empty());
        let plan = vec![r"Add tests in src\chat_ui\ and fix the card".to_string()];
        assert!(drift(&plan, &[r"C:\work\app\src\chat_ui\a.rs", "C:/work/app/src/chat_ui/b.rs"], cwd).is_empty());
        assert_eq!(drift(&plan, &[r"C:\work\app\src\other\a.rs"], cwd), vec![r"C:\work\app\src\other\a.rs".to_string()], "a folder that the plan does not name");
        // What a tool writes by itself stands in a folder of its own, said with either slash.
        let plan = vec!["Add a dependency on serde".to_string()];
        let changed = [r"C:\work\app\target\debug\x", r"C:\work\app\web\node_modules\x\index.js", "C:/work/app/target/debug/y"];
        assert!(drift(&plan, &changed, cwd).is_empty());
    }

    #[test]
    fn a_drift_of_a_thousand_files_or_more_is_counted_with_its_commas() {
        // b215 (fix95 p4): a turn that formatted a whole project strays over more than a thousand files; the count was 1234 and 12345.
        assert_eq!(files_words(999), "999 files");
        assert_eq!(files_words(1_234), "1,234 files");
        assert_eq!(files_words(12_345), "12,345 files");
        let some: Vec<String> = (0..1_237).map(|at| format!("/w/f{at}.rs")).collect();
        assert_eq!(names_shown(&some, "/w"), "f0.rs, f1.rs, f2.rs +1,234 more");
        let many: Vec<String> = (0..12_348).map(|at| format!("/w/f{at}.rs")).collect();
        assert_eq!(names_shown(&many, "/w"), "f0.rs, f1.rs, f2.rs +12,345 more");
    }
}

#[cfg(test)]
mod separators_tests;
#[cfg(test)]
mod windows_names_tests;
#[cfg(test)]
mod looks_that_write_tests;
