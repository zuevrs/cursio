//! The status bar of the Thread (b3559, the setting `Show the status bar of a Thread`, key `show_status_bar`): the chain that says where the Thread works (`folder > branch`) and the chips of
//! where it will run (`This folder`, `New worktree`, `This Mac`) stand in the foot line unless the file says `show_status_bar = false`. Off, none of them is drawn, in an empty Thread and in one
//! that has begun, and the Thread's own field stays. What the key does to the file is in `config/show_status_bar_tests.rs`, and what the switch of the settings does is in
//! `settings_ui/window_tests/show_status_bar_switch.rs`. No agent runs: the Thread is told by hand.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::{names_with, slash_window};
use super::*;
use crate::chat_ui::branch_chip::WhereNow;
use std::rc::Rc;

/// The names of the segments of the status bar, which the foot line draws only where the setting lets it.
const SEGMENTS: [&str; 5] = ["chat-where", "chat-above-branch", "chat-where-folder", "chat-isolation", "chat-place"];

/// The window 900 by 700, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(900.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// `drawn` once the clock has gone past the glide of the field (200 ms), so that where the field stands is where it is laid out.
fn settled(window: &mut Window, cx: &mut App) -> Boxes {
    let _ = drawn(window, cx);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn(window, cx)
}

/// An agent that is up in `/w` and has said nothing.
fn up() -> Vec<Event> {
    vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]
}

/// The Thread, made while the file of the person says `config`, and told by its window that its folder is on a branch, so that it has the chain that says where it works.
fn made_under(cx: &mut TestAppContext, config: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let config = crate::config::Config::parse(config).expect("the file is right");
    let (guard, handle, terminal, view) = with_test_config(config, || slash_window(cx, up()));
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("main".into()), worktree: false }))));
    (guard, handle, terminal, view)
}

/// How many segments of the status bar are drawn in `boxes`.
fn segments(boxes: &Boxes) -> Vec<&'static str> {
    SEGMENTS.into_iter().filter(|name| boxes.contains_key(*name)).collect()
}

#[gpui_kit::test]
fn the_chain_of_where_the_thread_works_stands_unless_the_file_turns_the_status_bar_off_before_and_after_the_first_message(cx: &mut TestAppContext) {
    for (what, config, shown) in [("a file that says nothing of it", "", true), ("a file that turns it on", "show_status_bar = true\n", true), ("a file that turns it off", "show_status_bar = false\n", false)] {
        let (_guard, handle, terminal, _view) = made_under(cx, config);
        let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx)).unwrap();
        assert!(boxes.contains_key("chat-state-room"), "{what}: the empty Thread has its field in the middle: {:?}", names_with(&boxes, "chat-"));
        assert_eq!(boxes.contains_key("chat-where"), shown, "{what}: the chain of the empty Thread stands exactly where the file lets it: {:?}", names_with(&boxes, "chat-"));
        if !shown {
            assert_eq!(segments(&boxes), Vec::<&str>::new(), "{what}: no segment of the bar is drawn: {:?}", names_with(&boxes, "chat-"));
        }
        // The first message: the field is at the foot, and the chain is the foot line's.
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started], cx));
            let boxes = settled(window, cx);
            assert!(boxes.contains_key("chat-field"), "{what}: the field is there: {:?}", names_with(&boxes, "chat-"));
            assert_eq!(boxes.contains_key("chat-where"), shown, "{what}: and so it is once the Thread has begun: {:?}", names_with(&boxes, "chat-"));
            if !shown {
                assert_eq!(segments(&boxes), Vec::<&str>::new(), "{what}: no segment of the bar is drawn: {:?}", names_with(&boxes, "chat-"));
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_thread_that_is_open_follows_the_switch_of_the_settings_with_no_restart(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = made_under(cx, "");
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where"), "the status bar stands where the file says nothing of it: {:?}", names_with(&boxes, "chat-"));
    view.update(cx, |view, cx| view.set_show_status_bar(false, cx));
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx)).unwrap();
    assert_eq!(segments(&boxes), Vec::<&str>::new(), "the switch is turned off in the settings and the open Thread has none of it: {:?}", names_with(&boxes, "chat-"));
    assert!(boxes.contains_key("chat-state-room"), "the empty Thread stays as it was: {:?}", names_with(&boxes, "chat-"));
    view.update(cx, |view, cx| view.set_show_status_bar(true, cx));
    let boxes = cx.update_window(handle, |_, window, cx| settled(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where"), "and on again: the bar is back: {:?}", names_with(&boxes, "chat-"));
}
