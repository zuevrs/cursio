//! What the composer of a conversation offers while a message is written: at a `/` that begins the message, the commands that the agent
//! has of its own and the skills and commands that the agents keep in their folders on this computer; at an `@`, the files and folders
//! of the project, and what else can be named there: the changes in git (`@diff`), the nearest terminal (`@terminal`), a page of the
//! web (`@url:`), a function or a type of the source (`@symbol:`). Which word is being completed, which offers go with it, and what a
//! choice puts in its place. There is no window in it, so tests read it.

use crate::chat::{ChatLog, Command, Item, Setting, setting_notes};
use crate::chat_options::{self, Footer, OtherKind};
use crate::library::{NativeItem, NativeKind, NativeSource};
use crate::sessions::Product;
use std::ops::Range;
use std::path::PathBuf;

pub mod walk;

/// What kind of word is being completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `/compact`: the first word of the message.
    Command,
    /// `@src/main.rs`: a word that begins with `@`.
    File,
    /// `/model opus`: what follows a command of Cursio's own that lists values to choose from (see `argument_at`).
    Argument,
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
    if let Some(start) = before.rfind("@\"") {
        let tail = &before[start + 2..];
        let typed = tail.strip_suffix('"').unwrap_or(tail);
        if before[..start].chars().next_back().is_none_or(char::is_whitespace)
            && !typed.contains(['"', '@', '\n', '\r', '`'])
        {
            return Some(Word { kind: Kind::File, range: start..cursor, typed: typed.to_string() });
        }
    }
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
    Hint { word: "folder:", about: tr_const!("A folder of the project: type its name") },
    Hint { word: "symbol:", about: tr_const!("A function, a type or a constant: type its name") },
    Hint { word: "url:", about: tr_const!("A page of the web, summarized: paste its address") },
];

/// The word of `@` that names an earlier Thread of the project and lists only those. It is not among `HINTS`: the window offers it only where
/// the project has earlier Threads, which this module cannot know, and an empty `@` shows the files first and the Threads behind them, out of
/// sight of the eight rows that are shown, unless a row says they are there.
pub const THREAD_HINT: Hint = Hint { word: "thread:", about: tr_const!("An earlier Thread of this project: type its name") };

/// The word of `@` that names one of the person's own subagents (Claude Code's agent files) and lists only those. Like `THREAD_HINT` it is not among `HINTS`: `mentions` offers it only where the
/// agent has such files, which this module cannot know. What it puts in the field is what Claude Code's own `@agent-NAME` is, and no more: whether the model obeys it is the model's.
pub const AGENT_HINT: Hint = Hint { word: "agent-", about: tr_const!("A subagent of yours: type its name") };

/// The word of `@` that names a commit or a branch of the clone and lists those. Like `THREAD_HINT` it is not among `HINTS`: `mentions` offers it only where the folder is a clone.
pub const GIT_HINT: Hint = Hint { word: "git:", about: tr_const!("A commit or a branch of this clone: type what it said, or its name") };

/// An earlier Thread of the project, as the `@` list says it: what `chat_ui::thread_refs` reads of it is not here, only what a row shows
/// and what is needed to find it again when it is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Earlier {
    pub product: Product,
    /// The id its agent knows it by.
    pub id: String,
    /// What it is called: one line.
    pub name: String,
    /// How long ago it was last written to, as the lists of the window say it (`2d ago`).
    pub ago: String,
    /// Only its name is known: its agent keeps it where Cursio cannot read it.
    pub said_only: bool,
}

/// What a row of `@git:` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitKind {
    Commit,
    Branch,
}

/// A commit or a branch of the clone, as the `@git:` list says it: what a row shows and what is needed to read it again when it is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRef {
    pub kind: GitKind,
    /// What git is given to read it: a commit's whole hash, a branch's name.
    pub rev: String,
    /// What the field and the chip say: a commit's short hash, a branch's name.
    pub name: String,
    /// What the commit said first, or what the newest commit of the branch said: one line, and it may be empty.
    pub subject: String,
    /// Who made a commit and how long ago (`Ada · 1h ago`), and how long ago the newest commit of a branch was made.
    pub about: String,
    /// The branch that the clone is on.
    pub current: bool,
}

/// The head of the list of an earlier Thread's passages (`Offer::Quoting`): the Thread they are of, and how many of them are marked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quoting {
    pub name: String,
    pub marked: usize,
}

/// Where a passage stands in its message, as its row says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassagePlace {
    /// The message is one paragraph, which is the passage.
    Only,
    /// All the paragraphs of a message.
    Whole,
    /// The paragraph with this number (from 1) of the message, which has this many.
    Part(usize, usize),
}

/// One passage of an earlier Thread, as a row of the list that chooses among them (`Offer::Passage`): what it begins with, whose it is, where it stands, and whether it is marked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageRow {
    /// Its place among the passages that were read: what a press on the row takes.
    pub at: usize,
    pub by_person: bool,
    /// What it begins with, in one line.
    pub line: String,
    pub place: PassagePlace,
    pub marked: bool,
    /// It is too long to be quoted whole, and is not taken.
    pub too_long: bool,
    /// A secret was found in it and is left out of what goes along.
    pub hidden: bool,
    /// What the tip of the row says: the passage itself, to a bound.
    pub tip: String,
}

/// What stands in the place of the passages while they are read, or when there are none to choose: what it is, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageNote {
    pub title: String,
    pub why: String,
}

impl PassageRow {
    /// What the row says after what the passage begins with: whose it is, where it stands in its message, and what is not as it was said.
    pub fn note(&self) -> String {
        let mut parts: Vec<String> = vec![if self.by_person { tr!("You").to_string() } else { tr!("Agent").to_string() }];
        match self.place {
            PassagePlace::Only => {}
            PassagePlace::Whole => parts.push(tr!("whole message").to_string()),
            PassagePlace::Part(number, of) => parts.push(tr_f!("paragraph {number} of {of}", number = number, of = of)),
        }
        if self.too_long {
            parts.push(tr!("too long to quote whole").to_string());
        }
        if self.hidden {
            parts.push(tr!("a secret is left out").to_string());
        }
        parts.join(" \u{b7} ")
    }
}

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
    /// An agent's settings, in this window: `/settings` in a Thread of an agent that has a sheet opens it and is not said to the agent.
    /// It carries the agent's name, as its card gives it (`omp`, `Claude Code`).
    Settings(&'static str),
    /// A command of Cursio's own, run in the window (tier 1 of the `/` menu).
    Builtin(Own),
    /// One value of a command of Cursio's own that lists them: `/model` and the models.
    Pick(Pick),
    /// A command of the agent's own screen that a thread cannot run (tier 3).
    TerminalOnly(Away),
    /// A command of the agent's own screen that has a window of its own here (`Sheet`): chosen, it opens that window over the Thread.
    Window(Sheet),
    /// An earlier Thread of the project (`@`, under the files): it goes along with the message as a chip and a block, and no word of it is
    /// put in the field.
    Thread(Earlier),
    /// A commit or a branch of the clone (`@git:`): its name is put in the field and what it says goes along with the message as a chip and a block.
    Git(GitRef),
    /// A subagent that the person keeps as a file (`@agent-`, Claude Code's `.claude/agents`): `@agent-NAME ` is put in the field as words, and Claude Code asks the model to use it.
    Agent(Skill),
    /// A command of the window's own that was typed whole and that this Thread cannot run now (`/fork` before a message, `/ask` where the agent has no ask mode): it stands first, greyed, with
    /// its reason, and choosing it says the reason and runs no other row.
    Cannot(Cannot),
    /// The head of the passages of an earlier Thread, which the arrow to the right on its row opens inside this list: choosing it goes back to the Threads.
    Quoting(Quoting),
    /// A passage of that Thread: choosing it marks it, or, where nothing is marked, takes it.
    Passage(PassageRow),
    /// The row that takes what is marked, with how many.
    QuoteAdd(usize),
    /// What stands in the place of the passages while they are read, and when there are none.
    PassageNote(PassageNote),
    /// An assistant that a message can be handed to from this Thread (`@name`): choosing it shows what would be handed over and to whom, and puts nothing in the field.
    Assistant(AssistantRow),
}

/// An assistant, as the list of `@` says it (`Workspace::assistant_mentions`). The card that choosing it opens is made from the window's own record of the assistant again, never from this row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantRow {
    pub destination: Option<crate::assistants::mentions::Destination>,
    /// Its id, as the store writes it.
    pub id: String,
    pub name: String,
    /// What the row says after its name: the agent that it talks with.
    pub about: String,
    /// Whose it is where another row has this very name (a personal assistant and a Project's own of one name): the Project's folder, or that it is the person's own. It stands where the row's
    /// small tag stands and in its place, so that a name that is cut by the width of the list never takes away the only thing that tells the two apart. None where the name does.
    pub whose: Option<String>,
    /// Why it cannot be chosen here, in words: the row stands greyed and choosing it says why. None for a row that can be chosen.
    pub cannot: Option<String>,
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
            Offer::Settings(_) => "/settings ".to_string(),
            Offer::Builtin(own) => format!("/{} ", own.name),
            Offer::Pick(pick) => format!("{} ", pick.value),
            Offer::TerminalOnly(away) => format!("/{} ", away.name),
            Offer::Window(sheet) => format!("/{} ", sheet.name()),
            // The chip stands for it: nothing of it stays in the words.
            Offer::Thread(_) => String::new(),
            Offer::Git(git) => format!("@git:{} ", git.name),
            Offer::Agent(agent) => format!("@{}{} ", AGENT_HINT.word, agent.name),
            Offer::Cannot(refusal) => format!("/{} ", refusal.name),
            // The chips stand for them: nothing of them stays in the words.
            Offer::Quoting(_) | Offer::Passage(_) | Offer::QuoteAdd(_) | Offer::PassageNote(_) => String::new(),
            // Nothing is written into the field for an assistant: its card shows what would be handed over first.
            Offer::Assistant(_) => String::new(),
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
            Offer::Settings(_) => "/settings".to_string(),
            Offer::Builtin(own) => format!("/{}", own.name),
            Offer::Pick(pick) => pick.title.clone(),
            Offer::TerminalOnly(away) => format!("/{}", away.name),
            Offer::Window(sheet) => format!("/{}", sheet.name()),
            Offer::Thread(earlier) => earlier.name.clone(),
            // A commit is what it said; one that said nothing is its hash, so that its row is not blank.
            Offer::Git(git) if git.kind == GitKind::Commit && !git.subject.is_empty() => git.subject.clone(),
            Offer::Git(git) => git.name.clone(),
            Offer::Agent(agent) => format!("@{}{}", AGENT_HINT.word, agent.name),
            Offer::Cannot(refusal) => format!("/{}", refusal.name),
            Offer::Quoting(head) => head.name.clone(),
            Offer::Passage(row) => row.line.clone(),
            Offer::QuoteAdd(count) => tr_n!(*count, "Add {n} passage", "Add {n} passages"),
            Offer::PassageNote(note) => note.title.clone(),
            Offer::Assistant(row) => row.name.clone(),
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
            Offer::Context(Context::Diff) => tr!("What changed and is not committed, as a patch").to_string(),
            Offer::Context(Context::BranchDiff) => tr!("All that this branch changed since it left the trunk").to_string(),
            Offer::Context(Context::Terminal) => tr!("The last 80 lines of the nearest terminal").to_string(),
            Offer::Url(url) => url.clone(),
            Offer::Symbol(symbol) => format!("{} \u{b7} {}:{}", symbol.kind, symbol.path, symbol.line),
            Offer::Skill(skill) => skill.about.clone(),
            Offer::Hint(hint) => tr!(hint.about).to_string(),
            Offer::Settings(who) => settings_about(who),
            Offer::Builtin(own) => own.which.about().to_string(),
            Offer::Pick(pick) => pick.note.clone(),
            Offer::TerminalOnly(away) if away.terminal => String::new(),
            Offer::TerminalOnly(_) => tr!("Not available in a Thread").to_string(),
            Offer::Window(sheet) => sheet.about().to_string(),
            Offer::Thread(earlier) => format!("{} \u{b7} {}", earlier.product.name(), earlier.ago),
            Offer::Git(git) => {
                let lead = if git.kind == GitKind::Commit { git.name.as_str() } else { tr!("Branch") };
                if git.about.is_empty() { lead.to_string() } else { format!("{lead} \u{b7} {}", git.about) }
            }
            Offer::Agent(agent) => agent.about.clone(),
            Offer::Cannot(refusal) => refusal.why.clone(),
            Offer::Quoting(head) if head.marked == 0 => tr!("\u{2192} marks \u{b7} Return adds \u{b7} \u{2190} goes back").to_string(),
            Offer::Quoting(head) => tr_f!("{n} marked \u{b7} Return adds \u{b7} \u{2190} goes back", n = head.marked),
            Offer::Passage(row) => row.note(),
            Offer::QuoteAdd(_) => String::new(),
            Offer::PassageNote(note) => note.why.clone(),
            Offer::Assistant(row) => row.cannot.clone().unwrap_or_else(|| row.about.clone()),
        }
    }

    /// Whether what `note` says is a sentence about what the row does (a command, a skill, a way to name something, a screen of the agent's), and not a fact of the row itself
    /// (the folder of a file, whose Thread it is and when, what a commit is). Cursor's list says its sentence for the picked row and in a tip, never on every row; the facts it keeps.
    pub fn note_is_sentence(&self) -> bool {
        matches!(
            self,
            Offer::Command(_) | Offer::Skill(_) | Offer::Hint(_) | Offer::Settings(_) | Offer::Builtin(_) | Offer::Window(_) | Offer::TerminalOnly(_) | Offer::Context(_) | Offer::Agent(_)
        )
            // What a model or a mode is for is a sentence, and a column of them cut to three words each says nothing: the picked row has it. The levels of thinking keep theirs, which are a word.
            || matches!(self, Offer::Pick(pick) if pick.what != setting_notes::WHAT_THINKING)
    }

    /// What the row says after its name: the facts of the row on every row, and the sentence of one that has a sentence (`note_is_sentence`) only where it is `picked`. The word that a
    /// command waits for (`<number>`) is a fact of its name and stays, so that the sentence is what the pick adds to it.
    pub fn note_shown(&self, picked: bool) -> String {
        match self {
            Offer::Command(command) => match (&command.hint, picked && !command.about.is_empty()) {
                (Some(hint), true) => format!("<{hint}>  {}", command.about),
                (Some(hint), false) => format!("<{hint}>"),
                (None, true) => command.about.clone(),
                (None, false) => String::new(),
            },
            // Where a model comes from is a fact of its row, said on every row of the models that share a name (`/model gpt-5` lists two); the sentence that the model has stays with the picked row.
            Offer::Pick(pick) if !pick.route.is_empty() => match (picked, pick.note.is_empty()) {
                (true, false) => format!("{} \u{b7} {}", pick.route, pick.note),
                _ => pick.route.clone(),
            },
            _ if self.note_is_sentence() && !picked => String::new(),
            _ => self.note(),
        }
    }

    /// The small tag after the title, for a row that says whose it is, where it stands now or where it goes.
    pub fn badge(&self) -> Option<&str> {
        match self {
            Offer::Skill(skill) | Offer::Agent(skill) => Some(skill.badge.as_str()),
            Offer::Builtin(own) => own.now.as_deref(),
            Offer::Pick(pick) => pick.current.then_some(tr!("Current")),
            Offer::TerminalOnly(away) => away.terminal.then_some(away.door),
            Offer::Git(git) => git.current.then_some(tr!("Current")),
            Offer::Assistant(row) => Some(row.whose.as_deref().unwrap_or(tr!("Assistant"))),
            _ => None,
        }
    }

    /// The small tag as the list shows it: `badge`, but the PICKED row of a command of the window's own says what choosing it does where its tag was. The tag of `/model` is the model's name and
    /// how much it thinks (`gpt-5.4 · Medium`), which the model chip of the Thread's bar says already, and beside it the sentence of the picked row was cut to `Switch m…` in the
    /// small popover. The tag is back as soon as the pick moves on.
    pub fn badge_shown(&self, picked: bool) -> Option<&str> {
        match self {
            Offer::Builtin(_) if picked && !self.note().is_empty() => None,
            _ => self.badge(),
        }
    }

    /// Where the row came from, for its tip: a skill is the Library's, and a command is the agent's unless `window` says it is one of the window's own. A door of the window is a row of the
    /// shape of the agent's commands (`slash_doors::woven`), and the list that goes with the rows says which are doors: the origin is in the shape of the row and in that list, and nowhere
    /// else. What is not a command has no source to say, and nor has a row of the window's own.
    pub fn origin(&self, window: bool) -> Option<Origin> {
        match self {
            Offer::Skill(_) => Some(Origin::Library),
            Offer::Command(_) if !window => Some(Origin::Agent),
            _ => None,
        }
    }

    /// What the tip of the row says, a line at a time: the name, the note when it has one, and last where it came from (`origin`). A row that has no source to say has no tip.
    pub fn tip_lines(&self, window: bool) -> Vec<String> {
        // A passage says itself, as far as the tip goes, and last how it is taken.
        if let Offer::Passage(row) = self {
            let mut lines: Vec<String> = row.tip.lines().map(str::to_string).collect();
            lines.push(tr!("\u{2192} marks it \u{b7} Return adds it").to_string());
            return lines;
        }
        // What stands in the place of the passages says why in the whole, which the row cuts to its width.
        if let Offer::PassageNote(note) = self {
            return vec![note.title.clone(), note.why.clone()].into_iter().filter(|line| !line.is_empty()).collect();
        }
        let Some(origin) = self.origin(window) else { return Vec::new() };
        let mut lines = vec![self.title()];
        lines.extend(Some(self.note()).filter(|note| !note.is_empty()));
        lines.push(origin.words());
        lines
    }

    /// The part of the `/` menu that the row belongs to, for the quiet heads between the parts: none for what is not a command. The row of the agent's
    /// settings is the window's own sheet, so it stands in the window's part with the commands that the window runs (as `slash_doors::help_of` lists it):
    /// with no part of its own it broke the run of the Thread's rows, and the head `Thread` was said again over the rows after it.
    pub fn section(&self) -> Option<Section> {
        match self {
            Offer::Builtin(_) | Offer::Window(_) | Offer::Settings(_) | Offer::Cannot(_) => Some(Section::Thread),
            Offer::Command(_) | Offer::Skill(_) => Some(Section::Agent),
            Offer::TerminalOnly(_) => Some(Section::Terminal),
            Offer::Thread(_) => Some(Section::Threads),
            Offer::Git(git) => Some(if git.kind == GitKind::Commit { Section::Commits } else { Section::Branches }),
            _ => None,
        }
    }
}

/// Where a row of the `/` menu came from, as its tip says it: the skills and commands that the agents keep in their folders are the Library's (`library::discover_native`), and the
/// commands that the agent itself lists are the agent's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Library,
    Agent,
}

impl Origin {
    /// The line of the tip that says it.
    pub fn words(self) -> String {
        match self {
            Origin::Library => tr!("From the Library").to_string(),
            Origin::Agent => tr!("From the agent").to_string(),
        }
    }
}

/// The three parts of the `/` menu, in the order they are listed, and the parts of the `@` list that come after its files: the earlier Threads, and what `@git:` lists after its diffs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// What the window does for the thread itself.
    Thread,
    /// What the agent says it can do, and the skills of its folders.
    Agent,
    /// What the agent's own screen has and a thread has not.
    Terminal,
    /// The earlier Threads of the project, under the files of an `@`.
    Threads,
    /// The commits of the clone, after what `@git:` names besides them.
    Commits,
    /// The branches of the clone, after its commits.
    Branches,
}

impl Section {
    pub fn words(self) -> &'static str {
        match self {
            Section::Thread => tr!("Thread"),
            Section::Agent => tr!("Agent"),
            Section::Terminal => tr!("In terminal"),
            Section::Threads => tr!("Threads"),
            Section::Commits => tr!("Commits"),
            Section::Branches => tr!("Branches"),
        }
    }

    /// Whether a quiet head stands over each part of a list of these rows: where the list has more than one part, and where the earlier
    /// Threads stand under rows that are not theirs (the files), for a row with a logo and an agent's name is no file and should not be
    /// taken for one. A list of the `/` menu that has one part has none. The window asks this of its own list in `slash_doors::parted`, which also
    /// knows the rows that are doors of the window; the tests ask it here of the rows alone, to pin what `Offer::section` says of each.
    #[cfg(any(test, test_support))]
    pub fn parted(rows: &[Offer]) -> bool {
        let sections: Vec<Section> = rows.iter().filter_map(Offer::section).collect();
        sections.windows(2).any(|pair| pair[0] != pair[1]) || sections.contains(&Section::Threads)
    }
}

/// How well a name and what is said of it go with what was typed: 0 when it is just that name, 1 when it begins with it (or nothing was
/// typed), 2 when it has it, 3 when what is said of it has it, 4 when the letters that were typed stand in the name in the order they were typed though not side by side
/// (`cpt` in `compact`; the name alone, never what is said of it), none when it does not go with it at all. The fifth comes after the four, so that no row that was offered
/// before moves: the rows that went with nothing are the ones that it adds, at the end.
fn rank_of(typed: &str, name: &str, about: &str) -> Option<u8> {
    four_ranks(typed, name, about).or_else(|| scattered(typed, &crate::fold::lower(name)).then_some(APART))
}

/// The fifth rank of `rank_of`: the letters that were typed stand in the name apart. The `/` menu keeps these rows behind every other row, whichever tier it is in (`offers`).
const APART: u8 = 4;

/// Whether the letters of `typed` stand in `name` in the order they were typed, each after the one before it. Both are small letters already (`fold::lower`).
fn scattered(typed: &str, name: &str) -> bool {
    let mut rest = name.chars();
    typed.chars().all(|letter| rest.any(|have| have == letter))
}

/// Whether the row of a command of the window's own goes with what was typed by the letters alone that stand apart in its name (`/frk` in `/fireworks`: the fifth rank). Such a row is a guess:
/// a Return that moved the pick nowhere does not run it (`ChatView::offer_accept`), and the person who moves onto it, by an arrow or the pointer, does.
pub fn only_apart(offer: &Offer, typed: &str) -> bool {
    let typed = crate::fold::lower(typed);
    match offer {
        Offer::Builtin(own) => rank_of(&typed, own.name, "") == Some(APART),
        Offer::Window(sheet) => rank_of(&typed, sheet.name(), "") == Some(APART),
        _ => false,
    }
}

/// `rank_of` as it was before the letters apart were a rank: the lists of `@` (commits, branches, symbols) are cut by it still, for a few letters scattered through the subject of a
/// commit would find nearly every one.
fn four_ranks(typed: &str, name: &str, about: &str) -> Option<u8> {
    let name = crate::fold::lower(name);
    if !typed.is_empty() && name == typed {
        Some(0)
    } else if typed.is_empty() || name.starts_with(typed) {
        Some(1)
    } else if name.contains(typed) {
        Some(2)
    } else if crate::fold::lower(about).contains(typed) {
        Some(3)
    } else {
        None
    }
}

/// The commands and skills that go with what was typed after the `/`: the one that has just that name first, then those whose
/// names begin with it, then those that have it in the name, then those that have it in what they say; each group in the order
/// the agent gave them, with the skills and commands that the agents keep in their folders after those of the agent itself. Where
/// one of those has the name of a command the agent has, the agent's own is the one that is offered. The menu asks `ranked_slash` (`offers`); this is the tests' way to read one tier's order.
#[cfg(any(test, test_support))]
pub fn slash(list: &[Command], skills: &[Skill], typed: &str, most: usize) -> Vec<Offer> {
    ranked_slash(list, skills, typed).into_iter().take(most).map(|(_, offer)| offer).collect()
}

/// `slash` with the rank that each row went with, for the `/` menu to tell the rows whose letters only stand apart (`APART`) from the others.
fn ranked_slash(list: &[Command], skills: &[Skill], typed: &str) -> Vec<(u8, Offer)> {
    let typed = crate::fold::lower(typed);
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
    found.into_iter().map(|(rank, _, offer)| (rank, offer)).collect()
}

/// What the row of an agent's settings says of itself.
fn settings_about(who: &str) -> String {
    tr_f!("Open {who}'s settings, in this Thread", who = who)
}

/// The row of an agent's settings (`who`: its name) among the rows of a `/` that begins a message in a Thread of an agent that has a
/// sheet. It stands where the word goes with `settings` as the commands do (before the first row that goes with the word no better,
/// and before the commands of the agent's own screen, which are the last tier), and a command of the agent that is also called
/// `settings`, and the row of the same name that opens the agent's Terminal, are not offered beside it: the window's is the one that
/// opens, and it is the one that is not said to the agent.
pub fn with_settings(mut rows: Vec<Offer>, typed: &str, most: usize, who: &'static str) -> Vec<Offer> {
    let typed = typed.to_lowercase();
    rows.retain(|row| match row {
        Offer::Command(command) => !command.name.eq_ignore_ascii_case("settings"),
        Offer::TerminalOnly(away) => !away.name.eq_ignore_ascii_case("settings"),
        _ => true,
    });
    let Some(own) = rank_of(&typed, "settings", &settings_about(who)) else {
        return rows;
    };
    let rank = |offer: &Offer| match offer {
        Offer::Command(command) => rank_of(&typed, &command.name, &command.about),
        Offer::Skill(skill) => rank_of(&typed, &skill.name, &skill.about),
        _ => None,
    };
    let at = rows
        .iter()
        .position(|row| matches!(row, Offer::TerminalOnly(_)) || rank(row).is_some_and(|rank| rank >= own))
        .unwrap_or(rows.len());
    rows.insert(at, Offer::Settings(who));
    rows.truncate(most);
    rows
}

/// Whether what is typed is already the whole of the one command that is offered, so that there is nothing left to
/// complete, and Enter is for sending it. A skill of another agent is not: choosing it is what puts its file along with the message.
pub fn is_all_typed(rows: &[Offer], word: &str) -> bool {
    match rows {
        [only @ Offer::Command(_)] => only.text().trim_end() == word,
        [only @ Offer::Skill(skill)] => !skill.foreign && only.text().trim_end() == word,
        [only @ Offer::Settings(_)] => only.text().trim_end() == word,
        // What the window runs asks something of its own (`/model` asks which): Enter chooses it. What the agent is told in words is sent.
        [only @ Offer::Builtin(own)] => own.which.is_said() && only.text().trim_end() == word,
        _ => false,
    }
}

// The `/` menu has three tiers. What the window does for the thread itself comes first (`Builtin`), then what the agent says it can do and
// the skills of the folders (`slash`), then what only the agent's own screen has (`TERMINAL_ONLY`), listed only once it is typed. An agent
// leaves the commands that draw a screen out of what it advertises, so before this a typed `/model` went to the model as words.

/// A command that the window has of its own, for a thread with any agent. The agent's screen runs `/model` or `/new` itself; a thread
/// gets them as words for a model, which cannot do them, so the window runs them as it runs the chips of the footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Model,
    Thinking,
    Mode,
    Plan,
    Fast,
    Compact,
    New,
    Fork,
    Undo,
    Diff,
    /// `/stage`: the files this Thread changed are put in the next commit (`g4`; the window does it, in a repository).
    Stage,
    /// `/commit`: the same, and the commit, with the words after the name for its message.
    Commit,
    /// `/ask`: ask mode of an agent that has one (Cursor Agent's: it answers and changes nothing), switched on and off as plan mode is (b2396). It is the window's only where the
    /// agent has an ask mode (`has_ask_mode`); for any other agent `/ask` is words, as it always was.
    Ask,
    /// `/btw` and `/side`: a question asked on the side, in a card over the pane that reads a fork of this Thread's session and puts nothing in the Thread (`Ask on the side`, b2426).
    /// It is the window's wherever the agent has no command of either name, and the Thread says why where no side can be asked (`Talk::side`, `ChatView::run_side`).
    Side,
    /// `/shell LINE` and `/bash LINE` (b3392): the line is asked of the agent in words, which runs it in its terminal by its own leave (`ChatView::run_shell`); the window runs nothing itself. The agent's own
    /// command of a name and a skill of it are theirs (`gives_way`).
    Shell,
    /// `/fireworks`: a short show over the Thread's background; `/fireworks auto off` and `auto on` choose whether one goes off by itself when the agent says "merged" or a Task's pull request is merged. The window's only where the agent has no
    /// command or skill of the name (`gives_way`).
    Fireworks,
    /// `/restart`: the agent of this Thread is begun again in the same conversation, so that it sees the tool servers, skills, plugins and sign-in as they are now (`ChatView::restart_agent`). The window's only where the agent has
    /// no command or skill of the name (`gives_way`).
    Restart,
}

impl Builtin {
    /// All of them, in the order that the menu lists them.
    pub const ALL: [Builtin; 17] = [
        Builtin::Model,
        Builtin::Thinking,
        Builtin::Mode,
        Builtin::Plan,
        Builtin::Ask,
        Builtin::Fast,
        Builtin::Compact,
        Builtin::New,
        Builtin::Fork,
        Builtin::Undo,
        Builtin::Diff,
        Builtin::Stage,
        Builtin::Commit,
        Builtin::Side,
        Builtin::Shell,
        Builtin::Fireworks,
        Builtin::Restart,
    ];

    /// The names it answers to, its own first.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Builtin::Model => &["model"],
            Builtin::Thinking => &["thinking", "effort"],
            Builtin::Mode => &["mode"],
            Builtin::Plan => &["plan"],
            Builtin::Fast => &["fast"],
            Builtin::Compact => &["compact"],
            Builtin::New => &["new", "clear"],
            Builtin::Fork => &["fork"],
            Builtin::Undo => &["undo", "revert"],
            Builtin::Diff => &["diff", "changes"],
            Builtin::Stage => &["stage"],
            Builtin::Commit => &["commit"],
            Builtin::Ask => &["ask"],
            Builtin::Side => &["btw", "side"],
            Builtin::Shell => &["shell", "bash"],
            Builtin::Fireworks => &["fireworks"],
            Builtin::Restart => &["restart"],
        }
    }

    /// What the menu says of it.
    pub fn about(self) -> &'static str {
        match self {
            Builtin::Model => tr!("Switch model or thinking effort"),
            Builtin::Thinking => tr!("Set how much it thinks"),
            Builtin::Mode => tr!("Change how freely it acts"),
            Builtin::Plan => tr!("Switch plan mode on or off"),
            Builtin::Fast => tr!("Switch fast mode on or off"),
            Builtin::Compact => tr!("Compact the context of this Thread"),
            Builtin::New => tr!("Start a new Thread in this pane"),
            Builtin::Fork => tr!("Branch this Thread into a new tab"),
            Builtin::Undo => tr!("Go back to before your last message"),
            Builtin::Diff => tr!("Open the changes of the project"),
            Builtin::Stage => tr!("Stage the files this Thread changed"),
            Builtin::Commit => tr!("Commit the files this Thread changed"),
            Builtin::Ask => tr!("Switch ask mode on or off"),
            Builtin::Side => tr!("Ask on the side"),
            Builtin::Shell => tr!("Have the agent run a shell command"),
            Builtin::Fireworks => tr!("Set off a show of fireworks"),
            Builtin::Restart => tr!("Restart the agent in this Thread"),
        }
    }

    /// It is a step of git for the folder of the Thread (`g4`). The agent's own `/commit`, and a skill of that name, are theirs where they
    /// exist: a person who has one keeps it, and the window offers its own only where nothing of the name is there already.
    pub fn is_git(self) -> bool {
        matches!(self, Builtin::Stage | Builtin::Commit)
    }

    /// The agent's own command of a name of it, and a skill of that name, are theirs where they exist: a person who has one keeps it, and the window offers its own only where
    /// nothing of the name is there already. It is so for the two steps of git, for the two words of the side and for the two of the shell line.
    pub fn gives_way(self) -> bool {
        self.is_git() || matches!(self, Builtin::Side | Builtin::Shell | Builtin::Fireworks | Builtin::Restart)
    }

    /// The one that goes by `name`, in any case.
    pub fn named(name: &str) -> Option<Builtin> {
        Builtin::ALL.into_iter().find(|builtin| builtin.names().iter().any(|own| own.eq_ignore_ascii_case(name)))
    }

    /// The word that this Thread's agent has for the command, besides its names (b2397): what OpenCode calls its agents are `build` and `plan`, the modes of its footer, so its
    /// `/agents` is the window's `/mode`. Claude Code's and Codex's `/agents` list their subagents and omp's browses them: each is theirs. The word is the command's only where
    /// the Thread has the command to run (`alias_named`); where it has none, the word is the screen's that the card lists.
    pub fn alias_in(self, talk: &Talk) -> Option<&'static str> {
        match (self, talk.terminal()) {
            (Builtin::Mode, Some(Product::OpenCode)) => Some("agents"),
            _ => None,
        }
    }

    /// The names it answers to in this Thread: its own, and the word that the agent has for it (`alias_in`).
    pub fn names_in(self, talk: &Talk) -> impl Iterator<Item = &'static str> {
        self.names().iter().copied().chain(self.alias_in(talk))
    }

    /// It is said to the agent as words, and not run here: the agent does it (the context ring says `/compact` the same way).
    pub fn is_said(self) -> bool {
        matches!(self, Builtin::Compact)
    }

    /// It lists values after its name, one row each: `/model ` the models.
    pub fn has_picks(self) -> bool {
        matches!(self, Builtin::Model | Builtin::Thinking | Builtin::Mode)
    }
}

/// A command of the window's own as a row of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    pub which: Builtin,
    /// The name that the row has: the one that was typed, when the command has more than one.
    pub name: &'static str,
    /// Where it stands now, in a few words, for the small tag after its name.
    pub now: Option<String>,
}

/// A command of the window's own that this Thread cannot run now, as a row of the menu (`Offer::Cannot`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cannot {
    /// The name that was typed.
    pub name: &'static str,
    /// Why, in the words that the Thread says when the same line is sent (`cannot`).
    pub why: String,
}

/// One value of a setting, as a row under a command that lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The setting that the value is of, and the value as the agent names it.
    pub id: String,
    pub value: String,
    pub title: String,
    pub note: String,
    pub current: bool,
    /// What the value is of, for the thread's note that it was set: `Model`, `Thinking`, `Mode`.
    pub what: &'static str,
    /// Where the model comes from, for a model whose name another model of the agent has (`Azure OpenAI`): the window fills it (`chat_ui::view_offers`), which reads the agent's rows as the chip does.
    /// A row says it with its name, so that the two models of `/model gpt-5` do not read alike. Empty for every other row.
    pub route: String,
}

/// A command of the agent's own screen, as a row of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Away {
    pub name: &'static str,
    /// The agent has a screen of its own to go to from this Thread (`Talk::screen`); the others have nowhere.
    pub terminal: bool,
    /// What the row says that choosing it does, where there is a screen to go to (`door_of`).
    pub door: &'static str,
}

/// What the row of a command of the agent's screen says that choosing it does: the pane goes to the agent's Terminal, and nothing is typed
/// into it, so the command is still to be typed there.
const OPEN_IN_TERMINAL: &str = tr_const!("Open in Terminal");

/// The same for omp, whose row names the Terminal that it leaves the Thread for: "in Terminal" read as a command that is run there and
/// answered here, which it is not (b298). Until a command of omp's screen has a window of its own over the Thread (`Sheet`), its row is this.
const OPEN_OMP_TERMINAL: &str = tr_const!("Open omp's Terminal");

/// The words of the row of a command of the agent's screen in this Thread (`Away::door`).
fn door_of(talk: &Talk) -> &'static str {
    door_for(&talk.who)
}

/// The same for the agent that a Thread is of, by the name it goes by: the words that send a person to the row (`away_words_by`) call it as the row is called.
fn door_for(who: &str) -> &'static str {
    if Product::named(who) == Some(Product::Omp) { tr!(OPEN_OMP_TERMINAL) } else { tr!(OPEN_IN_TERMINAL) }
}

/// A window of the agent's own screen that this Thread draws itself (`chat_ui::omp_sheets`): where omp opens a window for a command in its
/// terminal, the same window comes over the Thread, and the command is not a way to the terminal nor words for the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// `/resume`: the sessions of the agent, to go back to one.
    Resume,
    /// `/settings`: omp's settings, which are a sheet of this window already (`omp_settings`, b289). It is not in `ALL`: the `/` menu has a row of
    /// its own for it (`with_settings`), and a typed `/settings` is the same sheet.
    Settings,
    /// `/history` (omp's `ctrl+r`): every prompt typed in any of its sessions, to put one in the field (`build72_omp_windows_2` q2).
    History,
    /// `/tree`: the turns of the session and the ways it went, to go back to one (`build72_omp_windows_2` q3). The same list as `Branch`.
    Tree,
    /// `/branch` (omp's rewind, which Escape twice on an empty field opens too): the same turns, asked for as a way back.
    Branch,
    /// `/session`: the ID, the file, the folder and the counts of the session, to copy (`build72_omp_windows_2` q4). Where omp advertises the name, the
    /// exact word is this window all the same, and omp's own note is a button of it.
    Session,
    /// `/usage`: how full the context is and what it cost, and where the limits of the providers are.
    Usage,
    /// `/jobs`: what omp runs besides the conversation, as it has told this Thread.
    Jobs,
    /// `/hotkeys`: omp's keys are the keys of omp's own composer, so the window says where they are. omp does not answer the command in a Thread.
    Hotkeys,
    /// `/login`: the providers that omp can sign in to, to pick one (omp's RPC mode signs in to it: `login`). The page and the code that follow are a note and a
    /// question of the Thread.
    Login,
    /// `/logout`: the accounts that omp has a login for, to pick one that omp signs out (`logout`, which takes the provider and omp's number of the credential). What came of it is a note of
    /// the Thread.
    Logout,
}

impl Sheet {
    /// Every window there is.
    pub const ALL: [Sheet; 10] =
        [Sheet::Resume, Sheet::History, Sheet::Tree, Sheet::Branch, Sheet::Session, Sheet::Usage, Sheet::Jobs, Sheet::Hotkeys, Sheet::Login, Sheet::Logout];

    /// The window only tells: a table of what the Thread knows, and no list to pick from.
    pub fn tells(self) -> bool {
        matches!(self, Sheet::Session | Sheet::Usage | Sheet::Jobs | Sheet::Hotkeys)
    }

    /// The window that `name` opens in this thread, where its agent has one, among those that the `/` menu lists as rows of their own.
    pub fn listed(talk: &Talk, name: &str) -> Option<Sheet> {
        if talk.terminal() != Some(Product::Omp) {
            return None;
        }
        Sheet::ALL.into_iter().find(|sheet| sheet.name().eq_ignore_ascii_case(name))
    }

    /// The window that a typed command opens in this thread: those of `listed`, and omp's settings.
    pub fn named(talk: &Talk, name: &str) -> Option<Sheet> {
        Sheet::listed(talk, name).or_else(|| {
            let is_omp = talk.terminal() == Some(Product::Omp);
            (is_omp && Sheet::Settings.name().eq_ignore_ascii_case(name)).then_some(Sheet::Settings)
        })
    }

    /// The command that opens it, as it is typed after the slash.
    pub fn name(self) -> &'static str {
        match self {
            Sheet::Resume => "resume",
            Sheet::Settings => "settings",
            Sheet::History => "history",
            Sheet::Tree => "tree",
            Sheet::Branch => "branch",
            Sheet::Session => "session",
            Sheet::Usage => "usage",
            Sheet::Jobs => "jobs",
            Sheet::Hotkeys => "hotkeys",
            Sheet::Login => "login",
            Sheet::Logout => "logout",
        }
    }

    /// What the row of the `/` menu says of it.
    pub fn about(self) -> &'static str {
        match self {
            Sheet::Resume => tr!("Look through the sessions and go back to one"),
            Sheet::Settings => tr!("Open omp's settings"),
            Sheet::History => tr!("Look through your past prompts and put one in the field"),
            Sheet::Tree => tr!("Look at the turns of this session and the ways it went"),
            Sheet::Branch => tr!("Go back to an earlier turn of this session"),
            Sheet::Session => tr!("Show the ID, the file and the counts of this session"),
            Sheet::Usage => tr!("Show how full the context is and what it cost"),
            Sheet::Jobs => tr!("Show what omp runs besides this Thread"),
            Sheet::Hotkeys => tr!("Say where omp's keys are"),
            Sheet::Login => tr!("Sign in to a provider"),
            Sheet::Logout => tr!("Sign out of an account"),
        }
    }
}

/// What the offers and what Enter does need of a thread: a copy of the parts of its log that they read, so that they are made, and tested, with no window.
#[derive(Clone, Debug, Default)]
pub struct Talk {
    pub who: String,
    pub ready: bool,
    pub settings: Vec<Setting>,
    pub commands: Vec<Command>,
    /// The last item that is a message the agent has taken (not one that waits its turn).
    pub last_user: Option<usize>,
    /// The agent is at work.
    pub working: bool,
    /// The agent has a screen of its own to go to from here (`Product::has_screen`): the commands that only that screen has are offered
    /// as a door to it where it is, and as words that they are not to be had in a Thread where it is not. Every agent that Cursio knows
    /// has one wherever its program is, but dsh: its screen is a profile in dsh's home that the person makes, and that home is looked
    /// into on this computer only (a dsh on another computer is a Thread, as far as this window can tell).
    pub screen: bool,
    /// The folder of the Thread is a git repository that git has said how it stands (`/stage` and `/commit` are for such a folder).
    pub git: bool,
    /// A side can be asked of this Thread now, or one is open (`/btw` is listed): the window says it, since what it takes is the pane's (the folder, the way to start the side's
    /// program) and the agent's card (`ChatView::side_in_reach`).
    pub side: bool,
}

impl Talk {
    /// `local` is whether the Thread runs on this computer, the one whose files the window can look into.
    pub fn of(log: &ChatLog, local: bool) -> Talk {
        Talk {
            who: log.who.clone(),
            ready: log.ready,
            settings: log.settings.clone(),
            commands: log.commands.clone(),
            last_user: log.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })),
            working: log.working.is_some(),
            screen: Product::named(&log.who).is_some_and(|product| product.has_screen(local)),
            git: false,
            side: false,
        }
    }

    /// The agent, when it is one that Cursio knows: its pane starts the next Thread and a branch by the agent's own program (a Thread
    /// of the same agent, which needs no screen), and what it does when it is told `/compact` is known. Whether the agent has a screen to
    /// go to is `screen`.
    pub fn terminal(&self) -> Option<Product> {
        Product::named(&self.who)
    }

    pub fn footer(&self) -> Footer {
        chat_options::footer(&self.who, &self.settings)
    }

    /// The agent has a command of this name that takes words after it: what is typed after the name is for the agent, and the window
    /// leaves it be (`/compact keep the tests`).
    fn takes_words(&self, name: &str) -> bool {
        self.commands.iter().any(|command| command.name.eq_ignore_ascii_case(name) && command.hint.is_some())
    }

    /// The card of the agent says that its own screen hides a command of this name, though its adapter advertises it (`VendorAcpQuirks::hidden_commands`, b2387): the menu
    /// leaves the row out. Only that: the name is still among the agent's (`has`), so the same name typed by hand is answered as any advertised name is.
    fn hides(&self, name: &str) -> bool {
        crate::vendors::by_name(&self.who).is_some_and(|vendor| vendor.spec().acp_quirks.hidden_commands().iter().any(|hidden| hidden.eq_ignore_ascii_case(name)))
    }

    /// The agent has a command of this name, or one of the skills is.
    fn has(&self, skills: &[Skill], name: &str) -> bool {
        self.commands.iter().any(|command| command.name.eq_ignore_ascii_case(name)) || skills.iter().any(|skill| skill.name.eq_ignore_ascii_case(name))
    }

    /// The name of the command that the agent compacts its context by, when it is told `/NAME`: `compact` where it says it has that command or is one of those that compact when they are told it, and
    /// `compress` where that is all it says (Hermes Agent's `/compress` sums the conversation up, and it has no `/compact`). None where it has neither. The row of the ring's menu and the offer to compact
    /// a quiet Thread (`chat_ui/compact_offer.rs`) say the name that is returned, and the window's own `/compact` is listed only for `compact`.
    pub fn compact_word(&self) -> Option<&'static str> {
        let says = |name: &str| self.commands.iter().any(|command| command.name.eq_ignore_ascii_case(name));
        if says("compact") || matches!(self.terminal(), Some(Product::Claude | Product::Codex | Product::Omp | Product::Pi | Product::OpenCode)) {
            Some("compact")
        } else if says("compress") {
            Some("compress")
        } else {
            None
        }
    }

    /// The agent compacts its context when it is told the name that `compact_word` gives: it says it has the command, or it is one of those that do. The menu lists the command by it, and the offer to compact a
    /// quiet Thread (`chat_ui/compact_offer.rs`) asks it.
    pub fn compacts(&self) -> bool {
        self.compact_word().is_some()
    }

    /// The agent says what its context is made of when it is told `/context`, in its own words and with no turn of the model: omp does (parity study A, X10: a reply of lines, the system prompt, the
    /// tools, the skills, the messages and the room that is left, each with its tokens) and so does Claude Code (the tables of its `Context Usage`). The tray of the ring and the Usage window ask for it by
    /// that name, what the agent says comes into the Thread as it always did, and the words of both are read into the breakdown of the tray and the report (`acp::context_parts`). Only where the agent
    /// advertises the command, so that it is never typed into a Thread that would give it to the model as words.
    pub fn shows_context(&self) -> bool {
        matches!(self.terminal(), Some(Product::Omp | Product::Claude)) && self.commands.iter().any(|command| command.name.eq_ignore_ascii_case("context"))
    }
}

/// The commands of the window's own that this thread can run now, in the order the menu lists them. A command that the agent has with
/// words to take after its name (`/compact`, `/fast`) is the agent's, and is not among them.
pub fn builtins(talk: &Talk) -> Vec<Builtin> {
    if !talk.ready {
        return Vec::new();
    }
    let footer = talk.footer();
    Builtin::ALL
        .into_iter()
        .filter(|builtin| match builtin {
            Builtin::Model => footer.model.as_ref().is_some_and(|model| !model.rows.is_empty() || !model.levels.is_empty()),
            Builtin::Thinking => footer.model.as_ref().is_some_and(|model| model.levels_id.is_some() && !model.levels.is_empty()),
            Builtin::Mode => footer.mode.as_ref().is_some_and(|mode| !mode.rows.is_empty()),
            Builtin::Plan => plan_switch(&footer).is_some(),
            Builtin::Ask => ask_switch(&footer).is_some(),
            Builtin::Fast => fast_switch(&footer).is_some() && !talk.takes_words("fast"),
            // The window's `/compact` is the line that the agent is told by that name: an agent that compacts by `/compress` has no `/compact`, and its own row is the one in the menu.
            Builtin::Compact => talk.compact_word() == Some("compact") && !talk.takes_words("compact"),
            // The pane starts its next thread by its agent's own program: an agent that is not one of the six has none to start.
            Builtin::New => talk.terminal().is_some(),
            // A branch is started the way a new thread is, by the agent's own program; going back to a message restarts the one that runs.
            Builtin::Fork => talk.terminal().is_some() && talk.last_user.is_some(),
            Builtin::Undo => talk.last_user.is_some(),
            Builtin::Diff => true,
            // In a repository, and where the agent has no command of the name (a skill of the name is looked for where the skills are known).
            Builtin::Stage | Builtin::Commit => talk.git && !talk.has(&[], builtin.names()[0]),
            // Where the window says that a side can be asked: the menu lists it as a door, and not where it would only refuse (typed, it says why). Which of its two words are left
            // for it is `offers`'s to say, name by name.
            Builtin::Side => talk.side,
            // The line is words for the agent, so the Thread needs nothing but to be ready; the agent's own command of the name and a skill of it are theirs, name by name (`gives_way`).
            Builtin::Shell => true,
            // A show over the background needs nothing of the thread; the agent's own command of the name and a skill of it are theirs (`gives_way`).
            Builtin::Fireworks => true,
            // The agent that cannot go back to its conversation says so when it is told (`engine/restart.rs`): the window cannot know, so the command is listed for every Thread that is ready.
            Builtin::Restart => true,
        })
        .collect()
}

/// Why a key that stands for the command `which` (the next level of how much the agent thinks, the menu of the mode) did nothing, in the words that the typed command says
/// (`cannot`): None where this Thread can run the command now, so that the key has somewhere to go.
pub fn refused_by_key(which: Builtin, talk: &Talk) -> Option<String> {
    (!builtins(talk).contains(&which)).then(|| cannot(which, talk))
}

/// What stands between the model and how much it thinks, in the small tag of `/model`.
const TAG_JOIN: &str = " \u{b7} ";

/// Where a command of the window's own stands now, in a few words.
fn now_of(which: Builtin, footer: &Footer) -> Option<String> {
    // How much it thinks, in the words that its rows have.
    let level = |model: &chat_options::ModelControl| model.levels.iter().find(|row| row.current).map(|row| row.label.clone()).or_else(|| model.level.clone());
    match which {
        Builtin::Model => footer.model.as_ref().map(|model| match level(model) {
            Some(level) => format!("{}{TAG_JOIN}{level}", model.chip),
            None => model.chip.clone(),
        }),
        Builtin::Thinking => footer.model.as_ref().and_then(level),
        Builtin::Mode => footer.mode.as_ref().map(|mode| mode.chip.clone()),
        Builtin::Fast => fast_switch(footer).map(|fast| if fast.on { tr!("On") } else { tr!("Off") }.to_string()),
        _ => None,
    }
}

/// The small tags of the rows that tell where a setting stands say each thing once down the list, in the words the agent has for it. What
/// an agent calls its usual value (`Default`) is left out, as the bar leaves it out: it tells what differs, not everything, and it is no
/// news. So is a value that a row above says already (`/model` says `gpt-5.4 \u{b7} Medium`, and `/thinking` under it need not say `Medium`
/// again). The model's own name stays as it is, whatever it is called: it is what the row is about.
fn say_once(rows: &mut [Offer]) {
    let mut said: Vec<String> = Vec::new();
    for row in rows {
        let Offer::Builtin(own) = row else { continue };
        let Some(now) = own.now.take() else { continue };
        let name_first = own.which == Builtin::Model;
        let kept: Vec<&str> = now
            .split(TAG_JOIN)
            .enumerate()
            .filter(|(at, part)| (*at == 0 && name_first) || !(chat_options::is_usual(part) || said.iter().any(|seen| seen.eq_ignore_ascii_case(part))))
            .map(|(_, part)| part)
            .collect();
        said.extend(kept.iter().map(|part| part.to_string()));
        own.now = (!kept.is_empty()).then(|| kept.join(TAG_JOIN));
    }
}

/// The commands of the agent's own screen: what an agent leaves out of the commands it advertises, because they draw a screen. These are the names that every agent's screen
/// has; what only one agent's screen has is on its card (`VendorSpec::screen_only`).
const TERMINAL_ONLY: &[&str] = &[
    "settings", "config", "theme", "login", "logout", "oauth", "setup", "status", "permissions", "mcp", "plugins", "extensions", "memories", "hooks",
    "keys", "hotkeys", "vim", "tree", "branch", "resume", "jobs", "tasks", "bg", "voice", "reload", "update", "doctor", "models", "role", "smol",
    "slow", "modelpreset",
];

/// The commands that only the agent's own screen has, by name, as its card lists them (`VendorSpec::screen_only`): none where the agent is not one that Cursio knows.
/// A name that the agent or a skill advertises is theirs all the same (`Talk::has`), as it is for `TERMINAL_ONLY`.
fn card_screen_only(talk: &Talk) -> &'static [&'static str] {
    talk.terminal().map_or(&[], |product| product.spec().screen_only)
}

/// Whether a Thread of this agent names a door for `name` (no slash, any case): a name of the common list or of the agent's card. What Settings opens on the agent's own screen
/// (`vendors::own_screen`) is held against this, so that a word is a door in the Thread wherever Settings offers it.
#[cfg(any(test, test_support))]
pub fn is_screen_word(vendor: crate::vendors::VendorId, name: &str) -> bool {
    TERMINAL_ONLY.iter().chain(vendor.spec().screen_only.iter()).any(|own| own.eq_ignore_ascii_case(name))
}

/// The commands of the agent's own screen that this Thread cannot run, by name: the common list, and the card's of the agent of the Thread.
fn screen_only(talk: &Talk) -> impl Iterator<Item = &'static &'static str> {
    TERMINAL_ONLY.iter().chain(card_screen_only(talk).iter())
}

/// Whether the agent's card lists `name` as a command of its own screen, in any case.
fn card_lists(talk: &Talk, name: &str) -> bool {
    card_screen_only(talk).iter().any(|own| own.eq_ignore_ascii_case(name))
}

/// What a name of the agent's card is, said where the screen is: none where the agent or a skill has a command of that name. omp keeps the person's words in the field, since
/// nothing was done with them; the screen of another agent is said where it is, as a common name's is.
fn card_said(talk: &Talk, skills: &[Skill], name: &str) -> Option<Said> {
    let own = card_screen_only(talk).iter().find(|own| own.eq_ignore_ascii_case(name))?;
    if talk.has(skills, name) {
        return None;
    }
    Some(if talk.terminal() == Some(Product::Omp) { Said::Held(own) } else { Said::Away(own) })
}

/// What the menu offers for what was typed after the `/`, in its three tiers: the window's own, the agent's and the skills' (`slash`, but
/// without the names that the window's own took and the ones that the agent's card says its screen hides, `Talk::hides`), and the commands of
/// the agent's screen, once something is typed that they begin with.
pub fn offers(talk: &Talk, skills: &[Skill], typed: &str, most: usize) -> Vec<Offer> {
    let typed = crate::fold::lower(typed);
    // A name that the agent or a skill has a command of is theirs, for the two steps of git and the two words of the side (`Builtin::gives_way`): the window offers its own under the
    // names that are left, so that a Thread whose agent has a `/side` is still offered `/btw`.
    // The shell line gives way also to a name that the agent's card lists as a command of its own screen (`said`).
    let answers = |which: Builtin, name: &str| !(which.gives_way() && (talk.has(skills, name) || (which == Builtin::Shell && card_lists(talk, name))));
    let own: Vec<Builtin> = builtins(talk).into_iter().filter(|which| which.names_in(talk).any(|name| answers(*which, name))).collect();
    let taken = |name: &str| own.iter().any(|which| which.names_in(talk).any(|known| known.eq_ignore_ascii_case(name) && answers(*which, known)));
    let footer = talk.footer();
    let mut first: Vec<(u8, usize, Offer)> = Vec::new();
    for (at, which) in own.iter().enumerate() {
        // The name that goes best with what was typed; the first of them where they go alike. What the window says of its own is not looked
        // into: `/set` is for `/settings`, whatever `/thinking` says of itself.
        let best = which.names_in(talk).filter(|name| answers(*which, name)).filter_map(|name| rank_of(&typed, name, "").map(|rank| (rank, name))).min_by_key(|(rank, _)| *rank);
        if let Some((rank, name)) = best {
            first.push((rank, at, Offer::Builtin(Own { which: *which, name, now: now_of(*which, &footer) })));
        }
    }
    first.sort_by_key(|(rank, at, _)| (*rank, *at));
    // The names that the agent's own screen hides are advertised all the same: they are not rows of the menu, and are still the agent's when typed (`said`).
    let theirs: Vec<Command> = talk.commands.iter().filter(|command| !taken(&command.name) && !talk.hides(&command.name)).cloned().collect();
    let kept: Vec<Skill> = skills.iter().filter(|skill| !taken(&skill.name)).cloned().collect();
    let together = first.partition_point(|(rank, _, _)| *rank < APART);
    let mut rows: Vec<Offer> = first.into_iter().map(|(_, _, offer)| offer).collect();
    say_once(&mut rows);
    // The rows whose name has the letters that were typed only apart (the fifth rank) stand after every other row of every tier, as that rank was meant to: `/res` is for `/resume`,
    // and Enter on the first row must not run `/fireworks` because the window's own commands come first.
    let mut apart: Vec<Offer> = rows.split_off(together);
    // The windows that this Thread draws for the agent's screen come with the window's own commands, once something is typed that they begin with.
    if !typed.is_empty() {
        for sheet in Sheet::ALL {
            if Sheet::named(talk, sheet.name()) != Some(sheet) || talk.has(skills, sheet.name()) {
                continue;
            }
            match rank_of(&typed, sheet.name(), "") {
                Some(APART) => apart.push(Offer::Window(sheet)),
                Some(_) => rows.push(Offer::Window(sheet)),
                None => {}
            }
        }
    }
    // A command of the window's own that is typed whole and that this Thread cannot run is answered by its sentence when Return is pressed (`said`). The rows that only have its letters apart or its word
    // in what they say are not offered in its place: Return would put one of them in the field, and the sentence would never be read (Droid's `/plan` took `/migrate`). The rows with the word in their
    // names stay, for they complete what was typed.
    let unrunnable = !typed.is_empty() && matches!(said(talk, skills, &format!("/{typed}")), Said::Cannot(_));
    if unrunnable {
        apart.clear();
    }
    let (near, far): (Vec<_>, Vec<_>) =
        ranked_slash(&theirs, &kept, &typed).into_iter().filter(|(rank, _)| !unrunnable || *rank <= 2).partition(|(rank, _)| *rank < APART);
    let mut screen: Vec<Offer> = Vec::new();
    if !typed.is_empty() {
        let (terminal, door) = (talk.screen, door_of(talk));
        screen.extend(
            screen_only(talk)
                .filter(|name| name.starts_with(typed.as_str()) && !taken(name) && !talk.has(skills, name) && Sheet::listed(talk, name).is_none())
                .map(|name| Offer::TerminalOnly(Away { name, terminal, door })),
        );
        // A command of the window's own that this Thread has no switch for and whose place is the agent's screen (`/plan` of omp and of dsh, `said`) is a row of the screen's like any other,
        // where the whole word is typed: without it the menu holds only commands that have the word among their words, and Return would put one of them in the field.
        if talk.screen
            && let Said::Held(name) | Said::Away(name) = said(talk, skills, &format!("/{typed}"))
            && name == typed
            && !screen.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name))
        {
            screen.insert(0, Offer::TerminalOnly(Away { name, terminal, door }));
        }
    }
    // A name of the agent's screen that is typed whole stands before the commands that only have the letters in their names or words: Return is for what was typed.
    let whole = screen.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == typed));
    if whole {
        rows.extend(screen);
        rows.extend(near.into_iter().map(|(_, offer)| offer));
    } else {
        rows.extend(near.into_iter().map(|(_, offer)| offer));
        rows.extend(screen);
    }
    rows.extend(apart);
    rows.extend(far.into_iter().map(|(_, offer)| offer));
    // A command of the window's own that was typed whole and that this Thread cannot run stands first, greyed with its reason: the rows that are left only have its letters in their names or words
    // (`/fork` has them in `fireworks`), and Return on the first of them would run what was never typed.
    if let Some(refusal) = refusal(talk, skills, &typed) {
        rows.insert(0, Offer::Cannot(refusal));
    }
    rows.truncate(most);
    rows
}

/// What a message that begins with `/` is, for this thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// Not the window's: it goes to the agent as it is.
    Agent,
    /// A command of the window's own, with the words after its name.
    Own(Builtin, String),
    /// A command of the window's own that this thread cannot run now: the words that say why.
    Cannot(String),
    /// A command of the agent's own screen, by its name.
    Away(&'static str),
    /// A command of omp's own screen that the Thread has no answer for (the names on omp's card, and `/plan` where omp over rpc has no mode to switch):
    /// it is said where it is, and the person's words stay in the field, since nothing was done with them (`Away` takes them out of the field, as a
    /// message that was sent).
    Held(&'static str),
    /// A command of the agent's own screen that has a window of its own here (`Sheet`), with the words after its name.
    Sheet(Sheet, String),
}

/// The name and the words of a message that is one line and begins with a slash and a name: `/model fast` is `("model", "fast")`. Words on more than one line are a message for the agent
/// that happens to begin with a slash, and so is a path (`/usr/bin/ls`): they have no name.
pub fn slash_name(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let rest = text.strip_prefix('/')?;
    if text.contains('\n') {
        return None;
    }
    let (name, words) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(name, words)| (name, words.trim()));
    (!name.is_empty() && !name.contains('/')).then_some((name, words))
}

/// What `text` is, said in this thread. Whatever the agent says it has under a name is the agent's, but where the window has a command of
/// that name that it can run (the agent's screen has no `/model` that a thread could be told).
pub fn said(talk: &Talk, skills: &[Skill], text: &str) -> Said {
    let Some((name, words)) = slash_name(text) else {
        return Said::Agent;
    };
    // `ask` is a word of the window's only where the agent has an ask mode to switch; for every other agent it is words, as it always was.
    let named = Builtin::named(name).filter(|which| *which != Builtin::Ask || has_ask_mode(talk)).or_else(|| alias_named(talk, name));
    if let Some(which) = named {
        if which.is_said() {
            // `/compact` is told to the agent as it was typed, which runs it: unless the agent has no such command and its screen alone has (dsh's Thread ends the turn with no
            // answer for it, and Cursor Agent's screen takes it as the other name of its `/summarize`), which its card says.
            return card_said(talk, skills, name).unwrap_or(Said::Agent);
        }
        // `/btw` and `/side` are the window's wherever the agent has no command of the name: the side's card opens with the words, or the Thread says why no side can be asked
        // (`ChatView::run_side`), and what was typed is never words for the model. Whether a side can be asked is the window's to know, so it is not asked here.
        if which == Builtin::Side {
            return if talk.has(skills, name) { Said::Agent } else { Said::Own(which, words.to_string()) };
        }
        // `/shell` is the window's wherever the agent's screen has no command of the name; where the agent's card lists one (Cursor Agent's screen has a `/shell`), the name is the screen's and is said
        // where it is, as every name of a card's list is, and `/bash` is still the window's there (b3392).
        if which == Builtin::Shell && card_lists(talk, name) {
            return card_said(talk, skills, name).unwrap_or(Said::Agent);
        }
        if builtins(talk).contains(&which) && !(which.gives_way() && talk.has(skills, name)) {
            return Said::Own(which, words.to_string());
        }
        if talk.has(skills, name) {
            return Said::Agent;
        }
        // omp has a Plan mode, and it is its screen's: omp over rpc has no command that enters it, so this Thread has no switch for it (`plan_switch`), and
        // the word is not for omp's model, which would answer it as words (fix170). Said so, and held with the words and the files, as a command of omp's
        // screen is. Before the Thread is ready it is not known whether it has the switch (`omp acp` does), so the common note says that.
        if which == Builtin::Plan && talk.ready && talk.terminal() == Some(Product::Omp) {
            return Said::Held("plan");
        }
        // dsh has a Plan mode on its screen as well, and its Thread has no switch for it: the words of `cannot` said that dsh has none. It is said as a command of its screen,
        // with the way to it (`away_words_by` names the way for `plan`), and where dsh has no screen on this computer, that it is not to be had in a Thread.
        if which == Builtin::Plan && talk.ready && talk.terminal() == Some(Product::Dsh) {
            return Said::Away("plan");
        }
        return Said::Cannot(cannot(which, talk));
    }
    // The windows that only tell take their exact name even where omp advertises it (`/session`, `/usage` and `/jobs` are notes of omp's own): omp's own
    // words are the window's last button. With words after the name (`/usage reset`) the command is omp's, as it always was.
    // A skill of the person's under the name is still theirs.
    if words.is_empty()
        && !skills.iter().any(|skill| skill.name.eq_ignore_ascii_case(name))
        && let Some(sheet) = Sheet::listed(talk, name).filter(|sheet| sheet.tells())
    {
        return Said::Sheet(sheet, String::new());
    }
    if talk.has(skills, name) {
        return Said::Agent;
    }
    if let Some(sheet) = Sheet::named(talk, name) {
        return Said::Sheet(sheet, words.to_string());
    }
    if let Some(away) = TERMINAL_ONLY.iter().find(|away| away.eq_ignore_ascii_case(name)) {
        return Said::Away(away);
    }
    card_said(talk, skills, name).unwrap_or(Said::Agent)
}

/// Why the thread cannot run a command of the window's own now, in words for the thread's own quiet note.
fn cannot(which: Builtin, talk: &Talk) -> String {
    let who = if talk.who.is_empty() { tr!("This agent") } else { talk.who.as_str() };
    if !talk.ready {
        return tr!("The Thread is not ready yet.").to_string();
    }
    match which {
        Builtin::Fork if talk.last_user.is_some() => tr_f!("{who} cannot branch a Thread from here.", who = who),
        Builtin::Fork => tr!("There is no message yet to branch from.").to_string(),
        Builtin::Undo => tr!("There is no message yet to go back to.").to_string(),
        Builtin::New => tr_f!("{who} has no terminal to start a new Thread in.", who = who),
        Builtin::Fast => tr_f!("{who} has no fast mode to switch.", who = who),
        // Droid plans, and its mode that does is called `Spec`, which is no word of `/plan`: it is said where it is, and not that Droid has none.
        Builtin::Plan => match plan_mode_named(talk) {
            Some(mode) => tr_f!("{who} plans in {mode}. Pick it in the mode menu.", who = who, mode = mode),
            None => tr_f!("{who} has no plan mode to switch.", who = who),
        },
        Builtin::Ask => tr_f!("{who} has no ask mode to switch.", who = who),
        Builtin::Model => tr_f!("{who} has no model to switch.", who = who),
        // OpenCode's screen has a `/thinking` that shows or hides the thinking: the Thread has no level of it to set, and the words must not say that there is no such command. The level that
        // a person who types it wants is its `/variants`, a name on its card's list that the Thread says where it is (b4770).
        Builtin::Thinking if talk.terminal() == Some(Product::OpenCode) => {
            tr_f!("{who}'s /thinking only shows or hides thinking on its own screen. To pick a level, type /variants.", who = who)
        }
        Builtin::Thinking => tr_f!("{who} has no thinking level to set.", who = who),
        Builtin::Mode => tr_f!("{who} has no mode to change.", who = who),
        Builtin::Stage => tr!("This folder has no git repository to stage in.").to_string(),
        Builtin::Commit => tr!("This folder has no git repository to commit in.").to_string(),
        Builtin::Compact | Builtin::Diff | Builtin::Side | Builtin::Shell | Builtin::Fireworks | Builtin::Restart => tr_f!("/{name} is not available in this Thread.", name = which.names()[0]),
    }
}

/// The command of the window's own that `typed` is the whole name of, with the words that say why this Thread cannot run it now: what `said` answers to the same line, and for `/ask` in a Thread whose
/// agent has no ask mode, where `said` leaves the word to the agent, the words of `cannot` as well. None where the Thread can run it, where the agent or a skill has a command of the name, and where the
/// name is the agent's screen's (`said` is `Away`, `Held` or `Sheet`): that row is its own and stands first without help.
fn refusal(talk: &Talk, skills: &[Skill], typed: &str) -> Option<Cannot> {
    let which = Builtin::named(typed)?;
    let name = which.names().iter().copied().find(|own| own.eq_ignore_ascii_case(typed))?;
    let why = match said(talk, skills, &format!("/{typed}")) {
        Said::Cannot(why) => why,
        Said::Agent if which == Builtin::Ask && !talk.has(skills, typed) => cannot(which, talk),
        _ => return None,
    };
    Some(Cannot { name, why })
}

/// What the agent calls its mode that plans, where its card says that one of the modes it lists does (`ModeKind::Plan`) and the window has no switch for it, because it is not called
/// `plan` (Droid's `Spec`): the mode menu has it, and `/plan` has not.
fn plan_mode_named(talk: &Talk) -> Option<String> {
    let look = talk.terminal()?.spec().mode_look;
    let footer = talk.footer();
    let mode = footer.mode.as_ref()?;
    mode.rows.iter().find(|row| look.mode_kind(&row.value) == Some(crate::vendors::mode_look::ModeKind::Plan)).map(|row| row.title.clone())
}

/// The command of the window's own that `name` is in this Thread by the word of the agent's own screen for it (`Builtin::alias_in`), where the Thread can run it now.
fn alias_named(talk: &Talk, name: &str) -> Option<Builtin> {
    let found = Builtin::ALL.into_iter().find(|which| which.alias_in(talk).is_some_and(|alias| alias.eq_ignore_ascii_case(name)))?;
    builtins(talk).contains(&found).then_some(found)
}

/// The value that is being typed after a command of the window's own that lists values (`/model opu`), when the text goes on to its end
/// and the cursor is there: the command, and the word with the range of what was typed after the name.
pub fn argument_at(text: &str, cursor: usize) -> Option<(Builtin, Word)> {
    argument_of(text, cursor, Builtin::named)
}

/// `argument_at` in a Thread, where the agent's own word for a command lists its values as the command does (`/agents ` of OpenCode lists the modes, b2397).
pub fn argument_in(talk: &Talk, text: &str, cursor: usize) -> Option<(Builtin, Word)> {
    argument_at(text, cursor).or_else(|| argument_of(text, cursor, |name| alias_named(talk, name)))
}

fn argument_of(text: &str, cursor: usize, find: impl Fn(&str) -> Option<Builtin>) -> Option<(Builtin, Word)> {
    if cursor != text.len() || text.contains('\n') {
        return None;
    }
    let (name, after) = text.strip_prefix('/')?.split_once(char::is_whitespace)?;
    let which = find(name).filter(|which| which.has_picks())?;
    let typed = after.trim_start();
    Some((which, Word { kind: Kind::Argument, range: text.len() - typed.len()..text.len(), typed: typed.to_string() }))
}

/// Whether every word of `query` is in `hay`, in any case: what the menu of the models does with what is typed in it.
fn has_words(hay: &str, query: &str) -> bool {
    let hay = crate::fold::lower(hay);
    query.split_whitespace().all(|word| hay.contains(&crate::fold::lower(word)))
}

/// The values that `which` lists, for what was typed after its name: every word of it must be in the title or the value of a row. `/model`
/// lists the models and, while nothing is typed, how much they think after them, as the chip of the model does.
pub fn picks(talk: &Talk, which: Builtin, typed: &str) -> Vec<Pick> {
    let footer = talk.footer();
    let mut rows: Vec<Pick> = Vec::new();
    let level = |id: &str, row: &chat_options::LevelRow, note: String| Pick {
        id: id.to_string(),
        value: row.value.clone(),
        title: row.label.clone(),
        note,
        current: row.current,
        what: setting_notes::WHAT_THINKING,
        route: String::new(),
    };
    match which {
        Builtin::Model => {
            if let Some(model) = &footer.model {
                rows.extend(model.rows.iter().map(|row| Pick {
                    id: model.id.clone(),
                    value: row.value.clone(),
                    title: row.title.clone(),
                    note: row.tip.clone().unwrap_or_default(),
                    current: row.current,
                    what: setting_notes::WHAT_MODEL,
                    route: String::new(),
                }));
                if let (true, Some(id)) = (typed.trim().is_empty(), &model.levels_id) {
                    rows.extend(model.levels.iter().map(|row| level(id, row, model.levels_title.clone())));
                }
            }
        }
        Builtin::Thinking => {
            if let Some((model, id)) = footer.model.as_ref().and_then(|model| model.levels_id.as_ref().map(|id| (model, id))) {
                rows.extend(model.levels.iter().map(|row| level(id, row, row.tip.clone().unwrap_or_default())));
            }
        }
        Builtin::Mode => {
            if let Some(mode) = &footer.mode {
                rows.extend(mode.rows.iter().map(|row| Pick {
                    id: mode.id.clone(),
                    value: row.value.clone(),
                    title: row.title.clone(),
                    note: row.note.clone(),
                    current: row.current,
                    what: setting_notes::WHAT_MODE,
                    route: String::new(),
                }));
            }
        }
        _ => {}
    }
    rows.retain(|pick| has_words(&format!("{} {}", pick.title, pick.value), typed));
    rows
}

/// The row that `typed` names alone: one that has just that title or value, or the only one there is.
pub fn pick_one<'a>(found: &'a [Pick], typed: &str) -> Option<&'a Pick> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let just: Vec<&Pick> = found.iter().filter(|pick| pick.title.eq_ignore_ascii_case(typed) || pick.value.eq_ignore_ascii_case(typed)).collect();
    match (just.as_slice(), found) {
        ([only], _) => Some(only),
        ([], [only]) => Some(only),
        _ => None,
    }
}

/// Where a mode is switched on and off (`/plan`, `/ask`): the setting, its value for the mode, the value to go back to, and whether the mode is on now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeSwitch {
    pub id: String,
    pub to: String,
    pub back: String,
    pub on: bool,
}

/// Plan mode is a value of the agent's mode (`plan` of Claude's, Cursor's, OpenCode's and omp's) or of an option of its own (Codex's
/// collaboration mode), and it goes back to the value that the agent starts in.
pub fn plan_switch(footer: &Footer) -> Option<ModeSwitch> {
    mode_switch(footer, "plan", true, true)
}

/// Ask mode is a mode that the agent calls `Ask` (Cursor Agent's and Devin's, which answer and change nothing), and it goes back as plan mode does. Only the mode is looked in: an
/// option of an agent's own that has a value called `ask` is a question of what to allow, not a mode of the conversation. And only the agent's own name for it counts, not the value:
/// Hermes Agent's edit approval has a value `ask` that its screen calls Default, which asks before an edit; `/ask` there would have turned that question off.
pub fn ask_switch(footer: &Footer) -> Option<ModeSwitch> {
    mode_switch(footer, "ask", false, false)
}

/// Whether the agent has an ask mode to switch to: its footer lists one, or, before it has listed its modes, its card says it has one (`mode_look`). A Thread that has not
/// said it yet is told that it is not ready, and is not given the word as words for a model.
fn has_ask_mode(talk: &Talk) -> bool {
    ask_switch(&talk.footer()).is_some() || talk.terminal().is_some_and(|product| product.spec().mode_look.modes.iter().any(|(value, _)| value.eq_ignore_ascii_case("ask")))
}

/// The switch of the mode that `word` names, in the agent's mode and, where `among_options` is said, in the options of its own: the value of the mode, and the value that
/// the agent starts in (or the first other one) to go back to. A row is named by its title, and by its value too where `by_value` is said.
fn mode_switch(footer: &Footer, word: &str, among_options: bool, by_value: bool) -> Option<ModeSwitch> {
    type Rows<'a> = Vec<(&'a str, &'a str, bool)>;
    let from_mode = footer.mode.as_ref().map(|mode| (mode.id.as_str(), mode.rows.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.current)).collect::<Rows>()));
    let from_others = footer.others.iter().filter(|_| among_options).map(|other| (other.id.as_str(), other.rows.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.current)).collect::<Rows>()));
    from_mode.into_iter().chain(from_others).find_map(|(id, rows)| {
        let (to, _, on) = *rows.iter().find(|(value, title, _)| (by_value && value.eq_ignore_ascii_case(word)) || title.eq_ignore_ascii_case(word))?;
        let usual = ["default", "agent", "build", "code", "normal"];
        let others = || rows.iter().filter(|(value, _, _)| *value != to);
        let back = others().find(|(value, _, _)| usual.iter().any(|name| value.eq_ignore_ascii_case(name))).or_else(|| others().next())?.0;
        Some(ModeSwitch { id: id.to_string(), to: to.to_string(), back: back.to_string(), on })
    })
}

/// Where fast mode is switched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FastSwitch {
    pub id: String,
    pub on_value: String,
    pub off_value: String,
    pub on: bool,
}

/// Whether an option is called fast mode, by its id or by what the agent calls it: `fast`, `fast_mode`, `fast-mode`, `Fast mode`.
fn is_fast(words: &str) -> bool {
    matches!(words.trim().to_lowercase().replace(['-', ' '], "_").as_str(), "fast" | "fast_mode")
}

/// Fast mode is an option of the agent that is a plain on/off (Codex's, Cursor's), and it is called so.
pub fn fast_switch(footer: &Footer) -> Option<FastSwitch> {
    footer.others.iter().find_map(|other| match &other.kind {
        OtherKind::Switch { on, on_value, off_value } if is_fast(&other.id) || is_fast(&other.name) => {
            Some(FastSwitch { id: other.id.clone(), on_value: on_value.clone(), off_value: off_value.clone(), on: *on })
        }
        _ => None,
    })
}

/// What a row of the agent's screen does when it is chosen in a thread. Today every one of them goes to the agent's terminal; the day one
/// of them has a menu of its own in the window (omp's `/settings`), it gets its arm here and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier3Action {
    OpenTerminal,
    /// The window of its own that the command has in this Thread (`Sheet`): omp's `/resume`.
    Sheet(Sheet),
}

pub fn tier3_action(product: Option<Product>, name: &str) -> Tier3Action {
    if product == Some(Product::Omp)
        && let Some(sheet) = Sheet::ALL.into_iter().find(|sheet| sheet.name().eq_ignore_ascii_case(name))
    {
        return Tier3Action::Sheet(sheet);
    }
    Tier3Action::OpenTerminal
}

/// How a sentence of the window sends a person to the agent's own screen (`build133` t5): by the head's button while the head draws it (its tip is
/// the name of the way), by the key of the switch where the person hid the button (the calm set does), and by the palette's line where the key is
/// unbound as well. A sentence that names a button that is not there is a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenWay {
    Button,
    Key(&'static str),
    Palette,
}

impl ScreenWay {
    /// The way for a head whose button is hidden or not, and a key that `keymap::live::shown` says (empty where it has none).
    pub fn when(button_hidden: bool, key: &'static str) -> ScreenWay {
        match (button_hidden, key.is_empty()) {
            (false, _) => ScreenWay::Button,
            (true, false) => ScreenWay::Key(key),
            (true, true) => ScreenWay::Palette,
        }
    }
}

/// The quiet words for a command of the agent's screen that was typed in a thread (or chosen in it, where the agent has no screen), naming the head's
/// button: for a window that has not been told how the way is named (`away_words_by` says it).
pub fn away_words(who: &str, name: &str, terminal: bool) -> String {
    away_words_by(who, name, terminal, ScreenWay::Button)
}

/// How a sentence says the way to the agent's own screen after "use": the head's button, the key of the switch, or the palette's line (`ScreenWay`), named as
/// the Plan words of `away_words_by` name them.
fn way_to_screen(who: &str, way: ScreenWay) -> String {
    match way {
        ScreenWay::Button => tr!("Show Terminal").to_string(),
        ScreenWay::Key(key) => key.to_string(),
        ScreenWay::Palette => tr_f!("Switch {who} to Terminal, in the palette", who = who),
    }
}

/// The same, with the way that the window names for the agent's own screen.
pub fn away_words_by(who: &str, name: &str, terminal: bool, way: ScreenWay) -> String {
    match (terminal, who.is_empty()) {
        // The one name that a Thread also seems to have, as a Mode that says Plan: it is said as it is, not as a list's command (fix170).
        (true, false) if name == "plan" => match way {
            ScreenWay::Button => tr_f!("{who}'s Plan mode is in its own screen: Show Terminal opens it.", who = who),
            ScreenWay::Key(key) => tr_f!("{who}'s Plan mode is in its own screen: {key} opens it.", who = who, key = key),
            ScreenWay::Palette => tr_f!("{who}'s Plan mode is in its own screen: Switch {who} to Terminal, in the palette, opens it.", who = who),
        },
        // The row of the command is in the menu once a prefix of its name is typed, not before: the words say what to type, which row to pick (as that row is
        // called), and the other way, which is the one that the window names where the Plan words name it (b2393).
        (true, _) => tr_f!(
            "/{name} is a screen of {who}'s terminal: type /{name} and pick {door}, or use {way}.",
            name = name,
            who = who,
            door = door_for(who),
            way = way_to_screen(who, way)
        ),
        (false, false) => tr_f!("/{name} is not available in a Thread with {who}.", name = name, who = who),
        (false, true) => tr_f!("/{name} is not available in a Thread.", name = name),
    }
}

/// What `/upgrade` says in a Thread whose agent's card has no update line to run (the Agents page says `No command known` for them): that Cursio knows none, and the way to the agent's own screen,
/// where its own update may be. `way` names that way as the other sentences of the window do (`ScreenWay`).
pub fn no_update_words(who: &str, way: ScreenWay) -> String {
    tr_f!("{who} has no update command that Cursio knows. Its own screen may have one: use {way}.", who = who, way = way_to_screen(who, way))
}

/// The skills and commands that were found in the folders of the agents (and of the project), as the `/` menu offers them: not the
/// rules, which nobody runs. `who` is the agent of the conversation: what is its own is typed as it is, what is another's has its file
/// go along with the message, except what an agent keeps in such numbers that no other Thread lists it (`NativeSource::own_thread_only`).
pub fn skills(found: &[NativeItem], who: &str) -> Vec<Skill> {
    let own = own_source(who);
    found
        .iter()
        .filter(|item| matches!(item.kind, NativeKind::Command | NativeKind::Skill))
        .filter(|item| !item.source.own_thread_only() || Some(item.source) == own)
        .map(|item| Skill {
            name: item.name.clone(),
            about: crate::graphemes::head(item.description.lines().next().unwrap_or_default().trim(), 100).to_string(),
            badge: item.source.tag().trim_matches(['[', ']']).to_string(),
            path: item.path.clone(),
            foreign: item.source != NativeSource::Project && Some(item.source) != own,
        })
        .collect()
}

/// Whose folders an agent reads its own skills from.
pub fn own_source(who: &str) -> Option<NativeSource> {
    Product::named(who)?.spec().session.native_source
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
    /// The commits and the branches of the clone, as they were read: none until they are, and none where the folder is no clone.
    pub history: &'a [GitRef],
    /// The subagents that the person keeps as files, for the agent of the Thread: none until they are read, and none for an agent that has no such files.
    pub agents: &'a [Skill],
    /// The files that the Thread worked on last, the latest first, by their paths from where the agent works: they stand before the other files that go with what was typed.
    pub recent: &'a [String],
}

/// What follows `word` in `typed`, when `typed` begins with it (in any case).
fn after<'a>(typed: &'a str, word: &str) -> Option<&'a str> {
    typed.get(..word.len()).filter(|head| head.eq_ignore_ascii_case(word)).map(|_| &typed[word.len()..])
}

/// What goes with what was typed after the `@`: after a word that waits for its end (`symbol:`, `folder:`, `url:`), what that word
/// is for. Else the things that begin with what was typed (`@te` has `@terminal`), the files that go with it, the best first (the ones that the Thread worked on last stand before the
/// others that go as well), and the folders. Nothing typed yet offers the ways to name something, and then the files that the Thread worked on last and those nearest to where the agent works.
#[cfg(any(test, test_support))]
pub fn mentions(sources: &Sources, typed: &str, most: usize) -> Vec<Offer> {
    mentions_kept(sources, typed, most, Keep::default())
}

/// What the searches of the `@` list keep from one key to the next (`file_find::Narrowing`), for the files and for the folders: a key that adds a letter then looks at the paths that went with the words before
/// it and not at the whole list. None where nobody keeps it.
#[derive(Clone, Copy, Default)]
pub struct Keep<'a> {
    pub files: Option<&'a std::cell::RefCell<crate::file_find::Narrowing>>,
    pub folders: Option<&'a std::cell::RefCell<crate::file_find::Narrowing>>,
}

/// The places in `list` of the paths that go with `typed`, the best first: by what was kept of the words before it where something is (`Keep`), else by the whole list (`file_find::find`).
fn found_in(list: &[String], typed: &str, most: usize, keep: Option<&std::cell::RefCell<crate::file_find::Narrowing>>) -> Vec<usize> {
    match keep {
        Some(kept) => kept.borrow_mut().find(list, typed, most),
        None => crate::file_find::find(list, typed, most),
    }
}

/// `mentions` for a field whose searches keep what went with the last words (`Keep`): the same rows, found by looking at fewer paths.
pub fn mentions_kept(sources: &Sources, typed: &str, most: usize, keep: Keep) -> Vec<Offer> {
    if let Some(rest) = after(typed, "symbol:").or_else(|| after(typed, "sym:")) {
        return symbols(sources.symbols, rest, most);
    }
    if let Some(rest) = after(typed, "folder:") {
        return folders_kept(sources.folders, rest, most, keep.folders);
    }
    if let Some(rest) = after(typed, "url:") {
        return if looks_like_url(rest) { vec![Offer::Url(rest.to_string())] } else { Vec::new() };
    }
    if let Some(rest) = after(typed, "git:") {
        return if sources.git { git_rows(sources.history, rest, most) } else { Vec::new() };
    }
    // `@agent-` lists the subagents alone where there are some; where there are none the word is the beginning of a file's name like any other.
    if !sources.agents.is_empty()
        && let Some(rest) = after(typed, AGENT_HINT.word)
    {
        return agent_rows(sources.agents, rest, most);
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
    if sources.git && wants(GIT_HINT.word) {
        out.push(Offer::Hint(GIT_HINT));
    }
    if !sources.agents.is_empty() && wants(AGENT_HINT.word) {
        out.push(Offer::Hint(AGENT_HINT));
    }
    out.extend(files_with_recent_kept(sources.files, sources.recent, typed, most.saturating_sub(out.len()), keep.files));
    if !typed.trim().is_empty() {
        out.extend(folders_kept(sources.folders, typed, MOST_FOLDERS, keep.folders));
    }
    out.truncate(most);
    out
}

/// The rows of `@agent-` and of what follows it: the subagents whose names begin with it, then those that have it inside, each name once (a file of the project is read before one of the
/// person's own, and it is the one that the agent uses).
fn agent_rows(agents: &[Skill], typed: &str, most: usize) -> Vec<Offer> {
    let typed = crate::fold::lower(typed.trim());
    let mut seen = std::collections::HashSet::new();
    let (mut first, mut inside) = (Vec::new(), Vec::new());
    for agent in agents.iter().filter(|agent| seen.insert(agent.name.clone())) {
        let name = crate::fold::lower(&agent.name);
        if name.starts_with(&typed) {
            first.push(agent);
        } else if name.contains(&typed) {
            inside.push(agent);
        }
    }
    first.into_iter().chain(inside).take(most).map(|agent| Offer::Agent(agent.clone())).collect()
}

/// Whether what was typed after the `@` is the word that lists the commits and the branches (`git:`) with or without what follows it.
pub fn git_asked(typed: &str) -> bool {
    after(typed, "git:").is_some()
}

/// How many of the rows of a bare `@git:` are the branches: a quarter of what the two diffs left, rounded to the nearest, and one at least where there is a branch, so that a long
/// history does not push them out of the list and a short list still has one.
fn branch_room(left: usize, branches: usize) -> usize {
    ((left + 2) / 4).max(1).min(branches)
}

/// The rows of `@git:` and of what follows it. Nothing after it: the two diffs (their words are words of this one too), the newest commits, and the branches, the one that the clone is
/// on first. Something after it: the diffs whose words begin with it, and the commits and the branches that go with it, the best first: a commit goes with the beginning of its
/// hash and with what it said, a branch with its name and with what its newest commit said. Where the history is not read yet there are the diffs alone.
fn git_rows(history: &[GitRef], typed: &str, most: usize) -> Vec<Offer> {
    let typed = crate::fold::lower(typed.trim());
    let mut out: Vec<Offer> = [Context::Diff, Context::BranchDiff].into_iter().filter(|context| context.word().starts_with(&typed)).map(Offer::Context).collect();
    out.truncate(most);
    let left = most.saturating_sub(out.len());
    if left == 0 {
        return out;
    }
    if typed.is_empty() {
        let commits: Vec<&GitRef> = history.iter().filter(|git| git.kind == GitKind::Commit).collect();
        let branches: Vec<&GitRef> = history.iter().filter(|git| git.kind == GitKind::Branch).collect();
        let commits_taken = commits.len().min(left - branch_room(left, branches.len()).min(left));
        let branches_taken = branches.len().min(left - commits_taken);
        out.extend(commits.into_iter().take(commits_taken).map(|git| Offer::Git(git.clone())));
        out.extend(branches.into_iter().take(branches_taken).map(|git| Offer::Git(git.clone())));
        return out;
    }
    let mut found: Vec<(u8, usize)> = Vec::new();
    for (at, git) in history.iter().enumerate() {
        let rank = match git.kind {
            GitKind::Commit if crate::fold::lower(&git.rev).starts_with(&typed) => Some(1),
            GitKind::Commit => four_ranks(&typed, &git.subject, &git.about),
            GitKind::Branch => four_ranks(&typed, &git.name, &git.subject),
        };
        if let Some(rank) = rank {
            found.push((rank, at));
        }
    }
    found.sort();
    out.extend(found.into_iter().take(left).map(|(_, at)| Offer::Git(history[at].clone())));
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
    let typed = crate::fold::lower(typed.trim());
    let mut found: Vec<(u8, usize, usize)> = Vec::new();
    for (at, symbol) in list.iter().enumerate() {
        if let Some(rank) = four_ranks(&typed, &symbol.name, "").or_else(|| crate::fold::lower(&symbol.path).contains(&typed).then_some(3)) {
            found.push((rank, symbol.name.len(), at));
        }
    }
    found.sort();
    found.into_iter().take(most).map(|(_, _, at)| Offer::Symbol(list[at].clone())).collect()
}

/// The folders that go with what was typed after `folder:`, the best first; nothing typed yet offers those nearest to the root.
#[cfg(any(test, test_support))]
pub fn folders(list: &[String], typed: &str, most: usize) -> Vec<Offer> {
    folders_kept(list, typed, most, None)
}

/// `folders` by what was kept of the words before (`Keep`).
fn folders_kept(list: &[String], typed: &str, most: usize, keep: Option<&std::cell::RefCell<crate::file_find::Narrowing>>) -> Vec<Offer> {
    if typed.trim().is_empty() {
        return nearest_to_the_root(list, most).into_iter().map(|path| Offer::Folder(path.clone())).collect();
    }
    found_in(list, typed, most, keep).into_iter().map(|at| Offer::Folder(list[at].clone())).collect()
}

/// The `most` paths of `list` that are nearest to the root: those with the fewest folders above them, then the shortest, then in the order of the letters. What an `@` with nothing after it
/// offers, asked at the key that types the `@` in a project of three hundred thousand files: the paths are put to one side in one pass (`keep_first`) and the few that stay are put in order,
/// and no path is copied to be compared.
fn nearest_to_the_root(list: &[String], most: usize) -> Vec<&String> {
    let mut keyed: Vec<(usize, usize, &String)> = list.iter().map(|path| (path.bytes().filter(|byte| *byte == b'/').count(), path.len(), path)).collect();
    crate::file_find::keep_first(&mut keyed, most, |a, b| a.cmp(b));
    keyed.into_iter().map(|(_, _, path)| path).collect()
}

/// The folder that what was typed after an `@` has reached, from the root: all of it up to its last `/` (`Documents/Reports/` for `Documents/Reports/q`), and none while there is no `/`. What
/// follows the word `folder:` is the path there (`folder:Documents/` has reached `Documents/`).
pub fn folder_reached(typed: &str) -> &str {
    let path = after(typed, "folder:").unwrap_or(typed);
    path.rfind('/').map_or("", |slash| &path[..=slash])
}

/// What an empty `@` offers besides the files where the root is too wide to be walked (`disk::entries_one_level`): its folders, the nearest first. The folders of a project are offered for what is
/// typed, since its files are many; at such a root the entries of one folder are all there is, and a folder is the way to the next.
pub fn wide_root_folders(folders: &[String], most: usize) -> Vec<Offer> {
    folders_kept(folders, "", most, None)
}

/// The folders that the files of a project are in, each once, shortest first: every folder on the way to a file is one.
pub fn folders_of(files: &[String]) -> Vec<String> {
    // The folders are pieces of the paths themselves, taken as they are and not copied until each is known once: three hundred thousand files make a million and a half pieces, and a copy of each was
    // most of the time that the list of folders took. The order is the whole of the key (how many folders above, how long, then the letters), so that it does not depend on how the pieces were gathered.
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for file in files {
        let mut at = 0;
        while let Some(slash) = file[at..].find('/') {
            at += slash;
            seen.insert(&file[..at]);
            at += 1;
        }
    }
    let mut out: Vec<&str> = seen.into_iter().filter(|folder| !folder.is_empty()).collect();
    out.sort_by_key(|folder| (folder.bytes().filter(|byte| *byte == b'/').count(), folder.len(), *folder));
    out.into_iter().map(str::to_string).collect()
}

/// The files that go with what was typed after the `@`, the best first. Nothing typed yet offers those that are nearest
/// to where the agent works.
#[cfg(any(test, test_support))]
pub fn files(index: &[String], typed: &str, most: usize) -> Vec<Offer> {
    files_kept(index, typed, most, None)
}

/// `files` by what was kept of the words before (`Keep`).
pub fn files_kept(index: &[String], typed: &str, most: usize, keep: Option<&std::cell::RefCell<crate::file_find::Narrowing>>) -> Vec<Offer> {
    if typed.trim().is_empty() {
        return nearest_to_the_root(index, most).into_iter().map(|path| Offer::File(path.clone())).collect();
    }
    found_in(index, typed, most, keep).into_iter().map(|at| Offer::File(index[at].clone())).collect()
}

/// `files` for a Thread that worked on some files lately (`recent`, the latest first): with nothing typed those come first and the files nearest to the root after them, each once; with
/// something typed a recent file stands before the others that go with it as well as it does, and never before one that goes better (`file_find::find_recent_first`).
#[cfg(any(test, test_support))]
pub fn files_with_recent(index: &[String], recent: &[String], typed: &str, most: usize) -> Vec<Offer> {
    files_with_recent_kept(index, recent, typed, most, None)
}

/// `files_with_recent` by what was kept of the words before (`Keep`).
fn files_with_recent_kept(index: &[String], recent: &[String], typed: &str, most: usize, keep: Option<&std::cell::RefCell<crate::file_find::Narrowing>>) -> Vec<Offer> {
    if recent.is_empty() {
        return files_kept(index, typed, most, keep);
    }
    if typed.trim().is_empty() {
        let mut out: Vec<Offer> = recent.iter().take(most).map(|path| Offer::File(path.clone())).collect();
        // Some of the files nearest to the root may be recent ones, and are not offered twice: so many more are asked for.
        for path in nearest_to_the_root(index, most.saturating_add(recent.len())) {
            if out.len() >= most {
                break;
            }
            if !recent.contains(path) {
                out.push(Offer::File(path.clone()));
            }
        }
        return out;
    }
    crate::file_find::find_recent_first_by(index, recent, typed, most, |query, most| found_in(index, query, most, keep)).into_iter().map(Offer::File).collect()
}

#[cfg(all(test, feature = "offscreen"))]
mod dsh_screen_tests;

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod text_folding_tests;
// What an `@` offers at a root that is too wide to be walked: one folder's entries, and one folder deeper for each name typed.
#[cfg(test)]
mod wide_root_tests;
#[cfg(test)]
mod big_list_tests;
#[cfg(test)]
mod recent_files_tests;
// The `@` list of a field that keeps what went with the words before offers what one that keeps nothing does.
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod omp_screen_tests;
#[cfg(test)]
mod omp_window_tests;
#[cfg(test)]
mod omp_context_tests;
#[cfg(test)]
mod omp_door_tests;
// `/logout` is the window of omp's accounts (b2394).
#[cfg(test)]
mod omp_logout_door_tests;
#[cfg(test)]
mod thread_tests;
#[cfg(test)]
mod offer_notes_tests;
#[cfg(test)]
mod git_mention_tests;
#[cfg(test)]
mod git_words_tests;
#[cfg(test)]
mod omp_plan_tests;
#[cfg(test)]
mod switch_way_tests;
// The twelve names that Claude Code's screen hides, which the menu of its Thread leaves out (b2387).
#[cfg(test)]
mod hidden_names_tests;
#[cfg(test)]
mod screen_lists_tests;
// The commands that the agents' own documents name, held against the lists a typed `/name` is answered from.
#[cfg(test)]
mod documented_lists_tests;
#[cfg(test)]
mod ask_mode_tests;
#[cfg(test)]
mod opencode_agents_tests;
// `@agent-NAME`, the person's subagents as a way of an `@`.
#[cfg(test)]
mod agent_mention_tests;
#[cfg(test)]
mod side_door_tests;
#[cfg(test)]
mod origin_tests;
// `/shell` and `/bash` (b3392): offered last by every Thread that is ready, and the agent's or a skill's wherever one has the name, and the screen's where the agent's card lists it.
#[cfg(test)]
mod shell_words_tests;
#[cfg(test)]
mod scattered_letters_tests;
#[cfg(test)]
mod typed_whole_tests;
// The saved pages of four agents' commands walked word by word (b4757).
#[cfg(test)]
mod four_pages_tests;
// `/fork` in a Thread of an agent that has no fork of its own is the window's own branch and never the refusal (b4765).
#[cfg(test)]
mod fork_door_tests;
// The refusal of `/thinking` in a Thread of OpenCode names the command of its screen that sets the level (b4770).
#[cfg(test)]
mod thinking_door_tests;
// `/usage` and `/stats` of OpenCode's screen, which a Thread of it says where they are (b5524).
#[cfg(test)]
mod opencode_usage_tests;
// The words that go back in an agent's real history, which six agents' screens have and a Thread cannot do (b5532).
#[cfg(test)]
mod rewind_doors_tests;
// The commands of Droid's and Hermes Agent's own screens: said where the screen is, never sent to the agent as words.
#[cfg(test)]
mod droid_hermes_screen_tests;
// The 33 commands of the unified Cursor Agent's screen that no door named: said where the screen is, never sent to its model as words.
#[cfg(test)]
mod cursor_unified_screen_tests;
// pi's `/debug` and `/llama` and OpenCode's `/highlights`: said where the screen is.
#[cfg(test)]
mod small_screen_doors_tests;
// The names of Grok's and Antigravity's own screens that their cards were missing: said where the screen is, never billed as a turn.
#[cfg(test)]
mod grok_antigravity_screen_tests;
// The name that an agent compacts by (`compact`, or `compress` where that is all it says).
#[cfg(test)]
mod compact_word_tests;
// `/compact`, `/goal` and `/permission` in a Thread of dsh: the agent's own where it says it has them (its SDK), and a door to its screen where it says nothing (ACP).
#[cfg(test)]
mod dsh_sdk_commands_tests;
// A Thread of Grok Build whose start lists the model and no mode has no `/plan` of its own and says so in one line.
#[cfg(test)]
mod grok_no_mode_tests;
#[cfg(test)]
mod every_card_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Choose, Item};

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
        let row = Offer::Settings("omp");
        assert_eq!((row.text().as_str(), row.title().as_str()), ("/settings ", "/settings"));
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(row.note(), "Open omp's settings, in this Thread");
        assert_eq!(row.badge(), None);
        assert!(is_all_typed(&[Offer::Settings("omp")], "/settings"), "Enter is for sending it, and sending it opens the sheet");
        assert!(!is_all_typed(&[Offer::Settings("omp")], "/sett"));
        assert!(!is_all_typed(&[Offer::Settings("omp"), Offer::Command(command("setup", "", None))], "/settings"));
    }

    #[test]
    fn the_row_of_another_agents_settings_names_that_agent() {
        let row = Offer::Settings("Claude Code");
        assert_eq!((row.text().as_str(), row.title().as_str()), ("/settings ", "/settings"));
        assert_eq!(row.note(), "Open Claude Code's settings, in this Thread");
    }

    #[test]
    fn the_row_of_omp_settings_stands_where_the_word_goes_with_settings_and_takes_the_place_of_omps_own() {
        let list = vec![
            command("init", "Set up a project", None),
            command("settings", "Open settings menu", None),
            command("setup", "", None),
            command("compact", "Free up room", None),
        ];
        let titles = |typed: &str, most: usize| -> Vec<String> { with_settings(slash(&list, &[], typed, 8), typed, most, "omp").iter().map(Offer::title).collect() };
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
        let rows = with_settings(slash(&list, &[], "set", 8), "set", 8, "omp");
        assert_eq!(rows.iter().map(Offer::title).collect::<Vec<_>>(), ["/set", "/settings", "/settle"]);
    }

    #[test]
    fn in_a_thread_of_omp_the_sheet_takes_the_place_of_the_row_that_says_open_in_terminal() {
        // The commands of the agent's screen list `/settings` as typed-only. In a thread of omp the window's own sheet is that command: the row
        // that sends the pane to the terminal would stand first and be the one that Enter takes, and the sheet would never open.
        let rows = with_settings(offers(&omp(), &[], "settings", 40), "settings", 40, "omp");
        assert_eq!(titles(&rows), ["/settings"]);
        assert!(matches!(rows[0], Offer::Settings(_)), "{rows:?}");
        assert!(is_all_typed(&rows, "/settings"), "Enter is for sending it, and sending it opens the sheet");
        // Among the others of the last tier it stands before them.
        let rows = with_settings(offers(&omp(), &[], "set", 40), "set", 40, "omp");
        assert_eq!(titles(&rows), ["/settings", "/setup"]);
        assert!(matches!(rows[0], Offer::Settings(_)) && matches!(rows[1], Offer::TerminalOnly(_)), "{rows:?}");
        // An agent with a sheet of its own kind has its row, named for it; one with no sheet keeps the row that goes to its terminal.
        let rows = with_settings(offers(&claude(), &[], "settings", 40), "settings", 40, "Claude Code");
        assert!(matches!(rows[0], Offer::Settings("Claude Code")) && rows.len() == 1, "{rows:?}");
        let rows = offers(&claude(), &[], "settings", 40);
        assert!(matches!(rows[0], Offer::TerminalOnly(_)), "{rows:?}");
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
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true, history: &[], agents: &[], recent: &[] };
        assert_eq!(
            titles(&mentions(&sources, "", 8)),
            ["@diff", "@diff:branch", "@terminal", "@folder:", "@symbol:", "@url:", "@git:", "Cargo.toml"],
            "git and a terminal near, then the words that wait (`@git:` among them, where the folder is a clone), then the files"
        );
        // Nothing to name changes and no terminal near: those are not offered.
        let bare = Sources { files: &files, folders: &folders, symbols: &symbols, git: false, terminal: false, history: &[], agents: &[], recent: &[] };
        assert_eq!(titles(&mentions(&bare, "", 4)), ["@folder:", "@symbol:", "@url:", "Cargo.toml"]);
        // Before the files are read there are only the ways.
        assert_eq!(titles(&mentions(&Sources::default(), "", 8)), ["@folder:", "@symbol:", "@url:"]);
    }

    #[test]
    fn what_is_typed_brings_the_word_that_begins_with_it_before_the_files() {
        let (files, folders, symbols) = project();
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true, history: &[], agents: &[], recent: &[] };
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
        let sources = Sources { files: &files, folders: &folders, symbols: &symbols, git: true, terminal: true, history: &[], agents: &[], recent: &[] };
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
        NativeItem { name: name.into(), description: about.into(), kind, source, project_scoped: false, path: PathBuf::from(format!("/h/{name}.md")) }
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
        // MENDED to the new fact (build172, C1): OpenCode and pi were `None` here though their folders have always been scanned and tagged
        // `[OpenCode]` and `[Pi]`, so a skill of their own in their own Thread went along as a file. Their cards say whose folders they read now.
        assert_eq!(own_source("OpenCode"), Some(NativeSource::OpenCode));
        assert_eq!(own_source("pi"), Some(NativeSource::Pi));
        assert_eq!(own_source("something else"), None);
        // An agent with no folders of its own has every skill of another as one that goes along as a file; one with folders has its own typed.
        let found = vec![native("ship", NativeKind::Skill, NativeSource::Claude, ""), native("mine", NativeKind::Skill, NativeSource::OpenCode, "")];
        assert!(skills(&found, "Gemini CLI")[0].foreign && skills(&found, "Gemini CLI")[1].foreign);
        assert!(skills(&found, "OpenCode")[0].foreign, "Claude Code's skill is not one that OpenCode knows by that name");
        assert!(!skills(&found, "OpenCode")[1].foreign, "its own is typed as it is");
    }

    #[test]
    fn a_skill_of_another_agent_is_never_taken_for_typed_in_full() {
        let own = Skill { name: "ship".into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false };
        let other = Skill { foreign: true, ..own.clone() };
        assert!(is_all_typed(&[Offer::Skill(own)], "/ship"));
        assert!(!is_all_typed(&[Offer::Skill(other)], "/ship"), "choosing it is what puts its file along");
    }

    // The three tiers of the `/` menu (R43).

    fn setting(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> Setting {
        Setting {
            id: id.into(),
            name: id.into(),
            category: category.into(),
            current: current.into(),
            choices: choices
                .iter()
                .map(|(value, name)| Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() })
                .collect(),
            note: String::new(),
        }
    }

    fn models() -> Setting {
        setting("model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")])
    }

    fn levels() -> Setting {
        Setting { name: "Thinking".into(), ..setting("effort", "thought_level", "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]) }
    }

    fn modes() -> Setting {
        setting("mode", "mode", "default", &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan")])
    }

    /// A thread of `who` whose screen is there wherever the agent is one that Cursio knows: the fact is the stand-in's, so that no test of the
    /// menu reads the dsh home of the person who runs it (`dsh_screen_tests` says what happens where dsh has none).
    fn talk(who: &str, settings: Vec<Setting>, commands: Vec<Command>) -> Talk {
        Talk { who: who.into(), ready: true, settings, commands, last_user: Some(1), working: false, screen: Product::named(who).is_some(), git: false, side: false }
    }

    fn claude() -> Talk {
        talk("Claude", vec![models(), levels(), modes()], vec![command("init", "Set up a project", None), command("review", "Review a change", None)])
    }

    fn omp() -> Talk {
        let agent = vec![
            command("compact", "Compact the context", Some("instructions")),
            command("fast", "Toggle fast service", Some("on|off|status")),
            command("mcp", "Manage servers", None),
        ];
        talk("omp", vec![models(), levels(), modes()], agent)
    }

    /// An agent that is not one of the eight (a custom ACP server): no terminal of its own to go to.
    fn helper() -> Talk {
        talk("Helper", vec![models(), modes()], vec![])
    }

    /// dsh: it starts as a Thread and has a screen of its own as the other form (`Product::Dsh`, `fix16_agent_dsh_gemini`).
    fn dsh() -> Talk {
        talk("dsh", vec![models(), modes()], vec![])
    }

    fn footer_of(talk: &Talk) -> Footer {
        chat_options::footer(&talk.who, &talk.settings)
    }

    fn is_builtin(row: &Offer, which: Builtin) -> bool {
        matches!(row, Offer::Builtin(own) if own.which == which)
    }

    #[test]
    fn a_bare_slash_lists_what_the_window_does_for_the_thread_before_what_the_agent_says() {
        let rows = offers(&claude(), &[], "", 40);
        assert_eq!(
            titles(&rows),
            ["/model", "/thinking", "/mode", "/plan", "/compact", "/new", "/fork", "/undo", "/diff", "/shell", "/fireworks", "/restart", "/init", "/review"]
        );
        // Mended to the new fact (b3392): `/shell` is the window's own and stands last of them, so the Thread part is ten rows and the agent's begins after it. Mended again (b4552): `/fireworks`
        // stands after it, so the Thread part is eleven rows. Mended again: `/restart` stands after that, so the Thread part is twelve rows.
        let sections: Vec<_> = rows.iter().map(|row| row.section()).collect();
        assert!(sections[..12].iter().all(|section| *section == Some(Section::Thread)), "{sections:?}");
        assert!(sections[12..].iter().all(|section| *section == Some(Section::Agent)), "{sections:?}");
        // What each stands at now is its small tag, each thing said once: the level is `/model`'s and `/thinking` under it does not say it
        // again, and a mode that is only called `Default` says nothing (T2-12; `chat_ui::tests::slash_values` has it for three agents).
        assert_eq!(rows[0].badge(), Some("Claude Sonnet 4.5 \u{b7} High"));
        assert_eq!(rows[1].badge(), None);
        assert_eq!(rows[2].badge(), None);
        assert_eq!(rows[3].badge(), None);
        // The screens that a thread has not are not there until they are asked for.
        assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(_))));
        assert_eq!(titles(&offers(&claude(), &[], "", 3)), ["/model", "/thinking", "/mode"], "the list is cut at `most`");
    }

    #[test]
    fn a_command_of_the_window_is_offered_only_where_the_thread_can_run_it() {
        // Nothing to switch, nothing yet to go back to: what is left is what needs nothing of the thread, the shell line, which is words for the agent (b3392: mended to the new fact), and the show of fireworks (b4552: the same),
        // and `Restart agent`, which is asked of the engine (the same).
        let fresh = Talk { last_user: None, ..talk("Claude", vec![], vec![]) };
        assert_eq!(builtins(&fresh), [Builtin::Compact, Builtin::New, Builtin::Diff, Builtin::Shell, Builtin::Fireworks, Builtin::Restart]);
        // Every one of them, for an agent that has what they need: a mode called ask is what `/ask` needs (b2396), and a side that can be asked is what `/btw` needs (b2426).
        let with_ask = setting("mode", "mode", "default", &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan"), ("ask", "Ask")]);
        let every = Talk { git: true, side: true, ..talk("Codex", vec![models(), levels(), with_ask, setting("fast-mode", "", "false", &[("true", "On"), ("false", "Off")])], vec![]) };
        assert_eq!(builtins(&every), Builtin::ALL.to_vec());
        // The two steps of git are the window's only where git has said how the folder stands: in a folder that is no repository there is nothing to stage.
        let no_git = builtins(&Talk { git: false, ..every });
        assert_eq!(no_git, Builtin::ALL.iter().copied().filter(|each| !matches!(each, Builtin::Stage | Builtin::Commit)).collect::<Vec<_>>());
        // An agent that is not one of the eight has no terminal to start another thread in, and no compacting of its own.
        assert_eq!(builtins(&helper()), [Builtin::Model, Builtin::Mode, Builtin::Plan, Builtin::Undo, Builtin::Diff, Builtin::Shell, Builtin::Fireworks, Builtin::Restart]);
        // dsh has a screen of its own now, so its pane starts the next Thread and a branch by it, as the others' do.
        assert_eq!(builtins(&dsh()), [Builtin::Model, Builtin::Mode, Builtin::Plan, Builtin::New, Builtin::Fork, Builtin::Undo, Builtin::Diff, Builtin::Shell, Builtin::Fireworks, Builtin::Restart]);
        // A thread that is not ready runs none: the agent is not there to be told.
        assert!(builtins(&Talk { ready: false, ..claude() }).is_empty());
        // Plan is the window's only where the agent has a plan mode to switch to.
        let no_plan = talk("Claude", vec![setting("mode", "mode", "default", &[("default", "Default"), ("acceptEdits", "Accept Edits")])], vec![]);
        assert!(!builtins(&no_plan).contains(&Builtin::Plan));
        assert!(builtins(&no_plan).contains(&Builtin::Mode));
    }

    #[test]
    fn what_the_agent_says_it_has_under_the_name_of_one_of_the_windows_is_left_to_the_window() {
        let agent = vec![command("model", "Pick a model", None), command("new", "Start over", None), command("review", "Review a change", None)];
        let skill = Skill { name: "diff".into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false };
        let rows = offers(&talk("Claude", vec![models()], agent), &[skill], "", 40);
        assert!(is_builtin(&rows[0], Builtin::Model));
        let theirs: Vec<_> = rows.iter().filter_map(|row| if let Offer::Command(command) = row { Some(command.name.as_str()) } else { None }).collect();
        assert_eq!(theirs, ["review"]);
        assert!(rows.iter().all(|row| !matches!(row, Offer::Skill(_))), "a skill of the name of one of the window's is hidden by it");
        assert_eq!(rows.iter().filter(|row| row.title() == "/model").count(), 1);
        assert_eq!(rows.iter().filter(|row| row.title() == "/new").count(), 1);
    }

    #[test]
    fn compact_and_fast_are_the_agents_where_they_take_words_after_them() {
        let rows = offers(&omp(), &[], "", 40);
        assert!(matches!(rows.iter().find(|row| row.title() == "/compact"), Some(Offer::Command(_))), "{:?}", titles(&rows));
        assert!(matches!(rows.iter().find(|row| row.title() == "/fast"), Some(Offer::Command(_))));
        assert_eq!(rows.iter().filter(|row| row.title() == "/compact" || row.title() == "/fast").count(), 2, "one row each");
        // Where the agent says nothing of them, compact is the window's and fast is nobody's: no setting, nothing to switch.
        let rows = offers(&claude(), &[], "", 40);
        assert!(rows.iter().any(|row| is_builtin(row, Builtin::Compact)));
        assert!(rows.iter().all(|row| row.title() != "/fast"));
        // With a setting for it, fast is the window's.
        let codex = talk("Codex", vec![models(), setting("fast-mode", "", "false", &[("true", "On"), ("false", "Off")])], vec![]);
        let rows = offers(&codex, &[], "fast", 40);
        assert!(is_builtin(&rows[0], Builtin::Fast), "{rows:?}");
        assert_eq!(rows[0].badge(), Some("Off"));
    }

    #[test]
    fn a_command_of_the_agents_screen_is_offered_once_it_is_typed_and_says_where_it_goes() {
        assert!(offers(&omp(), &[], "", 80).iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "none until something is typed");
        let rows = offers(&omp(), &[], "set", 40);
        assert_eq!(titles(&rows), ["/settings", "/setup"]);
        // The row of omp names the Terminal that it opens (b298: it was "Open in Terminal", as the others still are).
        assert_eq!(rows[0].badge(), Some("Open omp's Terminal"));
        assert_eq!(rows[0].section(), Some(Section::Terminal));
        assert_eq!(rows[0].text(), "/settings ");
        for who in ["omp", "Claude", "Codex", "pi", "OpenCode", "Cursor Agent", "Gemini CLI", "dsh"] {
            let rows = offers(&talk(who, vec![], vec![]), &[], "settings", 8);
            assert_eq!(rows[0].badge(), Some(if who == "omp" { "Open omp's Terminal" } else { "Open in Terminal" }), "{who}");
        }
        // An agent with no screen of its own has nowhere to send it: the row says so, with no tag (Thread has its capital: fix6_thread_capital).
        let rows = offers(&helper(), &[], "set", 40);
        assert_eq!(titles(&rows), ["/settings", "/setup"]);
        assert_eq!(rows[0].badge(), None);
        assert_eq!(rows[0].note(), "Not available in a Thread");
        // What the agent says it has, it runs itself: its screen's command of the same name is not listed beside it.
        let rows = offers(&omp(), &[], "mcp", 40);
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0], Offer::Command(_)));
        // A name that none of the three tiers has is nobody's.
        assert!(offers(&omp(), &[], "zzz", 40).is_empty());
    }

    #[test]
    fn a_command_of_the_window_with_two_names_is_offered_under_the_one_that_was_typed() {
        let rows = offers(&claude(), &[], "clear", 8);
        assert_eq!(titles(&rows), ["/clear"]);
        assert!(is_builtin(&rows[0], Builtin::New));
        assert_eq!(titles(&offers(&claude(), &[], "effort", 8)), ["/effort"]);
        assert_eq!(titles(&offers(&claude(), &[], "revert", 8)), ["/revert"]);
        assert_eq!(titles(&offers(&claude(), &[], "changes", 8)), ["/changes"]);
        // Typed the first name, or nothing: the first name.
        assert_eq!(titles(&offers(&claude(), &[], "new", 8)), ["/new"]);
        assert_eq!(titles(&offers(&claude(), &[], "th", 8)), ["/thinking", "/theme"], "and the agent's screens come after the window's");
        // The one that has just the name typed comes before those that begin with it.
        assert_eq!(titles(&offers(&claude(), &[], "mode", 8))[0], "/mode");
        assert_eq!(titles(&offers(&claude(), &[], "mod", 8))[..2], ["/model", "/mode"]);
    }

    #[test]
    fn a_command_of_the_window_that_is_said_to_the_agent_is_typed_in_full_like_one_of_the_agents() {
        let rows = offers(&claude(), &[], "compact", 8);
        assert!(is_all_typed(&rows, "/compact"), "Enter sends it, as it does a command of the agent's");
        assert!(!is_all_typed(&rows, "/comp"));
        let rows = offers(&claude(), &[], "model", 8);
        assert!(!is_all_typed(&rows, "/model"), "Enter chooses the row: the window has things to ask");
    }

    #[test]
    fn a_message_that_begins_with_a_command_of_the_window_is_run_there() {
        let t = claude();
        assert_eq!(said(&t, &[], "/model"), Said::Own(Builtin::Model, String::new()));
        assert_eq!(said(&t, &[], "/model  opus 4"), Said::Own(Builtin::Model, "opus 4".into()));
        assert_eq!(said(&t, &[], "  /Clear "), Said::Own(Builtin::New, String::new()));
        assert_eq!(said(&t, &[], "/revert"), Said::Own(Builtin::Undo, String::new()));
        assert_eq!(said(&t, &[], "/effort high"), Said::Own(Builtin::Thinking, "high".into()));
        assert_eq!(said(&t, &[], "/plan"), Said::Own(Builtin::Plan, String::new()));
        // Words for the agent are the agent's, as they were typed.
        for text in ["hello", "", "/", "/usr/bin/env x", "/review", "/review the diff", "/nothing-of-ours", "look at /model", "/model\nand then use opus"] {
            assert_eq!(said(&t, &[], text), Said::Agent, "{text:?}");
        }
        // Compact is done by the agent, which is told in words.
        assert_eq!(said(&t, &[], "/compact keep the tests"), Said::Agent);
        assert_eq!(said(&omp(), &[], "/fast on"), Said::Agent, "omp says it has fast, and takes words after it");
    }

    #[test]
    fn a_command_of_the_agents_screen_that_is_typed_is_never_said_to_the_model() {
        // `/settings` was a command of this kind until omp's settings became a sheet of the window (b289, build66 o6): it opens that sheet now.
        assert_eq!(said(&omp(), &[], "/settings"), Said::Sheet(Sheet::Settings, String::new()));
        // Mended to the new fact: `/login` was a command of this kind until omp's RPC could sign in (`login`, `get_login_providers`). In a Thread of omp it opens the window of
        // the providers now, and the words after it are what that window is searched for; another agent's `/login` is still the screen of its terminal.
        assert_eq!(said(&omp(), &[], "/Login now"), Said::Sheet(Sheet::Login, "now".to_string()));
        assert_eq!(said(&dsh(), &[], "/login"), Said::Away("login"));
        assert_eq!(said(&dsh(), &[], "/theme"), Said::Away("theme"));
        // What the agent says it has is its own, and so is a skill of that name: it is the user's.
        assert_eq!(said(&omp(), &[], "/mcp list"), Said::Agent);
        let skill = Skill { name: "tree".into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false };
        assert_eq!(said(&claude(), &[skill], "/tree"), Said::Agent);
    }

    #[test]
    fn a_command_of_the_window_that_cannot_run_says_why() {
        let why = |talk: &Talk, text: &str| match said(talk, &[], text) {
            Said::Cannot(words) => words,
            other => panic!("{text}: {other:?}"),
        };
        assert!(why(&claude(), "/fast").contains("fast"), "no fast mode in this thread");
        let fresh = Talk { last_user: None, ..claude() };
        assert!(why(&fresh, "/fork").contains("message"), "{}", why(&fresh, "/fork"));
        assert!(why(&fresh, "/undo").contains("message"));
        assert!(why(&helper(), "/new").contains("Helper"), "{}", why(&helper(), "/new"));
        assert!(why(&helper(), "/fork").contains("Helper"), "{}", why(&helper(), "/fork"));
        assert!(why(&helper(), "/thinking").contains("Helper"));
        assert!(why(&Talk { ready: false, ..claude() }, "/model").contains("ready"));
    }

    #[test]
    fn what_is_typed_after_a_command_that_lists_values_is_completed() {
        let word = |typed: &str, range: Range<usize>| Word { kind: Kind::Argument, range, typed: typed.into() };
        assert_eq!(argument_at("/model ", 7), Some((Builtin::Model, word("", 7..7))));
        assert_eq!(argument_at("/model opu", 10), Some((Builtin::Model, word("opu", 7..10))));
        assert_eq!(argument_at("/Effort  hi", 11), Some((Builtin::Thinking, word("hi", 9..11))));
        assert_eq!(argument_at("/mode pl", 8).map(|(which, _)| which), Some(Builtin::Mode));
        // The caret is not at the end, the command lists nothing, or it is not the first word.
        assert_eq!(argument_at("/model opu", 8), None);
        assert_eq!(argument_at("/compact x", 10), None);
        assert_eq!(argument_at("/fast ", 6), None);
        assert_eq!(argument_at("/modelx y", 9), None);
        assert_eq!(argument_at("say /model x", 12), None);
        assert_eq!(argument_at("/model a\nb", 10), None);
        assert_eq!(argument_at("/model", 6), None);
    }

    #[test]
    fn a_command_that_lists_values_lists_those_of_the_setting_it_is_for() {
        let t = claude();
        let all = picks(&t, Builtin::Model, "");
        let names: Vec<_> = all.iter().map(|pick| pick.title.as_str()).collect();
        assert_eq!(names, ["Claude Sonnet 4.5", "Claude Opus 4.1", "Claude Haiku 4.5", "Low", "Medium", "High"], "the models, then how much it thinks");
        assert_eq!((all[0].id.as_str(), all[0].value.as_str(), all[0].current), ("model", "sonnet", true));
        assert_eq!((all[5].id.as_str(), all[5].value.as_str(), all[5].current, all[5].note.as_str()), ("effort", "high", true, "Thinking"));
        // Once something is typed, the models that have all its words.
        let values = |typed: &str| picks(&t, Builtin::Model, typed).into_iter().map(|pick| pick.value).collect::<Vec<_>>();
        assert_eq!(values("OPUS"), ["opus"]);
        assert_eq!(values("claude 4.5"), ["sonnet", "haiku"]);
        assert!(values("gpt").is_empty());
        let thinking: Vec<_> = picks(&t, Builtin::Thinking, "").into_iter().map(|pick| pick.title).collect();
        assert_eq!(thinking, ["Low", "Medium", "High"]);
        let modes: Vec<_> = picks(&t, Builtin::Mode, "pl").into_iter().map(|pick| (pick.id, pick.value)).collect();
        assert_eq!(modes, [("mode".to_string(), "plan".to_string())]);
        assert!(picks(&t, Builtin::Plan, "").is_empty(), "what lists nothing lists nothing");
        assert!(picks(&dsh(), Builtin::Thinking, "").is_empty(), "no levels, no rows");
        // A row of the menu says what it is a value of, where it is current.
        assert_eq!(Offer::Pick(all[0].clone()).badge(), Some("Current"));
        assert_eq!(Offer::Pick(all[1].clone()).badge(), None);
    }

    #[test]
    fn a_key_for_a_command_that_the_thread_cannot_run_says_what_the_typed_command_says() {
        let with_both = claude();
        for which in [Builtin::Thinking, Builtin::Mode] {
            assert_eq!(refused_by_key(which, &with_both), None, "{which:?}: this agent lists it, so its key has somewhere to go");
        }
        // No levels but a mode: the level key is refused with the words of `/thinking`, and the mode key is not.
        let no_levels = talk("Claude", vec![models(), modes()], Vec::new());
        assert_eq!(refused_by_key(Builtin::Thinking, &no_levels), Some(cannot(Builtin::Thinking, &no_levels)));
        assert_eq!(refused_by_key(Builtin::Mode, &no_levels), None);
        // No settings at all: both are refused, each in the words of its own command, and the words say that there is none.
        let bare = talk("Plain", Vec::new(), Vec::new());
        let thinking = refused_by_key(Builtin::Thinking, &bare).expect("a Thread with no levels says so");
        let mode = refused_by_key(Builtin::Mode, &bare).expect("a Thread with no mode says so");
        assert_eq!((thinking.as_str(), mode.as_str()), ("Plain has no thinking level to set.", "Plain has no mode to change."));
        // A Thread that is not ready has none to run anything in: the key says that and not that the agent lacks the command.
        let waiting = Talk { ready: false, ..claude() };
        assert_eq!(refused_by_key(Builtin::Mode, &waiting).as_deref(), Some("The Thread is not ready yet."));
    }

    #[test]
    fn a_name_that_fits_one_row_chooses_it() {
        let t = claude();
        let found = picks(&t, Builtin::Model, "opus");
        assert_eq!(pick_one(&found, "opus").map(|pick| pick.value.as_str()), Some("opus"));
        let found = picks(&t, Builtin::Model, "claude");
        assert_eq!(pick_one(&found, "claude"), None, "three fit it");
        assert_eq!(pick_one(&found, ""), None);
        assert_eq!(pick_one(&[], "x"), None);
        // One that is just what was typed is chosen though another has it too.
        let t = talk("Claude", vec![setting("model", "model", "a", &[("a", "GPT 5"), ("b", "GPT 5 mini")])], vec![]);
        let found = picks(&t, Builtin::Model, "gpt 5");
        assert_eq!(found.len(), 2);
        assert_eq!(pick_one(&found, "GPT 5").map(|pick| pick.value.as_str()), Some("a"));
        assert_eq!(pick_one(&found, "b").map(|pick| pick.value.as_str()), Some("b"), "or by its value");
    }

    #[test]
    fn plan_mode_is_found_in_the_agents_mode_or_in_codexs_collaboration_mode() {
        let plan = plan_switch(&footer_of(&claude())).expect("a mode with a plan");
        assert_eq!((plan.id.as_str(), plan.to.as_str(), plan.back.as_str(), plan.on), ("mode", "plan", "default", false));
        let on = talk("Claude", vec![setting("mode", "mode", "plan", &[("default", "Default"), ("plan", "Plan")])], vec![]);
        assert!(plan_switch(&footer_of(&on)).expect("on").on);
        let cursor = talk("Cursor Agent", vec![setting("mode", "mode", "agent", &[("agent", "Agent"), ("plan", "Plan"), ("ask", "Ask")])], vec![]);
        assert_eq!(plan_switch(&footer_of(&cursor)).map(|switch| switch.back), Some("agent".to_string()));
        let codex = talk("Codex", vec![setting("collaboration_mode", "", "default", &[("default", "Default"), ("plan", "Plan")])], vec![]);
        let plan = plan_switch(&footer_of(&codex)).expect("codex's own");
        assert_eq!((plan.id.as_str(), plan.to.as_str(), plan.back.as_str(), plan.on), ("collaboration_mode", "plan", "default", false));
        assert_eq!(plan_switch(&footer_of(&talk("dsh", vec![models()], vec![]))), None);
    }

    #[test]
    fn fast_mode_is_found_in_a_switch_that_is_called_fast() {
        let codex = talk("Codex", vec![setting("fast-mode", "", "false", &[("true", "On"), ("false", "Off")])], vec![]);
        let fast = fast_switch(&footer_of(&codex)).expect("codex's");
        assert_eq!((fast.id.as_str(), fast.on_value.as_str(), fast.off_value.as_str(), fast.on), ("fast-mode", "true", "false", false));
        let cursor = talk("Cursor Agent", vec![setting("fast_mode", "", "true", &[("true", "On"), ("false", "Off")])], vec![]);
        assert!(fast_switch(&footer_of(&cursor)).expect("cursor's").on);
        // A switch with another name is not fast mode, and an agent with none has none.
        let other = talk("Codex", vec![setting("web-search", "", "true", &[("true", "On"), ("false", "Off")])], vec![]);
        assert_eq!(fast_switch(&footer_of(&other)), None);
        assert_eq!(fast_switch(&footer_of(&claude())), None);
    }

    #[test]
    fn every_command_of_the_agents_screen_goes_to_its_terminal_today() {
        for product in [Some(Product::Omp), Some(Product::Claude), None] {
            assert_eq!(tier3_action(product, "settings"), Tier3Action::OpenTerminal);
            // Mended to the new fact: omp's RPC signs in, so the row of `/login` in a Thread of omp is the window of the providers; every other agent's is its terminal's.
            let login = if product == Some(Product::Omp) { Tier3Action::Sheet(Sheet::Login) } else { Tier3Action::OpenTerminal };
            assert_eq!(tier3_action(product, "login"), login);
        }
    }

    #[test]
    fn the_words_for_a_command_of_the_agents_screen_say_where_it_is() {
        assert_eq!(
            away_words("omp", "settings", true),
            "/settings is a screen of omp's terminal: type /settings and pick Open omp's Terminal, or use Show Terminal."
        );
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(away_words("dsh", "settings", false), "/settings is not available in a Thread with dsh.");
        assert_eq!(away_words("", "settings", false), "/settings is not available in a Thread.");
    }

    #[test]
    fn a_talk_is_what_the_log_says_of_the_thread() {
        let mut log = ChatLog { who: "omp".into(), ready: true, settings: vec![models()], commands: vec![command("mcp", "", None)], ..ChatLog::default() };
        log.items = vec![
            Item::User { text: "first".into(), queued: false, files: Vec::new() },
            Item::Said("answer".into()),
            Item::User { text: "second".into(), queued: false, files: Vec::new() },
            Item::User { text: "waits its turn".into(), queued: true, files: Vec::new() },
        ]
        .into();
        let talk = Talk::of(&log, true);
        assert_eq!((talk.who.as_str(), talk.ready, talk.working), ("omp", true, false));
        assert_eq!(talk.last_user, Some(2), "a message that waits its turn is not one that the agent has taken");
        assert_eq!((talk.settings.len(), talk.commands.len()), (1, 1));
        assert_eq!(Talk::of(&ChatLog::default(), true).last_user, None);
        // omp has its screen wherever its program is, on another computer too: only dsh's is looked for in a folder.
        assert!(talk.screen && Talk::of(&log, false).screen);
        assert!(!Talk::of(&ChatLog { who: "Helper".into(), ..ChatLog::default() }, true).screen, "an agent that Cursio does not know has none");
    }
}
