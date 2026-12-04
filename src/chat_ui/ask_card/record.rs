//! What an answered question leaves in the Thread (b2063, N07): ONE card of the Thread's own style (`thread_card`) in the place of the bare line.
//! A set of questions that the program keeps (`Shape::kept`, one id for all of them) is `3 questions` with a row `Scope -> Desktop, iOS` for each, and
//! so are the fields of a form that the window pages through (`Shape::paged`, one ask for the whole form), which are answered together the same way;
//! a question that was asked alone is one row `Question  Depth -> Deep dive`, and a question that was closed with no answer says `Not answered` (and
//! one that was let go, `Skipped`), both in the quiet ink. The line that a permission leaves (`Allowed`, `Skipped <command>`) and the plan's
//! (`Plan  Approved ...`) are not questions and stay as they were.
//!
//! The program says what a set was answered with as ONE label, the answers of the questions joined by ` · `, so the record can name each question
//! only where the window saw it asked: the names are what `AskState::note_name` remembered while the card stood at each of them. A Thread that is
//! read from a file, or a window that opened in the middle of a set, has no names, and its rows are numbered (`Question 2`).

use super::*;
use crate::chat_ui::thread_card::{self, Head, Seat, ThreadCard};

/// The most letters of a question that a row says as its name.
const NAME_MOST: usize = 40;

/// How the program joins the answers of the questions of a set into the one label of the ask (`Query::said`).
const JOINED_BY: &str = " \u{b7} ";

/// Whether the questions of an ask are one set that is answered together, with ONE label for all of them: the program keeps the set (`kept`), or the
/// ask is a form whose fields the window pages through (`paged`). A form that was not taken for one left a single row, named for the last field, that said
/// the answers of every field as that field's own.
fn answered_together(shape: &chat::Shape) -> bool {
    shape.kept || shape.paged
}

/// A question as a row says it: the first words of what was asked, in one line.
pub(crate) fn name_of(ask: &Ask) -> String {
    cut_to(first_line(&question_of(&ask.title).0), NAME_MOST)
}

/// One row of the record: the question, what it was answered with, and whether that is a word of the Thread's own (`Not answered`, `Skipped`) said quietly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: String,
    pub said: String,
    pub quiet: bool,
}

/// Whether an answer says that nothing was chosen: the question was let go (`Skipped`) or closed (`Not answered`).
fn nothing(said: &str) -> bool {
    // The words are the window's (`answer_words` says them in its language), and a part of a label that the program kept is in English: both are found.
    said == chat::SKIPPED || said == "Not answered" || said == crate::i18n::text(chat::SKIPPED) || said == tr!("Not answered")
}

/// The rows of the record of an answered question, or none when the record is the line's own (a permission, a plan, a set whose answers cannot be told
/// from each other). `names` are the questions of a set as the window saw them, where it did.
pub(crate) fn entries(ask: &Ask, answer: &chat::Answer, names: Option<&[String]>, from: Option<&str>) -> Option<Vec<Entry>> {
    if ask.what != AskKind::Question {
        return None;
    }
    let of = ask.shape.step.map_or(1, |(_, of)| of).max(1);
    let kept_set = answered_together(&ask.shape) && of > 1;
    let mut rows = if kept_set {
        let name = |at: usize| names.and_then(|names| names.get(at)).filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| tr_f!("Question {n}", n = at + 1));
        let said: Vec<String> = match answer.label.as_deref() {
            None => vec![answer_words(ask, answer); of],
            Some(label) if label == chat::SKIPPED => vec![answer_words(ask, answer); of],
            Some(label) => {
                let parts: Vec<String> = label.split(JOINED_BY).map(|part| plain(part).trim().to_string()).collect();
                if parts.len() != of {
                    return None;
                }
                parts
            }
        };
        said.into_iter().enumerate().map(|(at, said)| Entry { name: name(at), quiet: nothing(&said), said }).collect::<Vec<_>>()
    } else {
        let said = answer_words(ask, answer);
        vec![Entry { name: name_of(ask), quiet: nothing(&said), said }]
    };
    if let (Some(from), Some(last)) = (from, rows.last_mut()) {
        last.said = line_words(&last.said, Some(from.to_string()));
    }
    Some(rows)
}

/// How many sets have their questions remembered: the oldest go first. A Thread that goes on for days asks many.
const MOST_SETS: usize = 32;

/// Remembers the question that a card stands at, for the set or the form it is one of, so that the record can name each row when it is answered (the program
/// keeps the answers as ONE label and not the questions). A question that is asked alone is its own name in the record and needs none.
pub(crate) fn note_name(names: &mut std::collections::BTreeMap<u64, Vec<String>>, ask: &Ask) {
    let Some((at, of)) = ask.shape.step.filter(|(_, of)| answered_together(&ask.shape) && *of > 1) else { return };
    let row = names.entry(ask.id).or_default();
    if row.len() != of {
        row.resize(of, String::new());
    }
    if let Some(slot) = row.get_mut(at) {
        *slot = name_of(ask);
    }
    while names.len() > MOST_SETS {
        let Some(oldest) = names.keys().next().copied() else { break };
        names.remove(&oldest);
    }
}

/// The record as a card: the head `3 questions` over a row for each of a set, and for a question that was asked alone no head, its one row after the
/// mark and the word `Question`. The card is known by the number of its ask (`chat-answered-N`, as the line was), each row by its place (`-row-N`).
pub(crate) fn card(ask: &Ask, rows: Vec<Entry>, theme: Theme) -> AnyElement {
    let id = ask.id;
    let quiet = dim(theme);
    let mark = || glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.text_faint);
    let several = rows.len() > 1;
    let line = |at: usize, entry: &Entry| -> AnyElement {
        let said = if entry.quiet { quiet } else { theme.text };
        // A set's rows stand under the head's title; a question that is asked alone has the mark and the word `Question` before its words.
        let before = thread_card::SIDE + if several { thread_card::SIGN + thread_card::GAP } else { 0.0 };
        named(
            div()
                .w_full()
                .min_w_0()
                .min_h(px(thread_card::ROW))
                .pl(px(before))
                .pr(px(thread_card::SIDE))
                .flex()
                .items_center()
                .gap(px(thread_card::GAP))
                .text_size(px(thread_card::NAME))
                .line_height(px(thread_card::LINE))
                .when(!several, |this| {
                    this.child(div().flex_none().w(px(thread_card::SIGN)).child(mark()))
                        .child(div().flex_none().text_color(quiet).child(tr!("Question")))
                })
                .child(div().min_w_0().truncate().text_color(quiet).child(SharedString::from(entry.name.clone())))
                .child(div().flex_none().text_color(quiet).child("\u{2192}"))
                .child(div().flex_1().min_w_0().text_color(said).child(SharedString::from(entry.said.clone()))),
            move || format!("chat-answered-{id}-row-{at}"),
        )
        .into_any_element()
    };
    let rows: Vec<AnyElement> = rows.iter().enumerate().map(|(at, entry)| line(at, entry)).collect();
    let card = ThreadCard::new(Seat::Thread, theme).named(format!("chat-answered-{id}"));
    let card = if several {
        let count = tr_n!(rows.len(), "{n} question", "{n} questions");
        card.head(Head::new(("answered", id as usize), count).sign(mark()))
    } else {
        card
    };
    card.parts(rows).element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(what: AskKind, title: &str, kept: bool, step: Option<(usize, usize)>) -> Ask {
        Ask { id: 5, what, title: title.into(), details: Vec::new(), offers: Vec::new(), shape: chat::Shape { kept, step, ..chat::Shape::default() }, answer: None }
    }

    fn said(label: Option<&str>, ok: bool) -> chat::Answer {
        chat::Answer { label: label.map(str::to_string), ok }
    }

    fn pairs(rows: &[Entry]) -> Vec<(&str, &str, bool)> {
        rows.iter().map(|row| (row.name.as_str(), row.said.as_str(), row.quiet)).collect()
    }

    #[test]
    fn a_question_that_was_asked_alone_is_one_row_with_its_words_and_its_answer() {
        let one = ask(AskKind::Question, "Which parser for the config files?", false, None);
        let rows = entries(&one, &said(Some("nom"), true), None, None).expect("a row");
        assert_eq!(pairs(&rows), [("Which parser for the config files?", "nom", false)]);
        let rows = entries(&one, &said(Some("nom"), true), None, Some("the rail")).expect("a row");
        assert_eq!(rows[0].said, "nom \u{b7} answered from the rail", "where it was answered from is said after the answer, as the line said it");
    }

    #[test]
    fn a_question_that_was_closed_or_let_go_says_so_quietly() {
        let one = ask(AskKind::Question, "Ship?", false, None);
        assert_eq!(pairs(&entries(&one, &said(None, false), None, None).unwrap()), [("Ship?", "Not answered", true)]);
        assert_eq!(pairs(&entries(&one, &said(Some(chat::SKIPPED), false), None, None).unwrap()), [("Ship?", "Skipped", true)]);
    }

    #[test]
    fn a_question_that_was_closed_or_let_go_is_quiet_in_the_words_of_the_window_too() {
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let one = ask(AskKind::Question, "Ship?", false, None);
        // The words are the window's (`answer_words`), which in Russian are not the English that the code spells: what says that nothing was chosen is found by its meaning.
        assert_eq!(pairs(&entries(&one, &said(None, false), None, None).unwrap()), [("Ship?", "Без ответа", true)]);
        assert_eq!(pairs(&entries(&one, &said(Some(chat::SKIPPED), false), None, None).unwrap()), [("Ship?", "Пропущено", true)]);
        // A set that was let go is a row for each, all quiet; and an answer that is the agent's own word `Skipped` in a label is the one that it says.
        let set = ask(AskKind::Question, "Deadline?", true, Some((2, 3)));
        let rows = entries(&set, &said(Some(chat::SKIPPED), false), None, None).expect("rows");
        assert!(rows.len() == 3 && rows.iter().all(|row| row.quiet && row.said == "Пропущено"), "{rows:?}");
        let rows = entries(&set, &said(Some("Desktop \u{b7} A table \u{b7} Skipped"), true), None, None).expect("rows");
        let answers: Vec<(&str, bool)> = rows.iter().map(|row| (row.said.as_str(), row.quiet)).collect();
        assert_eq!(answers, [("Desktop", false), ("A table", false), ("Skipped", true)]);
    }

    #[test]
    fn a_set_is_a_row_for_each_question_from_the_one_label_the_program_kept() {
        let set = ask(AskKind::Question, "Deadline?", true, Some((2, 3)));
        let names = ["Scope".to_string(), "Format".to_string(), "Deadline".to_string()];
        let label = "Desktop, iOS \u{b7} A short table \u{b7} Skipped";
        let rows = entries(&set, &said(Some(label), true), Some(&names), None).expect("rows");
        assert_eq!(pairs(&rows), [("Scope", "Desktop, iOS", false), ("Format", "A short table", false), ("Deadline", "Skipped", true)]);
    }

    #[test]
    fn the_fields_of_a_form_are_a_row_for_each_as_a_set_is_and_not_the_answers_of_all_given_to_the_last() {
        // One ask for the whole form (`Shape::paged`, the program holds the answers and tells them at the last): the label is every field's answer, joined.
        let mut form = ask(AskKind::Question, "Which parts?", false, Some((1, 2)));
        form.shape.paged = true;
        let names = ["Which change?".to_string(), "Which parts?".to_string()];
        let rows = entries(&form, &said(Some("Ship it \u{b7} Tests"), true), Some(&names), None).expect("rows");
        assert_eq!(pairs(&rows), [("Which change?", "Ship it", false), ("Which parts?", "Tests", false)]);
        let rows = entries(&form, &said(Some("Ship it \u{b7} Tests"), true), None, Some("the rail")).expect("rows");
        assert_eq!(pairs(&rows), [("Question 1", "Ship it", false), ("Question 2", "Tests \u{b7} answered from the rail", false)], "no names: numbered, and the rail is said after the last");
        assert!(entries(&form, &said(Some("only the first had an answer"), true), Some(&names), None).is_none(), "two fields and one answer: the line says what there is");
        let rows = entries(&form, &said(Some(chat::SKIPPED), false), Some(&names), None).expect("rows");
        assert!(rows.len() == 2 && rows.iter().all(|row| row.quiet && row.said == "Skipped"), "a form that was let go is a row for each, none answered: {rows:?}");
        // A form of one field is a question asked alone.
        form.shape.step = Some((0, 1));
        assert_eq!(pairs(&entries(&form, &said(Some("Tests"), true), None, None).unwrap()), [("Which parts?", "Tests", false)]);
    }

    #[test]
    fn a_set_that_was_never_seen_asked_has_numbered_rows_and_one_that_does_not_add_up_is_left_to_the_line() {
        let set = ask(AskKind::Question, "Deadline?", true, Some((2, 3)));
        let rows = entries(&set, &said(Some("a \u{b7} b \u{b7} c"), true), None, None).expect("rows");
        assert_eq!(pairs(&rows), [("Question 1", "a", false), ("Question 2", "b", false), ("Question 3", "c", false)]);
        assert!(entries(&set, &said(Some("only one answer"), true), None, None).is_none(), "three questions and one answer: the line says what there is");
        let rows = entries(&set, &said(None, false), None, None).expect("rows");
        assert_eq!(rows.len(), 3, "a set that was closed is a row for each, none answered");
        assert!(rows.iter().all(|row| row.quiet && row.said == "Not answered"));
    }

    #[test]
    fn the_names_of_a_set_are_remembered_as_its_questions_are_asked_and_a_question_alone_is_not() {
        let mut names = std::collections::BTreeMap::new();
        for (at, title) in ["Scope?", "Format?", "Deadline?"].into_iter().enumerate() {
            note_name(&mut names, &ask(AskKind::Question, title, true, Some((at, 3))));
        }
        assert_eq!(names.get(&5).map(Vec::as_slice), Some(["Scope?".to_string(), "Format?".to_string(), "Deadline?".to_string()].as_slice()));
        note_name(&mut names, &ask(AskKind::Question, "Alone?", false, None));
        note_name(&mut names, &ask(AskKind::Question, "Not kept?", false, Some((0, 2))));
        assert_eq!(names.len(), 1, "a question that is not one of a set or of a form has nothing to remember");
        let mut field = ask(AskKind::Question, "Which parts?", false, Some((1, 2)));
        field.id = 6;
        field.shape.paged = true;
        note_name(&mut names, &field);
        assert_eq!(names.get(&6).map(Vec::as_slice), Some(["".to_string(), "Which parts?".to_string()].as_slice()), "a field of a form is remembered at its place");
    }

    #[test]
    fn a_question_that_was_asked_again_changes_its_name_and_the_oldest_sets_are_forgotten() {
        let mut names = std::collections::BTreeMap::new();
        note_name(&mut names, &ask(AskKind::Question, "First?", true, Some((0, 2))));
        note_name(&mut names, &ask(AskKind::Question, "Better?", true, Some((0, 2))));
        assert_eq!(names[&5][0], "Better?");
        for id in 100..100 + 2 * MOST_SETS as u64 {
            let mut one = ask(AskKind::Question, "Q?", true, Some((0, 2)));
            one.id = id;
            note_name(&mut names, &one);
        }
        assert_eq!(names.len(), MOST_SETS, "the most that are kept");
        assert!(!names.contains_key(&5), "the oldest went first");
    }

    #[test]
    fn a_permission_and_a_plan_are_no_questions_and_keep_their_lines() {
        let permission = ask(AskKind::Permission, "Run cargo test?", false, None);
        assert!(entries(&permission, &said(Some("Allow once"), true), None, None).is_none());
        let plan = ask(AskKind::Plan, "Plan", false, None);
        assert!(entries(&plan, &said(Some("Yes"), true), None, None).is_none());
    }

    #[test]
    fn a_name_is_the_first_line_of_the_question_cut_to_a_row() {
        let long = ask(AskKind::Question, &format!("{}\nsecond line", "w".repeat(200)), false, None);
        let name = name_of(&long);
        assert!(name.chars().count() <= NAME_MOST, "{name:?}");
        assert!(name.ends_with('\u{2026}') && !name.contains("second"), "{name:?}");
    }
}
