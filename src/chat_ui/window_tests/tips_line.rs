//! The quiet line of tips under the field of the empty Thread (b3395, his A1065 after the survey: a quiet line of tips on the empty screen, and a setting that turns it off). One tip
//! of Cursio at a time in the faintest ink, under the block of the field of a Thread that has said nothing and has no state; it stands only where the pane has the room for it, gives
//! way to everything else that stands there, and goes with the setting `Show tips in a new Thread` (`show_tips`). What the line says and when it changes is in `tests/tips_facts.rs`.
//! No agent runs: the Thread is told by hand.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;

/// The widths that the room is walked at: a phone's, a middle pane's and a wide one's.
const WIDTHS: [f32; 3] = [320.0, 520.0, 900.0];
/// The heights, from a pane that has hardly the field to one that has all the room there is.
const HEIGHTS: [f32; 10] = [150.0, 210.0, 270.0, 330.0, 390.0, 450.0, 500.0, 600.0, 700.0, 900.0];

/// The window `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// An agent that is up in `/w` and has said nothing.
fn up() -> Vec<Event> {
    vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]
}

/// The Thread, made while the file of the person says `config`.
fn made_under(cx: &mut TestAppContext, config: &str, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let config = crate::config::Config::parse(config).expect("the file is right");
    with_test_config(config, || slash_window(cx, said))
}

/// The names of the Thread's own controls in `boxes`, for a message that says what was drawn.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

#[gpui_kit::test]
fn an_empty_thread_has_one_quiet_line_of_tips_under_its_field_and_a_file_that_turns_it_off_has_none(cx: &mut TestAppContext) {
    for (what, config, line) in [("a file that says nothing of it", "", true), ("a file that turns the tips off", "show_tips = false\n", false)] {
        let (_guard, handle, _terminal, _view) = made_under(cx, config, up());
        let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
        assert!(boxes.contains_key("chat-field"), "{what}: the room has its field: {:?}", names(&boxes));
        assert_eq!(boxes.contains_key("chat-tips"), line, "{what}: the line of tips stands exactly where the file lets it: {:?}", names(&boxes));
        if line {
            // Under the field and what hangs from the card of it, and wholly in the pane.
            let (field, foot, tips) = (boxes["chat-field"], boxes.get("chat-foot-line").copied(), boxes["chat-tips"]);
            assert!(tips.1 + 0.5 >= field.1 + field.3, "under the field: {field:?} {tips:?}");
            if let Some(foot) = foot {
                assert!(tips.1 + 0.5 >= foot.1 + foot.3, "and under the line of the foot of the card: {foot:?} {tips:?}");
            }
            assert!(tips.0 >= -0.5 && tips.0 + tips.2 <= 900.5 && tips.1 + tips.3 <= 700.5, "inside the pane: {tips:?}");
        }
    }
}

#[gpui_kit::test]
fn the_line_is_for_a_thread_that_has_said_nothing_and_gives_way_to_a_start_and_to_a_conversation(cx: &mut TestAppContext) {
    let first = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let on_its_way = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }];
    let mut begun = up();
    begun.extend([first("fix the build"), Event::Started]);
    for (what, said, line) in [("an agent that is up and a Thread that has said nothing", up(), true), ("an agent that is on its way up", on_its_way, false), ("a conversation that has begun", begun, false)] {
        let (_guard, handle, _terminal, _view) = made_under(cx, "", said);
        let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
        assert_eq!(boxes.contains_key("chat-tips"), line, "{what}: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn wherever_the_line_is_drawn_it_is_inside_the_pane_and_a_pane_with_room_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = made_under(cx, "", up());
    let seen = cx
        .update_window(handle, |_, window, cx| {
            let mut seen = Vec::new();
            for width in WIDTHS {
                for height in HEIGHTS {
                    seen.push((width, height, drawn(window, cx, width, height)));
                }
            }
            seen
        })
        .unwrap();
    for (width, height, boxes) in &seen {
        if let Some(tips) = boxes.get("chat-tips") {
            assert!(tips.0 >= -0.5 && tips.0 + tips.2 <= width + 0.5, "{width}x{height}: the line is inside the pane at its sides: {tips:?}");
            assert!(tips.1 + tips.3 <= height + 0.5, "{width}x{height}: the line does not run past the foot of the pane: {tips:?}");
        }
    }
    for (width, height, boxes) in seen.iter().filter(|(_, height, _)| *height >= 700.0) {
        assert!(boxes.contains_key("chat-tips"), "{width}x{height}: a pane that has all the room has the line: {:?}", names(boxes));
    }
}

#[gpui_kit::test]
fn the_line_follows_the_setting_while_the_thread_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = made_under(cx, "", up());
    let has = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap().contains_key("chat-tips");
    assert!(has(cx), "on, as a file that says nothing of it has it");
    for on in [false, true, false] {
        view.update(cx, |view, cx| view.set_show_tips(on, cx));
        assert_eq!(has(cx), on, "the line goes and comes with the setting, the Thread open all the while");
    }
}

#[gpui_kit::test]
fn a_press_on_the_cross_sends_the_line_away_and_asks_the_window_to_write_the_setting_off(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = made_under(cx, "", up());
    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let _listening = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::TipsOff) {
                heard.set(heard.get() + 1);
            }
        })
    });
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    assert!(boxes.contains_key("chat-tips-dismiss"), "the line has its cross: {:?}", names(&boxes));
    cx.update_window(handle, |_, window, cx| super::mentions_and_drafts::click_on(window, cx, "chat-tips-dismiss")).unwrap();
    cx.run_until_parked();
    assert_eq!(heard.get(), 1, "the window is asked once to write the setting off");
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    assert!(!boxes.contains_key("chat-tips"), "and this Thread has stopped showing the line: {:?}", names(&boxes));
}

/// What the window drew as the tip (its place in the list of what there is to say), or None where it drew none.
fn the_tip_drawn(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    cx.update(|cx| view.read(cx).tips.drawn.get())
}

#[gpui_kit::test]
fn the_tip_stands_for_its_hold_and_the_next_comes_when_the_hold_and_the_fade_have_gone_by(cx: &mut TestAppContext) {
    use crate::chat_ui::tips::{FADE, HOLD};
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = made_under(cx, "", up());
    let draw = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    };
    draw(cx);
    let first = the_tip_drawn(cx, &view).expect("a tip is drawn");
    // Drawn over and over inside its hold, the tip is the same.
    crate::widgets::advance_clock(HOLD / 2);
    draw(cx);
    assert_eq!(the_tip_drawn(cx, &view), Some(first), "the same tip while it is held");
    // Past the hold and the fade the next is there.
    crate::widgets::advance_clock(HOLD / 2 + FADE);
    draw(cx);
    let next = the_tip_drawn(cx, &view).expect("a tip is drawn");
    assert_ne!(next, first, "the next tip, once the hold and the fade have gone by");
}

#[gpui_kit::test]
fn where_the_system_asked_for_less_motion_the_first_tip_stays_for_good(cx: &mut TestAppContext) {
    use crate::chat_ui::tips::{FADE, HOLD};
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = made_under(cx, "", up());
    super::effort_card::without_motion(cx, |cx| {
        let draw = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
        };
        draw(cx);
        let first = the_tip_drawn(cx, &view).expect("a tip is drawn");
        for _ in 0..3 {
            crate::widgets::advance_clock(HOLD + FADE);
            draw(cx);
            assert_eq!(the_tip_drawn(cx, &view), Some(first), "no motion, no change of the tip, and the picture of a scripted run is the same each time");
        }
    });
}
