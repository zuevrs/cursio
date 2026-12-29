//! What a quote of a Terminal is made of: the words as they were selected and nothing else, the record of where they came from, and whether rows still say them.

use super::*;

fn run(started: u64, command: &str, first: usize, lines: usize) -> Run {
    Run { started, digest: digest(command), part: Part::Output, first, lines, command: kept_command(command), exit: Some(0), twin: false, serial: None, cwd: None, output: None }
}

fn record(pane: u32, run: Option<Run>) -> Record {
    Record { pane, run, project: Some("/work/app".to_string()), at: 1_700_000_000_000 }
}

#[test]
fn a_quote_is_the_selected_words_with_the_padding_and_the_empty_lines_at_the_end_taken_off_and_nothing_else_changed() {
    let made = Capture::new("  indented  \r\n\r\nafter a blank\t \n\n\n", record(3, None)).unwrap();
    assert_eq!(made.text, "  indented\n\nafter a blank", "the indent and the line between stay as they were selected");
    // A control character is no letter, and a tab is one.
    assert_eq!(defused("a\u{1b}[31mb\u{7}\tc\u{0}"), "a[31mb\tc");
    // Wide letters and ones that combine are the selection's own.
    assert_eq!(defused("\u{65e5}\u{672c}\u{8a9e} e\u{301}"), "\u{65e5}\u{672c}\u{8a9e} e\u{301}");
}

#[test]
fn nothing_that_can_be_read_is_not_quoted_and_a_selection_that_is_too_long_is_refused_and_not_cut() {
    assert_eq!(Capture::new("", record(3, None)), Err(Refusal::Nothing));
    assert_eq!(Capture::new(" \n\t\n  \u{7}", record(3, None)), Err(Refusal::Nothing));
    let fits_exactly = "x".repeat(MOST);
    assert!(Capture::new(&fits_exactly, record(3, None)).is_ok());
    let too_long = "x".repeat(MOST + 1);
    assert_eq!(Capture::new(&too_long, record(3, None)), Err(Refusal::TooLong(MOST + 1)));
}

#[test]
fn what_goes_along_is_the_words_and_no_more_whatever_the_record_knows() {
    let marked = record(3, Some(run(1_700_000_000_123, "cargo test --lib", 4, 99)));
    let made = Capture::new("test a ... ok\ntest b ... FAILED", marked).unwrap();
    assert_eq!(made.file_text(), "test a ... ok\ntest b ... FAILED\n");
    for hidden in ["cargo", "--lib", "/work/app", "1700000000", "pane"] {
        assert!(!made.file_text().contains(hidden), "{hidden} is not among the words");
    }
    // The count of lines is the count of the words that were kept, whatever was selected after them.
    assert_eq!(made.record.run.as_ref().map(|run| (run.first, run.lines, run.last())), Some((4, 2, 5)));
}

#[test]
fn a_chip_is_called_by_its_command_else_by_the_first_line_with_anything_on_it_and_is_cut_where_it_is_long() {
    let marked = Capture::new("x", record(3, Some(run(1, "cargo test", 1, 1)))).unwrap();
    assert_eq!(marked.label(), "cargo test");
    let words = Capture::new("\n   \nerror: could not compile `app`\nmore", record(3, None)).unwrap();
    assert_eq!(words.label(), "error: could not compile `app`");
    let long = Capture::new(&"w".repeat(100), record(3, None)).unwrap();
    assert_eq!(long.label().chars().count(), LABEL_MOST + 1);
    assert!(long.label().ends_with('\u{2026}'));
}

#[test]
fn a_command_that_looks_like_it_holds_a_secret_is_not_kept_in_the_record_and_the_chip_is_called_by_its_words() {
    assert_eq!(kept_command("  cargo test  ").as_deref(), Some("cargo test"));
    assert_eq!(kept_command("export GITHUB_TOKEN=abc123 && make"), None);
    assert_eq!(kept_command("curl -H 'Authorization: Bearer abc' https://x.y"), None);
    assert_eq!(kept_command("   "), None);
    let long = "echo ".to_string() + &"a ".repeat(200);
    assert!(kept_command(&long).is_some_and(|kept| kept.chars().count() <= COMMAND_MOST));
    // What stands in the record in its place still tells the run from another.
    assert_ne!(digest("make a"), digest("make b"));
    assert_eq!(digest(" make a \n"), digest("make a"));
    let secret = "export GITHUB_TOKEN=abc123 && make";
    let made = Capture::new("built", record(3, Some(run(1, secret, 1, 1)))).unwrap();
    assert_eq!(made.label(), "built");
    assert!(!made.record.to_json().contains("abc123"), "the record never holds it");
}

#[test]
fn rows_say_a_quote_where_every_line_is_the_same_line_and_the_ends_may_be_parts_of_theirs() {
    let rows = "$ cargo test\nrunning 3 tests\ntest a ... ok\n\ntest result: FAILED";
    // The whole of it, and with blanks that the rows are padded with.
    assert!(fits(rows, rows));
    assert!(fits("running 3 tests   \ntest a ... ok  ", "running 3 tests\ntest a ... ok"));
    // The first line may be the end of its row, the last its beginning, a line between them is the same line.
    assert!(fits(rows, "cargo test\nrunning 3 tests\ntest a ... ok\n\ntest result"));
    assert!(fits("one two three", "two"), "a quote of one line may be a part of it");
    assert!(fits("test a ... ok\ntest b ... ok", "a ... ok\ntest b"));
    // Another word, another number of lines, a line between that is another one.
    assert!(!fits("test a ... ok\ntest b ... ok", "a ... ok\ntest c"));
    assert!(!fits("test a ... ok\ntest b ... ok", "a ... ok"));
    assert!(!fits("test a ... ok", "a ... ok\ntest b"));
    assert!(!fits("one\ntwo\nthree", "one\nTWO\nthree"));
    assert!(!fits("ok\nsecond\nend", "x\nsecond\nend"), "the first line is the end of its row");
    assert!(!fits("one\n", "two"), "no row has it");
    assert!(!fits("   \n  ", "   "), "a quote of blanks is not a place");
}

#[test]
fn the_record_is_kept_as_it_was_and_is_never_taken_for_what_it_is_not() {
    let marked = record(7, Some(Run { started: 1_700_000_000_123, digest: 0xfeed_beef_0000_0001, part: Part::Command, first: 2, lines: 3, command: Some("make \"all\"".to_string()), exit: Some(-1), twin: false, serial: None, cwd: Some("/work/my app, \"v2\"".to_string()), output: Some(0xface_feed_0000_0002) }));
    assert_eq!(Record::from_json(&marked.to_json()), Some(marked.clone()));
    let unmarked = Record { pane: 7, run: None, project: None, at: 5 };
    assert_eq!(Record::from_json(&unmarked.to_json()), Some(unmarked));
    // What is not a record, or is one of another version, or has a line that is no line, is none.
    for words in [
        "",
        "not json",
        "[]",
        r#"{"v":2,"pane":1,"at":1}"#,
        r#"{"pane":1,"at":1}"#,
        r#"{"v":1,"at":1}"#,
        r#"{"v":1,"pane":1}"#,
        r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"zz","part":"output","first":1,"lines":1}}"#,
        r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"elsewhere","first":1,"lines":1}}"#,
        r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":0,"lines":1}}"#,
        r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":0}}"#,
    ] {
        assert_eq!(Record::from_json(words), None, "{words:?}");
    }
}

#[test]
fn a_run_that_had_a_twin_when_it_was_quoted_is_kept_so_and_a_record_that_does_not_say_is_taken_for_one_that_had_none() {
    let twinned = record(7, Some(Run { twin: true, ..run(1_000, "make", 1, 1) }));
    let again = Record::from_json(&twinned.to_json()).unwrap();
    assert_eq!(again, twinned);
    assert!(again.run.unwrap().twin, "the word is kept with the record");
    // Whether it had a twin is no part of where a quote is: the same quote is one chip either way.
    let alone = record(7, Some(run(1_000, "make", 1, 1)));
    assert_eq!(Capture::new("done", twinned).unwrap().stem(), Capture::new("done", alone).unwrap().stem());
    // A record that an earlier build kept has no word for it, and is the run that had none, as it was.
    let old = r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":1}}"#;
    assert!(!Record::from_json(old).unwrap().run.unwrap().twin);
}

#[test]
fn the_name_that_the_server_gave_a_run_is_kept_with_the_record_and_a_record_that_does_not_say_has_none() {
    let named = record(7, Some(Run { serial: Some(u64::MAX), ..run(1_000, "make", 1, 1) }));
    let again = Record::from_json(&named.to_json()).unwrap();
    assert_eq!(again, named);
    assert_eq!(again.run.unwrap().serial, Some(u64::MAX), "a name is a number of 64 bits, and none of it is lost");
    // That the pane saw the run with no name is a word of its own, kept as well, and it is not the silence of a record that an earlier build kept.
    let unnamed = record(7, Some(Run { serial: Some(UNNAMED), ..run(1_000, "make", 1, 1) }));
    assert_eq!(Record::from_json(&unnamed.to_json()).unwrap().run.unwrap().serial, Some(UNNAMED), "a run that no name was given is not one that a record says nothing of");
    // A record that an earlier build kept has no word for it, and a word that is no number is no name: such a quote is found by its moments, as it was.
    let old = r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":1}}"#;
    assert_eq!(Record::from_json(old).unwrap().run.unwrap().serial, None);
    let odd = r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":1,"serial":"7"}}"#;
    assert_eq!(Record::from_json(odd).unwrap().run.unwrap().serial, None);
}

#[test]
fn the_folder_that_a_run_was_typed_in_is_kept_with_the_record_and_is_no_part_of_where_a_quote_is() {
    let folder = "/work/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442} one, \"two\"; 100%";
    let kept = record(7, Some(Run { cwd: Some(folder.to_string()), ..run(1_000, "make", 1, 1) }));
    let again = Record::from_json(&kept.to_json()).unwrap();
    assert_eq!(again, kept);
    assert_eq!(again.run.unwrap().cwd.as_deref(), Some(folder), "the folder is kept as the shell said it, with what a path may hold");
    // A record that an earlier build kept has none, a word that is no text is none, and so is a folder with nothing in it: such a quote is found by its moments, as it was.
    let old = r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":1}}"#;
    assert_eq!(Record::from_json(old).unwrap().run.unwrap().cwd, None);
    for odd in [r#""cwd":7"#, r#""cwd":null"#, r#""cwd":"""#] {
        let words = format!(r#"{{"v":1,"pane":1,"at":1,"run":{{"started":1,"digest":"1","part":"output","first":1,"lines":1,{odd}}}}}"#);
        assert_eq!(Record::from_json(&words).unwrap().run.unwrap().cwd, None, "{odd}");
    }
    // The same run quoted from a pane that was in another folder is the same chip: where a quote is does not depend on where the shell was.
    let elsewhere = record(7, Some(Run { cwd: Some("/work/other".to_string()), ..run(1_000, "make", 1, 1) }));
    assert_eq!(Capture::new("done", kept).unwrap().stem(), Capture::new("done", elsewhere).unwrap().stem());
}

/// What the lines of a run came to is kept with the record whole (a number of 64 bits, as the command's is), and only a number is taken back: a record that an earlier build kept says none.
#[test]
fn what_the_lines_of_a_run_came_to_is_kept_with_the_record_and_is_no_part_of_where_a_quote_is() {
    for output in [0, 1, 0xface_feed_0000_0002, u64::MAX] {
        let kept = record(7, Some(Run { output: Some(output), ..run(1_000, "make", 1, 1) }));
        let again = Record::from_json(&kept.to_json()).unwrap();
        assert_eq!(again, kept, "{output:x}");
        assert_eq!(again.run.unwrap().output, Some(output), "{output:x}");
    }
    let old = r#"{"v":1,"pane":1,"at":1,"run":{"started":1,"digest":"1","part":"output","first":1,"lines":1}}"#;
    assert_eq!(Record::from_json(old).unwrap().run.unwrap().output, None);
    for odd in [r#""output":7"#, r#""output":null"#, r#""output":"""#, r#""output":"not a number""#] {
        let words = format!(r#"{{"v":1,"pane":1,"at":1,"run":{{"started":1,"digest":"1","part":"output","first":1,"lines":1,{odd}}}}}"#);
        assert_eq!(Record::from_json(&words).unwrap().run.unwrap().output, None, "{odd}");
    }
    // The same run quoted with other lines in the pane is the same chip: where a quote is does not depend on what the run printed after it.
    let (one, other) = (record(7, Some(Run { output: Some(1), ..run(1_000, "make", 1, 1) })), record(7, Some(Run { output: Some(2), ..run(1_000, "make", 1, 1) })));
    assert_eq!(Capture::new("done", one).unwrap().stem(), Capture::new("done", other).unwrap().stem());
}

#[test]
fn two_quotes_are_two_files_where_they_come_from_two_runs_or_two_panes_and_one_where_the_same_is_quoted_twice() {
    let make = |pane: u32, started: u64, text: &str| Capture::new(text, record(pane, Some(run(started, "make", 1, 1)))).unwrap();
    // The same words printed by two runs of one command are two quotes.
    assert_ne!(make(3, 1_000, "done").stem(), make(3, 2_000, "done").stem());
    // The same run in two panes (a pane number that another pane took over) is two.
    assert_ne!(make(3, 1_000, "done").stem(), make(4, 1_000, "done").stem());
    // The same quote taken twice is the one.
    assert_eq!(make(3, 1_000, "done").stem(), make(3, 1_000, "done").stem());
    // Words that no run was found for are told by the pane and the words.
    let loose = |pane: u32, text: &str| Capture::new(text, record(pane, None)).unwrap().stem();
    assert_eq!(loose(3, "done"), loose(3, "done"));
    assert_ne!(loose(3, "done"), loose(4, "done"));
    assert_ne!(loose(3, "done"), loose(3, "fail"));
    assert!(make(3, 1, "x").stem().starts_with("excerpt-"), "the kind of the chip is told by its name");
}

#[test]
fn the_record_of_a_file_is_read_once_and_a_file_with_none_has_none() {
    let dir = crate::testkit::scratch::fresh("excerpt-record");
    let file = dir.join("excerpt-0000ffff-0123456789ab.txt");
    let words = file.to_str().unwrap();
    assert_eq!(record_of(words), None, "nothing was kept yet");
    let kept = record(9, Some(run(5, "make", 1, 2)));
    std::fs::write(&file, "one\ntwo\n").unwrap();
    keep_record(&file, &kept).unwrap();
    assert_eq!(record_of(words), Some(kept.clone()));
    // Read once: the record goes, and what it said stays, so that no frame reads the disk.
    std::fs::remove_file(record_path(&file)).unwrap();
    assert_eq!(record_of(words), Some(kept));
    assert_eq!(words_of_file(words).as_deref(), Some("one\ntwo"), "the line that ends the file is not a part of the words");
    assert_eq!(words_of_file(dir.join("gone.txt").to_str().unwrap()), None);
    std::fs::write(&file, "\n").unwrap();
    assert_eq!(words_of_file(words), None, "a file with no words in it holds none");
}

#[cfg(unix)]
#[test]
fn a_record_is_written_only_in_a_folder_that_is_the_persons_alone() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let dir = crate::testkit::scratch::fresh("excerpt-folder");
    let file = dir.join("excerpt-0000ffff-0123456789ab.txt");
    let kept = record(9, Some(run(5, "make", 1, 2)));
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    // A folder that is not there is made for the person alone, and the record in it is too.
    let own = dir.join("own");
    keep_record_in(&own, &file, &kept).unwrap();
    assert_eq!(mode(&own), 0o700);
    assert_eq!(mode(&record_path_in(&own, &file)), 0o600);
    // One that the others can enter was made by someone else or by a program that did not mind: nothing is written in it.
    let open = dir.join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(keep_record_in(&open, &file, &kept).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    assert!(!record_path_in(&open, &file).exists(), "no record went into a folder that others can read");
    // A link is not the person's folder, whatever it leads to.
    let link = dir.join("link");
    symlink(&own, &link).unwrap();
    let other = dir.join("excerpt-0000fffe-0123456789ab.txt");
    assert!(keep_record_in(&link, &other, &kept).is_err());
    assert_eq!(std::fs::read_dir(&own).unwrap().count(), 1, "the folder that the link leads to got no second record");
}

#[test]
fn a_chip_that_was_found_gone_is_not_marked_once_its_lines_are_found_or_its_pane_is_back_and_a_pane_that_is_not_the_one_keeps_the_mark() {
    let dir = crate::testkit::scratch::fresh("excerpt-lost-and-back");
    let (one, two) = (dir.join("excerpt-0000aa01-0123456789ab.txt"), dir.join("excerpt-0000aa02-0123456789ab.txt"));
    for (file, pane) in [(&one, 31), (&two, 32)] {
        std::fs::write(file, "one\ntwo\n").unwrap();
        keep_record(file, &record(pane, Some(run(5, "make", 1, 2)))).unwrap();
    }
    let (one, two) = (one.to_str().unwrap(), two.to_str().unwrap());
    mark_lost(one);
    mark_lost(two);
    // A press that finds the lines takes the mark of its own chip away and no other's.
    clear_lost(one);
    assert!(!is_lost(one));
    assert!(is_lost(two));
    // The pane of a chip that is back takes the mark away without a press, and only from the chips of its own quotes.
    mark_lost(one);
    clear_lost_in(99);
    assert!(is_lost(one) && is_lost(two), "a pane that no quote came from changes nothing");
    clear_lost_in(31);
    assert!(!is_lost(one), "the quote of that pane is not marked");
    assert!(is_lost(two), "the quote of another pane still is");
    // A mark that was never made is not made by taking it away, and a file with no record belongs to no pane.
    clear_lost(one);
    assert!(!is_lost(one));
    let loose = dir.join("excerpt-0000aa03-0123456789ab.txt");
    mark_lost(loose.to_str().unwrap());
    clear_lost_in(31);
    assert!(is_lost(loose.to_str().unwrap()));
    clear_lost(two);
    clear_lost(loose.to_str().unwrap());
}

#[test]
fn a_quote_taken_again_with_a_run_to_go_back_to_clears_the_mark_of_its_own_chip_and_no_other_and_one_with_none_clears_nothing() {
    let dir = crate::testkit::scratch::fresh("excerpt-lost-and-quoted-again");
    let files = [dir.join("excerpt-0000ab01-0123456789ab.txt"), dir.join("excerpt-0000ab02-0123456789ab.txt"), dir.join("excerpt-0000ab03-0123456789ab.txt")];
    let bound = |pane: u32| record(pane, Some(run(5, "make", 1, 2)));
    for file in &files {
        std::fs::write(file, "one\ntwo\n").unwrap();
        keep_record(file, &bound(41)).unwrap();
    }
    let (one, two, three) = (files[0].to_str().unwrap(), files[1].to_str().unwrap(), files[2].to_str().unwrap());
    // A fresh quote is not marked, and quoting it is no press that marks it.
    assert!(!is_lost(one) && !is_lost(two) && !is_lost(three));
    for found_gone in [one, two, three] {
        mark_lost(found_gone);
    }
    // The first is selected again, where its lines are, and quoted: its record is written again with its run, and its own mark goes and no other.
    keep_record(&files[0], &bound(41)).unwrap();
    assert!(!is_lost(one), "its lines were selected in the Terminal just now");
    assert!(is_lost(two) && is_lost(three), "no other quote is touched");
    // The same again is the same: nothing is marked by it, and the others stay as they were.
    keep_record(&files[0], &bound(41)).unwrap();
    assert!(!is_lost(one) && is_lost(two) && is_lost(three));
    // A selection that lay in no run has no lines to be found by: a record without one clears nothing, the mark of the quote that it is kept for included.
    mark_lost(one);
    keep_record(&files[0], &record(41, None)).unwrap();
    assert!(is_lost(one) && is_lost(two) && is_lost(three));
    for found in [one, two, three] {
        clear_lost(found);
    }
}
