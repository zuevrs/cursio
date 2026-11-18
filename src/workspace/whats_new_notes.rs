//! The short list of what changed that the card of an update carries (b1584; Rex tells what an update brought and Tern opens the notes since the version a person last ran): the
//! notes of the versions between the one that ran last and the one that runs now, picked from the file `CHANGELOG.md` that the build carries, so that a window needs no network, no
//! page and no release body to say them. The page of the whole version stays one press away (`What's new`).
//!
//! The file says each version once, newest first (`## 0.1.0-alpha.4 - 2026-11-12`), with areas under it (`### Thread`) and one line for each thing that a person gets. A version
//! may begin with the area `In short`: its lines are the notes of that version, written to be read in a card, one short sentence each (`release/` says to write them at a release, and
//! a test holds every version since alpha 2 to them). A version that has none is read from its areas, the first line of each cut to its first sentence and to `MOST_LETTERS`, so a
//! release that forgot them still says something true. A line that begins with `Windows` is told on Windows only, and so is the area `Windows` (its lines say what a PC gets).
//!
//! With several versions between, the notes are taken a line at a time from each, the newest first, until the card has `MOST_NOTES`, and are shown newest first.

use crate::graphemes;
use crate::update_version::{is_newer, is_version};
use std::cmp::Ordering;

/// The changelog of this build: the file at the top of the tree, carried by the program.
pub(super) const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

/// How many notes the card carries: the card is a corner of the window, not a page.
pub(super) const MOST_NOTES: usize = 3;

/// How many letters a note may have: the card is 320 points wide, a line of its words holds about 44 letters, and a note takes two lines or three.
pub(super) const MOST_LETTERS: usize = 90;

/// Whether an area of the file is the one whose lines are written for the card. It is a name that the file uses and no text of the window, so it is compared and not kept as a text.
fn is_in_short(area: &str) -> bool {
    area == "In short"
}

/// Whether an area of the file says what a PC gets.
fn is_windows(area: &str) -> bool {
    area == "Windows"
}

/// Whether a line of the file is told on Windows only: it begins with the word.
fn windows_only(line: &str) -> bool {
    line.starts_with("Windows")
}

/// One version of the file: its areas, each with the lines that are kept of it (every line of `In short`, the first line of any other area).
struct Release<'a> {
    version: &'a str,
    areas: Vec<(&'a str, Vec<String>)>,
}

/// The versions of a changelog, in the order of the file. A heading that is no version (`## Unreleased`) is read and left to `since`, which keeps only versions.
fn releases(changelog: &str) -> Vec<Release<'_>> {
    let mut releases: Vec<Release<'_>> = Vec::new();
    // Whether an indented line goes on from the line that was read last (a line of a list that was cut in two).
    let mut going_on = false;
    for line in changelog.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            releases.push(Release { version: heading.split_whitespace().next().unwrap_or(""), areas: Vec::new() });
            going_on = false;
        } else if let Some(name) = line.strip_prefix("### ") {
            if let Some(release) = releases.last_mut() {
                release.areas.push((name.trim(), Vec::new()));
            }
            going_on = false;
        } else if let Some(text) = line.strip_prefix("- ") {
            going_on = false;
            if let Some((name, lines)) = releases.last_mut().and_then(|release| release.areas.last_mut())
                && (is_in_short(name) || lines.is_empty())
            {
                lines.push(text.trim().to_string());
                going_on = true;
            }
        } else if going_on && line.starts_with("  ") && !line.trim().is_empty() {
            if let Some(last) = releases.last_mut().and_then(|release| release.areas.last_mut()).and_then(|(_, lines)| lines.last_mut()) {
                last.push(' ');
                last.push_str(line.trim());
            }
        } else {
            going_on = false;
        }
    }
    releases
}

/// The notes of the versions after `before`, up to and including `running`, on a window that is on Windows or not: at most `MOST_NOTES`, newest version first, each a plain line
/// of at most `MOST_LETTERS` letters. None when no version lies between (the same version, a downgrade, a text that is no version) or the file has none of them.
pub(super) fn since(changelog: &str, before: &str, running: &str, windows: bool) -> Vec<String> {
    // A text that is no version has nothing before it and nothing after it (`update_version::is_newer`), so the versions between would be all of them.
    if !is_version(before) || !is_version(running) {
        return Vec::new();
    }
    let mut releases: Vec<Release<'_>> =
        releases(changelog).into_iter().filter(|release| is_version(release.version) && is_newer(before, release.version) && !is_newer(running, release.version)).collect();
    releases.sort_by(|a, b| {
        if is_newer(b.version, a.version) {
            Ordering::Less
        } else if is_newer(a.version, b.version) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let lines: Vec<Vec<String>> = releases.iter().map(|release| notes_of(release, windows)).collect();
    // A line at a time from each version, the newest first, until the card is full.
    let mut picks: Vec<(usize, usize)> = Vec::new();
    for round in 0..MOST_NOTES {
        for (version, of) in lines.iter().enumerate() {
            if picks.len() < MOST_NOTES && round < of.len() {
                picks.push((version, round));
            }
        }
    }
    // Shown by version, the newest first, and in the order of its own lines.
    picks.sort_unstable();
    picks.into_iter().map(|(version, line)| lines[version][line].clone()).collect()
}

/// The notes of one version, in the order of its file: its `In short` lines, or where it has none the first line of each of its areas.
fn notes_of(release: &Release<'_>, windows: bool) -> Vec<String> {
    let told = |note: &String| !note.is_empty() && (windows || !windows_only(note));
    let short: Vec<String> =
        release.areas.iter().filter(|(name, _)| is_in_short(name)).flat_map(|(_, lines)| lines).map(|line| cut(plain(line).trim_end_matches('.'), MOST_LETTERS)).filter(told).collect();
    if !short.is_empty() {
        return short;
    }
    release.areas.iter().filter(|(name, _)| windows || !is_windows(name)).filter_map(|(_, lines)| lines.first()).map(|line| shorten(line)).filter(told).collect()
}

/// A line of the first lines of an area, as a note: its first sentence, in plain words, cut to the size of a note.
fn shorten(line: &str) -> String {
    let text = plain(line);
    cut(first_sentence(&text), MOST_LETTERS)
}

/// The words of a line as a person reads them: no backticks and no bold, a link by its words, and one space between words.
fn plain(line: &str) -> String {
    let mut linked = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|at| open + at) else { break };
        let Some(close) = rest[mid..].find(')').map(|at| mid + at) else { break };
        linked.push_str(&rest[..open]);
        linked.push_str(&rest[open + 1..mid]);
        rest = &rest[close + 1..];
    }
    linked.push_str(rest);
    linked.replace("**", "").replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text up to the end of its first sentence: a full stop, a space and a capital letter. A text of one sentence is returned without its full stop.
fn first_sentence(text: &str) -> &str {
    let marks: Vec<(usize, char)> = text.char_indices().collect();
    for three in marks.windows(3) {
        if three[0].1 == '.' && three[1].1 == ' ' && three[2].1.is_uppercase() {
            return &text[..three[0].0];
        }
    }
    text.trim_end_matches('.')
}

/// The text as it is when it has no more than `most` letters (whole clusters, `graphemes`), else its first words, cut back to a whole word with a mark of the cut at the end.
fn cut(text: &str, most: usize) -> String {
    if graphemes::clusters(text).count() <= most {
        return text.to_string();
    }
    let head = graphemes::head(text, most.saturating_sub(1));
    let words = head.rsplit_once(' ').map_or(head, |(whole, _)| whole);
    format!("{}\u{2026}", words.trim_end_matches([',', ';', ':', '(', ' ', '-']))
}

#[cfg(test)]
#[path = "whats_new_notes_tests.rs"]
mod tests;
