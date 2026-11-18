//! The press of a script that names a control (`ctl`, `tapctl`): it lands on the control where it stands when the button goes down, and not where it stood when the step began.
//!
//! A row whose parts arrive while the pointer hovers (a branch name, the chip that says where the work runs) pushes the control away, and the place that the pointer was taken to is then
//! another control's, or nobody's: the press hit a note, a field or a gap and the script read a state that no press had made. The tap looks for the control's box again after its hover frames.

use super::aim_again;

#[test]
fn the_pointer_is_taken_again_only_to_a_control_that_has_moved_away_from_it() {
    let button = [0.0, 60.0, 120.0, 30.0];
    assert_eq!(aim_again((60.0, 15.0), Some(button)), Some((60.0, 75.0)), "the button stands lower now: its middle");
    assert_eq!(aim_again((60.0, 75.0), Some(button)), None, "the pointer is on it");
    assert_eq!(aim_again((3.0, 61.0), Some(button)), None, "anywhere on the box is on it: the press lands on the box and not on its middle");
    assert_eq!(aim_again((120.0, 90.0), Some(button)), None, "the edge is on it");
    assert_eq!(aim_again((60.0, 59.0), Some(button)), Some((60.0, 75.0)), "a point short of the box is not");
    assert_eq!(aim_again((60.0, 15.0), None), None, "a control that is not drawn says nothing of where it went: the press goes where the pointer is");
}

#[cfg(feature = "offscreen")]
mod under_the_pointer {
    use super::super::{draw_now, mouse_tap};
    use crate::shell::Shell;
    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TestAppContext, WeakEntity, Window,
        WindowOptions, div, point, px,
    };
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    /// A column of a note over a button. The note has no height until a part of the row has arrived, and then `ARRIVED` of it; the button counts what presses it.
    const ARRIVED: f32 = 60.0;

    struct Stage {
        note: f32,
        presses: Rc<Cell<u32>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let presses = self.presses.clone();
            let button = div().id("stage-button").w(px(120.0)).h(px(30.0)).flex_none().on_click(move |_, _, _| presses.set(presses.get() + 1));
            div()
                .w(px(300.0))
                .h(px(200.0))
                .flex()
                .flex_col()
                .child(div().w(px(300.0)).h(px(self.note)).flex_none())
                .child(crate::probe::named(button, || "stage-button".to_string()))
        }
    }

    /// The tap that a script makes on `stage-button` while `during_the_hover` happens after the pointer has come in and a frame was drawn: the presses that the button counted, and
    /// where the button stood when the step began and where it stands at the end.
    fn tapped_while(cx: &mut TestAppContext, during_the_hover: impl FnOnce(&mut TestAppContext, &gpui_kit::Entity<Stage>)) -> (u32, f32, f32) {
        let _guard = crate::probe::lock_window();
        let presses = Rc::new(Cell::new(0));
        let (window, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Stage { note: 0.0, presses: presses.clone() })).expect("a window")
        });
        let mut app = cx.to_async();
        // A window does not have all of itself in its first frame: draw as the steps of a script do, until the button is there.
        for _ in 0..4 {
            draw_now(&window, &mut app);
        }
        let (x, y) = crate::probe::centre("stage-button").expect("the button is drawn");
        let began_at = y;
        let (done, shell) = (Rc::new(Cell::new(false)), WeakEntity::<Shell>::new_invalid());
        let task = cx.spawn({
            let done = done.clone();
            move |mut app| async move {
                // What a script's `ctl` looks for: the box of the button as the last frame drew it.
                let aim = || crate::probe::drawn_of("stage-button").map(|(x, y, width, height, ..)| [x, y, width, height]);
                mouse_tap(&window, &shell, &mut app, point(px(x), px(y)), Modifiers::none(), false, &aim).await;
                done.set(true);
            }
        });
        // The tap has moved the pointer in and drawn its first frame: now the part of the row arrives, and the frames that follow draw the button lower.
        cx.run_until_parked();
        during_the_hover(cx, &view);
        for _ in 0..40 {
            if done.get() {
                break;
            }
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.run_until_parked();
        }
        assert!(done.get(), "the tap ended");
        drop(task);
        let (_, ended_at) = crate::probe::centre("stage-button").unwrap_or((x, f32::NAN));
        (presses.get(), began_at, ended_at)
    }

    #[gpui_kit::test]
    fn a_press_lands_on_the_control_that_a_late_part_of_the_row_pushed_away_while_the_pointer_hovered(cx: &mut TestAppContext) {
        let (presses, began_at, ended_at) = tapped_while(cx, |cx, view| {
            view.update(cx, |stage, cx| {
                stage.note = ARRIVED;
                cx.notify();
            });
        });
        assert!((ended_at - began_at - ARRIVED).abs() < 0.5, "the part of the row did arrive and the button stands lower by its height ({began_at} to {ended_at})");
        assert_eq!(presses, 1, "the press went to the button where it stood when the button went down, and not to the note that came to its old place");
    }

    #[gpui_kit::test]
    fn a_control_that_stays_where_it_is_is_pressed_once_as_it_was(cx: &mut TestAppContext) {
        let (presses, began_at, ended_at) = tapped_while(cx, |_, _| {});
        assert!((ended_at - began_at).abs() < 0.01, "nothing moved ({began_at} to {ended_at})");
        assert_eq!(presses, 1, "a tap on a steady control is one press");
    }
}
