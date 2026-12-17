//! Tests of the plain rules of a folded paste: when a text is long, what its chip is called and says, what it shows when it is rested on,
//! the file that holds it, and that a text of 20 MB is made into its chip in time. What the window does with the key is in
//! `window_tests/paste_chip.rs`.

use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use crate::testkit::scratch::Scratch;
use std::time::Instant;

/// A folder of this test's own: the user's alone, as `keep_file` wants it, and gone when the test ends, a pass or not (it is not made until
/// the test or `keep` makes it).
fn scratch(name: &str) -> Scratch {
    Scratch::new(&format!("paste-chip-{name}"))
}

/// The path of a paste in the folder where the window keeps what it made for a message, for a test that never writes it.
fn pasted(name: &str) -> String {
    context_dir().join(format!("paste-{name}.txt")).to_string_lossy().into_owned()
}

#[test]
fn a_paste_is_long_after_a_thousand_characters_and_not_before_and_bytes_are_not_characters() {
    assert!(!is_long(""));
    assert!(!is_long(&"a".repeat(MOST_CHARS - 1)));
    assert!(!is_long(&"a".repeat(MOST_CHARS)), "a thousand is not more than a thousand");
    assert!(is_long(&"a".repeat(MOST_CHARS + 1)), "a thousand and one is");
    // 600 letters of three bytes each are 1,800 bytes and 600 characters: text.
    let wide = "\u{3042}".repeat(600);
    assert_eq!(wide.len(), 1_800);
    assert!(!is_long(&wide));
    assert!(!is_long(&"\u{3042}".repeat(MOST_CHARS)));
    assert!(is_long(&"\u{3042}".repeat(MOST_CHARS + 1)));
    // A letter that is two characters' worth of bytes in the other way (a mark over a letter) counts as the characters that it is made of.
    assert!(is_long(&"e\u{301}".repeat(501)));
    // The line ends count, as the characters that they are.
    assert!(!is_long(&format!("{}\n", "a".repeat(MOST_CHARS - 1))));
    assert!(is_long(&format!("{}\n", "a".repeat(MOST_CHARS))));
    assert_eq!(MOST_CHARS, 1_000);
}

#[test]
fn the_chips_of_a_message_are_numbered_by_their_place_among_its_files() {
    assert_eq!(name_of(0), "Pasted text");
    assert_eq!(name_of(1), "Pasted text");
    assert_eq!(name_of(2), "Pasted text 2");
    assert_eq!(name_of(10), "Pasted text 10");
    let (a, b, c) = (pasted("0a1b2c3d4e5f"), pasted("111122223333"), pasted("aaaabbbbcccc"));
    let element = context_dir().join("element-3fa2b1c4d5e6.md").to_string_lossy().into_owned();
    let paths = [a.as_str(), "/work/src/main.rs", b.as_str(), element.as_str(), c.as_str()];
    assert_eq!(
        names(&paths),
        [Some("Pasted text".to_string()), None, Some("Pasted text 2".to_string()), None, Some("Pasted text 3".to_string())],
        "a file of the project and an element are not pasted text, and do not take a number"
    );
    // The first is taken off and the second is the first, as pictures are.
    assert_eq!(names(&[b.as_str(), c.as_str()]), [Some("Pasted text".to_string()), Some("Pasted text 2".to_string())]);
    // The same name outside the folder of what the window made is a file of someone's own.
    assert_eq!(names(&["/tmp/other/paste-0a1b2c3d4e5f.txt"]), [None]);
    assert_eq!(names(&[]), Vec::<Option<String>>::new());
}

#[test]
fn the_second_line_says_the_lines_and_the_size_in_the_words_of_the_other_chips() {
    let table = [
        (Some(14 * 1024), Some(312), "312 lines \u{b7} 14 KB"),
        (Some(14 * 1024 + 300), Some(312), "312 lines \u{b7} 14 KB"),
        (Some(1_200), Some(1), "1 line \u{b7} 1.2 KB"),
        (Some(77), Some(1), "1 line \u{b7} 77 B"),
        // Mended for fix95 p4 (b215): a count from a thousand up has its commas, as every count of the window does.
        (Some(3 * 1_048_576 + 524_288), Some(90_000), "90,000 lines \u{b7} 3.5 MB"),
        // The lines of a file that is read back from the disk are not counted over a megabyte: the size is what is known.
        (Some(20 * 1_048_576), None, "20 MB"),
        (None, Some(5), "5 lines"),
        (None, None, ""),
    ];
    for (size, lines, want) in table {
        assert_eq!(about(size, lines), want, "size {size:?}, lines {lines:?}");
    }
}

#[test]
fn the_tooltip_is_the_first_eight_lines_each_cut_and_then_what_the_keys_do() {
    // Eight lines show whole; a ninth is an ellipsis, not a line.
    let nine: String = (1..=12).map(|n| format!("line {n}\n")).collect();
    let shown = tip(&nine).expect("a tip");
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines.len(), TIP_LINES + 1, "{shown}");
    assert_eq!((lines[0], lines[7], lines[8]), ("line 1", "line 8", "\u{2026}"));
    let eight: String = (1..=8).map(|n| format!("line {n}\n")).collect();
    assert_eq!(tip(&eight).unwrap().lines().count(), 8, "no ellipsis when there is no more");
    // Blank lines are not shown, the indent of a line is, and the end of a line of spaces is not.
    assert_eq!(tip("\n\nfn main() {   \n\n    run();\n}\n").as_deref(), Some("fn main() {\n    run();\n}"));
    assert_eq!(tip(""), None);
    assert_eq!(tip("\n \n\t\n"), None);
    // A line is cut at a hundred characters, the last of them an ellipsis, and never in the middle of a character of several bytes.
    let long = tip(&"a".repeat(300)).unwrap();
    assert_eq!(long.chars().count(), TIP_WIDTH);
    assert!(long.ends_with('\u{2026}'));
    let wide = tip(&"\u{3042}".repeat(300)).unwrap();
    assert_eq!(wide.chars().count(), TIP_WIDTH);
    assert_eq!(tip(&"b".repeat(TIP_WIDTH)).unwrap(), "b".repeat(TIP_WIDTH), "a line of a hundred is whole");
    // A paste of 20 MB in one line is looked at for its first lines only: it costs no more than a short one.
    let huge = "x".repeat(20 << 20);
    let started = Instant::now();
    let seen = tip(&huge).unwrap();
    assert_eq!(seen.chars().count(), TIP_WIDTH);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(250)), "the tip of 20 MB took {:?}", started.elapsed());
    // The kind says the same, and a mention's kinds say nothing of the sort.
    assert_eq!(Kind::Paste.tip(&nine), tip(&nine));
    assert_eq!(Kind::Diff.tip(&nine), None);
}

#[test]
fn the_tooltip_in_the_field_says_what_a_press_does_and_the_key_that_pastes_as_text() {
    let dir = scratch("tip");
    let words = "first line\nsecond line\n".repeat(80);
    let kept = keep(words, &dir).unwrap();
    let path = kept.path.to_string_lossy().into_owned();
    let said = tip_in_field(&path);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(&lines[..2], ["first line", "second line"], "{said}");
    let hint = hint();
    assert_eq!(lines.last(), Some(&hint.as_str()), "{said}");
    assert!(hint.contains("Show in field") && hint.contains("\u{21e7}\u{2318}V") && hint.contains("as text"), "{hint}");
    // A file that cannot be read says the hint alone, and a file that is not a text is no worse off.
    assert_eq!(tip_in_field(&dir.join("paste-gone.txt").to_string_lossy()), hint);
    // What the paste read at once is not read again: the file can go and the chip says the same.
    std::fs::remove_file(&kept.path).unwrap();
    assert_eq!(tip_in_field(&path), said);
}

/// The key that pastes as text is the one that `field_keys` binds on a PC (Ctrl+Shift+V), said in a PC's words, and a Mac's glyphs are not on the line.
#[test]
fn on_a_pc_the_tooltip_in_the_field_names_control_shift_and_v() {
    assert_eq!(hint(), "Show in field \u{b7} \u{21e7}\u{2318}V pastes as text");
    crate::keymap::windows::as_a_pc(|| {
        assert_eq!(hint(), "Show in field \u{b7} Ctrl+Shift+V pastes as text");
    });
}

#[cfg(unix)]
#[test]
fn a_chip_that_was_brought_back_or_sent_says_its_first_lines_from_the_file_once() {
    let dir = scratch("preview");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let path = dir.join("paste-0123456789ab.txt");
    std::fs::write(&path, "alpha\nbeta\ngamma\n").unwrap();
    let path = path.to_string_lossy().into_owned();
    assert_eq!(preview(&path).as_deref(), Some("alpha\nbeta\ngamma"));
    // Read once: the file goes and the lines stay, so that no frame reads it again.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(preview(&path).as_deref(), Some("alpha\nbeta\ngamma"));
    // A file that was never there says nothing.
    assert_eq!(preview(&dir.join("paste-ffffffffffff.txt").to_string_lossy()), None);
}

#[cfg(unix)]
#[test]
fn the_text_is_one_file_whole_that_gives_back_every_byte_and_the_same_text_is_the_same_file() {
    let dir = scratch("whole");
    // Line ends of both kinds, a last newline, characters of several bytes, a NUL-free text of more than a thousand characters.
    let words = format!("{}\r\nsecond \u{1f600} line\n\n{}\n", "caf\u{e9} ".repeat(300), "last");
    let kept = keep(words.clone(), &dir).unwrap();
    assert!(kept.path.starts_with(&dir) && kept.path.extension().is_some_and(|extension| extension == "txt"), "{:?}", kept.path);
    let name = kept.path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("paste-"), "{name}: the file is named by its kind, which is how a chip of it is known again");
    assert_eq!(std::fs::read_to_string(&kept.path).unwrap(), words, "byte for byte, with its last newline");
    assert_eq!(kept.size, words.len() as u64);
    assert_eq!(kept.lines, Some(4), "four lines as an editor counts them: the last newline ends the line and starts no other");
    // The same text again is the one file; another text is another.
    assert_eq!(keep(words.clone(), &dir).unwrap().path, kept.path);
    assert_ne!(keep(format!("{words}x"), &dir).unwrap().path, kept.path);
    // A last line with no end still counts.
    assert_eq!(keep("one\ntwo".repeat(200), &dir).unwrap().lines, Some(201));
    // The file is the user's alone, as is the folder, and nothing is left of the writing: no staging file stays beside the others.
    assert_eq!(std::fs::metadata(&kept.path).unwrap().permissions().mode() & 0o077, 0);
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
    let strays: Vec<String> =
        std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).filter(|name| !name.starts_with("paste-")).collect();
    assert!(strays.is_empty(), "left behind: {strays:?}");
}

#[cfg(unix)]
#[test]
fn a_write_that_fails_leaves_no_half_of_a_file_under_the_name_and_a_half_that_was_there_is_replaced() {
    let dir = scratch("cut");
    let words = "w".repeat(5_000);
    let kept = keep(words.clone(), &dir).unwrap();
    // A half that an older write left under the name (the size is not the whole's) is replaced by the whole, never kept.
    std::fs::write(&kept.path, "half").unwrap();
    assert_eq!(keep(words.clone(), &dir).unwrap().path, kept.path);
    assert_eq!(std::fs::read_to_string(&kept.path).unwrap(), words);
    // A folder that cannot be written in: the paste fails and nothing is in it, not under the name and not beside it.
    let shut = scratch("shut");
    std::fs::create_dir_all(&shut).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o500)).unwrap();
    let refused = keep("v".repeat(5_000), &shut);
    assert!(refused.is_err(), "kept in a folder that cannot be written in");
    assert_eq!(std::fs::read_dir(&shut).unwrap().count(), 0, "nothing was left");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_folder_that_others_can_write_in_is_no_place_for_a_paste() {
    let dir = scratch("open");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(keep("p".repeat(2_000), &dir).is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(keep("p".repeat(2_000), &dir).is_ok());
}

#[test]
fn a_paste_over_what_a_message_takes_is_refused_with_a_line_that_names_the_pasted_text() {
    let lead = Kind::Paste.lead();
    assert_eq!(lead, "The pasted text");
    let most = chat::MOST_FILE;
    assert_eq!(refusal_words(&lead, most, false, ""), None, "what is the most is not over it");
    let said = refusal_words(&lead, most + 1, false, "").expect("a line");
    assert_eq!(said, "The pasted text is larger than 50 MB, so it was not attached");
}

#[test]
fn a_paste_of_twenty_megabytes_is_a_chip_without_a_wait_and_a_file_that_is_the_text() {
    let dir = scratch("twenty");
    // One line of 20 MB, the shape that made a frame cost a quarter of a second in the field; and one of the same size in 400,000 lines.
    let one_line = "q".repeat(20 << 20);
    let many_lines = "twenty megabytes, fifty bytes a line, so many lines\n".repeat((20 << 20) / 52);
    for (what, words) in [("one line", one_line), ("many lines", many_lines)] {
        let size = words.len();
        // What the paste costs is the work of this thread (`keep` is all on it), and that is the thread's CPU clock and not the wall's: a
        // machine with a load of 100 gives a thread a tenth of a core, and 0.1 s of work takes more than a second of the wall's time.
        let started = crate::testkit::mutate::thread_cpu_time();
        assert!(is_long(&words));
        let kept = keep(words, &dir).unwrap();
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(started);
        eprintln!("paste of 20 MB ({what}): is_long + keep (hash, write, rename, lines, tip) took {took:?} of CPU time");
        assert!(took.as_millis() < 1_000, "{what}: {took:?} of CPU time");
        assert_eq!(kept.size, size as u64);
        assert_eq!(std::fs::metadata(&kept.path).unwrap().len(), size as u64, "the file is the whole text");
        let counted = kept.lines.expect("the lines of a text in hand are counted however long it is");
        assert_eq!(counted, if what == "one line" { 1 } else { (20 << 20) / 52 });
        // What the chip says of it is its lines and its size, even though the file is too long for the lines to be counted from the disk.
        assert!(about(Some(kept.size), kept.lines).ends_with(" \u{b7} 20 MB"), "{}", about(Some(kept.size), kept.lines));
    }
}

#[cfg(unix)]
#[test]
fn what_the_paste_says_of_its_weight_is_what_the_chip_of_the_sent_message_says_without_reading_the_file() {
    // In the folder of what the window made, as a chip of a message is, and with a text of this run's own so that no other run keeps the file.
    let ctx = context_dir();
    std::fs::create_dir_all(&ctx).unwrap();
    std::fs::set_permissions(&ctx, std::fs::Permissions::from_mode(0o700)).unwrap();
    let words = format!("{}\n{}\n{}\n", "z".repeat(1_100), std::process::id(), "end");
    let kept = keep(words.clone(), &ctx).unwrap();
    let path = kept.path.to_string_lossy().into_owned();
    std::fs::remove_file(&kept.path).unwrap();
    assert_eq!(kept_weight(&path), (Some(words.len() as u64), Some(3)), "known from the paste, and not read from a file that is gone");
    assert_eq!(kept.lines, Some(3));
}

#[test]
fn the_kind_is_in_every_list_of_kinds_and_a_file_of_it_is_known_again_by_its_name() {
    // Mended to the new fact (build58_at_past_thread): the earlier Thread is a kind that came after the pasted text, so the kinds are eight
    // and it is the last; the pasted text is the one before it, where it was the last. The rule that a new kind goes at the end is the same.
    // Mended again (design55, the Annotate button of the browser): the element that was picked with it is a kind that came after the earlier Thread,
    // so the kinds are nine, it is the last, the earlier Thread is the one before it and the pasted text the one before that.
    // Mended again (`@git:`): a commit or a branch of the clone is a kind that came after the picked element, so the kinds are ten, it is the last,
    // the picked element is the one before it, the earlier Thread the one before that and the pasted text the one before that.
    // Mended again (`b2077`): the comments of a review are a kind that came after the commit or the branch, so the kinds are eleven, it is the last,
    // the commit is the one before it, the picked element two before it, the earlier Thread three and the pasted text four.
    // Mended again (`b2604`): the window that a key took the picture of is a kind that came after the review, so the kinds are twelve, it is the last, the review is the one before it,
    // the commit two before it, the picked element three, the earlier Thread four and the pasted text five.
    // MENDED to the NEW fact: a quote of an earlier Thread, a citation and the words of a Terminal came after the window, so the kinds are counted from the start: the pasted text is the seventh,
    // the earlier Thread the eighth, the picked element the ninth, the commit the tenth, the review the eleventh and the window the twelfth.
    assert_eq!(Kind::ALL.get(6), Some(&Kind::Paste), "a new kind goes at the end of the list");
    assert_eq!(Kind::ALL.get(7), Some(&Kind::Thread), "and the earlier Thread is the one after the pasted text");
    assert_eq!(Kind::ALL.get(8), Some(&Kind::Annotation), "and the picked element after it");
    assert_eq!(Kind::ALL.get(9), Some(&Kind::Git), "and the commit after that");
    assert_eq!(Kind::ALL.get(10), Some(&Kind::Review), "and the review after that");
    assert_eq!(Kind::ALL.get(11), Some(&Kind::Window), "and the window after that");
    assert_eq!((Kind::Paste.word(), Kind::Paste.title(), Kind::Paste.extension()), ("paste", "Pasted text", "txt"));
    assert_eq!(Kind::Paste.lead(), "The pasted text");
    assert_eq!(Kind::Paste.icon(), assets::FILE_TEXT, "a glyph that reads as text");
    let dir = Path::new("/tmp/cursio-context");
    assert_eq!(context::kind_of_file("/tmp/cursio-context/paste-3fa2b1c4d5e6.txt", dir), Some(Kind::Paste));
    assert_eq!(context::kind_of_file("/tmp/other/paste-3fa2b1c4d5e6.txt", dir), None);
    // No word of a kind begins another's, so that no file is taken for the kind of another.
    let words: Vec<&str> = Kind::ALL.iter().map(|kind| kind.word()).collect();
    for (at, word) in words.iter().enumerate() {
        assert!(!words.iter().enumerate().any(|(other, w)| other != at && w == word), "{word} is the word of two kinds");
    }
    // Every card of a kind says its glyph, its title and a place for its file that the rest of the window knows by the kind.
    for kind in Kind::ALL {
        assert!(!kind.title().is_empty() && !kind.icon().is_empty() && !kind.extension().is_empty() && !kind.lead().is_empty(), "{kind:?}");
    }
}

#[test]
fn the_paste_of_the_key_that_means_text_is_asked_once_and_never_waits_for_another() {
    assert!(!taken_as_text(), "no key was pressed");
    AS_TEXT.with(|flag| flag.set(true));
    assert!(taken_as_text(), "the paste that the key asked for is text");
    assert!(!taken_as_text(), "and the next one is not");
}

#[test]
fn a_long_paste_is_the_last_thing_done_while_its_chip_is_the_last_and_the_chips_beside_it_are_as_they_were() {
    let files = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect::<Vec<_>>();
    let pasted = Pasted::of(&files(&["a.png", "b.rs", "paste-1.txt"])).expect("the chip that a paste put last");
    assert_eq!(pasted.place(&files(&["a.png", "b.rs", "paste-1.txt"])), Some(2), "nothing was done to the chips since");
    // Anything done to the chips since is another step, and Undo is not this one's.
    assert_eq!(pasted.place(&files(&["a.png", "b.rs"])), None, "its chip was taken off");
    assert_eq!(pasted.place(&files(&["a.png", "b.rs", "paste-1.txt", "c.md"])), None, "a chip was put on after it");
    assert_eq!(pasted.place(&files(&["b.rs", "paste-1.txt"])), None, "a chip beside it was taken off");
    assert_eq!(pasted.place(&files(&["a.png", "c.md", "paste-1.txt"])), None, "a chip beside it is another");
    assert_eq!(pasted.place(&files(&["a.png", "paste-1.txt", "b.rs"])), None, "its chip is not the last any more");
    assert_eq!(pasted.place(&files(&["a.png", "b.rs", "paste-2.txt"])), None, "another text is another chip");
    assert_eq!(pasted.place(&[]), None, "a message that was sent has none");
    // The only chip, and no chip at all.
    let alone = Pasted::of(&files(&["paste-1.txt"])).unwrap();
    assert_eq!(alone.place(&files(&["paste-1.txt"])), Some(0));
    assert_eq!(alone.place(&files(&["x.txt", "paste-1.txt"])), None);
    assert_eq!(Pasted::of(&[]), None, "no chip, no paste to take back");
}

#[test]
fn the_chip_that_undo_took_comes_back_only_while_the_chips_beside_it_are_as_they_were() {
    let files = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect::<Vec<_>>();
    let pasted = Pasted::of(&files(&["a.png", "b.rs", "paste-1.txt"])).expect("the chip that a paste put last");
    // The chip is gone and the others stand as they stood: it comes back after them.
    assert!(pasted.can_come_back_after(&files(&["a.png", "b.rs"])));
    // Anything done to the chips beside it since is another step, and Redo is not this one's.
    assert!(!pasted.can_come_back_after(&files(&["a.png"])), "a chip beside it was taken off");
    assert!(!pasted.can_come_back_after(&files(&["a.png", "b.rs", "c.md"])), "a chip was put on");
    assert!(!pasted.can_come_back_after(&files(&["a.png", "c.md"])), "a chip beside it is another");
    assert!(!pasted.can_come_back_after(&files(&["b.rs", "a.png"])), "the chips are not in the order that they stood");
    assert!(!pasted.can_come_back_after(&[]), "a message that was sent has none");
    // The only chip: it comes back to a field with no chip at all, and to no other.
    let alone = Pasted::of(&files(&["paste-1.txt"])).unwrap();
    assert!(alone.can_come_back_after(&[]));
    assert!(!alone.can_come_back_after(&files(&["x.txt"])));
}
