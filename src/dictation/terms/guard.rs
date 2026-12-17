//! The pieces of a phrase that was heard, and which of them a correction never touches: a path, an address, a flag, a variable, code, a mention, a
//! number with its point. A phrase is cut at its blanks; what lies between two blanks is one piece, and a piece that looks like any of those is
//! guarded: it takes no part in a match, so nothing is changed in it and nothing is changed across it.
//!
//! The rule is wide on purpose. A piece that is guarded and was only prose costs one correction that is not made; a piece that was a path and was
//! changed is a command or a file that is not what its person said.

use crate::config::voice_terms::spans_of;
use crate::fold;

/// What lies between two blanks of a phrase.
pub(super) struct Piece {
    /// The words in it, as byte ranges of the phrase: runs of letters and digits.
    pub words: Vec<(usize, usize)>,
    /// The same words in the one small form.
    pub folded: Vec<String>,
    /// Whether the piece begins with its first word: nothing before it, no quote and no bracket.
    pub bare_start: bool,
    /// Whether the piece ends with its last word: no comma, stop, quote or bracket after it.
    pub bare_end: bool,
    /// Whether no match may reach it.
    pub guarded: bool,
}

/// The marks that no prose has in it and that a path, an address, a command, a variable or a line of code does: a piece with one anywhere is guarded.
const NOT_PROSE: [char; 21] = ['`', '$', '%', '@', '#', '\\', '/', '<', '>', '{', '}', '[', ']', '|', '&', '*', '^', '=', '+', '~', '_'];

/// The marks that end a sentence or a clause, or close a bracket, and that code has between its words: they are prose at the edge of a piece (`Cursio.`,
/// `(Cursio)`) and a name of a file, a call or a key inside it (`main.rs`, `f(x)`, `key:value`).
const NOT_INSIDE: [char; 5] = ['.', ':', ';', '(', ')'];

/// Whether the text of one piece is a path, an address, a flag, code or a variable.
fn looks_like_code(text: &str, words: &[(usize, usize)]) -> bool {
    if text.chars().any(|ch| NOT_PROSE.contains(&ch)) {
        return true;
    }
    // A flag: `--force`, `-rf`.
    let mut chars = text.chars();
    if chars.next() == Some('-') && chars.next().is_some_and(|next| next == '-' || next.is_alphanumeric()) {
        return true;
    }
    match (words.first(), words.last()) {
        (Some(first), Some(last)) => text[first.0..last.1].contains(NOT_INSIDE),
        _ => false,
    }
}

/// The pieces of `phrase`, in order, each with its words and whether it is guarded.
pub(super) fn pieces(phrase: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    // Between two backticks everything is code, whatever the pieces look like.
    let mut inside_ticks = false;
    let mut began: Option<usize> = None;
    for (at, ch) in phrase.char_indices().chain(std::iter::once((phrase.len(), ' '))) {
        match (ch.is_whitespace(), began) {
            (false, None) => began = Some(at),
            (true, Some(from)) => {
                began = None;
                let text = &phrase[from..at];
                let words: Vec<(usize, usize)> = spans_of(text).into_iter().map(|(first, last)| (from + first, from + last)).collect();
                let folded = words.iter().map(|(first, last)| fold::lower(&phrase[*first..*last])).collect();
                let ticks = text.matches('`').count();
                let guarded = inside_ticks || ticks > 0 || looks_like_code(text, &words.iter().map(|(first, last)| (first - from, last - from)).collect::<Vec<_>>());
                if ticks % 2 == 1 {
                    inside_ticks = !inside_ticks;
                }
                pieces.push(Piece {
                    bare_start: words.first().is_some_and(|(first, _)| *first == from),
                    bare_end: words.last().is_some_and(|(_, last)| *last == at),
                    words,
                    folded,
                    guarded,
                });
            }
            _ => {}
        }
    }
    pieces
}
