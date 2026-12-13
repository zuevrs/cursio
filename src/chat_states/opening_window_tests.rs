//! What the page of a Thread that is being opened draws as the wait gets older, on a clock that the test steps by hand: which of its parts stand at each age (the table of
//! `opening::page_at`, seen through the window), and that the bars stand where they stood whatever the words and the ways under them do. Nothing of a size, a colour, a gap or a word is pinned.

use super::window_tests::{room_of, spots};
use crate::chat::Event;
use crate::quiet_start::LOADING_AFTER;
use crate::wait_ladder::{STILL_AT, WAYS_AT};
use gpui_kit::TestAppContext;
use std::time::Duration;

const MS: Duration = Duration::from_millis(1);

/// What the program tells when a session is asked for and is not up yet.
fn to_a_session() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("old-1".into()) }]
}

#[gpui_kit::test]
fn the_page_has_its_parts_at_the_ages_of_the_table_and_its_bars_stand_where_they_stood_through_all_of_them(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = crate::quiet_start::on_for_test();
    let room = room_of(cx, true, to_a_session());
    // The age of the wait, whether the page stands (the bars and the words under them), and whether the ways out stand.
    let table = [
        (Duration::ZERO, false, false),
        (LOADING_AFTER - MS, false, false),
        (LOADING_AFTER, true, false),
        (STILL_AT - MS, true, false),
        (STILL_AT, true, false),
        (WAYS_AT - MS, true, false),
        (WAYS_AT, true, true),
        (Duration::from_secs(3600), true, true),
    ];
    let mut age = Duration::ZERO;
    let mut bars_stood: Option<[f32; 4]> = None;
    for (at, page, ways) in table {
        crate::widgets::advance_clock(at - age);
        age = at;
        cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
        let mut seen = spots(cx, room.handle);
        assert_eq!(seen.contains_key("chat-state-loading"), page, "at {at:?}: {seen:?}");
        assert_eq!(seen.contains_key("chat-state-skeleton") && seen.contains_key("chat-state-words"), page, "at {at:?}: the bars and the words come together: {seen:?}");
        assert_eq!(seen.contains_key("chat-state-retry") && seen.contains_key("chat-state-terminal"), ways, "at {at:?}: the ways come at {WAYS_AT:?}: {seen:?}");
        assert!(ways || (!seen.contains_key("chat-state-retry") && !seen.contains_key("chat-state-terminal")), "at {at:?}: no way before its time: {seen:?}");
        if page && bars_stood.is_none() {
            // What comes up arrives (`widgets::arrive`): it is let finish before the place of the bars is taken.
            crate::widgets::advance_clock(crate::widgets::ARRIVAL);
            age += crate::widgets::ARRIVAL;
            cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
            seen = spots(cx, room.handle);
            bars_stood = Some(seen["chat-state-skeleton"]);
        }
        if let (Some(stood), Some(bars)) = (bars_stood, seen.get("chat-state-skeleton")) {
            assert!(stood.iter().zip(bars).all(|(was, now)| (was - now).abs() < 0.25), "at {at:?} the bars moved: they stood at {stood:?} and are at {bars:?}");
        }
    }
    // The list comes: the next frame has none of the page.
    let first = Event::User { text: "first".into(), queued: false, files: Vec::new() };
    room.hears(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("old-1".into()) }, first]);
    let up = spots(cx, room.handle);
    assert!(up.keys().all(|name| !name.starts_with("chat-state-")), "{up:?}");
}
