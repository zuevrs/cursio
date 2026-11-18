//! The notes of the card of an update (`whats_new_notes`, b1584): which versions lie between what ran last and what runs now, which lines are picked from them, how a line is made plain
//! and cut, and the real file of this tree, whose versions are held to the lines that the card is written from.

use super::*;

/// A changelog of the shape of the real one, with a heading that is no version, a version that has short lines and one that has not.
const FIXTURE: &str = "\
# Changelog

Words before the first version.

## Unreleased

### Thread

- Not a version yet.

## 0.1.0-alpha.4 - 2026-11-12

### In short

- Windows: a first build for Windows 10 and 11
- A new tab is a page of tiles
- Review asks another agent to read it.

### Windows

- A zip that is not signed.

### Thread

- An agent's own screen starts with the model. The rest is for the page.

## 0.1.0-alpha.3 - 2026-11-07

### Thread

- After a turn that changed files, a quiet line offers `Commit`, then `Push`. A second sentence.
- Another line of the Thread.

### Terminal

- A path in the output is a **link** while ⌘ is held; see [the guide](https://example.org/guide) for more.

## 0.1.0-alpha.2 - 2026-10-30

### In short

- One line of alpha 2
- A second line of alpha 2
";

const ALPHA_3_THREAD: &str = "After a turn that changed files, a quiet line offers Commit, then Push";
const ALPHA_3_TERMINAL: &str = "A path in the output is a link while ⌘ is held; see the guide for more";

#[test]
fn a_version_that_has_short_lines_gives_them_and_a_pc_line_is_told_on_a_pc_only() {
    let mac = since(FIXTURE, "0.1.0-alpha.3", "0.1.0-alpha.4", false);
    assert_eq!(mac, ["A new tab is a page of tiles", "Review asks another agent to read it"], "the line that begins with Windows is left out, and a full stop at the end of a line is not kept");
    let pc = since(FIXTURE, "0.1.0-alpha.3", "0.1.0-alpha.4", true);
    assert_eq!(pc, ["Windows: a first build for Windows 10 and 11", "A new tab is a page of tiles", "Review asks another agent to read it"]);
}

#[test]
fn a_version_with_no_short_lines_is_read_from_the_first_line_of_each_area_and_its_first_sentence() {
    let notes = since(FIXTURE, "0.1.0-alpha.2", "0.1.0-alpha.3", false);
    assert_eq!(notes, [ALPHA_3_THREAD, ALPHA_3_TERMINAL], "one line for each area, the first, in plain words, to its first sentence");
}

#[test]
fn several_versions_give_a_line_at_a_time_each_and_are_shown_newest_first_and_no_more_than_the_card_holds() {
    let notes = since(FIXTURE, "0.1.0-alpha.1", "0.1.0-alpha.4", false);
    assert_eq!(notes.len(), MOST_NOTES);
    assert_eq!(notes, ["A new tab is a page of tiles", ALPHA_3_THREAD, "One line of alpha 2"], "the first line of each version, the newest first on the card");
    // With one place more, the second line of the newest version is the next to come (the file's own order is kept inside a version).
    let two = since(FIXTURE, "0.1.0-alpha.2", "0.1.0-alpha.4", false);
    assert_eq!(two, ["A new tab is a page of tiles", "Review asks another agent to read it", ALPHA_3_THREAD], "a line at a time from each, so the older version is not forgotten");
}

#[test]
fn what_runs_now_is_the_last_version_told_and_a_version_after_it_is_not() {
    let notes = since(FIXTURE, "0.1.0-alpha.1", "0.1.0-alpha.2", false);
    assert_eq!(notes, ["One line of alpha 2", "A second line of alpha 2"], "a changelog that is ahead of the program tells nothing of what the program does not have");
}

#[test]
fn no_version_between_is_no_notes() {
    for (before, running) in [
        ("0.1.0-alpha.4", "0.1.0-alpha.4"),
        ("0.1.0-alpha.4", "0.1.0-alpha.3"),
        ("garbage", "0.1.0-alpha.4"),
        ("", "0.1.0-alpha.4"),
        ("0.1.0-alpha.3", "not a version"),
        ("0.1.0-alpha.4", "0.1.0-alpha.5"),
    ] {
        assert_eq!(since(FIXTURE, before, running, true), Vec::<String>::new(), "ran last {before:?}, runs now {running:?}");
    }
    assert_eq!(since("", "0.1.0-alpha.1", "0.1.0-alpha.4", true), Vec::<String>::new(), "an empty file");
    assert_eq!(since("no headings at all\n- a line\n", "0.1.0-alpha.1", "0.1.0-alpha.4", true), Vec::<String>::new(), "a file with no version");
}

#[test]
fn a_line_that_is_cut_in_two_in_the_file_is_one_note() {
    let file = "## 0.1.0-alpha.9 - 2026-12-01\n\n### In short\n\n- A line that the file\n  goes on with here\n- The next one\n";
    assert_eq!(since(file, "0.1.0-alpha.8", "0.1.0-alpha.9", false), ["A line that the file goes on with here", "The next one"]);
}

#[test]
fn a_line_is_plain_words_in_one_sentence() {
    assert_eq!(plain("The `Agent` row of the **model** menu,   and [a page](https://example.org/x) of it"), "The Agent row of the model menu, and a page of it");
    assert_eq!(plain("a [broken link and no end"), "a [broken link and no end", "a bracket that opens nothing is left alone");
    assert_eq!(first_sentence("It starts here. And ends there."), "It starts here");
    assert_eq!(first_sentence("Version 0.1.0 of the app. Next"), "Version 0.1.0 of the app");
    assert_eq!(first_sentence("one sentence with no end."), "one sentence with no end");
    assert_eq!(first_sentence("e.g. a thing. then more"), "e.g. a thing. then more", "a full stop before a small letter is not the end of a sentence");
    assert_eq!(shorten("`Review with…` asks   another agent. A second sentence."), "Review with… asks another agent");
}

#[test]
fn a_long_note_is_cut_at_a_whole_word_with_a_mark_and_never_through_a_cluster() {
    let long = "An agent's own screen starts with the model, the effort and the mode that the Thread had, where the agent's own help names a flag for each of them";
    let note = cut(long, MOST_LETTERS);
    assert!(note.ends_with('\u{2026}') && graphemes::clusters(&note).count() <= MOST_LETTERS, "{note}");
    let before_mark = note.trim_end_matches('\u{2026}');
    assert!(long.starts_with(before_mark) && !long[before_mark.len()..].starts_with(char::is_alphanumeric), "the cut is between two words: {note}");
    assert_eq!(cut("A short one", MOST_LETTERS), "A short one");
    let exact = "x".repeat(MOST_LETTERS);
    assert_eq!(cut(&exact, MOST_LETTERS), exact, "the size that fits is left whole");
    // A word longer than a note has no space to cut at: it is cut as it is, to the size.
    let unbroken = "u".repeat(300);
    assert_eq!(graphemes::clusters(&cut(&unbroken, MOST_LETTERS)).count(), MOST_LETTERS);
    // Hostile: a family of emoji, a flag and a letter with its accents are never torn.
    for piece in ["\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}", "\u{1F1F8}\u{1F1EA}", "e\u{301}\u{302}"] {
        let text = format!("{} end", format!("{piece} ").repeat(80));
        let note = cut(&text, MOST_LETTERS);
        assert!(graphemes::clusters(&note).count() <= MOST_LETTERS, "{note}");
        assert!(note.trim_end_matches('\u{2026}').split(' ').filter(|word| !word.is_empty()).all(|word| word == piece), "whole pieces only: {note}");
    }
}

#[test]
fn the_real_file_gives_the_card_notes_that_are_plain_and_of_a_size_to_read() {
    for windows in [false, true] {
        let notes = since(CHANGELOG, "0.1.0-alpha.3", "0.1.0-alpha.4", windows);
        assert!(!notes.is_empty() && notes.len() <= MOST_NOTES, "{windows}: {notes:?}");
        for note in &notes {
            assert!(graphemes::clusters(note).count() <= MOST_LETTERS, "{note}");
            assert!(!note.contains(['`', '\n', '*']) && note == note.trim() && !note.ends_with('.'), "{note:?}");
        }
        assert_eq!(notes.iter().any(|note| note.starts_with("Windows")), windows, "{notes:?}");
    }
    // From the first alpha to the newest, every version has a say, and the card is not longer for it.
    let all = since(CHANGELOG, "0.1.0-alpha.1", "0.1.0-alpha.4", false);
    assert_eq!(all.len(), MOST_NOTES, "{all:?}");
}

#[test]
fn every_version_of_the_file_after_the_first_alpha_begins_with_its_short_lines() {
    let mut told = 0;
    for release in releases(CHANGELOG).iter().filter(|release| is_version(release.version) && is_newer("0.1.0-alpha.1", release.version)) {
        assert_eq!(release.areas.first().map(|(name, _)| *name), Some("In short"), "{}: the first area is `In short`", release.version);
        let lines = &release.areas[0].1;
        assert!((1..=4).contains(&lines.len()), "{}: `In short` has {} lines, and one to four are asked", release.version, lines.len());
        for line in lines {
            let note = plain(line);
            assert!(graphemes::clusters(&note).count() <= MOST_LETTERS, "{}: {note:?} is more than {MOST_LETTERS} letters", release.version);
            assert!(!note.ends_with('.') && !note.contains('\n'), "{}: {note:?} is one line with no full stop", release.version);
        }
        told += 1;
    }
    assert!(told >= 3, "{told} versions were read: the file, or the way it is read, has changed");
}
