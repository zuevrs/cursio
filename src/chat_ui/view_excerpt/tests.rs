//! What the chip of a quote of a Terminal's words says of them (`view_excerpt`), as plain facts: where the lines are counted from, how much of the words the tip shows, and what a press is said to do.
//! What the field does with the chip is `window_tests/excerpt_chip.rs`, and what a press does is `workspace::excerpt_window_tests`.

use super::*;

/// The run of a command that printed lines `first` to `first + lines - 1` of its output (or of what was typed, for `Part::Command`).
fn run(part: Part, first: usize, lines: usize, command: Option<&str>, exit: Option<i32>) -> Run {
    Run { started: 1_000, digest: excerpt::digest(command.unwrap_or_default()), part, first, lines, command: command.map(str::to_string), exit, twin: false, serial: None, cwd: None, output: None }
}

fn record(run: Option<Run>) -> Record {
    Record { pane: 4, run, project: Some("/work/app".to_string()), at: 2_000 }
}

#[test]
fn the_kind_is_a_text_file_called_by_its_word_and_is_known_again_by_its_name_in_the_folder_of_the_files() {
    assert!(Kind::ALL.contains(&Kind::Excerpt));
    assert_eq!(Kind::Excerpt.word(), excerpt::WORD);
    assert_eq!(Kind::Excerpt.extension(), "txt");
    let dir = std::path::Path::new("/tmp/cursio-context");
    assert_eq!(context::kind_of_file("/tmp/cursio-context/excerpt-3fa2b1c4-0123456789ab.txt", dir), Some(Kind::Excerpt));
    assert_eq!(context::kind_of_file("/tmp/other/excerpt-3fa2b1c4-0123456789ab.txt", dir), None, "a file of another folder is no quote of ours");
    assert_eq!(context::kind_of_file("/tmp/cursio-context/excerpts-3fa2b1c4.txt", dir), None, "and only the word itself names the kind");
}

#[test]
fn the_place_of_the_words_counts_their_lines_from_one_and_says_how_the_command_ended_where_the_shell_said() {
    let said = place_words(&run(Part::Output, 4, 3, Some("make"), Some(127)));
    assert!(said.contains('4') && said.contains('6'), "lines 4 to 6 of its output: {said}");
    assert!(said.contains("127"), "how it ended: {said}");
    let one = place_words(&run(Part::Output, 9, 1, Some("make"), None));
    assert!(one.contains('9') && !one.contains("10"), "one line has one number: {one}");
    let ended = place_words(&run(Part::Output, 9, 1, Some("make"), Some(0)));
    assert_ne!(one, ended, "a command that has not ended says nothing of an exit");
    let typed = place_words(&run(Part::Command, 1, 1, Some("make"), Some(0)));
    assert!(!typed.contains("output"), "the command as it was typed is not its output: {typed}");
}

#[test]
fn the_tip_shows_the_first_lines_each_cut_and_counts_the_rest() {
    let many: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
    let shown = preview(&many.join("\n"));
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines.len(), PREVIEW_LINES + 1, "the first lines and one that counts the others: {shown}");
    assert_eq!(&lines[..PREVIEW_LINES], &["line 1", "line 2", "line 3", "line 4", "line 5", "line 6"]);
    assert!(lines[PREVIEW_LINES].contains('4'), "four more: {shown}");
    assert_eq!(preview("one\ntwo"), "one\ntwo", "a short quote is shown whole");
    let long = "x".repeat(PREVIEW_WIDTH * 2);
    let cut = preview(&long);
    assert!(cut.ends_with('\u{2026}') && cut.chars().count() == PREVIEW_WIDTH + 1, "a long line is cut and says so: {cut}");
    assert_eq!(cut.chars().filter(|letter| *letter == 'x').count(), PREVIEW_WIDTH);
}

#[test]
fn the_head_of_the_chip_names_the_command_and_its_lines_and_then_the_words() {
    let with = head_of(Some(&record(Some(run(Part::Output, 2, 2, Some("seq 1 5"), Some(0))))), "2\n3");
    let lines: Vec<&str> = with.lines().collect();
    assert!(lines[0].contains("seq 1 5"), "the first line says which command: {with}");
    assert!(lines[1].contains('2') && lines[1].contains('3'), "the second says which of its lines: {with}");
    assert_eq!(&lines[lines.len() - 2..], &["2", "3"], "and the words are last, as they are: {with}");
    // A command that looks as if it holds a secret is not kept (`excerpt::kept_command`), so the head does not name one.
    let unnamed = head_of(Some(&record(Some(run(Part::Output, 1, 1, None, Some(0))))), "ok");
    assert!(!unnamed.contains("seq"), "{unnamed}");
    assert_ne!(unnamed.lines().next(), with.lines().next(), "and says so in its first line");
    // Words that were taken from no one run say that they were selected, and have the words.
    let loose = head_of(Some(&record(None)), "alpha");
    assert!(loose.ends_with("alpha") && !loose.is_empty(), "{loose}");
    assert_ne!(loose.lines().next(), with.lines().next());
    // A chip whose record is gone says the same as one that never had a run.
    assert_eq!(head_of(None, "alpha"), loose);
}

#[test]
fn what_a_press_is_said_to_do_is_one_of_four_things_by_the_record_and_by_what_a_press_has_found() {
    let path = format!("/tmp/cursio-context/excerpt-{:08x}-0123456789ab.txt", std::process::id());
    assert!(!excerpt::is_lost(&path));
    let goes = last_line(&path, Way::Goes);
    let nowhere = last_line(&path, Way::NoCommand);
    // Mended to the new fact: a record that is gone used to say what a record with no run says, which is not known of it. It is a fourth thing now and says that its source is unavailable.
    let unknown = last_line(&path, Way::Unknown);
    assert_eq!(nowhere, tr!(excerpt::NOT_ONE_COMMAND), "words that were taken from no one command have nowhere to go back to");
    assert_eq!(unknown, tr!(excerpt::SOURCE_UNAVAILABLE), "words that nothing is kept of say so, and not that they came from no command");
    assert_ne!(goes, nowhere);
    assert_ne!(unknown, nowhere);
    assert_ne!(unknown, goes);
    assert!(under(&path, &Pill { kind: Kind::Excerpt, label: "make".into(), tip: None }) == kind_under(&Pill { kind: Kind::Excerpt, label: "make".into(), tip: None }));
    // A press found that its lines are not in the Terminal: the chip says so from then on, whatever its record says.
    excerpt::mark_lost(&path);
    assert!(excerpt::is_lost(&path));
    for way in [Way::Goes, Way::NoCommand, Way::Unknown] {
        assert_eq!(last_line(&path, way), tr!(excerpt::NOT_IN_THE_TERMINAL), "{way:?}");
    }
    assert_ne!(under(&path, &Pill { kind: Kind::Excerpt, label: "make".into(), tip: None }), kind_under(&Pill { kind: Kind::Excerpt, label: "make".into(), tip: None }));
}

#[test]
fn a_file_that_is_gone_or_holds_no_words_is_no_chip_of_a_quote() {
    let dir = crate::testkit::scratch::fresh("view-excerpt-gone");
    assert!(sent_words(dir.join("excerpt-00000001-0123456789ab.txt").to_str().unwrap()).is_none(), "no file");
    let empty = dir.join("excerpt-00000002-0123456789ab.txt");
    std::fs::write(&empty, "\n").unwrap();
    assert!(sent_words(empty.to_str().unwrap()).is_none(), "a file with no words in it");
}

#[test]
fn a_chip_says_what_its_record_says_now_when_the_same_quote_is_taken_again_and_writes_its_record_again() {
    let dir = crate::testkit::scratch::fresh("view-excerpt-again");
    let path = dir.join(format!("excerpt-{:08x}-0123456789ad.txt", std::process::id()));
    std::fs::write(&path, "alpha\nbeta\n").unwrap();
    let said = path.to_str().unwrap();
    // The record was tidied away with the temporary folder: the chip says its words and that its source is unavailable (and not that it was taken from no command).
    let before = sent_words(said).expect("the words are the quote's whatever the record says");
    assert_eq!(before.label, "alpha");
    assert!(before.tip.ends_with(last_line(said, Way::Unknown).as_str()), "{}", before.tip);
    // The same words are quoted again from the Terminal, which writes the record again: the chip is called by its command and says where the lines are, with no restart in between.
    excerpt::keep_record(&path, &record(Some(run(Part::Output, 2, 2, Some("seq 1 5"), Some(0))))).unwrap();
    let after = sent_words(said).expect("the words are still the quote's");
    assert_eq!(after.label, "seq 1 5");
    assert!(after.tip.lines().next().is_some_and(|line| line.contains("seq 1 5")), "{}", after.tip);
    assert!(after.tip.ends_with(last_line(said, Way::Goes).as_str()), "{}", after.tip);
    // What it says is made once: nothing changes while the record stays as it is.
    assert_eq!(sent_words(said).map(|words| words.tip), Some(after.tip));
}

#[test]
fn a_chip_says_that_its_lines_are_gone_only_while_the_last_press_found_them_so() {
    let path = format!("/tmp/cursio-context/excerpt-{:08x}-0123456789ac.txt", std::process::id());
    let pill = Pill { kind: Kind::Excerpt, label: "make".into(), tip: None };
    let before = under(&path, &pill);
    excerpt::mark_lost(&path);
    assert_ne!(under(&path, &pill), before, "a press found them gone");
    assert_eq!(last_line(&path, Way::Goes), tr!(excerpt::NOT_IN_THE_TERMINAL));
    // A press that finds them (the Terminal was closed and is open again) puts the chip back as it was, in the small print and in the tip.
    excerpt::clear_lost(&path);
    assert_eq!(under(&path, &pill), before);
    assert_ne!(last_line(&path, Way::Goes), tr!(excerpt::NOT_IN_THE_TERMINAL));
}

#[test]
fn a_chip_whose_record_is_gone_says_that_its_source_is_unavailable_and_one_whose_record_holds_no_run_says_that_it_was_taken_from_no_command() {
    let dir = crate::testkit::scratch::fresh("view-excerpt-record-states");
    let words_in = |tag: &str, words: &str| {
        let file = dir.join(format!("excerpt-{:08x}-0123456789{tag}.txt", std::process::id()));
        std::fs::write(&file, format!("{words}\n")).unwrap();
        file
    };
    let (gone, loose, bound) = (words_in("e1", "alpha"), words_in("e2", "beta"), words_in("e3", "gamma"));
    excerpt::keep_record(&loose, &record(None)).unwrap();
    excerpt::keep_record(&bound, &record(Some(run(Part::Output, 1, 1, Some("make"), Some(0))))).unwrap();
    let tip = |file: &std::path::Path| sent_words(file.to_str().unwrap()).expect("the words are the quote's").tip;
    // Nothing kept of where it came from: it is not told that it came from no command, for that is not known.
    let unknown = tip(&gone);
    assert!(unknown.ends_with(tr!(excerpt::SOURCE_UNAVAILABLE)), "{unknown}");
    assert!(!unknown.contains(tr!(excerpt::NOT_ONE_COMMAND)), "{unknown}");
    // A record that says that the words lay in no run of a command says so, which is so.
    let none = tip(&loose);
    assert!(none.ends_with(tr!(excerpt::NOT_ONE_COMMAND)) && !none.contains(tr!(excerpt::SOURCE_UNAVAILABLE)), "{none}");
    // A record with a run says where a press goes.
    let goes = tip(&bound);
    assert!(goes.ends_with(way_words().as_str()), "{goes}");
    // The chip is called by its words where there is no run to name it by, and the words are the quote's in each.
    let label = |file: &std::path::Path| sent_words(file.to_str().unwrap()).map(|words| words.label);
    assert_eq!((label(&gone).as_deref(), label(&loose).as_deref(), label(&bound).as_deref()), (Some("alpha"), Some("beta"), Some("make")));
    // A record that cannot be read is no record: the chip, which was made from one, is made again and says what it says of one that was never kept.
    crate::testkit::small::lose_record(bound.to_str().unwrap());
    std::fs::write(excerpt::record_path(&bound), "not a record").unwrap();
    let unread = tip(&bound);
    assert!(unread.ends_with(tr!(excerpt::SOURCE_UNAVAILABLE)), "{unread}");
}
