//! The words of a batch line as Cursor's (his A987a, b2488 and b2489): what was changed first, then what was looked at, what was run and who was started; the stat `+A -D` at the end
//! with the side that is nothing left out and no `in K files`; and the verb that leads in the present while the batch is open (`Running 69 commands`) and in the past when it has settled.
//! The examples that stand as Cursor's own are those that the study of its recordings read (`research117`, rows p1b1 to p1b4).

use super::*;

/// What a batch did apart from its edits: files read, searches, fetches, tools of no other kind, commands and agents started.
fn did(read: u32, searched: u32, fetched: u32, other: u32, ran: u32, agents: u32) -> Tally {
    Tally { read, searched, fetched, other, ran, agents, ..Tally::default() }
}

/// `tally` with an edit of these files added, with its size when it was told.
fn edited(mut tally: Tally, paths: &[&str], size: Option<(u32, u32)>) -> Tally {
    tally.edit(paths, size);
    tally
}

const FOUR: [&str; 4] = ["a.rs", "b.rs", "c.rs", "d.rs"];

#[test]
fn the_edit_leads_and_the_first_thing_that_was_looked_at_takes_the_word_explored_after_it() {
    assert_eq!(edited(did(4, 0, 0, 0, 95, 0), &FOUR, Some((26, 0))).words(), "Edited 4 files, explored 4 files, ran 95 commands +26", "Cursor's own, with the word `explored`");
    // The things that were looked at stand together in one order whatever the order of the calls: files, searches, fetches, tools. Only the first has the word.
    assert_eq!(edited(did(2, 1, 3, 1, 0, 0), &["a.rs"], None).words(), "Edited 1 file, explored 2 files, 1 search, 3 fetches, 1 tool");
    assert_eq!(edited(did(0, 0, 0, 0, 1, 0), &["a.rs"], None).words(), "Edited 1 file, ran 1 command", "no looking: the commands keep their own word");
    assert_eq!(edited(did(0, 0, 0, 0, 0, 2), &FOUR, None).words(), "Edited 4 files, 2 agents");
}

#[test]
fn what_leads_the_line_is_the_first_part_of_it_and_the_parts_keep_one_order() {
    assert_eq!(did(4, 2, 0, 0, 1, 0).words(), "Explored 4 files, 2 searches, ran 1 command");
    assert_eq!(did(0, 1, 3, 0, 6, 0).words(), "Explored 1 search, 3 fetches, ran 6 commands", "Cursor's own");
    assert_eq!(did(0, 0, 0, 0, 95, 0).words(), "Ran 95 commands");
    assert_eq!(did(0, 0, 0, 0, 1, 0).words(), "Ran 1 command");
    assert_eq!(did(0, 0, 2, 0, 0, 0).words(), "Explored 2 fetches");
    assert_eq!(did(0, 0, 0, 1, 3, 0).words(), "Explored 1 tool, ran 3 commands");
    assert_eq!(did(0, 0, 0, 0, 3, 1).words(), "Ran 3 commands, 1 agent");
    assert_eq!(did(0, 0, 0, 0, 0, 2).words(), "Started 2 agents");
    assert_eq!(did(3, 0, 0, 0, 0, 2).words(), "Explored 3 files, 2 agents");
    assert_eq!(did(0, 0, 0, 0, 0, 0).words(), "", "nothing was done: nothing is said");
}

/// b4867: Cursor's part of kind `mcpTools` has the icon of the tools before its text, so the line says where in its details that icon stands.
#[test]
fn the_chip_of_the_tools_stands_before_the_words_that_count_them_and_nowhere_else() {
    for (tally, before, after) in [
        (did(0, 0, 0, 1, 3, 0), "", "1 tool, ran 3 commands"),
        (did(4, 2, 0, 2, 0, 0), "4 files, 2 searches, ", "2 tools"),
        (edited(did(0, 0, 0, 1, 0, 0), &["a.rs"], None), "1 file, ", "explored 1 tool"),
        (edited(did(2, 0, 0, 3, 1, 0), &["a.rs"], Some((1, 0))), "1 file, explored 2 files, ", "3 tools, ran 1 command"),
    ] {
        let phrase = tally.phrase(false);
        let at = phrase.chip.expect("a line that counts tools has the chip");
        assert_eq!(phrase.details.split_at(at), (before, after), "{}", phrase.plain());
    }
    for tally in [did(4, 2, 1, 0, 3, 1), edited(did(0, 0, 0, 0, 0, 0), &["a.rs"], None), Tally::default(), Tally { thoughts: 2, ..Tally::default() }] {
        assert_eq!(tally.phrase(false).chip, None, "no tools, no chip");
    }
    // The words are the words with it: a place that draws no chip says them as before.
    assert_eq!(did(0, 0, 0, 1, 3, 0).words(), "Explored 1 tool, ran 3 commands");
}

#[test]
fn the_stat_is_plus_and_minus_with_the_side_that_is_nothing_left_out_and_no_count_of_files() {
    let with = |added, removed| edited(did(0, 0, 0, 0, 86, 0), &FOUR, Some((added, removed))).words();
    assert_eq!(with(68, 0), "Edited 4 files, ran 86 commands +68", "Cursor's own: a bare plus");
    assert_eq!(with(3, 3), "Edited 4 files, ran 86 commands +3 -3", "Cursor's own");
    assert_eq!(with(0, 5), "Edited 4 files, ran 86 commands -5", "a bare minus");
    assert_eq!(with(0, 0), "Edited 4 files, ran 86 commands", "an edit that came to nothing says no stat");
    let phrase = edited(Tally::default(), &["a.rs"], Some((18, 3))).phrase(false);
    assert_eq!((phrase.plus(), phrase.minus(), phrase.stat()), (Some("+18".into()), Some("-3".into()), Some("+18 -3".into())));
    assert_eq!(phrase.plain(), "Edited 1 file +18 -3", "the stat is after the words with a space and no dot, and says nothing of files");
    let lone = Phrase { added: 0, removed: 2, ..Phrase::default() };
    assert_eq!((lone.plain().as_str(), lone.is_empty()), ("-2", false), "a stat alone is a line");
}

#[test]
fn the_files_that_were_edited_are_counted_once_and_by_the_calls_where_no_path_was_told() {
    let mut one_file = Tally::default();
    for _ in 0..3 {
        one_file.edit(&["src/a.rs"], None);
    }
    assert_eq!(one_file.words(), "Edited 1 file", "three edits of one file are one file");
    let mut no_paths = Tally::default();
    no_paths.edit(&[], None);
    no_paths.edit(&[], None);
    assert_eq!(no_paths.words(), "Edited 2 files", "where no path was told each call that changed files is one");
}

#[test]
fn the_verb_that_leads_is_the_present_one_while_the_batch_is_open_and_nothing_else_changes() {
    assert_eq!(did(0, 0, 0, 0, 69, 0).phrase(true).plain(), "Running 69 commands", "the task's own");
    let eight = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let tally = edited(did(5, 0, 0, 0, 92, 0), &eight, Some((17, 0)));
    assert_eq!(tally.phrase(true).plain(), "Editing 8 files, explored 5 files, ran 92 commands +17", "the task's own: only the verb of the line is the present one");
    assert_eq!(tally.phrase(false).plain(), "Edited 8 files, explored 5 files, ran 92 commands +17", "and when the batch settles it is the past, with the rest as it was");
    for (tally, now, past) in [
        (did(4, 1, 0, 0, 0, 0), "Exploring 4 files, 1 search", "Explored 4 files, 1 search"),
        (did(0, 0, 0, 0, 2, 1), "Running 2 commands, 1 agent", "Ran 2 commands, 1 agent"),
        (did(0, 0, 0, 0, 0, 1), "Starting 1 agent", "Started 1 agent"),
        (edited(Tally::default(), &["a"], None), "Editing 1 file", "Edited 1 file"),
    ] {
        assert_eq!((tally.phrase(true).plain().as_str(), tally.phrase(false).plain().as_str()), (now, past));
        assert_eq!(tally.words(), past, "`words` says the settled line");
    }
    let (open, shut) = (tally.phrase(true), tally.phrase(false));
    assert_ne!(open.action, shut.action);
    assert_eq!((&open.details, open.added, open.removed), (&shut.details, shut.added, shut.removed), "the details and the stat are the same line in the present and in the past");
}

#[test]
fn a_batch_of_thoughts_only_is_said_as_it_was_in_both_tenses() {
    let one = Tally { thoughts: 1, ..Tally::default() };
    let three = Tally { thoughts: 3, ..Tally::default() };
    for open in [true, false] {
        assert_eq!(one.phrase(open).plain(), "Thought");
        assert_eq!(three.phrase(open).plain(), "Thought 3 times");
    }
    assert_eq!(three.short().as_deref(), Some("thought 3 times"));
    assert_eq!(edited(three, &["a.rs"], None).words(), "Edited 1 file", "thinking is not counted when anything else was done");
}

#[test]
fn a_line_that_begins_with_the_time_has_what_was_done_after_it_and_the_stat_at_the_end() {
    let tally = edited(did(1, 0, 0, 0, 4, 0), &["a.rs"], Some((1, 1)));
    let time = || Some("Worked for 1s".to_string());
    assert_eq!(fold_line(time(), &tally), "Worked for 1s \u{b7} edited 1 file, explored 1 file, ran 4 commands +1 -1");
    let phrase = fold_phrase(time(), &tally, true);
    assert_eq!((phrase.head.as_deref(), phrase.stat().as_deref()), (Some("Worked for 1s"), Some("+1 -1")));
    assert_eq!(phrase.words(), "Worked for 1s \u{b7} editing 1 file, explored 1 file, ran 4 commands", "the verb of an open batch is the present one after the time too");
    // Mended to the new fact (b2499): the closed line was the time and no more (`closed_line`, b2039). The Thread asks for a line with no time now: a closed line says what was
    // done, as an open one does, and the time of the turn is the title of the stamp under its answer.
    assert_eq!(fold_phrase(None, &tally, false).plain(), tally.words(), "a line with no time says what was done");
    assert_eq!(fold_phrase(None, &tally, true).plain(), tally.phrase(true).plain());
    assert_eq!(fold_phrase(time(), &Tally { thoughts: 2, ..Tally::default() }, true), Phrase::said("Worked for 1s".into()), "a turn that only thought has its time and no words");
}

#[test]
fn the_short_form_names_what_was_changed_with_its_size_else_the_first_of_what_was_done() {
    assert_eq!(edited(did(4, 0, 0, 0, 0, 0), &["a", "b"], Some((18, 3))).short().as_deref(), Some("edited 2 files +18 -3"));
    assert_eq!(did(4, 2, 0, 0, 1, 0).short().as_deref(), Some("explored 4 files"));
    assert_eq!(did(0, 0, 0, 0, 3, 0).short().as_deref(), Some("ran 3 commands"));
    assert_eq!(Tally::default().short(), None);
}
