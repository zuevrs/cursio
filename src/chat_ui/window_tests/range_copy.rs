//! A run of messages that is picked from the menus of its two ends and copied as Markdown (`range_copy.rs`): both ends in either order, one message alone, the card that shows exactly what Copy
//! puts on the clipboard, and what happens when a message of the run goes, changes or is still being written. No agent runs: the Thread is told by hand, and what is said to the agent is looked at.

use super::*;
use crate::chat::How;

fn clipboard(cx: &mut App) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

/// A window over a Thread that is told `said`, wide and tall enough for the menu and the card.
fn window_over(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, said);
    cx.update_window(made.1, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    made
}

/// The names of the boxes that are drawn while the menu of the message `ix` is open.
fn menu_names(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, ix: usize) -> Vec<String> {
    view.update(cx, |view, cx| view.open_msg_menu(ix, gpui_kit::point(px(80.0), px(80.0)), window, cx));
    window.render_frame(cx);
    assert!(view.read(cx).msg_menu.is_some(), "the menu of the message {ix} is open");
    frames_of(window, cx).into_keys().filter(|name| name.starts_with("msg-menu-")).collect()
}

/// The line `msg-menu-LINE-IX` of the menu of the message `ix` is pressed, as a person does.
fn press_in_menu(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, ix: usize, line: &str) {
    let names = menu_names(window, cx, view, ix);
    let name = format!("msg-menu-{line}-{ix}");
    assert!(names.contains(&name), "the menu of the message {ix} has {name}: {names:?}");
    click_named(window, cx, &name);
}

/// The two ends of a range are picked from their menus, the first and then the second.
fn pick(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, one: usize, other: usize) {
    press_in_menu(window, cx, view, one, "range-from");
    press_in_menu(window, cx, view, other, "range-to");
}

/// What the card says on the line that begins with `prefix` (the lines that a script reads: `range_describe`).
fn said_on(view: &Entity<ChatView>, cx: &App, prefix: &str) -> Option<String> {
    view.read(cx).range_describe().iter().find_map(|line| line.strip_prefix(prefix).map(|rest| rest.trim_end().to_string()))
}

/// How the range stands: `start`, `ready`, `writing`, `gone` or `copied`, and nothing where there is no card.
fn phase(view: &Entity<ChatView>, cx: &App) -> String {
    said_on(view, cx, "range card: phase=").map(|rest| rest.split(' ').next().unwrap_or_default().to_string()).unwrap_or_default()
}

/// The whole document that the card holds, which Copy puts on the clipboard.
fn document(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    said_on(view, cx, "range words: ").and_then(|json| serde_json::from_str(&json).ok())
}

/// The row of the first item of the Thread that `is`.
fn row_of(terminal: &Entity<Terminal>, cx: &App, is: impl Fn(&Item) -> bool) -> usize {
    terminal.read(cx).chat().expect("a Thread").items.iter().position(is).expect("the row is there")
}

fn focus_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the Thread is told, as a person's Thread tells it, then one more frame of the window so that what follows from it is drawn.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, events: Vec<Event>) {
    // A live update notifies the view at the end of the batch. Seeding the log alone leaves the open card unchanged.
    let frames = events.iter().map(|event| serde_json::to_string(event).expect("a chat event")).collect();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch(frames, cx)));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn put_before_on_the_clipboard(cx: &mut App) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
}

#[gpui_kit::test]
fn a_range_is_picked_from_the_menus_of_its_two_ends_and_copied_only_when_copy_is_pressed(cx: &mut TestAppContext) {
    // His messages are the rows 0, 3 and 6, the answers 1, 4 and 7.
    let (_guard, handle, terminal, view) = window_over(cx, three_turns(false));
    forget_told();
    let (rows, draft) = cx.update(|cx| (terminal.read(cx).chat().expect("a Thread").items.len(), view.read(cx).draft(cx)));
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        let names = menu_names(window, cx, &view, 0);
        assert!(names.contains(&"msg-menu-range-from-0".to_string()), "a message begins a range: {names:?}");
        assert!(!names.contains(&"msg-menu-range-to-0".to_string()), "and ends none while none was begun: {names:?}");
        click_named(window, cx, "msg-menu-range-from-0");
        assert_eq!(phase(&view, cx), "start");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-range-card"), "the card says where the range begins");
        assert!(!boxes.contains_key("chat-range-copy"), "and has no Copy before there is a range");

        press_in_menu(window, cx, &view, 4, "range-to");
        assert_eq!(phase(&view, cx), "ready");
        let shown = document(&view, cx).expect("the card holds the document");
        let log = terminal.read(cx).chat().expect("a Thread");
        assert_eq!(shown, crate::chat::export::range_markdown(&log.who, &log.items, 0, 4), "the card holds exactly the document of the rows from the first message to the answer of the second turn");
        for words in ["first", "Answer 0.", "second", "Answer 1."] {
            assert!(shown.contains(words), "{words:?} is in the range: {shown}");
        }
        for words in ["third", "Answer 2."] {
            assert!(!shown.contains(words), "{words:?} is outside the range: {shown}");
        }
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-range-text") && boxes.contains_key("chat-range-copy"), "the card draws the text and has Copy");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "nothing is copied before Copy is pressed");

        click_named(window, cx, "chat-range-copy");
        assert_eq!(clipboard(cx).as_deref(), Some(shown.as_str()), "Copy puts exactly the shown document on the clipboard");
        assert_eq!(phase(&view, cx), "copied");
    })
    .unwrap();
    assert!(said_so().is_empty(), "nothing was said to the agent");
    let (now, written) = cx.update(|cx| (terminal.read(cx).chat().expect("a Thread").items.len(), view.read(cx).draft(cx)));
    assert_eq!((now, written), (rows, draft), "no row was added or taken, and the field is as it was");
}

#[gpui_kit::test]
fn the_two_ends_may_be_picked_in_either_order_and_one_message_is_a_range_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_over(cx, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        pick(window, cx, &view, 0, 4);
        let forward = document(&view, cx).expect("a document");
        let ends = said_on(&view, cx, "range ends: ").expect("a line of ends");
        assert!(ends.starts_with("first=0 last=4 messages=4 "), "{ends}");
        pick(window, cx, &view, 4, 0);
        assert_eq!(document(&view, cx).as_deref(), Some(forward.as_str()), "the answer picked first and his message second is the same range");
        let ends = said_on(&view, cx, "range ends: ").expect("a line of ends");
        assert!(ends.starts_with("first=0 last=4 messages=4 "), "the places are in the Thread's order whichever end was picked first: {ends}");

        pick(window, cx, &view, 3, 3);
        let one = document(&view, cx).expect("a document");
        assert!(one.contains("second") && !one.contains("first") && !one.contains("Answer"), "one message, and nothing else: {one}");
        assert!(said_on(&view, cx, "range ends: ").expect("a line of ends").starts_with("first=3 last=3 messages=1 "));
        // A message of the agent can be the one, too.
        pick(window, cx, &view, 7, 7);
        let one = document(&view, cx).expect("a document");
        assert!(one.contains("Answer 2.") && !one.contains("third"), "{one}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn cancel_and_escape_put_the_card_away_and_copy_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_over(cx, three_turns(false));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        press_in_menu(window, cx, &view, 0, "range-from");
        assert!(frames_of(window, cx).contains_key("chat-range-cancel"), "the card that waits for the other end has Cancel");
        click_named(window, cx, "chat-range-cancel");
        assert_eq!(phase(&view, cx), "");
        assert!(!frames_of(window, cx).contains_key("chat-range-card"), "the card is gone");

        pick(window, cx, &view, 0, 4);
        click_named(window, cx, "chat-range-cancel");
        assert_eq!(phase(&view, cx), "", "Cancel on the card of a range puts it away");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "and copies nothing");
        pick(window, cx, &view, 0, 4);
    })
    .unwrap();
    focus_field(cx, handle, &view);
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| phase(&view, cx)), "", "Escape puts the card away");
    assert_eq!(cx.update(|cx| clipboard(cx)).as_deref(), Some("before"), "and copies nothing");
    assert!(said_so().is_empty(), "and Escape did not stop or ask the agent");
}

#[gpui_kit::test]
fn a_message_that_goes_ends_the_range_and_nothing_is_copied(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = window_over(cx, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        pick(window, cx, &view, 0, 4);
        assert_eq!(phase(&view, cx), "ready");
    })
    .unwrap();
    // The Thread is cut back to the three rows of the first turn: the answer of the second turn, where the range ends, is gone.
    hear(cx, handle, &terminal, vec![Event::Truncated { keep: 3 }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(phase(&view, cx), "gone", "a message of the range is not in the Thread any more");
        assert!(document(&view, cx).is_none(), "no document is held for a range that is not one");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-range-card") && boxes.contains_key("chat-range-close"), "the card says so and can be closed");
        assert!(!boxes.contains_key("chat-range-copy"), "and has no Copy: the range is not copied as another range");
        assert_eq!(clipboard(cx).as_deref(), Some("before"));
        click_named(window, cx, "chat-range-close");
        assert_eq!(phase(&view, cx), "");
        // What was begun at a message that is gone is no range either, and a range begun at the message that stands is picked again from it.
        pick(window, cx, &view, 0, 1);
        assert_eq!(phase(&view, cx), "ready");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_comes_after_the_range_leaves_the_card_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = window_over(cx, three_turns(false));
    cx.update_window(handle, |_, window, cx| pick(window, cx, &view, 0, 4)).unwrap();
    let shown = cx.update(|cx| document(&view, cx)).expect("a document");
    hear(cx, handle, &terminal, vec![Event::User { text: "fourth".into(), queued: false, files: Vec::new() }, Event::Said { text: "Answer 3.".into(), fresh: true }]);
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        assert_eq!(phase(&view, cx), "ready");
        assert_eq!(document(&view, cx).as_deref(), Some(shown.as_str()), "a new turn after the range does not change it");
        assert!(said_on(&view, cx, "range ends: ").expect("a line of ends").ends_with("changed=false"), "and the card does not say that it changed");
        click_named(window, cx, "chat-range-copy");
        assert_eq!(clipboard(cx).as_deref(), Some(shown.as_str()));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_range_that_changes_under_the_card_is_shown_again_with_a_word_and_the_press_copies_what_is_shown(cx: &mut TestAppContext) {
    let told = vec![Event::User { text: "q".into(), queued: false, files: Vec::new() }, Event::Said { text: "Answer A".into(), fresh: true }];
    let (_guard, handle, terminal, view) = window_over(cx, told);
    let (one, other) = cx.update(|cx| (row_of(&terminal, cx, |item| matches!(item, Item::User { .. })), row_of(&terminal, cx, |item| matches!(item, Item::Said(_)))));
    cx.update_window(handle, |_, window, cx| {
        pick(window, cx, &view, one, other);
        assert!(document(&view, cx).expect("a document").contains("Answer A"));
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![Event::Said { text: " and B".into(), fresh: false }]);
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        assert_eq!(phase(&view, cx), "ready");
        let shown = document(&view, cx).expect("a document");
        assert!(shown.contains("Answer A and B"), "the card shows the range as it is now: {shown}");
        assert!(said_on(&view, cx, "range ends: ").expect("a line of ends").ends_with("changed=true"), "and says that it changed");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "what changed was not copied by itself");
        click_named(window, cx, "chat-range-copy");
        assert_eq!(clipboard(cx).as_deref(), Some(shown.as_str()), "Copy puts what the card shows on the clipboard");
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_waits_while_the_agent_writes_a_message_of_the_range_and_goes_on_when_it_is_done(cx: &mut TestAppContext) {
    let told = vec![
        Event::User { text: "q".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Said { text: "Part of an answer".into(), fresh: true },
    ];
    let (_guard, handle, terminal, view) = window_over(cx, told);
    let (one, other) = cx.update(|cx| (row_of(&terminal, cx, |item| matches!(item, Item::User { .. })), row_of(&terminal, cx, |item| matches!(item, Item::Said(_)))));
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        pick(window, cx, &view, one, other);
        assert_eq!(phase(&view, cx), "writing", "the answer is still being written");
        assert!(frames_of(window, cx).contains_key("chat-range-copy"), "Copy is there, and waits");
        click_named(window, cx, "chat-range-copy");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "a press on it copies nothing");
        assert_eq!(phase(&view, cx), "writing");
    })
    .unwrap();
    // More of the answer comes: the card keeps the text it has.
    hear(cx, handle, &terminal, vec![Event::Said { text: " and more".into(), fresh: false }]);
    cx.update(|cx| {
        let shown = document(&view, cx).expect("a document");
        assert!(shown.contains("Part of an answer") && !shown.contains("and more"), "the card does not follow the words piece by piece: {shown}");
        assert_eq!(phase(&view, cx), "writing");
    });
    // The turn ends: the card is made again with the whole answer, and Copy is for it.
    hear(cx, handle, &terminal, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(phase(&view, cx), "ready", "the agent is done with it");
        let shown = document(&view, cx).expect("a document");
        assert!(shown.contains("Part of an answer and more"), "{shown}");
        click_named(window, cx, "chat-range-copy");
        assert_eq!(clipboard(cx).as_deref(), Some(shown.as_str()));
    })
    .unwrap();
}

/// Three turns that each ask for another thing, in the shape of `three_turns(false)` (his messages are the rows 0, 3 and 6, the answers 1, 4 and 7): the second is the range of the tests of
/// `Make an assistant…`, and the first and the third carry words that no role made from the range may hold.
fn turns_that_ask_for_three_things() -> Vec<Event> {
    let mut told = Vec::new();
    for (ask, answer) in [
        ("Please write the release notes for BEFORE-THE-RANGE", "Writing them now."),
        ("Triage the new bug reports every morning", "I will label each report and tell you which are urgent."),
        ("Run the formatter on AFTER-THE-RANGE", "Formatted."),
    ] {
        told.push(Event::User { text: ask.into(), queued: false, files: Vec::new() });
        told.push(Event::Said { text: answer.into(), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// What the Thread tells the window when `Make an assistant…` is pressed: the words that are proposed for the role and how many messages they were made from. The subscription is the way
/// that the window hears the Thread, and it ends with the value that is given back. What a Thread tells is heard when the press is over, so it is read after `settle`.
fn proposals(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (std::rc::Rc<std::cell::RefCell<Vec<(String, usize)>>>, gpui_kit::Subscription) {
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = heard.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::AssistantFromMessages { role, picked } = event {
                sink.borrow_mut().push((role.clone(), *picked));
            }
        })
    });
    (heard, subscription)
}

/// A press on the card's control of this name, as a click makes it; what it tells the window is delivered once the press is done.
fn press_on_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn make_an_assistant_tells_the_window_the_words_of_the_picked_messages_alone_and_changes_nothing_in_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = window_over(cx, turns_that_ask_for_three_things());
    let (heard, _window_hears) = proposals(cx, &view);
    forget_told();
    let (rows, draft) = cx.update(|cx| (terminal.read(cx).chat().expect("a Thread").items.len(), view.read(cx).draft(cx)));
    cx.update_window(handle, |_, window, cx| {
        put_before_on_the_clipboard(cx);
        pick(window, cx, &view, 3, 4);
        assert_eq!(phase(&view, cx), "ready");
        assert!(frames_of(window, cx).contains_key("chat-range-assistant"), "the card has the press next to Copy");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "picking a range tells the window nothing");

    press_on_the_card(cx, handle, "chat-range-assistant");
    let told = heard.borrow().clone();
    assert_eq!(told.len(), 1, "one press, one proposal: {told:?}");
    let (role, picked) = &told[0];
    assert_eq!(*picked, 2, "his message and the answer of the second turn");
    assert!(role.contains("Triage the new bug reports every morning"), "the role is made of what he asked in the range: {role}");
    for outside in ["BEFORE-THE-RANGE", "AFTER-THE-RANGE", "release notes", "formatter", "label each report"] {
        assert!(!role.contains(outside), "{outside:?} is no word of the range, or is the answer's where he said his own: {role}");
    }
    cx.update(|cx| {
        assert_eq!(phase(&view, cx), "ready", "the card stays, so that a sheet that is left can be asked for again from it");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "and nothing was copied");
    });

    // The sheet was left and the press is made again: the same range gives the same words.
    press_on_the_card(cx, handle, "chat-range-assistant");
    let told = heard.borrow().clone();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[0], told[1], "no model is asked: the same messages give the same words");

    assert!(said_so().is_empty(), "nothing was said to the agent");
    let (now, written) = cx.update(|cx| (terminal.read(cx).chat().expect("a Thread").items.len(), view.read(cx).draft(cx)));
    assert_eq!((now, written), (rows, draft), "no row was added or taken, and the field is as it was");
}

#[gpui_kit::test]
fn make_an_assistant_waits_for_a_message_of_the_range_that_is_still_written(cx: &mut TestAppContext) {
    let told = vec![
        Event::User { text: "Write the release notes for each merged pull request".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Said { text: "Part of an answer".into(), fresh: true },
    ];
    let (_guard, handle, terminal, view) = window_over(cx, told);
    let (heard, _window_hears) = proposals(cx, &view);
    let (one, other) = cx.update(|cx| (row_of(&terminal, cx, |item| matches!(item, Item::User { .. })), row_of(&terminal, cx, |item| matches!(item, Item::Said(_)))));
    cx.update_window(handle, |_, window, cx| pick(window, cx, &view, one, other)).unwrap();
    assert_eq!(cx.update(|cx| phase(&view, cx)), "writing", "the answer is still being written");
    press_on_the_card(cx, handle, "chat-range-assistant");
    assert!(heard.borrow().is_empty(), "the press waits, as Copy does: nothing is proposed from a message that is not finished");
    assert_eq!(cx.update(|cx| phase(&view, cx)), "writing");

    hear(cx, handle, &terminal, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    assert_eq!(cx.update(|cx| phase(&view, cx)), "ready", "the agent is done with it");
    press_on_the_card(cx, handle, "chat-range-assistant");
    let told = heard.borrow().clone();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].1, 2);
}

#[gpui_kit::test]
fn make_an_assistant_on_a_range_that_changed_under_the_card_shows_it_again_and_the_press_that_follows_proposes(cx: &mut TestAppContext) {
    let told = vec![
        Event::User { text: "Write the release notes for each merged pull request".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Answer A".into(), fresh: true },
    ];
    let (_guard, handle, terminal, view) = window_over(cx, told);
    let (heard, _window_hears) = proposals(cx, &view);
    let (one, other) = cx.update(|cx| (row_of(&terminal, cx, |item| matches!(item, Item::User { .. })), row_of(&terminal, cx, |item| matches!(item, Item::Said(_)))));
    cx.update_window(handle, |_, window, cx| pick(window, cx, &view, one, other)).unwrap();
    // This press races the batch notification. Change the log only, and prove the preview still shows A when pressed.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: " and B".into(), fresh: false }], cx)));
    let before = cx.update(|cx| document(&view, cx)).expect("the original preview");
    assert!(before.contains("Answer A") && !before.contains(" and B"));
    press_on_the_card(cx, handle, "chat-range-assistant");
    assert!(heard.borrow().is_empty(), "the card showed what the range was before: the first press shows what it is now and proposes nothing");
    assert!(cx.update(|cx| said_on(&view, cx, "range ends: ")).expect("a line of ends").ends_with("changed=true"), "and says that it changed");
    press_on_the_card(cx, handle, "chat-range-assistant");
    assert_eq!(heard.borrow().len(), 1, "the press that follows proposes what was seen");
}

#[gpui_kit::test]
fn a_range_that_is_cancelled_or_gone_proposes_nothing_and_has_no_press_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = window_over(cx, turns_that_ask_for_three_things());
    let (heard, _window_hears) = proposals(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        pick(window, cx, &view, 3, 4);
        click_named(window, cx, "chat-range-cancel");
        assert_eq!(phase(&view, cx), "");
        assert!(!frames_of(window, cx).contains_key("chat-range-assistant"), "Cancel put the card away, and the press with it");
        pick(window, cx, &view, 3, 4);
        assert_eq!(phase(&view, cx), "ready");
    })
    .unwrap();
    // The Thread is cut back to its first turn: the messages of the range are gone.
    hear(cx, handle, &terminal, vec![Event::Truncated { keep: 3 }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(phase(&view, cx), "gone");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-range-close") && !boxes.contains_key("chat-range-assistant"), "a range that is gone can only be closed: {:?}", boxes.keys().filter(|name| name.starts_with("chat-range-")).collect::<Vec<_>>());
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "nothing was proposed to the window at any point");
}

#[gpui_kit::test]
fn the_message_menu_proposes_only_that_message_and_leaves_the_copy_range_alone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = window_over(cx, turns_that_ask_for_three_things());
    let (heard, _subscription) = proposals(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        press_in_menu(window, cx, &view, 0, "range-from");
        press_in_menu(window, cx, &view, 3, "assistant");
        assert_eq!(phase(&view, cx), "start");
    })
    .unwrap();
    cx.run_until_parked();
    let expected = cx.update(|cx| match &terminal.read(cx).chat().unwrap().items[3] {
        crate::chat::Item::User { text, .. } => text.clone(),
        _ => panic!("expected the second request"),
    });
    assert_eq!(&*heard.borrow(), &[(expected, 1)]);
    cx.update_window(handle, |_, _, cx| {
        let stale = view.read(cx).message_mark(0, cx).unwrap();
        view.update(cx, |this, cx| this.assistant_from_message(3, stale, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().len(), 1);
}
