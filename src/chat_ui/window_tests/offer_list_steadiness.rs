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
