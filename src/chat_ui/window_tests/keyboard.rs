//! What the keyboard does in the conversation: which controls the Tab key stops at and in what order, what Enter does on each, and where
//! Escape goes. Every key goes through the window's own input path (`window.press`, the bindings of the library first, then the
//! listeners), as a hand sends it; where the keyboard is, is read from the key context of the stop that has it (`controls::stop_here`).
//!
//! A menu of the library is shut by an event that GPUI hands over when the update that pressed Escape is over, so a test that presses a
//! key and then looks at what it did looks in the next `update_window`, after `run_until_parked`.

use super::*;

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// Where the keyboard is: the name of the stop of the Tab key that has it, `field` for the field to write in, or `nowhere`.
fn at(window: &Window, view: &Entity<ChatView>, cx: &App) -> String {
    if let Some(name) = crate::controls::stop_here(window) {
        return name;
    }
    if view.read(cx).focus.is_focused(window) { "field".to_string() } else { "nowhere".to_string() }
}

/// The keyboard put in the field to write in, as it is when a conversation opens and after a message was sent.
fn to_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
}

/// Tab, from where the keyboard is, until it is in the field again or on a control it has been on: the places it was on, in order (a place
/// that has no name is `nowhere`, and may come again). Not past sixty presses.
fn tabbed(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..60 {
        press(window, cx, "tab");
        let here = at(window, view, cx);
        if here == "field" || (here != "nowhere" && seen.contains(&here)) {
            break;
        }
        seen.push(here);
    }
    seen
}

/// Tab until the keyboard is on `name`, and fail if it never is.
fn tab_to(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, name: &str) {
    for _ in 0..60 {
        if at(window, view, cx) == name {
            return;
        }
        press(window, cx, "tab");
    }
    panic!("Tab never reached {name}: the keyboard is at {}", at(window, view, cx));
}

/// Whether `seen` has `names`, in that order (not necessarily next to each other).
fn in_order(seen: &[String], names: &[&str]) -> bool {
    let mut from = 0;
    for name in names {
        match seen[from..].iter().position(|one| one == name) {
            Some(place) => from += place + 1,
            None => return false,
        }
    }
    true
}

/// The window at a width that gives every chip of the bar its room, drawn until it settles.
fn drawn_wide(window: &mut Window, cx: &mut App) -> Boxes {
    drawn_at(window, cx, 900.0)
}

#[gpui_kit::test]
fn tab_goes_from_the_field_through_every_control_of_the_bar_in_the_order_of_the_screen_and_round_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, crowded_bar());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        to_the_field(window, cx, &view);
        assert_eq!(at(window, &view, cx), "field");
        let seen = tabbed(window, cx, &view);
        // The bar is read from the top and from the left (A868 to A874): the card's row, the plus, the model, the ring of the context and the round button that ends the row.
        // Mended to the new fact (the owner's A1395: the line under the card is gone, and the ring stands in the card's row, before the voice, not after it; the owner's A1399: the mode is no chip): with nothing
        // written the round button in Send's place is the microphone (the owner's A959, P2), so the voice is the last of the row and there is no send; the next walk, with words written,
        // has the send after the bare voice.
        let bar = ["chat-attach", "chat-setting-model", "chat-usage", "chat-voice"];
        for name in bar {
            assert!(boxes.contains_key(name), "{name} is drawn: {:?}", names_with(&boxes, "chat-"));
            assert!(seen.iter().any(|one| one == name), "Tab stops at {name}: {seen:?}");
        }
        assert!(!boxes.contains_key("chat-send") && !seen.iter().any(|one| one == "chat-send"), "no arrow while nothing is written: {seen:?}");
        assert!(in_order(&seen, &bar), "the order of the screen: {seen:?}");
        // The stops of the bar, from the first to the round button of the row: each is to the right of the one before it.
        let last = seen.iter().position(|one| one == "chat-voice").expect("the microphone in Send's place is a stop");
        let screen: Vec<(String, f32)> = seen[..=last].iter().filter_map(|name| boxes.get(name).map(|b| (name.clone(), b.0))).collect();
        assert!(screen.windows(2).all(|pair| pair[0].1 <= pair[1].1 + 0.5), "left to right, as the bar is read: {screen:?}");
        assert!(!seen.iter().any(|one| one == "nowhere"), "the keyboard never leaves the conversation: {seen:?}");
        // And back with Shift-Tab: from the field, the last stop of the round.
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), seen.last().cloned().unwrap_or_default(), "Shift-Tab goes back along the same way");

        // With words written the arrow is after the bare microphone, and the walk is the old one.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.empty = false;
        });
        let boxes = drawn_wide(window, cx);
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        let bar = ["chat-attach", "chat-setting-model", "chat-usage", "chat-voice", "chat-send"];
        for name in bar {
            assert!(boxes.contains_key(name), "{name} is drawn with words written: {:?}", names_with(&boxes, "chat-"));
            assert!(seen.iter().any(|one| one == name), "Tab stops at {name} with words written: {seen:?}");
        }
        assert!(in_order(&seen, &bar), "the order of the screen with words written: {seen:?}");
        let last = seen.iter().position(|one| one == "chat-send").expect("the send is a stop");
        let screen: Vec<(String, f32)> = seen[..=last].iter().filter_map(|name| boxes.get(name).map(|b| (name.clone(), b.0))).collect();
        assert!(screen.windows(2).all(|pair| pair[0].1 <= pair[1].1 + 0.5), "left to right, as the bar is read, with words written: {screen:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn enter_on_the_chip_of_the_model_opens_its_menu_and_escape_shuts_it_with_the_keyboard_back_on_the_chip_and_a_second_escape_goes_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, crowded_bar());
    cx.update_window(handle, |_, window, cx| {
        drawn_wide(window, cx);
        to_the_field(window, cx, &view);
        tab_to(window, cx, &view, "chat-setting-model");
        press(window, cx, "enter");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-model-menu") && open.contains_key("chat-model-row-model"), "Enter opened the first menu of the model: {:?}", names_with(&open, "chat-"));
        press(window, cx, "escape");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-model-menu"), "Escape shut the menu: {:?}", names_with(&shut, "chat-"));
        assert_eq!(at(window, &view, cx), "chat-setting-model", "the keyboard is back on the chip that opened it");
        press(window, cx, "escape");
        assert_eq!(at(window, &view, cx), "field", "the next Escape is one step back, to the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_on_a_stop_takes_the_keyboard_back_to_the_field_and_is_not_the_stop_of_the_agent_that_works(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_wide(window, cx);
        assert!(terminal.read(cx).chat().is_some_and(|log| log.working.is_some()), "the agent is at work");
        forget_told();
        to_the_field(window, cx, &view);
        press(window, cx, "tab");
        let stop = at(window, &view, cx);
        assert!(stop != "field" && stop != "nowhere", "Tab went to a control: {stop}");
        press(window, cx, "escape");
        assert_eq!(at(window, &view, cx), "field", "Escape on {stop} is one step back, to the field");
        assert!(said_so().is_empty(), "and it did not stop the agent: {:?}", said_so());
        assert!(terminal.read(cx).chat().is_some_and(|log| log.working.is_some()), "the agent is still at work");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_failed_turn_has_try_again_in_the_walk_of_tab_and_enter_on_it_says_the_question_once_more(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: How::Failed, words: "it failed: Connection reset by peer".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        assert!(boxes.contains_key("chat-retry"), "the failed turn offers Try again: {:?}", names_with(&boxes, "chat-"));
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        assert!(seen.iter().any(|one| one == "chat-retry"), "Tab stops at Try again: {seen:?}");
        tab_to(window, cx, &view, "chat-retry");
        assert!(said_so().is_empty(), "nothing is said by getting there");
        press(window, cx, "enter");
    })
    .unwrap();
    cx.run_until_parked();
    let said = format!("{:?}", said_so());
    assert!(said.contains("deploy to staging"), "Enter on Try again said the question once more: {said}");
}

#[gpui_kit::test]
fn the_buttons_of_an_ended_thread_are_in_the_walk_of_tab_in_the_order_they_are_read_with_the_keyboard_taken_from_the_field_that_went(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // The field has the keyboard when the program ends, as it has all the time: the band takes the place of the field.
    cx.update_window(handle, |_, window, cx| {
        drawn_wide(window, cx);
        to_the_field(window, cx, &view);
    })
    .unwrap();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }, Event::Over], cx)
        })
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        assert!(boxes.contains_key("chat-ended-resume") && boxes.contains_key("chat-ended-terminal"), "{:?}", names_with(&boxes, "chat-"));
        // The window does not have nothing focused: a Tab would be heard by nobody, since the root hears it from a focus that is inside.
        assert!(window.focused(cx).is_some(), "the keyboard is somewhere in the window");
        let seen = tabbed(window, cx, &view);
        assert!(in_order(&seen, &["chat-ended-resume", "chat-ended-terminal"]), "Tab reaches Resume and then Terminal: {seen:?}");
        let (resume, shell) = (boxes["chat-ended-resume"], boxes["chat-ended-terminal"]);
        assert!(resume.0 < shell.0, "and that is the order of the screen: {resume:?} {shell:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_card_is_walked_by_tab_through_its_head_as_it_stands_and_then_its_files_and_enter_on_review_asks_for_the_list_of_changes(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit /w/src/a.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit /w/src/a.rs".into(), ok: true, details: vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let (heard, _listening) = watch_events(&view, cx);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap());
    let (title, review, file, undo, keep) = (
        format!("turn-changes-{footer}"),
        format!("turn-open-changes-{footer}"),
        format!("chat-edit-{footer}-0"),
        format!("turn-revert-{footer}"),
        format!("turn-keep-all-{footer}"),
    );
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        for name in [&title, &review, &file, &undo, &keep] {
            assert!(boxes.contains_key(name.as_str()), "{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
        }
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        // Mended to the new fact (pack_thread_blocks_like_cursor_1129): Undo all and Keep all are in the head with Review, as Cursor's card has its words, and the walk goes along the head as it stands, then down the files.
        assert!(in_order(&seen, &[&undo, &keep, &review, &file]), "the card is read along its head, Undo all, Keep all and Review, and then through its files: {seen:?}");
        tab_to(window, cx, &view, &review);
        press(window, cx, "enter");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), ["review"], "Enter on Review asked the window for the list of the changes");
}

#[gpui_kit::test]
fn the_rows_of_the_queue_are_in_the_walk_of_tab_each_with_its_send_now_and_its_more_in_the_order_they_stand(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        Event::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() },
        Event::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // The rows of the queue are the card of the chip `Queue` (build125): it is opened, and the walk of Tab goes through its rows.
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-queue", 900.0);
        assert!(boxes.contains_key("queue-send-now-1") && boxes.contains_key("queue-more-1"), "{:?}", names_with(&boxes, "queue-"));
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        // MENDED to the new fact (build315): the walk goes along a row as the row stands, the menu, the cross, and Steer (the quiet word) last at the edge; it went Send now first.
        assert!(
            in_order(&seen, &["queue-more-0", "queue-take-back-0", "queue-send-now-0", "queue-more-1", "queue-take-back-1", "queue-send-now-1"]),
            "the rows of the queue, from the top, each with its three: {seen:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_the_work_of_a_turn_and_the_rows_in_it_open_on_enter_from_the_walk_of_tab_and_a_press_of_the_pointer_leaves_the_keyboard_in_the_field(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit /w/src/a.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit /w/src/a.rs".into(), ok: true, details: vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())], stopped: false },
        // Two edits: the work of one call is its row and no line (Cursor's way, fix7_thread_look).
        Event::ToolBegan { id: "e2".into(), title: "Edit /w/src/b.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e2".into(), title: "Edit /w/src/b.rs".into(), ok: true, details: vec![Detail::File("/w/src/b.rs".into()), Detail::Added("y".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let first = cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        let folds = names_with(&boxes, "chat-fold-");
        assert_eq!(folds.len(), 1, "one line for the work of the turn: {:?}", names_with(&boxes, "chat-"));
        let fold = folds[0].clone();
        let first: usize = fold.trim_start_matches("chat-fold-").parse().expect("the number of the row");
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        assert!(seen.contains(&fold), "Tab stops at the line of the work of the turn: {seen:?}");
        // Enter on the line opens what is in it, as a press does.
        tab_to(window, cx, &view, &fold);
        let before = view.read(cx).folds.get(&first).copied();
        press(window, cx, "enter");
        let after = view.read(cx).folds.get(&first).copied();
        assert!(after.is_some() && after != before, "Enter turned the line over: {before:?} then {after:?}");
        first
    })
    .unwrap();
    // The row of the tool that is in the line, once the line is open, is a stop as well.
    let moment = std::time::Duration::from_millis(600);
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    cx.update_window(handle, |_, window, cx| {
        if view.read(cx).folds.get(&first).copied() != Some(true) {
            press(window, cx, "enter");
        }
        window.render_frame(cx);
        let boxes = drawn_again(window, cx);
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        assert!(seen.iter().any(|name| name.starts_with("tool-open-")), "the row of a tool that opens is a stop: {seen:?} {:?}", names_with(&boxes, "chat-"));
        // A press of the pointer on the line: it opens or shuts, and the keyboard stays where it was, in the field.
        to_the_field(window, cx, &view);
        let before = view.read(cx).folds.get(&first).copied();
        let (x, y, width, height) = boxes[&format!("chat-fold-{first}")];
        let position = gpui_kit::point(px(x + width / 2.0), px(y + height / 2.0));
        let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
        assert_ne!(view.read(cx).folds.get(&first).copied(), before, "the pointer turned the line over");
        assert_eq!(at(window, &view, cx), "field", "and what is typed next is still the message");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_copy_and_the_revert_of_a_sent_message_are_in_the_walk_of_tab_in_the_order_they_are_drawn(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_wide(window, cx);
        assert!(boxes.contains_key("msg-copy-0") && boxes.contains_key("msg-revert-0"), "{:?}", names_with(&boxes, "msg-"));
        to_the_field(window, cx, &view);
        let seen = tabbed(window, cx, &view);
        assert!(in_order(&seen, &["msg-copy-0", "msg-revert-0"]), "the two buttons of a sent message are stops, copy first: {seen:?}");
        assert!(boxes["msg-copy-0"].0 < boxes["msg-revert-0"].0, "and that is how they stand: {:?} {:?}", boxes["msg-copy-0"], boxes["msg-revert-0"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_way_back_to_the_latest_is_in_the_walk_of_tab_and_enter_on_it_brings_a_reader_who_is_up_to_the_end(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    for _ in 0..16 {
        said.extend(one_turn());
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        to_the_field(window, cx, &view);
        assert!(!view.read(cx).list.read(cx).is_scrolled_up(), "the list is at its end, which it follows");
        // The reader goes up into the conversation: the pill that brings him back is offered, and the keyboard can go to it.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    // The pill comes up over a moment of the clock.
    let moment = std::time::Duration::from_millis(400);
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is up in the conversation");
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-latest"), "the pill is drawn: {:?}", names_with(&boxes, "chat-"));
        tab_to(window, cx, &view, "chat-latest");
        press(window, cx, "enter");
    })
    .unwrap();
    // The way back glides (`build309`, his A900c): the clock goes on until it is over, and the reader is at the end as the cut put him.
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert!(!view.read(cx).list.read(cx).is_scrolled_up(), "Enter on the pill took the reader to the end of the conversation");
    })
    .unwrap();
}

/// A surface of the conversation that opens: how it is opened from the field with keys, how it is known to be open, and the width of the pane
/// that shows it. THE list of them: a surface that opens over or in the conversation is a row here, and it must have its way out by Escape.
struct Way {
    name: &'static str,
    width: f32,
    /// What a hand does from the field to open it.
    open: fn(&mut Window, &mut App, &Entity<ChatView>),
    /// Whether the window shows it now.
    shown: fn(&Boxes, &ChatView) -> bool,
}

/// Tab to the control that has the name, and press Enter on it.
fn enter_on(name: &'static str) -> impl Fn(&mut Window, &mut App, &Entity<ChatView>) {
    move |window, cx, view| {
        tab_to(window, cx, view, name);
        press(window, cx, "enter");
    }
}

const WAYS: &[Way] = &[
    Way {
        name: "the bar of the find",
        width: 900.0,
        open: |window, cx, view| view.update(cx, |view, cx| view.open_find(window, cx)),
        shown: |boxes, _| boxes.contains_key("chat-find-input"),
    },
    Way {
        name: "the bar of the find, with the keyboard on one of its arrows",
        width: 900.0,
        open: |window, cx, view| {
            view.update(cx, |view, cx| view.open_find(window, cx));
            window.render_frame(cx);
            for _ in 0..8 {
                press(window, cx, "tab");
                if matches!(at(window, view, cx).as_str(), "chat-find-prev" | "chat-find-next" | "chat-find-close") {
                    break;
                }
            }
            let here = at(window, view, cx);
            assert!(here.starts_with("chat-find-") && here != "chat-find-open", "Tab from the field of the find comes to a button of its bar: {here}");
        },
        shown: |boxes, _| boxes.contains_key("chat-find-input"),
    },
    Way {
        name: "the menu of the model",
        width: 900.0,
        open: |window, cx, view| enter_on("chat-setting-model")(window, cx, view),
        shown: |boxes, _| boxes.contains_key("chat-model-menu"),
    },
    Way {
        name: "the menu of the ring of the context",
        width: 900.0,
        open: |window, cx, view| enter_on("chat-usage")(window, cx, view),
        shown: |boxes, _| boxes.contains_key("chat-usage-used"),
    },
    Way {
        name: "the list behind the overflow of a narrow pane",
        width: 360.0,
        open: |window, cx, view| enter_on("chat-more")(window, cx, view),
        // Mended with build305 (the owner's A910, way C) and again for the owner's A1395: the `+`, the model, the ring and the voice stand in the card's row, so what is behind the
        // overflow of a pane of 360 points is the settings that do not fit (it was `chat-more-attach`, `chat-more-mode` and the like, the rows of what the old bar left out).
        shown: |boxes, _| !names_with(boxes, "chat-more-").is_empty() || boxes.contains_key("chat-setting-approval-ask"),
    },
];

/// Walks the first menu of the model with Down to the row of the mode and presses Enter on it: its list opens beside the menu (the owner's A1399: the mode is a row of that menu).
fn enter_on_the_mode(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    enter_on("chat-setting-model")(window, cx, view);
    for _ in 0..8 {
        if drawn_again(window, cx).contains_key("chat-model-row-mode-lit") {
            break;
        }
        press(window, cx, "down");
    }
    press(window, cx, "enter");
}

#[gpui_kit::test]
fn the_list_of_the_mode_opens_from_the_keys_by_its_row_and_escape_shuts_the_list_then_the_menu_and_leaves_the_keyboard_on_the_chip_of_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, crowded_bar());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        to_the_field(window, cx, &view);
        enter_on_the_mode(window, cx, &view);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        assert!(!names_with(&open, "chat-setting-mode-").is_empty() && open.contains_key("chat-model-menu"), "the list of the mode is open beside the menu: {:?}", names_with(&open, "chat-"));
        press(window, cx, "escape");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let first = drawn_again(window, cx);
        assert!(names_with(&first, "chat-setting-mode-").is_empty() && first.contains_key("chat-model-menu"), "the first Escape shuts the list and leaves the menu: {:?}", names_with(&first, "chat-"));
        press(window, cx, "escape");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-model-menu"), "the next Escape shuts the menu: {:?}", names_with(&shut, "chat-"));
        assert_eq!(at(window, &view, cx), "chat-setting-model", "the keyboard is on the chip that opened it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_surface_that_opens_in_the_conversation_is_shut_by_escape_and_leaves_the_keyboard_on_a_control(cx: &mut TestAppContext) {
    for way in WAYS {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, crowded_bar());
        cx.update_window(handle, |_, window, cx| {
            drawn_at(window, cx, way.width);
            to_the_field(window, cx, &view);
            (way.open)(window, cx, &view);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let open = drawn_again(window, cx);
            assert!((way.shown)(&open, view.read(cx)), "{} is open before Escape: {:?}", way.name, names_with(&open, "chat-"));
            press(window, cx, "escape");
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let shut = drawn_again(window, cx);
            assert!(!(way.shown)(&shut, view.read(cx)), "Escape shuts {}: {:?}", way.name, names_with(&shut, "chat-"));
            let here = at(window, &view, cx);
            assert!(here != "nowhere", "{}: the keyboard is not lost when it shuts", way.name);
            // And one more Escape is never a trap: from where it is, it comes to the field.
            if here != "field" {
                press(window, cx, "escape");
                assert_eq!(at(window, &view, cx), "field", "{}: the Escape after it comes to the field", way.name);
            }
        })
        .unwrap();
    }
}
