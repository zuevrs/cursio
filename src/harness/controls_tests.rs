//! The `controls` step of a script (`controls /tmp/c.txt [fresh]`): the file it writes and whether the dump is only what the window draws now.

use super::controls_request;

#[test]
fn a_controls_step_names_its_file_and_may_ask_for_what_is_drawn_now() {
    assert_eq!(controls_request("/tmp/c.txt"), ("/tmp/c.txt", false), "the file only: what the registry has, as it always was");
    assert_eq!(controls_request("/tmp/c.txt fresh"), ("/tmp/c.txt", true), "the word after the file asks for the dump of what is drawn now");
    assert_eq!(controls_request("  /tmp/c.txt   fresh  "), ("/tmp/c.txt", true), "the spaces round the words do not matter");
    assert_eq!(controls_request("/tmp/c.txt stale"), ("/tmp/c.txt", false), "a word that is not `fresh` asks for nothing");
    assert_eq!(controls_request(""), ("", false), "no file: nothing is written, and nothing is forgotten");
}

/// What `controls` lists is what the last frame of the window drew, and a step begins with a frame (b1070): the harness draws a window with `draw_now`, and a control that the view
/// no longer draws is gone from the registry when that frame ends, so `ctl NAME` finds no box where nothing is. The rule with two windows is pinned in `probe.rs`.
#[cfg(feature = "offscreen")]
mod drawn_by_a_step {
    use super::super::draw_now;
    use gpui_kit::{AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, WindowOptions, div, px};

    /// A column of two named boxes, or of the first alone: what a pane was while it held a Thread and what it is once a Terminal has taken its place.
    struct Stage {
        both: bool,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let box_of = |name: &'static str| crate::probe::named(div().w(px(80.0)).h(px(20.0)).flex_none(), move || name.to_string());
            div().w(px(300.0)).h(px(100.0)).flex().flex_col().child(box_of("stage-first")).children(self.both.then(|| box_of("stage-second")))
        }
    }

    #[gpui_kit::test]
    fn a_control_that_the_view_left_out_of_the_frame_that_a_step_draws_is_not_listed_afterwards(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let (window, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Stage { both: true })).expect("a window")
        });
        let mut app = cx.to_async();
        // A window does not have all of itself in its first frame: draw as the steps of a script do, until the two boxes are there.
        for _ in 0..4 {
            draw_now(&window, &mut app);
        }
        let listed = crate::probe::all();
        assert!(listed.contains("stage-first") && listed.contains("stage-second"), "both boxes are drawn: {listed}");
        // The view draws the first box alone now: the frame of the next step is the one that takes the second out of the list.
        view.update(cx, |stage, cx| {
            stage.both = false;
            cx.notify();
        });
        draw_now(&window, &mut app);
        let listed = crate::probe::all();
        assert!(listed.contains("stage-first"), "the box that is still drawn stays: {listed}");
        assert!(!listed.contains("stage-second"), "the box that the frame left out is not listed: {listed}");
        assert_eq!(crate::probe::centre("stage-second"), None, "a press by its name finds no box: {listed}");
    }
}
