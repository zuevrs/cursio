//! The cut in the middle (`middle`, `middle_to_fit`) that the Files panel gives a name that is wider than its row: the start of the
//! name, a mark, and the end of it with the extension, so that `report-final-version-2.pdf` is told from `report-final-draft.pdf`
//! and from a `.md`. The hostile corpus is cut at every count: nothing is torn, nothing is left over, the extension is whole.
use super::*;
use crate::testkit::hostile;
use std::cell::Cell;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
const MARK: &str = "\u{2026}";

#[test]
fn a_name_that_fits_is_kept_whole() {
    for name in ["", "a", "a.rs", "README.md", FAMILY, ".gitignore", "e\u{301}", "\u{1F1F7}\u{1F1FA}"] {
        let chars = name.chars().count();
        assert_eq!(middle(name, chars), name, "{name:?}");
        assert_eq!(middle(name, chars + 10), name, "{name:?}");
        assert_eq!(middle(name, usize::MAX), name, "{name:?}");
    }
    assert_eq!(middle("anything", 0), "", "no room is no name, not a mark");
    assert_eq!(middle("", 0), "");
}

#[test]
fn a_long_name_is_cut_in_the_middle_and_keeps_its_extension() {
    assert_eq!(middle("abcdefghijklmnopqrstuvwxyz.txt", 12), format!("abcd{MARK}xyz.txt"));
    assert_eq!(middle("report-final-version-2.pdf", 14), format!("repor{MARK}on-2.pdf"));
    // It is as long as it is allowed to be, and the type is always there.
    for most in 7..=29 {
        let cut = middle("abcdefghijklmnopqrstuvwxyz.txt", most);
        assert_eq!(cut.chars().count(), most, "{cut}");
        assert!(cut.ends_with(".txt"), "{cut}");
    }
    // Only the last extension is kept apart: what is before it is the name's, and the end of the name is shown with it.
    assert_eq!(middle("backup-of-the-whole-machine.tar.gz", 16), format!("backup{MARK}ne.tar.gz"));
}

#[test]
fn an_extension_stays_only_when_a_couple_of_letters_of_the_name_stay_with_it() {
    // `.json` is five of the five chars of room that are left after the mark: a mark and a type say nothing of the file.
    assert_eq!(middle("package-lock.json", 6), format!("pac{MARK}on"));
    assert_eq!(middle("package-lock.json", 7), format!("pac{MARK}son"));
    assert_eq!(middle("package-lock.json", 8), format!("p{MARK}k.json"));
    assert_eq!(middle("package-lock.json", 9), format!("pa{MARK}k.json"));
}

#[test]
fn a_name_that_is_only_an_extension_is_a_name() {
    // A hidden file's dot is its first letter, not the start of an extension.
    assert_eq!(middle(".gitignore", 6), format!(".gi{MARK}re"));
    assert_eq!(middle(".pdf", 3), format!(".{MARK}f"));
    assert_eq!(middle(".pdf", 1), MARK);
    // The extension of `.env.local` is `.local`, which is too much of the room to keep apart here.
    assert_eq!(middle(".env.local", 8), format!(".env{MARK}cal"));
    assert_eq!(middle(".env.local", 9), format!(".{MARK}v.local"), "with the room for it, the extension is kept");
    // A dot at the end is nothing, and so is a long tail after one.
    assert_eq!(middle("archive.", 5), format!("ar{MARK}e."));
    assert_eq!(middle("notes.version-two-final-draft", 12), format!("notes.{MARK}draft"));
    // Nothing but dots.
    assert_eq!(middle("........", 4), format!("..{MARK}."));
}

#[test]
fn a_family_and_a_letter_with_its_accents_are_whole_or_not_there() {
    let name = format!("{FAMILY}-holiday-photos-of-the-whole-family.png");
    assert_eq!(middle(&name, 20), format!("{FAMILY}-{MARK}-family.png"));
    // Five chars of the start would be half a family: the start is nothing, the mark is first, and the end has the room that the start
    // could not use (nine chars before the extension, and not the four that are its half).
    assert_eq!(middle(&name, 14), format!("{MARK}le-family.png"));
    let accents = format!("{}.rs", "e\u{301}".repeat(10));
    // Ten letters, each of two chars: six chars are left before the extension, the end asks for three and has one letter (two chars), the start
    // has the four that are left of the six, and the end is given the two that remain, which is the same one letter.
    assert_eq!(middle(&accents, 10), format!("e\u{301}e\u{301}{MARK}e\u{301}.rs"));
    let flags = format!("{}.rs", "\u{1F1F7}\u{1F1FA}".repeat(6));
    assert_eq!(middle(&flags, 9), format!("\u{1F1F7}\u{1F1FA}{MARK}\u{1F1F7}\u{1F1FA}.rs"));
}

/// The whole table, at every count: what is kept is a start and an end of the name that begin and end where a cluster does, they
/// and the mark are no more than the count, something was taken out, and the extension is whole when it was worth keeping.
#[test]
fn every_hostile_name_is_cut_whole_at_every_count() {
    let counts = (0..=40).chain([100, usize::MAX]);
    for (name, text) in hostile::texts() {
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
        let chars = text.chars().count();
        for most in counts.clone() {
            let out = middle(&text, most);
            if most == 0 {
                assert_eq!(out, "", "`{name}` at 0");
                continue;
            }
            assert!(out.chars().count() <= most, "`{name}` at {most}: {} chars", out.chars().count());
            let Some((start, end)) = kept(&text, most) else {
                assert!(chars <= most, "`{name}` at {most}: {chars} chars were not cut");
                assert_eq!(out, text, "`{name}` at {most}");
                continue;
            };
            assert!(chars > most, "`{name}` at {most}: a name that fits was cut");
            assert_eq!(out, format!("{start}{MARK}{end}"), "`{name}` at {most}");
            assert!(text.starts_with(start) && edges.contains(&start.len()), "`{name}` at {most}: {start:?} does not end where a cluster does");
            assert!(text.ends_with(end) && edges.contains(&(text.len() - end.len())), "`{name}` at {most}: {end:?} does not begin where a cluster does");
            assert!(start.chars().count() + 1 + end.chars().count() <= most, "`{name}` at {most}: {out:?} is longer than asked");
            assert!(start.len() + end.len() < text.len(), "`{name}` at {most}: nothing was taken out");
            let ext = extension(&text);
            if !ext.is_empty() && ext.chars().count() + 2 < most {
                assert!(end.ends_with(ext), "`{name}` at {most}: {out:?} lost {ext:?}");
            }
        }
    }
}

#[test]
fn a_name_of_plain_letters_uses_the_whole_count() {
    let long = "a".repeat(600);
    for text in ["The quick brown fox jumps over the lazy dog", long.as_str(), "no-extension-at-all-just-a-very-long-name-indeed"] {
        for most in 1..text.chars().count() {
            assert_eq!(middle(text, most).chars().count(), most, "{text:?} at {most}");
        }
    }
}

/// A font where a letter of the east (the kana, the han, the hangul) and an emoji take two places, and any other one.
fn width(text: &str) -> usize {
    text.chars().map(|letter| if letter as u32 >= 0x3000 { 2 } else { 1 }).sum()
}

#[test]
fn the_longest_middle_that_fits_the_room_is_the_one_shown() {
    let name = "abcdefghijklmnopqrstuvwxyz.txt";
    for room in 1..=name.len() + 2 {
        let shown = middle_to_fit(name, |text| width(text) <= room);
        assert!(width(&shown) <= room, "{room}: {shown:?}");
        // Every letter is a place, so the best that fits is the middle that has as many letters as there are places.
        assert_eq!(shown, middle(name, room), "{room}");
    }
}

#[test]
fn a_wide_name_is_cut_to_the_width_and_not_the_count() {
    let family = format!("{FAMILY}{FAMILY}-holiday.png");
    for name in ["日本語のファイルの名前がとても長い場合.txt", "abc日本語def한국어ghi.rs", family.as_str()] {
        let whole = width(name);
        for room in 1..=whole + 2 {
            let shown = middle_to_fit(name, |text| width(text) <= room);
            assert!(width(&shown) <= room, "{name:?} in {room}: {shown:?} is {} wide", width(&shown));
            assert_eq!(shown == name, whole <= room, "{name:?} in {room}: {shown:?}");
            if room >= 14 {
                assert!(shown.contains(MARK) || shown == name, "{name:?} in {room}: {shown:?}");
            }
        }
    }
}

#[test]
fn a_name_that_fits_is_asked_about_once_and_a_long_one_in_a_few_asks() {
    let asked = Cell::new(0);
    let shown = middle_to_fit("short.rs", |_| {
        asked.set(asked.get() + 1);
        true
    });
    assert_eq!((shown.as_str(), asked.get()), ("short.rs", 1));
    let long = format!("{}.rs", "x".repeat(2000));
    asked.set(0);
    let shown = middle_to_fit(&long, |text| {
        asked.set(asked.get() + 1);
        width(text) <= 40
    });
    assert_eq!(width(&shown), 40);
    assert!(shown.ends_with(".rs"));
    assert!(asked.get() <= 14, "{} asks", asked.get());
}

#[test]
fn when_not_even_the_mark_fits_the_mark_is_what_is_given() {
    assert_eq!(middle_to_fit("a-long-name.rs", |text| text.is_empty()), MARK);
    assert_eq!(middle_to_fit("a-long-name.rs", |_| false), MARK);
}
