//! The previous match of the find where the plan is (b3655). Shift-Enter in the bar, Shift-Command-G and Shift-F3 go back along the road that the next match goes: from the first row round to the last
//! step of the plan's card over the field, and on back through its steps to the rows. Cursor's plan find has the same keys (`previousPlanFindMatch`: Shift-Enter in its bar;
//! `planEditor.findPrevious`: Shift-F3 and Shift-Command-G). No agent runs: the Thread is told by hand.

use super::plan_find_escape::opened;
use super::plan_find_next::{pressed, ringed};
use super::*;

#[gpui_kit::test]
fn shift_enter_in_the_bar_goes_back_from_the_first_row_to_the_last_step_and_through_the_steps_to_the_last_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        let (state, boxes) = pressed(window, cx, &view, "shift-enter");
        assert_eq!(state, (None, Some(3), "7 of 7".to_string()), "Shift-Enter from the first row is the last step: {:?}", names_with(&boxes, "plan-"));
        for step in (0..3).rev() {
            let (state, boxes) = pressed(window, cx, &view, "shift-enter");
            assert_eq!(state, (None, Some(step), format!("{} of 7", 4 + step)), "step {step} is place {}", 4 + step);
            assert_eq!(ringed(&boxes, 4), Some(step), "it has the ring");
        }
        let (state, _) = pressed(window, cx, &view, "shift-enter");
        assert_eq!((state.0, state.1), (Some(3), None), "and before the first step is the last row");
        let (state, _) = pressed(window, cx, &view, "shift-enter");
        assert_eq!((state.0, state.1), (Some(2), None), "the row before it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn shift_f3_goes_back_the_same_road_with_the_keyboard_in_the_field_of_the_message(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        let (state, _) = pressed(window, cx, &view, "shift-f3");
        assert_eq!((state.0, state.1), (None, Some(3)), "Shift-F3 from the first row is the last step, as Shift-Enter is");
        let (state, _) = pressed(window, cx, &view, "shift-f3");
        assert_eq!((state.0, state.1), (None, Some(2)), "and the step before it");
        for step in (0..2).rev() {
            let (state, _) = pressed(window, cx, &view, "shift-f3");
            assert_eq!((state.0, state.1), (None, Some(step)));
        }
        let (state, _) = pressed(window, cx, &view, "shift-f3");
        assert_eq!((state.0, state.1), (Some(3), None), "and before the first step is the last row");
    })
    .unwrap();
}
