//! The line of a Manager whose helpers are at work (his A949a, gap 4): where it would say `Planning next moves` because nothing has come since a result, or `Working`, it names the helper
//! (`Helper: reviewer`, `Helpers: reviewer, fixer`) by the name that the helper's pane and tab carry; a helper that is idle, or that asks the person something, is no helper at work, and
//! the line says what it said. The data is in `tests/live_line_says.rs`; what this holds is the window's part: the roster that the workspace tells the Thread at every drawing, asked for
//! the panes that are at work. No agent runs: the window is told the bar by hand.

use super::thought_line::{Drawn, at_rest, message};
use super::*;
use crate::chat::Event;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use crate::widgets;
use std::rc::Rc;
use std::time::Duration;

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

/// The window is told this bar, as the workspace tells it at every drawing.
fn tell_bar(view: &Entity<ChatView>, cx: &mut App, bar: Bar) {
    view.update(cx, |view, cx| {
        view.set_family_source(Rc::new(move |_| bar.clone()));
        cx.notify();
    });
}

/// What the line says (the names of its probe after `chat-live-says-`) once it has had the time to change its words: the words that it shows stay 1200 ms from the frame in which they
/// came in (b2491, his A987a: Cursor's `minHoldMs`; it was 300 ms after a frame first saw new ones, MENDED to the new fact), so the first frame is drawn at once and the second a hold
/// later (1300 ms, a margin over the 1200).
fn says_after(window: &mut Window, cx: &mut App) -> Vec<String> {
    let mut boxes: Drawn = Drawn::new();
    for ms in [0, 1300] {
        widgets::advance_clock(Duration::from_millis(ms));
        boxes = frames_of(window, cx);
    }
    boxes.keys().filter_map(|name| name.strip_prefix("chat-live-says-")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn a_manager_whose_helper_works_names_it_in_the_line_and_one_whose_helpers_do_not_work_says_what_it_said(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let alone = says_after(window, cx);
        assert_eq!(alone, ["planning-next-moves"], "no helper has been started: {alone:?}");
        // One helper at work: the line names it as its row calls it.
        tell_bar(&view, cx, Bar::new(vec![kin(4, "reviewer", Look::Working)], None));
        let one = says_after(window, cx);
        assert!(one.contains(&"helper--reviewer".to_string()), "{one:?}");
        assert!(!one.contains(&"planning-next-moves".to_string()), "the helper is named in place of the plan: {one:?}");
        // Two at work are listed; one that is idle is left out.
        tell_bar(&view, cx, Bar::new(vec![kin(4, "reviewer", Look::Working), kin(5, "scout", Look::Idle), kin(6, "fixer", Look::Working)], None));
        let two = says_after(window, cx);
        assert!(two.contains(&"helpers--reviewer--fixer".to_string()), "{two:?}");
        // A helper that asks the person something is not at work, and one that is done or idle is not either: the line is as it was.
        tell_bar(&view, cx, Bar::new(vec![kin(4, "reviewer", Look::Waiting), kin(5, "scout", Look::Idle)], None));
        let asking = says_after(window, cx);
        assert_eq!(asking, ["planning-next-moves"], "{asking:?}");
        tell_bar(&view, cx, Bar::new(Vec::new(), None));
        let gone = says_after(window, cx);
        assert_eq!(gone, ["planning-next-moves"], "no helper left: {gone:?}");
    })
    .unwrap();
}
