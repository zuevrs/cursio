//! What omp 19.1.0 says when the Bun that runs it is older than the one it needs, and how a Thread reads it.
//!
//! omp is a program that Bun runs. From 19.1.0 it looks at the version of Bun first and, with an older one, ends at once with ONE line on its error output (read in its README, not run):
//! `error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade`. Before this, a person who upgraded omp from 19.0.0 met a bare end of the program, and the Thread said the
//! first thing that it printed, in omp's words. The line has three facts in it, and the Thread says those: the least version, the one that was found, and the way (the command that the line gives).

/// What the line says of the Bun that runs the agent: the least version that it needs, the version that was found, and the command that the line gives as the way to a newer one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TooOld {
    pub(crate) minimum: String,
    pub(crate) found: String,
    pub(crate) command: String,
}

/// The way to a newer Bun that is Bun's own, said where the line gives none, or gives a way that is no plain command.
const BUN_UPGRADE: &str = "bun upgrade";

/// The most letters of a way that is repeated: a command is short, and the line is an agent's.
const MOST_WAY: usize = 80;

/// What `line` says of a Bun that is too old, when it is the line of an agent that says so; `None` for any other line.
pub(crate) fn too_old(line: &str) -> Option<TooOld> {
    let rest = without_start(line.trim(), "error:")?.trim_start();
    let rest = without_start(rest, "Bun runtime must be >=")?.trim_start();
    let (minimum, rest) = version(rest)?;
    let rest = rest.trim_start().strip_prefix("(found")?.trim_start();
    let rest = rest.strip_prefix(['v', 'V']).unwrap_or(rest);
    let (found, rest) = version(rest)?;
    let rest = rest.trim_start().strip_prefix(')')?;
    let command = rest.split_once("Please upgrade:").map(|(_, way)| way.trim()).filter(|way| plain_command(way)).unwrap_or(BUN_UPGRADE);
    Some(TooOld { minimum: minimum.to_string(), found: found.to_string(), command: command.to_string() })
}

/// `text` without `start` at its beginning (in any case), when it begins with it.
fn without_start<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let head = text.get(..start.len())?;
    head.eq_ignore_ascii_case(start).then(|| &text[start.len()..])
}

/// The version that `text` begins with (digits and dots, and the marks of a pre-release: `1.4.4`, `1.4.0-canary.5`), and what comes after it; none where it begins with anything else.
fn version(text: &str) -> Option<(&str, &str)> {
    let end = text.find(|ch: char| ch.is_whitespace() || ch == ')').unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    let is_version = word.starts_with(|ch: char| ch.is_ascii_digit()) && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+'));
    is_version.then_some((word, rest))
}

/// Whether the way that the line gives is a command to be said as it stands: a few words of letters, digits and the marks of a package or a path, and nothing that a shell reads as more than
/// that (`;`, `|`, `&`, `$`, a quote). The line is an agent's, and what a Thread says to run is not to be made of it unread.
fn plain_command(way: &str) -> bool {
    !way.is_empty() && way.chars().count() <= MOST_WAY && way.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '.' | '@' | '/' | ':' | '='))
}
