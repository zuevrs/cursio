//! Where an agent said that it compacts by itself, in the tray of the ring (`chat::Limit`, `ChatLog::compacts_at`, `cursor::tray`), in a window: two rows and a hairline on the bar where the agent said it,
//! and nothing where it did not; opening the tray asks the agent nothing. No agent runs: what the engine would tell is told to the pane by hand, and what the window says to the agent is read from `said_so`.

use super::model_notes::{press, seen};
use super::*;

/// A Thread of Claude Code in the folder `/w` with its context 80 per cent full of a window of 100k (the ring stands in the bar) and one turn done, after `told`.
fn thread(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) },
        Event::Usage { used: 80_000, size: 100_000, cost: None },
    ];
    events.extend(told);
    events.extend([
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]);
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    (guard, handle, terminal, view)
}

const POINT_ROWS: [&str; 3] = ["chat-usage-compacts-at", "chat-usage-room", "chat-usage-tick"];

#[gpui_kit::test]
fn the_tray_says_where_the_agent_compacts_by_itself_when_the_agent_said_it_and_asks_nothing_to_do_so(cx: &mut TestAppContext) {
    let at = chat::Limit::Tokens { at: 90_000, window: 100_000 };
    let (_guard, handle, _terminal, _view) = thread(cx, vec![Event::AutoCompact { limit: Some(at) }]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    for name in ["chat-usage-left"].into_iter().chain(POINT_ROWS) {
        assert!(open.contains_key(name), "the point was said, so the tray has {name}: {:?}", names_with(&open, "chat-usage"));
    }
    assert!(said_so().is_empty(), "opening the tray asks the agent nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn the_tray_has_no_point_where_the_agent_said_none_or_said_one_that_is_not_in_its_window(cx: &mut TestAppContext) {
    for (what, told) in [
        ("nothing said", Vec::new()),
        ("said that it has none", vec![Event::AutoCompact { limit: None }]),
        ("a point past the window", vec![Event::AutoCompact { limit: Some(chat::Limit::Tokens { at: 120_000, window: 100_000 }) }]),
        ("a point of another window", vec![Event::AutoCompact { limit: Some(chat::Limit::Tokens { at: 90_000, window: 200_000 }) }]),
    ] {
        let (_guard, handle, _terminal, _view) = thread(cx, told);
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        assert!(open.contains_key("chat-usage-left"), "{what}: the tray is open: {:?}", names_with(&open, "chat-usage"));
        for name in POINT_ROWS {
            assert!(!open.contains_key(name), "{what}: no {name}: {:?}", names_with(&open, "chat-usage"));
        }
    }
}

#[gpui_kit::test]
fn a_count_that_is_past_the_point_keeps_the_point_and_says_no_room_before_it(cx: &mut TestAppContext) {
    let at = chat::Limit::Tokens { at: 70_000, window: 100_000 };
    let (_guard, handle, _terminal, _view) = thread(cx, vec![Event::AutoCompact { limit: Some(at) }]);
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-compacts-at") && open.contains_key("chat-usage-tick"), "the point is still said: {:?}", names_with(&open, "chat-usage"));
    assert!(!open.contains_key("chat-usage-room"), "there is no room before a point that was passed: {:?}", names_with(&open, "chat-usage"));
}
