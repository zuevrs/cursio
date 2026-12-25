//! A new assistant that begins from something that is already there: another assistant, or the words of Thread messages that a person picked. This only FILLS THE SHEET (`sheet::Fields`) that makes an
//! assistant: nothing is made or written here. The person sees every field, changes any of them and saves with Create (`sheet::save`, `Form::New`); Esc and a click away leave, and nothing was written.
//!
//! What such a sheet is filled with is a short list, and everything else is left behind because `Fields` has no place for it. From an assistant: its role, its agents and models, and the kind it is (the
//! person's own, or one Project's). NOT its name (a name is one assistant's), not the Projects it is allowed in (that is access which a person gave to IT: the new one is allowed where the person says so,
//! in the sheet), not its Threads and conversations (`binding`), nor the names it had, what it remembers, a yes it was given, its jobs, its schedules, or any key of its record that this build does
//! not know (`Assistant::other`). The new one is made with an id of its own, so what is kept under another id is not its either, and a change of either one later never reaches the other.
//!
//! From messages: ONE line of words made of the messages that were picked and of nothing else. No model is asked, no file is read and nothing is sent: the same messages give the same words, and the
//! person edits them in the field of the role before anything is made.

pub mod examples;

use super::boundary;
use super::names;
use super::record::Assistant;
use super::sheet::{Fields, Reach};
use crate::graphemes;
use std::path::{Path, PathBuf};

/// How many words a line has to have to be taken as what a person asked for; where none has, the longest line is.
const ENOUGH_WORDS: usize = 3;

/// Whether `folder` is one of the Projects that `one` is allowed in, by whatever way the folder is named: an allowance is the place that the disk named when it was made (`boundary::grant`), and a
/// folder that is not there any more is told by its words. It is access that a person gave to `one`, so nothing that begins from `one` is given it by being asked in it (`like`).
pub fn is_project_of(one: &Assistant, folder: &Path) -> bool {
    let named = boundary::grant(&one.host, folder, 0).ok();
    one.allowed.iter().any(|have| named.as_ref().is_some_and(|want| want.project == have.project) || crate::os_fs::same_place(Path::new(&have.root), folder))
}

/// The sheet of a new assistant that begins as `one` is: its role and agents and models, and whose it is. It has no name: a person gives it one. `folder` is the Project of the folder that the person is in
/// now, named as the plain `New assistant` names it, except where it is one of the Projects of `one` (`is_project_of`): that one is left out, and the person chooses.
pub fn like(one: &Assistant, folder: Option<PathBuf>) -> Fields {
    let works = one.works.as_ref();
    let folder = folder.filter(|folder| !is_project_of(one, folder));
    Fields {
        role: one.role.clone(),
        agent: one.talks.agent.clone(),
        model: one.talks.model.clone().unwrap_or_default(),
        works_agent: works.map(|seat| seat.agent.clone()).unwrap_or_default(),
        works_model: works.and_then(|seat| seat.model.clone()).unwrap_or_default(),
        ..Fields::empty(Reach::of(&one.scope), folder)
    }
}

/// The sheet of a new assistant whose role begins as the words `role` that picked messages proposed (`from_messages`). Nothing else is chosen for the person: no agent, no name.
pub fn of_role(role: &str, folder: Option<PathBuf>) -> Fields {
    Fields { role: role.to_string(), ..Fields::empty(Reach::Personal, folder) }
}

/// One message that a person picked: whether they said it themselves, and its words as they stand in the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said<'a> {
    pub person: bool,
    pub text: &'a str,
}

/// The words that the picked messages propose for a role, or none where they have no words to go by. It is what the person asked for: the first line of their own messages (of the others', where the
/// person said nothing among those picked), made plain. Of those lines the first with enough words is taken, or else the longest. A line that is longer than a role may be is cut at a word, and a secret
/// in it is hidden as it is in every report. What the sheet would refuse is never proposed.
pub fn from_messages(picked: &[Said<'_>]) -> String {
    let lines_of = |person: bool| -> Vec<String> { picked.iter().filter(|said| said.person == person).filter_map(|said| opening(said.text)).collect() };
    let mut lines = lines_of(true);
    if lines.is_empty() {
        lines = lines_of(false);
    }
    let words = |line: &String| line.split(' ').count();
    // The earliest of the longest: `max_by_key` keeps the last of equals, so the lines are walked from the end.
    let chosen = lines.iter().find(|line| words(line) >= ENOUGH_WORDS).or_else(|| lines.iter().rev().max_by_key(|line| words(line)));
    let Some(line) = chosen else { return String::new() };
    names::line(&shortened(&crate::report::redact(line)), "role", true).unwrap_or_default()
}

/// The first line of a message that says something, as plain words: lines of a block of code are not words, and the marks of Markdown at the start of a line (a heading, a quote, a bullet, a number) are not
/// either. Every run of blanks and control characters is one space.
fn opening(text: &str) -> Option<String> {
    let mut fence = None;
    // A picked Thread message can retain bare returns between lines. Empty parts of CRLF are skipped below.
    for raw in text.split(['\r', '\n']) {
        let mut body = raw.trim();
        let mut quotes = 0;
        while let Some(rest) = body.strip_prefix('>') {
            body = rest.trim_start();
            quotes += 1;
        }
        // A shorter fence or another marker may be part of the example itself.
        // Neither it nor a line with trailing code ends the example.
        if let Some((marker, width, depth)) = fence {
            if quotes == depth && body.len() >= width && body.trim_start_matches(marker).is_empty() {
                fence = None;
            }
            continue;
        }
        let line = unmarked(body);
        if let Some(marker @ ('`' | '~')) = line.chars().next() {
            let rest = line.trim_start_matches(marker);
            let width = line.len() - rest.len();
            if width >= 3 && (marker != '`' || !rest.contains('`')) {
                fence = Some((marker, width, quotes));
                continue;
            }
        }
        let plain = line.split(|c: char| c.is_whitespace() || c.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        if !plain.is_empty() {
            return Some(plain);
        }
    }
    None
}

/// `line` without the marks of Markdown that begin it, as many as there are: `## `, `> `, `- `, `* `, `+ ` and `12. ` or `12) `. A star or a dash that is not followed by a blank is part of a word.
fn unmarked(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        let hashes = rest.trim_start_matches('#');
        let next = if let Some(after) = rest.strip_prefix('>') {
            after
        } else if hashes.len() < rest.len() && hashes.starts_with([' ', '\t']) {
            hashes
        } else if let Some(after) = ['-', '*', '+'].iter().find_map(|mark| rest.strip_prefix(*mark)).filter(|after| after.starts_with([' ', '\t'])) {
            after
        } else if let Some(after) = numbered(rest) {
            after
        } else {
            return rest;
        };
        rest = next.trim_start();
    }
}

/// What follows `12. ` or `12) ` at the start of `line`, where a line begins so.
fn numbered(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let after = line.get(digits..).filter(|_| (1..=3).contains(&digits))?;
    after.strip_prefix(['.', ')']).filter(|after| after.starts_with([' ', '\t']))
}

/// `line` as a role that fits: all of it where it has no more letters than a role may, or else its first words, with `\u{2026}` where they end, so that the cut is seen.
fn shortened(line: &str) -> String {
    if graphemes::clusters(line).count() <= names::MOST_WORD {
        return line.to_string();
    }
    let head = graphemes::head(line, names::MOST_WORD - 1);
    // At the end of a word where there is one to end at: a cut that falls just after a word keeps it.
    let whole = line[head.len()..].starts_with(' ');
    let head = match head.rfind(' ') {
        Some(at) if !whole && at > 0 => &head[..at],
        _ => head,
    };
    format!("{}\u{2026}", head.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '-')))
}
