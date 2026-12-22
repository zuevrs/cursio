//! The messages that wait for their turn, in a window of GPUI's test context: each is a line over the field and no row of the
//! conversation, and its row comes when the agent takes it. No agent runs: the program of the pane is told by hand.

use super::window_tests::{chat_window, frames_with_card};
use super::*;
use crate::chat::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

fn waiting(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

/// How high the row of the item `ix` was drawn, as the last frame drew the list; `None` when it was not drawn.
fn height_of(view: &Entity<ChatView>, ix: usize, cx: &App) -> Option<f32> {
    view.read(cx).spans.borrow().span_of(ix).map(|(top, bottom)| bottom - top)
}

#[gpui_kit::test]
fn a_message_that_waits_is_drawn_once_over_the_field_and_has_its_row_when_the_agent_takes_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        waiting("First queued", &[]),
        waiting("Second queued", &["/tmp/a.png", "/tmp/b.txt"]),
        waiting("Third queued", &[]),
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // The lines that wait are the card of the chip `Queue` over the field (build125): it is opened to see them.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let all = crate::probe::all();
        // Each of the three is a line over the field that offers to be said now, and has what a row of the conversation has nowhere.
        for place in 0..3 {
            assert!(all.contains(&format!("queue-send-now-{place}:")), "the line of the message at place {place} is missing in:\n{all}");
        }
        assert!(!all.contains("queue-send-now-3:"), "three lines and no more in:\n{all}");
        assert!(all.contains("msg-copy-0:"), "the message that is being answered has its row in:\n{all}");
        for ix in 1..=3 {
            assert!(!all.contains(&format!("msg-copy-{ix}:")), "the message at item {ix} waits and has no row in:\n{all}");
            assert!(!all.contains(&format!("msg-quote-{ix}:")), "nor the buttons of one in:\n{all}");
            assert_eq!(height_of(&view, ix, cx), Some(0.0), "the room of the row of item {ix}");
        }
        assert!(height_of(&view, 0, cx).is_some_and(|height| height > 20.0), "the message that went has its card");
        assert!(!view.read(cx).draft(cx).contains("queued"));

        // The agent ends the turn and takes the first of them: its row is there, in its place among the items, and the other two wait.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Done { how: chat::How::Fine, words: "done".into(), secs: 3 }, Event::Started], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        {
            let log = terminal.read(cx).chat().unwrap();
            assert!(matches!(&log.items[2], Item::User { text, queued: false, .. } if text == "First queued"), "{:?}", log.items);
            assert!(matches!(&log.items[3], Item::User { queued: true, .. }) && matches!(&log.items[4], Item::User { queued: true, .. }));
        }
        assert!(all.contains("msg-copy-2:") && !all.contains("msg-quote-2:"), "the message that was taken has its row (Copy only: Quote is the bar over a selection), numbered as its item, in:\n{all}");
        for ix in [3, 4] {
            assert!(!all.contains(&format!("msg-copy-{ix}:")), "the item {ix} still waits in:\n{all}");
            assert_eq!(height_of(&view, ix, cx), Some(0.0), "and has no room");
        }
        assert!(height_of(&view, 2, cx).is_some_and(|height| height > 20.0), "the row that came has its card");
        assert!(all.contains("queue-send-now-1:") && !all.contains("queue-send-now-2:"), "two lines wait in the strip now in:\n{all}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_scrolled_up_reader_keeps_their_place_and_unread_counts_a_taken_queued_message_once(cx: &mut TestAppContext) {
    let mut initial = Vec::new();
    for i in 0..16 {
        initial.push(Event::User { text: format!("Question {i}"), queued: false, files: Vec::new() });
        initial.push(Event::Started);
        initial.push(Event::Said { text: format!("Paragraph {i}: {}\n\nSecond line of {i}.", "word ".repeat(30)), fresh: true });
        initial.push(Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 });
    }
    initial.push(Event::User { text: "Active turn".into(), queued: false, files: Vec::new() });
    initial.push(Event::Started);
    initial.push(Event::Working { doing: Some("Thinking".into()), secs: 1 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, initial);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.render_frame(cx);
        window.render_frame(cx);
        // Scroll to the top of the conversation.
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| {
            list.scroll_to_item(0, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up());
        assert_eq!(view.read(cx).unread, 0);

        // Two messages wait in the strip, and the first is taken back: the strip alone and the taken-back message count 0.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[waiting("Take me back", &[]), waiting("Keep me queued", &[])], cx);
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up());
        assert_eq!(view.read(cx).unread, 0, "the strip alone does not count");

        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Unqueued { at: 0 }], cx);
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up());
        assert_eq!(view.read(cx).unread, 0, "a message taken back never counts");

        // The active turn ends without saying a new `Said` block, and the agent takes "Keep me queued" from the queue:
        // the scrolled-up reader stays scrolled up, and `unread` counts the taken message once (1, not 0 and not 2).
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Done { how: chat::How::Fine, words: "done".into(), secs: 2 }, Event::Started], cx);
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "taking a queued message must not scroll a scrolled-up reader to the end");
        assert_eq!(view.read(cx).unread, 1, "a message taken from the queue counts once");

        // At the end of the conversation, the unread count is gone.
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!view.read(cx).list.read(cx).is_scrolled_up());
        assert_eq!(view.read(cx).unread, 0, "the count is gone at the end");
    })
    .unwrap();
}

#[gpui_kit::test]
fn new_line_divider_tracks_unread_turn_carrier_and_clears_on_user_send(cx: &mut TestAppContext) {
    let mut initial = Vec::new();
    // Twelve turns where there were eight: an older answer has no room under it for its copy line since fix8_copy_overlay (24 points less
    // each), and the thread of eight was then no taller than its window, so that a reader who is not at its end had nowhere to be.
    for i in 0..12 {
        initial.push(Event::User { text: format!("Loaded turn {i}"), queued: false, files: Vec::new() });
        initial.push(Event::Started);
        initial.push(Event::Said { text: format!("History paragraph {i}: {}", "word ".repeat(24)), fresh: true });
        initial.push(Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, terminal, view) = chat_window(cx, true, initial);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(!all.contains("chat-new-line:"), "initial history load must not show New line:\n{all}");

        // A turn watched at the bottom never leaves a New line behind.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "Watched turn".into(), queued: false, files: Vec::new() },
                    Event::Started,
                    Event::ToolBegan {
                        id: "t-watched".into(),
                        title: "Read src/main.rs".into(),
                        kind: "read".into(),
                        parent: None,
                        agent: None,
                        args: None,
                    },
                    Event::ToolEnded {
                        id: "t-watched".into(),
                        title: "Read src/main.rs".into(),
                        ok: true,
                        details: Vec::new(),
                        stopped: false,
                    },
                    Event::Said { text: format!("Watched answer: {}", "word ".repeat(20)), fresh: true },
                    Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(!all.contains("chat-new-line:"), "turn watched at the bottom must not show New line:\n{all}");

        // Scroll slightly up so the reader is away from the end while the next turn arrives, with the new turn still in the viewport.
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| {
            list.scroll_to_item(6, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up());

        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Started,
                    Event::ToolBegan {
                        id: "t-unread".into(),
                        title: "Read src/lib.rs".into(),
                        kind: "read".into(),
                        parent: None,
                        agent: None,
                        args: None,
                    },
                    Event::ToolEnded {
                        id: "t-unread".into(),
                        title: "Read src/lib.rs".into(),
                        ok: true,
                        details: Vec::new(),
                        stopped: false,
                    },
                    Event::Said { text: "Unread answer arrived while scrolled up.".into(), fresh: true },
                    Event::Done { how: chat::How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        assert_eq!(view.read(cx).unread, 1, "unread chip counts the new Said item");
        assert!(view.read(cx).slots.iter().filter(|slot| slot.fresh).count() == 1, "exactly one carrier slot is marked fresh");

        // Scroll to the bottom: the "1 new" chip clears, while the "New" line stays above the unread turn while reading it.
        list.update(cx, |list, cx| {
            list.scroll_to_end(cx);
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert_eq!(view.read(cx).unread, 0, "scrolling to bottom clears unread chip");
        assert!(all.contains("chat-new-line:"), "New line remains visible above the turn that arrived while scrolled up:\n{all}");

        // Sending the user's next message moves `read_mark` to `items.len()` and clears the "New" line.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "Next message".into(), queued: false, files: Vec::new() },
                    Event::Started,
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(!all.contains("chat-new-line:"), "sending next message clears the New line:\n{all}");
        assert!(view.read(cx).slots.iter().all(|slot| !slot.fresh), "no slot remains fresh after user send");
    })
    .unwrap();
}

#[gpui_kit::test]
fn codex_send_now_in_window_moves_queued_message_into_live_turn_and_keeps_running_tool(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Codex".into(), cwd: "/work/app".into(), ready: true, session: None },
        Event::User { text: "inspect src/main.rs".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan {
            id: "t1".into(),
            title: "Read src/main.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        },
        waiting("also check Cargo.toml", &[]),
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert!(crate::probe::all().contains("queue-send-now-0:"), "the card of the queue renders Send now before steering");

        // Codex steers the turn in place: `Event::Started` moves the queued message into the turn without cancelling it.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Started,
                    Event::ToolEnded {
                        id: "t1".into(),
                        title: "Read src/main.rs".into(),
                        ok: true,
                        details: Vec::new(),
                        stopped: false,
                    },
                ],
                cx,
            )
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(!all.contains("queue-send-now-0:"), "strip is cleared once steered into the turn:\n{all}");
        assert!(all.contains("msg-copy-2:"), "the steered message has its row inside the turn:\n{all}");

        let chat = view.read(cx).terminal.read(cx).chat().expect("chat log");
        assert!(
            !chat.items.iter().any(|item| matches!(item, chat::Item::User { queued: true, .. })),
            "no queued items remain"
        );
        assert!(chat.working.is_some(), "turn is still running, not cancelled");
        let tools: Vec<(&str, &chat::ToolState)> = chat
            .items
            .iter()
            .filter_map(|item| match item {
                chat::Item::Tool(tool) => Some((tool.id.as_str(), &tool.state)),
                _ => None,
            })
            .collect();
        assert_eq!(tools, [("t1", &chat::ToolState::Done)]);

        // If the agent refuses or does not answer the steer, the message returns to the queued strip with a note saying why.
        // Mended to the NEW fact: the program says that the steer came back by an event of its own, and a `User` that waits is a message of its own.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::SteerGivenBack { text: "also check Cargo.toml".into(), files: Vec::new() },
                    Event::Note {
                        text: "Your message is back in the queue.\nCodex did not take it while it works: no active turn to steer".into(),
                        bad: true,
                    },
                ],
                cx,
            )
        });
        view.update(cx, |view, cx| view.sync(cx));
        // The queue was empty a moment, so its card was shut with its chip: the chip is pressed again.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let all = crate::probe::all();
        assert!(all.contains("queue-send-now-0:"), "message is back in the queued strip:\n{all}");
        let chat = view.read(cx).terminal.read(cx).chat().expect("chat log");
        let users: Vec<(&str, bool)> = chat
            .items
            .iter()
            .filter_map(|item| match item {
                chat::Item::User { text, queued, .. } => Some((text.as_str(), *queued)),
                _ => None,
            })
            .collect();
        assert_eq!(
            users,
            [("inspect src/main.rs", false), ("also check Cargo.toml", true)],
            "steered message was returned to the queue without duplicating"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn claude_code_send_now_tip_states_that_the_message_starts_as_a_new_turn(cx: &mut TestAppContext) {
    assert_eq!(
        crate::testkit::vendors::send_now_tip("Claude Code"),
        Some("This agent starts the message as a new turn")
    );
    assert_eq!(crate::testkit::vendors::send_now_tip("Codex"), None);

    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/work/app".into(), ready: true, session: None },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        waiting("also check Cargo.toml", &[]),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let all = crate::probe::all();
        assert!(all.contains("queue-send-now-0:"), "Claude Code queued strip renders Send now:\n{all}");
        let chat = view.read(cx).terminal.read(cx).chat().expect("chat log");
        assert_eq!(
            crate::testkit::vendors::send_now_tip(&chat.who),
            Some("This agent starts the message as a new turn")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn other_agents_show_new_turn_tip_on_send_now_while_omp_and_codex_do_not(cx: &mut TestAppContext) {
    for who in ["Cursor Agent 1.0", "OpenCode 0.3", "pi 0.1", "Gemini", "dsh"] {
        assert_eq!(
            crate::testkit::vendors::send_now_tip(who),
            Some("This agent starts the message as a new turn"),
            "{who} should explain that Send now starts a new turn"
        );
    }
    for who in ["Codex", "Codex 0.157.0", "omp", "omp 1.2.0"] {
        assert_eq!(crate::testkit::vendors::send_now_tip(who), None, "{who} steers in-turn and has no cancel tooltip");
    }
    let said = vec![
        Event::Hello { who: "Cursor Agent 1.0".into(), cwd: "/work/app".into(), ready: true, session: None },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        waiting("also check Cargo.toml", &[]),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        let chat = view.read(cx).terminal.read(cx).chat().expect("chat log");
        assert_eq!(
            crate::testkit::vendors::send_now_tip(&chat.who),
            Some("This agent starts the message as a new turn")
        );
    })
    .unwrap();
}

