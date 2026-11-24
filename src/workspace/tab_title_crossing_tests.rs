//! A Thread's name that changes in the strip of tabs and the list (b3419): the agent names the session, and the new words come in while the old ones go out, the old laid over the new in the
//! same place until the crossing is over. A name that is not a Thread's is changed in place, as it was. How long it takes and how it eases is the look, and no test pins it; what is read here is
//! which names cross and that the old words stand where the new ones do. No agent runs: the line is drawn by hand.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Context, Render, TestAppContext, Window};

/// The line of a tab's name as the strip draws it, for a tab that is a Thread's or not.
struct Line {
    name: SharedString,
    thread: bool,
}

impl Render for Line {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        let theme = Theme::new(Appearance::Dark);
        let tab = self.thread.then_some(7);
        div().w(px(300.0)).p(px(8.0)).child(tab_title::crossing("tabs-title", tab, &self.name, 0, |words, with_rest| {
            tab_title::title(
                13.0,
                6.0,
                (words, theme.text, gpui_kit::FontWeight::MEDIUM),
                with_rest.then(|| ("a-folder".into(), theme.text_faint)),
                ("tabs-title", 0),
            )
            .flex_shrink(1.0)
        }))
    }
}

/// A frame drawn twice, so that what stands in the table of names is what is drawn now.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .unwrap();
}

fn drawn(name: &str) -> Option<(f32, f32)> {
    crate::probe::drawn_of(name).map(|(x, y, ..)| (x, y))
}

#[gpui_kit::test]
fn a_threads_name_that_changes_has_the_old_words_over_the_new_ones_until_the_crossing_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |_, _| Line { name: "New Thread".into(), thread: true });
    frame(cx, handle);
    assert!(drawn("tabs-title-name-0").is_some(), "the name is drawn: {}", crate::probe::all());
    assert!(drawn("tabs-title-old-0").is_none(), "the first sight of a name is no change: {}", crate::probe::all());

    view.update(cx, |line, cx| {
        line.name = "Fix the login".into();
        cx.notify();
    });
    frame(cx, handle);
    let (name, old) = (drawn("tabs-title-name-0"), drawn("tabs-title-old-0"));
    assert!(old.is_some(), "the agent named the session: the words that were there are drawn still: {}", crate::probe::all());
    let (name, old) = (name.expect("the name is drawn"), old.expect("the old words are drawn"));
    assert!((name.0 - old.0).abs() < 1.0 && (name.1 - old.1).abs() < 1.0, "the old words lie where the new ones do: {name:?} {old:?}");

    crate::widgets::advance_clock(tab_title::CROSSFADE + std::time::Duration::from_millis(50));
    frame(cx, handle);
    assert!(drawn("tabs-title-name-0").is_some(), "the name stays: {}", crate::probe::all());
    assert!(drawn("tabs-title-old-0").is_none(), "the crossing is over and the old words are gone: {}", crate::probe::all());
}

#[gpui_kit::test]
fn a_name_that_is_not_a_threads_changes_in_place_with_nothing_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |_, _| Line { name: "zsh".into(), thread: false });
    frame(cx, handle);
    view.update(cx, |line, cx| {
        line.name = "vim".into();
        cx.notify();
    });
    frame(cx, handle);
    assert!(drawn("tabs-title-name-0").is_some(), "the name is drawn: {}", crate::probe::all());
    assert!(drawn("tabs-title-old-0").is_none(), "a shell's name is changed in place, as it was: {}", crate::probe::all());
}
