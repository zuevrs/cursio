//! What the composer of a conversation offers while a message is written: at a `/` that begins the message, the commands that the agent
//! has of its own and the skills and commands that the agents keep in their folders on this computer; at an `@`, the files and folders
//! of the project, and what else can be named there: the changes in git (`@diff`), the nearest terminal (`@terminal`), a page of the
//! web (`@url:`), a function or a type of the source (`@symbol:`). Which word is being completed, which offers go with it, and what a
//! choice puts in its place. There is no window in it, so tests read it.

use crate::chat::Command;
use crate::library::{NativeItem, NativeKind, NativeSource};
use std::ops::Range;
use std::path::PathBuf;

/// What kind of word is being completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `/compact`: the first word of the message.
    Command,
    /// `@src/main.rs`: a word that begins with `@`.
    File,
}

/// The word that the caret is at the end of, when it is one that is completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub kind: Kind,
    /// Where it is in the text, in bytes, with its `/` or its `@`.
    pub range: Range<usize>,
    /// What is typed of it after that.
    pub typed: String,
}

/// The word that ends at the caret, if it is to be completed. A `/` completes only as the first word of the message (a
/// path in the middle of it is a path), and only up to a name (`/usr/bin` is a path too); an `@` completes anywhere,
/// where it begins a word. Where the caret is in the middle of a word, there is nothing to complete: the word goes on.
pub fn word_at(text: &str, cursor: usize) -> Option<Word> {
    if cursor > text.len() || !text.is_char_boundary(cursor) {
        return None;
    }
    if text[cursor..].chars().next().is_some_and(|next| !next.is_whitespace()) {
        return None;
    }
    let before = &text[..cursor];
    let start = before.rfind(char::is_whitespace).map_or(0, |at| at + before[at..].chars().next().map_or(1, char::len_utf8));
    let word = &before[start..];
    if let Some(typed) = word.strip_prefix('/') {
        return (start == 0 && !typed.contains('/')).then(|| Word { kind: Kind::Command, range: start..cursor, typed: typed.to_string() });
    }
    let typed = word.strip_prefix('@')?;
    Some(Word { kind: Kind::File, range: start..cursor, typed: typed.trim_start_matches('"').to_string() })
}

/// What else an `@` can name, besides a file: something the window reads when it is chosen, and puts along with the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// What changed in the folder and was not committed, as a patch.
    Diff,
    /// Everything that this branch changed since it left the trunk, as a patch.
    BranchDiff,
    /// The last lines of the nearest terminal.
    Terminal,
}

impl Context {
    /// The word after the `@`.
    pub fn word(self) -> &'static str {
        match self {
            Context::Diff => "diff",
            Context::BranchDiff => "diff:branch",
            Context::Terminal => "terminal",
        }
    }
}

/// A function, a type or a constant of the source of the project: what `@symbol:` finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    /// What it is (`fn`, `struct`, `class`).
    pub kind: &'static str,
    /// Its file, by the path from where the agent works, and the line where it begins (from 1).
    pub path: String,
    pub line: usize,
}

/// A skill or a command that an agent keeps in a folder of its own, as the `/` menu has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub about: String,
    /// Whose it is, in a word (`Claude`, `Cursor`, `Codex`, `omp`, `Project`).
    pub badge: String,
    pub path: PathBuf,
    /// It is another agent's: the one in the conversation does not know it by its name, so the file goes along with the message.
    pub foreign: bool,
}

/// A word that is only the beginning of a mention: `@symbol:` waits for the name that follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hint {
    pub word: &'static str,
    pub about: &'static str,
}

/// The words of `@` that wait for what follows them.
pub const HINTS: [Hint; 3] = [
    Hint { word: "folder:", about: "A folder of the project: type its name" },
    Hint { word: "symbol:", about: "A function, a type or a constant: type its name" },
    Hint { word: "url:", about: "A page of the web, summarised: paste its address" },
];

/// One thing that is offered.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Command(Command),
    /// A file, by its path from where the agent works.
    File(String),
    /// A folder, by its path from where the agent works.
    Folder(String),
    Context(Context),
    /// A page of the web, by its address.
    Url(String),
    Symbol(Symbol),
    Skill(Skill),
    Hint(Hint),
    /// omp's settings, in this window: `/settings` in a thread of omp opens the sheet of them and is not said to the agent.
    OmpSettings,
}

/// A path as a mention: `@name` ends at a space, so a path that has one is put in quotes after the `@`.
fn at_path(path: &str) -> String {
    if path.contains(char::is_whitespace) { format!("@\"{path}\" ") } else { format!("@{path} ") }
}

impl Offer {
    /// What goes in place of the word: with a space after it, for what comes next (but for a word that waits for its end).
    pub fn text(&self) -> String {
        match self {
            Offer::Command(command) => format!("/{} ", command.name),
            Offer::File(path) => at_path(path),
            Offer::Folder(path) => at_path(&format!("{}/", path.trim_end_matches('/'))),
            Offer::Context(context) => format!("@{} ", context.word()),
            Offer::Url(url) => format!("@url:{url} "),
            Offer::Symbol(symbol) => format!("@symbol:{} ", symbol.name),
            Offer::Skill(skill) => format!("/{} ", skill.name),
            Offer::Hint(hint) => format!("@{}", hint.word),
            Offer::OmpSettings => "/settings ".to_string(),
        }
    }

    /// What the row says first.
    pub fn title(&self) -> String {
        match self {
            Offer::Command(command) => format!("/{}", command.name),
            Offer::File(path) => path.rsplit('/').next().unwrap_or(path).to_string(),
            Offer::Folder(path) => format!("{}/", path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)),
            Offer::Context(context) => format!("@{}", context.word()),
            Offer::Url(_) => "@url".to_string(),
            Offer::Symbol(symbol) => symbol.name.clone(),
            Offer::Skill(skill) => format!("/{}", skill.name),
            Offer::Hint(hint) => format!("@{}", hint.word),
            Offer::OmpSettings => "/settings".to_string(),
        }
    }

    /// What the row says after it, in fainter words: what a command does and takes, or the folder of a file.
    pub fn note(&self) -> String {
        match self {
            Offer::Command(command) => match (&command.hint, command.about.is_empty()) {
                (Some(hint), true) => format!("<{hint}>"),
                (Some(hint), false) => format!("<{hint}>  {}", command.about),
                (None, _) => command.about.clone(),
            },
            Offer::File(path) => path.rsplit_once('/').map_or_else(String::new, |(folder, _)| folder.to_string()),
            Offer::Folder(path) => path.trim_end_matches('/').rsplit_once('/').map_or_else(String::new, |(folder, _)| folder.to_string()),
            Offer::Context(Context::Diff) => "What changed and is not committed, as a patch".to_string(),
            Offer::Context(Context::BranchDiff) => "All that this branch changed since it left the trunk".to_string(),
            Offer::Context(Context::Terminal) => "The last 80 lines of the nearest terminal".to_string(),
            Offer::Url(url) => url.clone(),
            Offer::Symbol(symbol) => format!("{} \u{b7} {}:{}", symbol.kind, symbol.path, symbol.line),
            Offer::Skill(skill) => skill.about.clone(),
            Offer::Hint(hint) => hint.about.to_string(),
            Offer::OmpSettings => OMP_SETTINGS_ABOUT.to_string(),
        }
    }

    /// The small tag after the title, for a row that says whose it is.
    pub fn badge(&self) -> Option<&str> {
        match self {
            Offer::Skill(skill) => Some(skill.badge.as_str()),
            _ => None,
        }
    }
}

/// How well a name and what is said of it go with what was typed: 0 when it is just that name, 1 when it begins with it (or nothing was
/// typed), 2 when it has it, 3 when what is said of it has it, none when it does not go with it at all.
fn rank_of(typed: &str, name: &str, about: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if !typed.is_empty() && name == typed {
        Some(0)
    } else if typed.is_empty() || name.starts_with(typed) {
        Some(1)
    } else if name.contains(typed) {
        Some(2)
    } else if about.to_lowercase().contains(typed) {
        Some(3)
    } else {
        None
    }
}

/// The commands and skills that go with what was typed after the `/`: the one that has just that name first, then those whose
/// names begin with it, then those that have it in the name, then those that have it in what they say; each group in the order
/// the agent gave them, with the skills and commands that the agents keep in their folders after those of the agent itself. Where
/// one of those has the name of a command the agent has, the agent's own is the one that is offered.
pub fn slash(list: &[Command], skills: &[Skill], typed: &str, most: usize) -> Vec<Offer> {
    let typed = typed.to_lowercase();
    let mut found: Vec<(u8, usize, Offer)> = Vec::new();
    for (at, command) in list.iter().enumerate() {
        if let Some(rank) = rank_of(&typed, &command.name, &command.about) {
            found.push((rank, at, Offer::Command(command.clone())));
        }
    }
    for (at, skill) in skills.iter().enumerate() {
        if list.iter().any(|command| command.name.eq_ignore_ascii_case(&skill.name)) {
            continue;
        }
        if let Some(rank) = rank_of(&typed, &skill.name, &skill.about) {
            found.push((rank, list.len() + at, Offer::Skill(skill.clone())));
        }
    }
    found.sort_by_key(|(rank, at, _)| (*rank, *at));
    found.into_iter().take(most).map(|(_, _, offer)| offer).collect()
}

/// What the row of omp's settings says of itself.
const OMP_SETTINGS_ABOUT: &str = "Open omp's settings, in this thread";

/// The row of omp's settings among the rows of a `/` that begins a message in a thread of omp. It stands where the word goes with
/// `settings` as the commands do (before the first row that goes with the word no better), and a command of the agent that is
/// also called `settings` is not offered beside it: the window's is the one that opens, and it is the one that is not said to the agent.
pub fn with_omp_settings(mut rows: Vec<Offer>, typed: &str, most: usize) -> Vec<Offer> {
    let typed = typed.to_lowercase();
    rows.retain(|row| !matches!(row, Offer::Command(command) if command.name.eq_ignore_ascii_case("settings")));
    let Some(own) = rank_of(&typed, "settings", OMP_SETTINGS_ABOUT) else {
        return rows;
    };
    let rank = |offer: &Offer| match offer {
        Offer::Command(command) => rank_of(&typed, &command.name, &command.about),
        Offer::Skill(skill) => rank_of(&typed, &skill.name, &skill.about),
        _ => None,
    };
    let at = rows.iter().position(|row| rank(row).is_some_and(|rank| rank >= own)).unwrap_or(rows.len());
    rows.insert(at, Offer::OmpSettings);
    rows.truncate(most);
    rows
}

/// Whether what is typed is already the whole of the one command that is offered, so that there is nothing left to
/// complete, and Enter is for sending it. A skill of another agent is not: choosing it is what puts its file along with the message.
pub fn is_all_typed(rows: &[Offer], word: &str) -> bool {
    match rows {
        [only @ Offer::Command(_)] => only.text().trim_end() == word,
        [only @ Offer::Skill(skill)] => !skill.foreign && only.text().trim_end() == word,
        [only @ Offer::OmpSettings] => only.text().trim_end() == word,
        _ => false,
    }
}

/// The skills and commands that were found in the folders of the agents (and of the project), as the `/` menu offers them: not the
/// rules, which nobody runs. `who` is the agent of the conversation: what is its own is typed as it is, what is another's has its file
/// go along with the message.
pub fn skills(found: &[NativeItem], who: &str) -> Vec<Skill> {
    let own = own_source(who);
    found
        .iter()
        .filter(|item| matches!(item.kind, NativeKind::Command | NativeKind::Skill))
        .map(|item| Skill {
            name: item.name.clone(),
            about: item.description.lines().next().unwrap_or_default().trim().chars().take(100).collect(),
            badge: item.source.tag().trim_matches(['[', ']']).to_string(),
            path: item.path.clone(),
            foreign: item.source != NativeSource::Project && Some(item.source) != own,
        })
        .collect()
}

/// Whose folders an agent reads its own skills from.
pub fn own_source(who: &str) -> Option<NativeSource> {
    use crate::sessions::Product;
    match Product::named(who)? {
        Product::Claude => Some(NativeSource::Claude),
        Product::Cursor => Some(NativeSource::Cursor),
        Product::Codex => Some(NativeSource::Codex),
        Product::Omp => Some(NativeSource::Omp),
        Product::Pi | Product::OpenCode => None,
    }
}

/// What the composer can name with an `@` just now.
#[derive(Default)]
pub struct Sources<'a> {
    /// The files of the project, by their paths from where the agent works: none until they are read.
    pub files: &'a [String],
    /// Its folders, the same way.
    pub folders: &'a [String],
    pub symbols: &'a [Symbol],
    /// The folder is a clone: its changes can be named.
    pub git: bool,
    /// There is a terminal near that can be named.
    pub terminal: bool,
}

/// What follows `word` in `typed`, when `typed` begins with it (in any case).
fn after<'a>(typed: &'a str, word: &str) -> Option<&'a str> {
    typed.get(..word.len()).filter(|head| head.eq_ignore_ascii_case(word)).map(|_| &typed[word.len()..])
}

/// What goes with what was typed after the `@`: after a word that waits for its end (`symbol:`, `folder:`, `url:`), what that word
/// is for. Else the things that begin with what was typed (`@te` has `@terminal`), the files that go with it, the best first, and the
/// folders. Nothing typed yet offers the ways to name something, and then the files nearest to where the agent works.
pub fn mentions(sources: &Sources, typed: &str, most: usize) -> Vec<Offer> {
    if let Some(rest) = after(typed, "symbol:").or_else(|| after(typed, "sym:")) {
        return symbols(sources.symbols, rest, most);
    }
    if let Some(rest) = after(typed, "folder:") {
        return folders(sources.folders, rest, most);
    }
    if let Some(rest) = after(typed, "url:") {
        return if looks_like_url(rest) { vec![Offer::Url(rest.to_string())] } else { Vec::new() };
    }
    let lowered = typed.to_lowercase();
    let wants = |word: &str| lowered.is_empty() || word.starts_with(&lowered);
    let mut out: Vec<Offer> = Vec::new();
    if sources.git {
        if wants("diff") {
            out.push(Offer::Context(Context::Diff));
        }
        if wants("diff:branch") {
            out.push(Offer::Context(Context::BranchDiff));
        }
    }
    if sources.terminal && wants("terminal") {
        out.push(Offer::Context(Context::Terminal));
    }
    for hint in HINTS {
        if wants(hint.word) {
            out.push(Offer::Hint(hint));
        }
    }
    out.extend(files(sources.files, typed, most.saturating_sub(out.len())));
    if !typed.trim().is_empty() {
        out.extend(folders(sources.folders, typed, MOST_FOLDERS));
    }
    out.truncate(most);
    out
}

/// How many folders follow the files in the offers of a word typed with no prefix.
const MOST_FOLDERS: usize = 6;

/// An address that can be fetched: a web page, whole, with nothing in it that a shell or a command line could take for more.
pub fn looks_like_url(text: &str) -> bool {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty() && rest.chars().all(|ch| !ch.is_whitespace() && !ch.is_control() && !matches!(ch, '"' | '\'' | '`' | '<' | '>' | '\\')))
}

/// The functions and types that go with what was typed after `symbol:`: the one that has just that name first, then those whose names
/// begin with it, those that have it, and those in a file that has it in its path; the shortest names first within each.
pub fn symbols(list: &[Symbol], typed: &str, most: usize) -> Vec<Offer> {
    let typed = typed.trim().to_lowercase();
    let mut found: Vec<(u8, usize, usize)> = Vec::new();
    for (at, symbol) in list.iter().enumerate() {
        if let Some(rank) = rank_of(&typed, &symbol.name, "").or_else(|| symbol.path.to_lowercase().contains(&typed).then_some(3)) {
            found.push((rank, symbol.name.len(), at));
        }
    }
    found.sort();
    found.into_iter().take(most).map(|(_, _, at)| Offer::Symbol(list[at].clone())).collect()
}

/// The folders that go with what was typed after `folder:`, the best first; nothing typed yet offers those nearest to the root.
pub fn folders(list: &[String], typed: &str, most: usize) -> Vec<Offer> {
    if typed.trim().is_empty() {
        let mut near: Vec<&String> = list.iter().collect();
        near.sort_by_key(|path| (path.matches('/').count(), path.len(), path.to_string()));
        return near.into_iter().take(most).map(|path| Offer::Folder(path.clone())).collect();
    }
    crate::files::find(list, typed, most).into_iter().map(|at| Offer::Folder(list[at].clone())).collect()
}

/// The folders that the files of a project are in, each once, shortest first: every folder on the way to a file is one.
pub fn folders_of(files: &[String]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    for file in files {
        let mut at = 0;
        while let Some(slash) = file[at..].find('/') {
            at += slash;
            seen.insert(file[..at].to_string());
            at += 1;
        }
    }
    let mut out: Vec<String> = seen.into_iter().filter(|folder| !folder.is_empty()).collect();
    out.sort_by_key(|folder| (folder.matches('/').count(), folder.len()));
    out
}

/// The files that go with what was typed after the `@`, the best first. Nothing typed yet offers those that are nearest
/// to where the agent works.
pub fn files(index: &[String], typed: &str, most: usize) -> Vec<Offer> {
    if typed.trim().is_empty() {
        let mut near: Vec<&String> = index.iter().collect();
        near.sort_by_key(|path| (path.matches('/').count(), path.len(), path.to_string()));
        return near.into_iter().take(most).map(|path| Offer::File(path.clone())).collect();
    }
    crate::files::find(index, typed, most).into_iter().map(|at| Offer::File(index[at].clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, about: &str, hint: Option<&str>) -> Command {
        Command { name: name.into(), about: about.into(), hint: hint.map(str::to_string) }
    }

    fn commands(list: &[Command], typed: &str, most: usize) -> Vec<Offer> {
        slash(list, &[], typed, most)
    }

    #[test]
    fn a_slash_that_begins_the_message_completes_a_command() {
        assert_eq!(word_at("/", 1), Some(Word { kind: Kind::Command, range: 0..1, typed: String::new() }));
        assert_eq!(word_at("/com", 4), Some(Word { kind: Kind::Command, range: 0..4, typed: "com".into() }));
        // Where the caret is in the middle of the word, the word goes on, and nothing is offered.
        assert_eq!(word_at("/com", 2), None);
        // A path in the middle of a message, or a path that is the first word of it, is a path.
        assert_eq!(word_at("look at /usr", 12), None);
        assert_eq!(word_at("/usr/bin", 8), None);
        // After the command has its space, what follows is its input.
        assert_eq!(word_at("/compact ", 9), None);
        assert_eq!(word_at("/compact now", 12), None);
    }

    #[test]
    fn an_at_that_begins_a_word_completes_a_file_wherever_it_is() {
        assert_eq!(word_at("@", 1), Some(Word { kind: Kind::File, range: 0..1, typed: String::new() }));
        assert_eq!(word_at("look at @src/ma", 15), Some(Word { kind: Kind::File, range: 8..15, typed: "src/ma".into() }));
        assert_eq!(word_at("a\n@x", 4), Some(Word { kind: Kind::File, range: 2..4, typed: "x".into() }));
        // An address is not a mention, nor is an `@` that is in the middle of a word.
        assert_eq!(word_at("mail me@example", 15), None);
        // The caret was moved back into the word.
        assert_eq!(word_at("look at @src/ma", 12), None);
        // A quote that was begun is not part of what is looked for; once a space is typed in it, the word is another.
        assert_eq!(word_at("@\"my fi", 7), None);
        assert_eq!(word_at("@\"x", 3).map(|word| word.typed), Some("x".to_string()));
    }

    #[test]
    fn the_caret_is_taken_where_it_can_be() {
        // Past the end, and in the middle of a letter that takes more than a byte.
        assert_eq!(word_at("/a", 5), None);
        assert_eq!(word_at("@привет", 3), None);
        assert_eq!(word_at("@привет", "@привет".len()).map(|word| word.typed), Some("привет".to_string()));
        assert_eq!(word_at("", 0), None);
    }

    #[test]
    fn commands_that_begin_with_what_is_typed_come_first() {
        let list = vec![
            command("init", "Set up a project", None),
            command("compact", "Free up room", Some("what to keep")),
            command("review", "Look at a change, and compact the findings", None),
            command("recompact", "again", None),
        ];
        let names = |typed: &str| -> Vec<String> { commands(&list, typed, 8).iter().map(Offer::title).collect() };
        // Nothing typed: all of them, as the agent gave them.
        assert_eq!(names(""), ["/init", "/compact", "/review", "/recompact"]);
        // A name that begins with it, then one that has it, then one that says it.
        assert_eq!(names("com"), ["/compact", "/recompact", "/review"]);
        assert_eq!(names("COMP"), ["/compact", "/recompact", "/review"]);
        assert_eq!(names("zzz"), Vec::<String>::new());
        assert_eq!(commands(&list, "", 2).len(), 2);
        // The one that has just that name is before the ones that begin with it, whatever order they came in.
        let list = vec![command("compact-all", "", None), command("compact", "", None)];
        assert_eq!(commands(&list, "compact", 8).iter().map(Offer::title).collect::<Vec<_>>(), ["/compact", "/compact-all"]);
    }

    #[test]
    fn a_command_that_is_typed_in_full_and_is_alone_has_nothing_left_to_complete() {
        let list = vec![command("compact", "", None), command("compact-all", "", None), command("init", "", None)];
        let rows = commands(&list, "init", 8);
        assert!(is_all_typed(&rows, "/init"));
        // Others that go with it, or less than the whole of it, are still to be completed.
        assert!(!is_all_typed(&commands(&list, "compact", 8), "/compact"));
        assert!(!is_all_typed(&commands(&list, "ini", 8), "/ini"));
        // A file that is typed in full is still put on the message, which is what choosing it does.
        assert!(!is_all_typed(&[Offer::File("a.md".into())], "@a.md"));
        assert!(!is_all_typed(&[], "/init"));
    }

    #[test]
    fn the_row_of_omp_settings_says_what_it_opens_and_is_typed_in_full_as_a_command_is() {
        let row = Offer::OmpSettings;
        assert_eq!((row.text().as_str(), row.title().as_str()), ("/settings ", "/settings"));
        assert_eq!(row.note(), "Open omp's settings, in this thread");
        assert_eq!(row.badge(), None);
        assert!(is_all_typed(&[Offer::OmpSettings], "/settings"), "Enter is for sending it, and sending it opens the sheet");
        assert!(!is_all_typed(&[Offer::OmpSettings], "/sett"));
        assert!(!is_all_typed(&[Offer::OmpSettings, Offer::Command(command("setup", "", None))], "/settings"));
    }

    #[test]
    fn the_row_of_omp_settings_stands_where_the_word_goes_with_settings_and_takes_the_place_of_omps_own() {
        let list = vec![
            command("init", "Set up a project", None),
            command("settings", "Open settings menu", None),
            command("setup", "", None),
            command("compact", "Free up room", None),
        ];
        let titles = |typed: &str, most: usize| -> Vec<String> { with_omp_settings(slash(&list, &[], typed, 8), typed, most).iter().map(Offer::title).collect() };
        // Nothing typed: it is the first, and omp's command of the same name is not listed beside it.
        assert_eq!(titles("", 8), ["/settings", "/init", "/setup", "/compact"]);
        assert_eq!(titles("set", 8), ["/settings", "/setup", "/init"]);
        assert_eq!(titles("SETT", 8), ["/settings"]);
        // Typed in full it is alone, so that Enter sends it.
        assert_eq!(titles("settings", 8), ["/settings"]);
        // A word that is only in the middle of its name.
        assert_eq!(titles("ting", 8), ["/settings"]);
        // A word that has nothing to do with it leaves the rows as they were.
        assert_eq!(titles("comp", 8), ["/compact"]);
        assert_eq!(titles("zzz", 8), Vec::<String>::new());
        // It does not push the list past the most that are shown.
        assert_eq!(titles("", 2), ["/settings", "/init"]);
    }

    #[test]
    fn a_command_that_has_just_the_name_that_was_typed_is_before_the_row_of_omp_settings() {
        let list = vec![command("set", "", None), command("settle", "", None)];
        let rows = with_omp_settings(slash(&list, &[], "set", 8), "set", 8);
        assert_eq!(rows.iter().map(Offer::title).collect::<Vec<_>>(), ["/set", "/settings", "/settle"]);
    }

    #[test]
    fn what_a_choice_puts_in_its_place_ends_with_a_space() {
        let compact = Offer::Command(command("compact", "Free up room", Some("what to keep")));
        assert_eq!(compact.text(), "/compact ");
        assert_eq!(compact.title(), "/compact");
        assert_eq!(compact.note(), "<what to keep>  Free up room");
        assert_eq!(Offer::Command(command("init", "", None)).note(), "");
        assert_eq!(Offer::Command(command("x", "", Some("a hint"))).note(), "<a hint>");
        let file = Offer::File("src/chat_ui.rs".into());
        assert_eq!((file.text().as_str(), file.title().as_str(), file.note().as_str()), ("@src/chat_ui.rs ", "chat_ui.rs", "src"));
        // A path with a space is put in quotes, as the mention of a file is anywhere else.
        assert_eq!(Offer::File("my notes/a b.md".into()).text(), "@\"my notes/a b.md\" ");
        assert_eq!(Offer::File("Cargo.toml".into()).note(), "");
    }

    #[test]
    fn files_that_go_with_what_is_typed_come_best_first_and_nothing_typed_is_the_nearest() {
        let index: Vec<String> =
            ["Cargo.toml", "src/chat.rs", "src/chat_ui.rs", "src/workspace.rs", "src/workspace/card.rs", "docs/a/b/c.md"].iter().map(|path| path.to_string()).collect();
        let titles = |typed: &str| -> Vec<String> {
            files(&index, typed, 3)
                .iter()
                .map(|offer| match offer {
                    Offer::File(path) => path.clone(),
                    _ => unreachable!(),
                })
                .collect()
        };
        assert_eq!(titles("chat"), ["src/chat.rs", "src/chat_ui.rs"]);
        assert_eq!(titles("wsp"), ["src/workspace.rs", "src/workspace/card.rs"]);
        assert_eq!(titles("card"), ["src/workspace/card.rs"]);
        // Nothing typed: the files that are nearest to the root, the shortest first.
        assert_eq!(titles(""), ["Cargo.toml", "src/chat.rs", "src/chat_ui.rs"]);
        assert_eq!(titles("nothing-like-it"), Vec::<String>::new());
    }

    fn project() -> (Vec<String>, Vec<String>, Vec<Symbol>) {
        let files: Vec<String> = ["Cargo.toml", "src/chat.rs", "src/chat_ui.rs", "src/workspace/card.rs", "docs/a/b/c.md"].iter().map(|path| path.to_string()).collect();
        let folders = folders_of(&files);
        let symbols = vec![
            Symbol { name: "offer_accept".into(), kind: "fn", path: "src/chat_ui.rs".into(), line: 1743 },
            Symbol { name: "Offer".into(), kind: "enum", path: "src/chat_offer.rs".into(), line: 46 },
            Symbol { name: "offers_list".into(), kind: "fn", path: "src/chat_ui.rs".into(), line: 1778 },
            Symbol { name: "Card".into(), kind: "struct", path: "src/workspace/card.rs".into(), line: 9 },
        ];
        (files, folders, symbols)
    }

    fn titles(rows: &[Offer]) -> Vec<String> {
        rows.iter().map(Offer::title).collect()
    }

    #[test]
    fn a_bare_at_offers_the_ways_to_name_something_before_the_nearest_files() {
        let (files, folders, symbols) = project();
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true };
        assert_eq!(
            titles(&mentions(&sources, "", 8)),
            ["@diff", "@diff:branch", "@terminal", "@folder:", "@symbol:", "@url:", "Cargo.toml", "chat.rs"],
            "git and a terminal near, then the words that wait, then the files"
        );
        // Nothing to name changes and no terminal near: those are not offered.
        let bare = Sources { files: &files, folders: &folders, symbols: &symbols, git: false, terminal: false };
        assert_eq!(titles(&mentions(&bare, "", 4)), ["@folder:", "@symbol:", "@url:", "Cargo.toml"]);
        // Before the files are read there are only the ways.
        assert_eq!(titles(&mentions(&Sources::default(), "", 8)), ["@folder:", "@symbol:", "@url:"]);
    }

    #[test]
    fn what_is_typed_brings_the_word_that_begins_with_it_before_the_files() {
        let (files, folders, symbols) = project();
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true };
        assert_eq!(titles(&mentions(&sources, "te", 8))[0], "@terminal");
        assert_eq!(titles(&mentions(&sources, "DIF", 8)), ["@diff", "@diff:branch"]);
        assert_eq!(titles(&mentions(&sources, "diff:", 8)), ["@diff:branch"]);
        assert_eq!(titles(&mentions(&sources, "sy", 8)), ["@symbol:"]);
        // A word that is no one of those is a file, and a folder after the files.
        let rows = mentions(&sources, "work", 8);
        assert_eq!(titles(&rows), ["card.rs", "workspace/"]);
        assert_eq!(rows[1].text(), "@src/workspace/ ");
        assert_eq!(rows[1].note(), "src");
    }

    #[test]
    fn a_word_that_waits_for_its_end_offers_what_it_is_for() {
        let (files, folders, symbols) = project();
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true };
        // The shortest of the names that begin with it first, the one that is just it before them, and a file that has it in its path last.
        assert_eq!(titles(&mentions(&sources, "symbol:offer", 8)), ["Offer", "offers_list", "offer_accept"]);
        assert_eq!(titles(&mentions(&sources, "SYM:offer_accept", 8)), ["offer_accept"]);
        assert_eq!(titles(&mentions(&sources, "symbol:card.rs", 8)), ["Card"]);
        assert_eq!(titles(&mentions(&sources, "symbol:", 2)).len(), 2);
        assert_eq!(titles(&mentions(&sources, "folder:work", 8)), ["workspace/"]);
        assert_eq!(titles(&mentions(&sources, "folder:", 2)), ["src/", "docs/"]);
        // An address is offered once it is one; before that nothing is.
        assert!(mentions(&sources, "url:", 8).is_empty());
        assert!(mentions(&sources, "url:exam", 8).is_empty());
        assert!(mentions(&sources, "url:https://", 8).is_empty());
        let url = mentions(&sources, "url:https://example.com/a?b=c", 8);
        assert_eq!(url.len(), 1);
        assert_eq!(url[0].text(), "@url:https://example.com/a?b=c ");
        assert!(mentions(&sources, "url:javascript:alert(1)", 8).is_empty());
    }

    #[test]
    fn an_address_is_one_page_with_nothing_in_it_that_a_command_line_could_take_for_more() {
        assert!(looks_like_url("https://example.com"));
        assert!(looks_like_url("http://localhost:3000/a?b=c&d=e#f"));
        for bad in ["", "example.com", "ftp://x", "file:///etc/passwd", "https://", "https://a b", "https://a\"b", "https://a`b`", "https://a\nb", "https://a<b>", "https://a\\b", "javascript:1"] {
            assert!(!looks_like_url(bad), "{bad:?}");
        }
    }

    #[test]
    fn what_a_choice_of_a_mention_puts_in_its_place() {
        let words = |offer: Offer| (offer.text(), offer.title(), offer.note());
        assert_eq!(words(Offer::Context(Context::Diff)).0, "@diff ");
        assert_eq!(words(Offer::Context(Context::BranchDiff)).0, "@diff:branch ");
        assert_eq!(words(Offer::Context(Context::Terminal)).0, "@terminal ");
        // A word that waits for its end has no space after it: the next letter is the name.
        assert_eq!(Offer::Hint(HINTS[1]).text(), "@symbol:");
        assert_eq!(words(Offer::Folder("src/workspace".into())), ("@src/workspace/ ".to_string(), "workspace/".to_string(), "src".to_string()));
        assert_eq!(Offer::Folder("a b/c d".into()).text(), "@\"a b/c d/\" ");
        assert_eq!(Offer::Folder("docs".into()).note(), "");
        let symbol = Offer::Symbol(Symbol { name: "offer_accept".into(), kind: "fn", path: "src/chat_ui.rs".into(), line: 1743 });
        assert_eq!(words(symbol), ("@symbol:offer_accept ".to_string(), "offer_accept".to_string(), "fn \u{b7} src/chat_ui.rs:1743".to_string()));
    }

    #[test]
    fn every_folder_on_the_way_to_a_file_is_one_and_the_nearest_come_first() {
        let files: Vec<String> = ["a.rs", "src/b.rs", "src/x/y/c.rs", "docs/d.md"].iter().map(|path| path.to_string()).collect();
        assert_eq!(folders_of(&files), ["src", "docs", "src/x", "src/x/y"]);
        assert!(folders_of(&["a.rs".to_string()]).is_empty());
        assert!(folders_of(&[]).is_empty());
    }

    fn native(name: &str, kind: NativeKind, source: NativeSource, about: &str) -> NativeItem {
        NativeItem { name: name.into(), description: about.into(), kind, source, project_scoped: false, path: PathBuf::from(format!("/h/{name}.md")), body: String::new() }
    }

    #[test]
    fn the_skills_that_agents_keep_are_offered_after_the_commands_of_the_agent_with_whose_they_are() {
        let found = vec![
            native("review", NativeKind::Command, NativeSource::Claude, "Review a change\nmore words"),
            native("ship", NativeKind::Skill, NativeSource::Cursor, "Ship it"),
            native("style", NativeKind::Rule, NativeSource::Cursor, "A rule is not run"),
            native("lint", NativeKind::Skill, NativeSource::Project, "Lint the project"),
        ];
        let skills = skills(&found, "Claude");
        assert_eq!(skills.iter().map(|skill| skill.name.as_str()).collect::<Vec<_>>(), ["review", "ship", "lint"], "rules are not offered");
        assert_eq!(skills.iter().map(|skill| skill.badge.as_str()).collect::<Vec<_>>(), ["Claude", "Cursor", "Project"]);
        assert_eq!(skills.iter().map(|skill| skill.foreign).collect::<Vec<_>>(), [false, true, false], "the Cursor skill is not one that Claude knows");
        assert_eq!(skills[0].about, "Review a change", "a line of what it says");
        // The agent's own commands first, and a skill of the name of one of them is not offered twice.
        let own = vec![command("review", "The agent's own", None), command("init", "", None)];
        let rows = slash(&own, &skills, "", 8);
        assert_eq!(titles(&rows), ["/review", "/init", "/ship", "/lint"]);
        assert!(matches!(rows[0], Offer::Command(_)));
        assert_eq!(rows[2].badge(), Some("Cursor"));
        assert_eq!(rows[0].badge(), None);
        // What is typed ranks them as it ranks commands.
        assert_eq!(titles(&slash(&own, &skills, "sh", 8)), ["/ship"]);
        assert_eq!(titles(&slash(&own, &skills, "claude", 8)), Vec::<String>::new(), "the badge is not what it says");
        assert_eq!(titles(&slash(&own, &skills, "ship it", 8)), ["/ship"], "what it says is looked in");
    }

    #[test]
    fn whose_skills_an_agent_reads_is_told_from_its_name() {
        assert_eq!(own_source("Claude"), Some(NativeSource::Claude));
        assert_eq!(own_source("Cursor Agent"), Some(NativeSource::Cursor));
        assert_eq!(own_source("Codex"), Some(NativeSource::Codex));
        assert_eq!(own_source("omp"), Some(NativeSource::Omp));
        assert_eq!(own_source("OpenCode"), None);
        assert_eq!(own_source("something else"), None);
        // An agent with no folders of its own has every skill of another as one that goes along as a file.
        let found = vec![native("ship", NativeKind::Skill, NativeSource::Claude, "")];
        assert!(skills(&found, "OpenCode")[0].foreign);
    }

    #[test]
    fn a_skill_of_another_agent_is_never_taken_for_typed_in_full() {
        let own = Skill { name: "ship".into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false };
        let other = Skill { foreign: true, ..own.clone() };
        assert!(is_all_typed(&[Offer::Skill(own)], "/ship"));
        assert!(!is_all_typed(&[Offer::Skill(other)], "/ship"), "choosing it is what puts its file along");
    }
}
