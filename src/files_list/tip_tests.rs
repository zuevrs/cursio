//! The tooltip of a name in the Files panel (b322). A name that is cut in the middle to fit its row (`row_name`) says all of it when it is
//! rested on, and a name that fits has no tip. The tip is decided by `name_tip` from the whole name and what the row shows of it, so here the
//! two are read where the cut is made: with the window's fonts, in the rooms that `name_tests` pins.
//!
//! The row itself is `files_list::row`, which is the real row of the tree and of the list of changes; `src/workspace/files_view.rs` only
//! holds the panel around it.
use super::*;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext};

/// Nothing is drawn by this: the window is only where the text is set.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn a_name_that_is_shown_whole_has_no_tip_and_one_that_is_shown_less_has_all_of_itself() {
    assert_eq!(name_tip("main.rs", "main.rs"), None);
    assert_eq!(name_tip("quarterly-report-final.pdf", "quarterly-\u{2026}nal.pdf"), Some("quarterly-report-final.pdf".to_string()));
    // A folder's name is the name, without the slash that a list of the changes puts after it.
    assert_eq!(name_tip("a-very-long-folder-name/", "a-very\u{2026}name/"), Some("a-very-long-folder-name".to_string()));
    // Nothing shown at all is a name that is cut.
    assert_eq!(name_tip("x.rs", ""), Some("x.rs".to_string()));
}

#[gpui_kit::test]
fn a_row_that_cuts_its_name_has_a_tip_of_the_whole_name_and_a_row_that_does_not_has_none(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, _blank) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window")
    });
    cx.update_window(handle, |_, window, _| {
        let name = "quarterly-financial-report-final-version-2-reviewed.pdf";
        let tip_at = |window: &Window, width: f32, depth: usize| {
            let shown = row_name(window, name.to_string(), width, false, depth, false, 0);
            name_tip(name, &shown)
        };
        // A panel that is wide enough shows the name whole: no tip. One of 260 points cuts it: the tip is the name.
        assert_eq!(tip_at(window, 900.0, 0), None);
        assert_eq!(tip_at(window, 260.0, 0).as_deref(), Some(name));
        // A panel whose width is not known cuts nothing, so there is nothing to add either.
        assert_eq!(tip_at(window, 0.0, 0), None);
        // A short name in a narrow panel is shown whole, and has none.
        let short = row_name(window, "main.rs".to_string(), 260.0, false, 0, false, 0);
        assert_eq!(name_tip("main.rs", &short), None);
        // The deeper a row is, the less room it has: a name that is cut at the top of the tree is cut inside folders too, and says all of itself.
        assert_eq!(tip_at(window, 260.0, 6).as_deref(), Some(name));
    })
    .expect("the window is open");
}
