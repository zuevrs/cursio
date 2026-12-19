//! The list of offers stays as the person has it while it is read again (b4844): a late answer of the disk does not put the arrow back on the first row, a press on a row takes the row that was
//! pressed and not whatever stands at its place now, and the skills are looked for again when the folder or the agent is another.

use super::mentions_and_drafts::a_project;
use super::*;

/// What is in the field, as a hand has typed it: the whole text and the caret after it, and the offers made for it (`add_text` is for words that are put in, and stands a blank line between them and
/// what was written, which would make the `@` a word of its own).
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// More words typed after what is in the field.
fn type_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert(text.to_string(), window, cx)))).unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Vec<String>, usize) {
    cx.update(|cx| view.read(cx).offers()).expect("the list is open")
}

#[gpui_kit::test]
fn the_arrow_stays_on_its_row_when_the_list_is_read_again_for_the_same_word_and_begins_again_for_another(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("offers-arrow")));
    write(cx, handle, &view, "see @");
    let (rows, first) = offered(cx, &view);
    assert!(rows.len() >= 4 && first == 0, "{rows:?}");
    view.update(cx, |view, cx| {
        view.offer_step(1, cx);
        view.offer_step(1, cx);
    });
    assert_eq!(offered(cx, &view).1, 2);
    // A late answer of the disk makes the offers again for the same word: the arrow is where the person put it.
    view.update(cx, |view, cx| view.offer(cx));
    assert_eq!(offered(cx, &view), (rows, 2), "the same rows, and the arrow on the row that it was on");
    // What is typed next is another word: the arrow begins at the first row.
    type_more(cx, handle, &view, "r");
    assert_eq!(offered(cx, &view).1, 0);
}

#[gpui_kit::test]
fn a_press_takes_the_row_that_was_pressed_wherever_the_list_has_put_it_and_nothing_where_it_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("offers-press")));
    write(cx, handle, &view, "see @");
    let (rows, _) = offered(cx, &view);
    let at = rows.iter().position(|row| row == "README.md").expect("the project's file is offered");
    let pressed = cx.update(|cx| view.read(cx).offering.as_ref().expect("a list").rows[at].clone());

    // The row is not offered any more by the time the press is heard: nothing is taken, and the list stands as it was.
    view.update(cx, |view, _| view.offering.as_mut().expect("a list").rows.retain(|row| *row != pressed));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_press(at, &pressed, window, cx))).unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).files.is_empty(), "no file was attached for a press on a row that is gone");
        assert_eq!(view.read(cx).draft(cx), "see @");
        assert!(view.read(cx).offers().is_some(), "the list is not let go of");
    });

    // The list is read again and a row comes in before the one that was pressed: the place that was drawn names another row now, and the press takes the row that it was made on.
    view.update(cx, |view, cx| view.offer(cx));
    view.update(cx, |view, _| view.offering.as_mut().expect("a list").rows.rotate_right(1));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_press(at, &pressed, window, cx))).unwrap();
    cx.run_until_parked();
    // Mended to the new fact: a chosen file is its chip in the words and no card over the field any more, so the row that was taken is read from the words.
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx), "see @README.md ", "the file that was pressed, and not the one that stands at its place now");
        assert!(view.read(cx).attached().is_empty(), "{:?}", view.read(cx).attached());
    });
}

#[test]
fn skills_are_looked_for_when_none_were_read_and_again_for_another_folder_or_agent_and_hand_made_ones_are_kept() {
    use super::super::view_offers::skills_to_read;
    let key = |folder: Option<&str>, agent: &str| (folder.map(PathBuf::from), agent.to_string());
    let here = key(Some("/work/a"), "Claude Code");
    assert!(skills_to_read(false, None, &here), "none were read");
    assert!(!skills_to_read(true, None, &here), "skills that were put in by hand are kept");
    assert!(!skills_to_read(true, Some(&here), &here), "read for these already");
    assert!(skills_to_read(true, Some(&key(Some("/work/b"), "Claude Code")), &here), "another folder");
    assert!(skills_to_read(true, Some(&key(Some("/work/a"), "Codex")), &here), "another agent");
    assert!(skills_to_read(true, Some(&key(None, "Claude Code")), &here), "a Thread that had no folder and has one now");
}

/// A list of `rows` rows with the row `at` chosen, offered a moment after one that began at `was`.
fn list_of(rows: usize, at: usize, was: Option<usize>) -> Offering {
    let word = crate::chat_offer::Word { kind: crate::chat_offer::Kind::File, range: 0..1, typed: String::new() };
    Offering::new(word, (0..rows).map(|ix| crate::chat_offer::Offer::File(format!("file-{ix}"))).collect(), vec![None; rows], at, was)
}

#[test]
fn the_list_moves_only_as_far_as_the_chosen_row_needs_to_stay_in_sight_and_never_past_its_last_row() {
    let mut offering = list_of(20, 0, None);
    assert_eq!(offering.top, 0);
    // Down: the list stands while the row is in sight, then goes one row at a time.
    for at in 1..OFFERS_SHOWN {
        offering.at = at;
        offering.keep_in_sight();
        assert_eq!(offering.top, 0, "row {at} is in sight");
    }
    for at in OFFERS_SHOWN..20 {
        offering.at = at;
        offering.keep_in_sight();
        assert_eq!(offering.top, at + 1 - OFFERS_SHOWN, "row {at} is the last in sight");
    }
    // Up: it stands again while the row is in sight.
    for at in (12..20).rev() {
        offering.at = at;
        offering.keep_in_sight();
        assert_eq!(offering.top, 12, "row {at} is in sight");
    }
    offering.at = 3;
    offering.keep_in_sight();
    assert_eq!(offering.top, 3, "and goes up as far as the row that is chosen");
    // A list that is shorter than what is in sight, and one that was further down than it is now.
    assert_eq!(list_of(3, 2, Some(9)).top, 0);
    assert_eq!(list_of(OFFERS_SHOWN + 2, 0, Some(7)).top, 0, "the row that is chosen is in sight at the top");
    assert_eq!(list_of(OFFERS_SHOWN + 2, OFFERS_SHOWN + 1, Some(9)).top, 2, "and never so far down that the foot of the list is empty");
}

#[test]
fn a_row_that_the_pointer_takes_the_choice_to_never_moves_the_list_under_it() {
    for top in 0..=12 {
        for at in top..top + OFFERS_SHOWN {
            assert_eq!(list_of(20, at, Some(top)).top, top, "row {at} in a list that begins at row {top}");
        }
    }
}

/// The list of the passages of a Thread as the window makes it: its head, the row that adds where something is marked, the notes that explain the list, and `count` passages.
fn passages_list(marked: usize, notes: usize, count: usize, at: usize, was: Option<usize>) -> Offering {
    use crate::chat_offer::{Kind, Offer, PassageNote, PassagePlace, PassageRow, Quoting, Word};
    let mut rows = vec![Offer::Quoting(Quoting { name: "The plan".into(), marked })];
    rows.extend((marked > 0).then_some(Offer::QuoteAdd(marked)));
    rows.extend((0..notes).map(|at| Offer::PassageNote(PassageNote { title: format!("note {at}"), why: "why".into() })));
    rows.extend((0..count).map(|at| {
        Offer::Passage(PassageRow { at, by_person: false, line: format!("step {at}"), place: PassagePlace::Part(at + 1, count), marked: false, too_long: false, hidden: false, tip: String::new() })
    }));
    let doors = vec![None; rows.len()];
    Offering::new(Word { kind: Kind::File, range: 0..1, typed: String::new() }, rows, doors, at, was)
}

#[test]
fn the_head_of_the_passages_and_the_row_that_adds_stay_in_sight_while_the_rest_of_a_long_list_scrolls() {
    // Ten steps of a plan with two of them marked and two notes over them: fourteen rows, with the newest step resting, as the window opens them.
    let total = 2 + 2 + 10;
    let mut list = passages_list(2, 2, 10, total - 1, None);
    assert_eq!(list.pinned, 2, "the head and the row that adds");
    let sight: Vec<usize> = list.in_sight().collect();
    assert_eq!(sight.len(), OFFERS_SHOWN, "the room is what it always was");
    assert_eq!(sight[..2], [0, 1], "the head and the row that adds are in sight though the newest step rests");
    assert_eq!(sight.last(), Some(&(total - 1)), "and so is the row that rests");
    // Walked from one end to the other and back: the two rows stay, the chosen row is in sight, and no row is drawn twice or out of order.
    for at in (0..total).chain((0..total).rev()) {
        list.at = at;
        list.keep_in_sight();
        let sight: Vec<usize> = list.in_sight().collect();
        assert!(sight.len() <= OFFERS_SHOWN && sight.starts_with(&[0, 1]), "row {at}: {sight:?}");
        assert!(sight.contains(&at), "row {at} is in sight: {sight:?}");
        assert!(sight.windows(2).all(|pair| pair[0] < pair[1]), "row {at}, in order and none twice: {sight:?}");
    }
    // The pointer that takes the choice to a row that is in sight never moves the list under it, the pinned rows included.
    for top in 2..=(total - 6) {
        for at in (0..2).chain(top..top + 6) {
            assert_eq!(passages_list(2, 2, 10, at, Some(top)).top, top, "row {at} in a list that begins at row {top}");
        }
    }
    // A list that is as long as the room has nothing to scroll and pins nothing, and with nothing marked there is only the head to keep.
    assert_eq!(passages_list(0, 0, OFFERS_SHOWN - 1, 0, None).pinned, 0);
    assert_eq!(passages_list(0, 0, OFFERS_SHOWN + 4, OFFERS_SHOWN + 4, None).pinned, 1);
    assert_eq!(passages_list(1, 0, OFFERS_SHOWN + 4, OFFERS_SHOWN + 5, None).in_sight().take(2).collect::<Vec<_>>(), [0, 1]);
}

#[gpui_kit::test]
fn the_pointer_takes_the_choice_to_the_row_it_is_on_and_a_row_that_is_gone_takes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("offers-pointer")));
    write(cx, handle, &view, "see @");
    let (rows, first) = offered(cx, &view);
    assert!(rows.len() >= 4 && first == 0, "{rows:?}");
    view.update(cx, |view, cx| view.offer_point(2, cx));
    assert_eq!(offered(cx, &view).1, 2, "the choice is where the pointer is, and the list has the one chosen row");
    view.update(cx, |view, cx| view.offer_point(rows.len() + 3, cx));
    assert_eq!(offered(cx, &view).1, 2, "a row that is not in the list is not chosen by a pointer that was left behind by it");
    view.update(cx, |view, cx| view.offer_step(1, cx));
    assert_eq!(offered(cx, &view).1, 3, "and the arrow goes on from where the pointer put the choice");
}
