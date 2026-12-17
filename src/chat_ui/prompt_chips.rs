//! The chips that stand inside the words of the field.
//!
//! A mention that was chosen from the list of an `@` (`@src/main.rs`, `@diff`, `@url:...`) is written in the field as ONE piece, which the library's text box keeps as an inline
//! token: the caret and the selection take it whole, one Backspace takes it out, and it is a step of undo of its own. The words that it stands for are the words that were
//! written before there were chips (`@src/main.rs `, with the space after it), so what the field sends is the same text; only the way it is drawn and edited is another. Words that
//! are typed whole by hand stay words. This file is pure, an offer in and a chip out, and a token back to its chip; what draws it, the x that takes it out and its tip are `view_chips.rs`.

use crate::chat_offer::{Context, GitKind, Offer};
use crate::scrollsave::SavedChip;
use gpui_kit::component::input::{InlineToken, InlineTokenSpan, InputContent};

/// What a chip stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Folder,
    Diff,
    Terminal,
    Url,
    Symbol,
    Commit,
    Branch,
    Skill,
    Command,
}

impl Kind {
    /// The word that the id of its token begins with.
    fn tag(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Diff => "diff",
            Kind::Terminal => "terminal",
            Kind::Url => "url",
            Kind::Symbol => "symbol",
            Kind::Commit => "commit",
            Kind::Branch => "branch",
            Kind::Skill => "skill",
            Kind::Command => "command",
        }
    }

    fn of_tag(tag: &str) -> Option<Kind> {
        [Kind::File, Kind::Folder, Kind::Diff, Kind::Terminal, Kind::Url, Kind::Symbol, Kind::Commit, Kind::Branch, Kind::Skill, Kind::Command].into_iter().find(|kind| kind.tag() == tag)
    }
}

/// A chip: what it stands for, the key that names it (a path, an address, a name), the short name that it shows, and the words that it stands for in the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chip {
    pub(crate) kind: Kind,
    key: String,
    pub(crate) label: String,
    pub(crate) text: String,
}

/// The last name of a path, with no separator after it: the separators of the system count, a path on Windows has a `\` between its names.
fn name_of(path: &str) -> &str {
    crate::os_paths::name_of(path)
}

/// What the chip of a file says: its name, and for a file of another folder of the Thread (`../web/src/main.rs`, told from the folder the agent works in: `more_files`) the name of that folder before it,
/// as the name alone could be the one of any of them. A path that goes up more than one level names no folder that can be told from the path, and is the name alone.
fn file_label(path: &str) -> String {
    let name = name_of(path);
    match path.strip_prefix("../").and_then(|rest| rest.split_once('/')) {
        Some((folder, below)) if !folder.is_empty() && folder != ".." && !below.is_empty() => format!("{folder}/{name}"),
        _ => name.to_string(),
    }
}

/// A name of a command or a skill as it is typed and shown: a slash before it; nothing for no name.
fn slash(name: &str) -> String {
    if name.is_empty() { String::new() } else { format!("/{name}") }
}

/// The chip that an offer is once it is chosen: none for what is no mention (a word that waits for its end, a value, a Thread, a command of the window's own).
pub(crate) fn chip_of(offer: &Offer) -> Option<Chip> {
    let (kind, key, label) = match offer {
        Offer::File(path) => (Kind::File, path.clone(), file_label(path)),
        Offer::Folder(path) => (Kind::Folder, path.clone(), name_of(path).to_string()),
        Offer::Context(context @ (Context::Diff | Context::BranchDiff)) => (Kind::Diff, context.word().to_string(), context.word().to_string()),
        Offer::Context(context @ Context::Terminal) => (Kind::Terminal, context.word().to_string(), context.word().to_string()),
        Offer::Url(url) => (Kind::Url, url.clone(), url.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string()),
        Offer::Symbol(symbol) => (Kind::Symbol, format!("{}:{}", symbol.path, symbol.name), symbol.name.clone()),
        Offer::Git(git) if git.kind == GitKind::Commit => (Kind::Commit, git.rev.clone(), git.name.clone()),
        Offer::Git(git) => (Kind::Branch, git.rev.clone(), git.name.clone()),
        Offer::Skill(skill) => (Kind::Skill, skill.name.clone(), slash(&skill.name)),
        Offer::Command(command) => (Kind::Command, command.name.clone(), slash(&command.name)),
        _ => return None,
    };
    let text = offer.text();
    (!label.is_empty() && !text.is_empty()).then_some(Chip { kind, key, label, text })
}

impl Chip {
    /// The piece of the field that stands for the chip: its words, named by the id that tells the chip again.
    pub(crate) fn token(&self) -> InlineToken {
        InlineToken::new(format!("{}:{}", self.kind.tag(), self.key), self.text.clone()).with_label(self.label.clone())
    }

    /// The chip that a token of the field is, when it is one of these.
    pub(crate) fn of_token(token: &InlineToken) -> Option<Chip> {
        let (tag, key) = token.id().split_once(':')?;
        Some(Chip { kind: Kind::of_tag(tag)?, key: key.to_string(), label: token.label().to_string(), text: token.text().to_string() })
    }

    /// What names it: a path, an address, a name.
    pub(crate) fn key(&self) -> &str {
        &self.key
    }
}

/// What a chip says when it is rested on, a line at a time: the words that it stands for, and what the row of its list said of it.
pub(crate) fn tip_of(offer: &Offer) -> Vec<String> {
    // A command or a skill says what its row says when it is rested on: its name, what it does and where it came from.
    let row = offer.tip_lines(false);
    if !row.is_empty() {
        return row;
    }
    let mut lines = vec![offer.text().trim_end().to_string()];
    if !matches!(offer, Offer::File(_) | Offer::Folder(_)) {
        lines.extend(Some(offer.note()).filter(|note| !note.is_empty()));
    }
    lines
}

/// The chips of a field as they are kept with its words: where each stood, what it was and the name that it showed. `moved` is how far the words went on in what is kept
/// (what waits for the agent goes in front of them).
pub(crate) fn kept(tokens: &[InlineTokenSpan], moved: usize) -> Vec<SavedChip> {
    let saved = |span: &InlineTokenSpan| SavedChip {
        start: span.range().start + moved,
        end: span.range().end + moved,
        id: span.token().id().to_string(),
        label: span.token().label().to_string(),
    };
    tokens.iter().map(saved).collect()
}

/// The words with the chips that were kept for them, for the field to take back. A chip that does not stand as it was kept (the words at its place are not the words that it stood for,
/// or it would lie over another) is left as the words that it is.
pub(crate) fn restored(text: &str, kept: &[SavedChip]) -> InputContent {
    let mut content = InputContent::new(text.to_string());
    for chip in kept {
        let Some(words) = text.get(chip.start..chip.end) else { continue };
        let token = InlineToken::new(chip.id.clone(), words.to_string()).with_label(chip.label.clone());
        if let Ok(with) = content.clone().with_token(chip.start..chip.end, token) {
            content = with;
        }
    }
    content
}
