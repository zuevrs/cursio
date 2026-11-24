//! The next match of the find where the plan is (b3571). Enter in the bar, Command-G and F3 go on through the rows of the Thread that say the words, and then through the steps of the plan's card over
//! the field that say them, each with the ring that the row has (`plan-step-hit-N`, N from 0), and round to the first row; the count of the bar counts the steps with the rows. Cursor's plan find has the
//! same keys (`nextPlanFindMatch`: Enter in its bar; `planEditor.findNext`: F3 and Command-G). No agent runs: the Thread is told by hand.

use super::plan_find_escape::{lit, opened};
use super::*;

/// The step that has the ring of the match that is looked at.
pub(super) fn ringed(boxes: &Boxes, of: usize) -> Option<usize> {
    (0..of).find(|at| boxes.contains_key(format!("plan-step-hit-{at}").as_str()))
}

/// What the walk stands on: the row of the Thread that is looked at, the step of the card that has the ring, and the words of the count.
pub(super) type Standing = (Option<usize>, Option<usize>, String);

/// A key, the frames that follow it, and what the walk stands on after that. The clock goes on first, past the glide to a row (about 200 ms), so that the next press finds the list where a hand's
/// next press would.
pub(super) fn pressed(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, keys: &str) -> (Standing, Boxes) {
    window.press(keys, cx);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_at(window, cx, 860.0);
    let boxes = drawn_at(window, cx, 860.0);
    let find = &view.read(cx).find;
    ((find.item(), ringed(&boxes, 4), find.label()), boxes)
}

#[gpui_kit::test]
fn enter_in_the_bar_goes_on_from_the_last_row_through_the_lit_steps_of_the_card_and_round_to_the_first_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!((view.read(cx).find.item(), view.read(cx).find.label()), (Some(0), "1 of 7".to_string()), "three rows and four steps say it, and the walk begins at the first row");
        // The rows first: the plan's own row, and the last answer. The card stays over the field at the plan's own row too, in sight as it is: the walk has the steps still to come, and a card that went
        // with its chip there would take them away.
        let (state, boxes) = pressed(window, cx, &view, "enter");
        assert_eq!(state, (Some(2), None, "2 of 7".to_string()), "Enter in the bar is the next row: {:?}", names_with(&boxes, "plan-"));
        assert_eq!(lit(&boxes, 4), [0, 1, 2, 3], "the card is drawn at the plan's own row too: {:?}", names_with(&boxes, "plan-"));
        let (state, boxes) = pressed(window, cx, &view, "enter");
        assert_eq!((state.0, state.1), (Some(3), None), "and the last row of all");
        assert_eq!(lit(&boxes, 4), [0, 1, 2, 3], "the card is drawn there: {:?}", names_with(&boxes, "plan-"));
        // Then the steps of the card, each with the ring in its turn, and the count that counts them with the rows.
        for step in 0..4 {
            let (state, boxes) = pressed(window, cx, &view, "enter");
            assert_eq!(state, (None, Some(step), format!("{} of 7", 4 + step)), "step {step} is place {}: {:?}", 4 + step, names_with(&boxes, "plan-"));
            assert_eq!(lit(&boxes, 4), [0, 1, 2, 3], "and the others stay lit");
        }
        let (state, boxes) = pressed(window, cx, &view, "enter");
        assert_eq!(state, (Some(0), None, "1 of 7".to_string()), "from the last step it goes round to the first row");
        assert_eq!(ringed(&boxes, 4), None, "the ring is off the steps");
    })
    .unwrap();
}

#[gpui_kit::test]
fn f3_goes_on_as_command_g_does_with_the_keyboard_in_the_field_and_with_the_bar_shut_it_opens_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        let (state, _) = pressed(window, cx, &view, "f3");
        assert_eq!((state.0, state.1), (Some(2), None), "F3 is the next place, with the keyboard in the field of the message");
        let (state, _) = pressed(window, cx, &view, "f3");
        assert_eq!((state.0, state.1), (Some(3), None), "and the next");
        for step in 0..4 {
            let (state, _) = pressed(window, cx, &view, "f3");
            assert_eq!((state.0, state.1), (None, Some(step)), "and on through the steps");
        }
        // Option and Control with it are other keys.
        let before = view.read(cx).find.label();
        window.press("alt-f3", cx);
        window.press("ctrl-f3", cx);
        assert_eq!(view.read(cx).find.label(), before, "Option-F3 and Control-F3 are no step of the find");
        // Escape shuts the bar; F3 with it shut opens it, with the keyboard in it, as Command-G does.
        window.press("escape", cx);
        assert!(!view.read(cx).find.is_open());
        window.press("f3", cx);
        drawn_at(window, cx, 860.0);
        assert!(view.read(cx).find.is_open(), "F3 opens the bar where it is shut");
        assert!(view.read(cx).find_has_keyboard(window, cx), "and the keyboard is in it");
    })
    .unwrap();
}
