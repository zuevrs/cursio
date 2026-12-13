//! The name of a schedule is held up against the others by the writer as the reader of the config holds it (`fold::lower` of its one word): a letter written as one character and the same letter
//! written as a letter and its mark are one letter, and so are `İ` and `i`. The reader keeps the first of two names that are one and leaves the second out of the list ("is a second schedule of
//! that name"), so a name that the writer takes for another that is not the reader's can leave out a schedule that was running.

use super::*;

/// Two spellings that the reader takes for one name: the accent as one character and as a letter and its mark, and the dotted capital of Turkish and the plain letter.
const ALIKE: [(&str, &str); 2] = [("Caf\u{e9}", "Cafe\u{301}"), ("istanbul", "\u{130}stanbul")];

fn schedule(name: &str) -> ScheduleFields {
    ScheduleFields { name: name.into(), when: "daily 03:00".into(), command: Some("make".into()), ..Default::default() }
}

fn written(name: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n")
}

#[test]
fn a_schedule_is_not_added_under_a_name_that_the_reader_takes_for_another_ones() {
    for (first, again) in ALIKE {
        // What the writer has to keep from: the reader keeps the first and leaves the second out.
        let read = Config::parse(&format!("{}\n{}", written(first), written(again))).unwrap().schedules;
        assert_eq!(read.list.len(), 1, "{first:?} and {again:?} are one name to the reader");
        assert!(read.problems.iter().any(|problem| problem.contains("is a second schedule of that name")), "{:?}", read.problems);
        // So the writer refuses it with its own sentence, as it refuses a name that is the same in other letters.
        let said = apply(&written(first), &[Change::AddSchedule(schedule(again))]).unwrap_err();
        // Mended to the new fact: the file is called the settings file in every sentence that names it.
        assert!(said.contains("is in the settings file already"), "{first:?}, then {again:?} added: {said}");
    }
}

#[test]
fn a_schedule_is_not_called_by_the_name_of_another_in_a_spelling_that_would_leave_one_of_them_out() {
    for (first, again) in ALIKE {
        // The schedule that is renamed stands after the one that has the name, and before it: in the second file the renamed one would be the first of the two to the reader, and the one that was
        // there, and ran, would be the one left out of the list, with the check of the name that was written passing.
        for file in [format!("{}\n{}", written(first), written("other")), format!("{}\n{}", written("other"), written(first))] {
            let said = apply(&file, &[Change::UpdateSchedule { name: "other".into(), fields: schedule(again) }]).unwrap_err();
            // Mended to the new fact: the file is called the settings file in every sentence that names it.
            assert!(said.contains("is in the settings file already"), "{first:?}, then another called {again:?}: {said}");
        }
    }
}
