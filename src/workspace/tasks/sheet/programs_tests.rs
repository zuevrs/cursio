//! What the question of an archive says of the programs that go with the task (`programs_words`, `archive_lines`): how many, and the first three of them by name,
//! in the words of the window's language. With none running the question says what it said.

use super::*;
use crate::i18n::Lang;

fn state() -> worktree::State {
    worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), ..Default::default() }
}

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn three_programs_are_counted_and_named_under_what_is_lost_and_none_leaves_the_question_as_it_was() {
    let programs = named(&["npm run dev", "tail -f app.log", "cargo watch"]);
    let lines = archive_lines(&state(), false, None, &programs);
    assert_eq!(lines.len(), 2, "what is lost, and the programs under it");
    assert_eq!(lines[0].0, archive_words_for(&state(), false, None).0, "the first line is what it always was");
    assert_eq!(lines[1].0, "It also stops 3 programs: npm run dev, tail -f app.log, cargo watch.");
    assert!(matches!(lines[1].1, Line::Plain), "the programs are not a loss of work, so the line is plain");

    for (working, merged_pr) in [(false, None), (true, None), (true, Some(7))] {
        let none = archive_lines(&state(), working, merged_pr, &[]);
        assert_eq!(none.len(), 1, "no program, no second line");
        assert_eq!(none[0].0, archive_words_for(&state(), working, merged_pr).0);
    }
}

#[test]
fn an_agent_at_work_and_the_programs_it_left_are_two_lines_and_neither_hides_the_other() {
    let lines = archive_lines(&state(), true, None, &named(&["vite"]));
    assert_eq!(lines.len(), 2);
    assert!(lines[0].0.ends_with("An agent is working in it and will be stopped."));
    assert_eq!(lines[1].0, "It also stops 1 program: vite.");
}

#[test]
fn a_list_longer_than_three_names_the_first_three_and_counts_the_rest() {
    assert_eq!(programs_words(&[]), None);
    assert_eq!(programs_words(&named(&["a", "b", "c"])).as_deref(), Some("It also stops 3 programs: a, b, c."));
    assert_eq!(programs_words(&named(&["a", "b", "c", "d"])).as_deref(), Some("It also stops 4 programs: a, b, c and 1 more."));
    assert_eq!(programs_words(&named(&["a", "b", "c", "d", "e", "f"])).as_deref(), Some("It also stops 6 programs: a, b, c and 3 more."));
}

#[test]
fn the_count_takes_the_form_of_its_number_in_russian() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(programs_words(&named(&["vite"])).as_deref(), Some("Также остановит 1 программу: vite."));
    assert_eq!(programs_words(&named(&["a", "b"])).as_deref(), Some("Также остановит 2 программы: a, b."));
    assert_eq!(programs_words(&named(&["a", "b", "c", "d", "e"])).as_deref(), Some("Также остановит 5 программ: a, b, c и ещё 2."));
}
