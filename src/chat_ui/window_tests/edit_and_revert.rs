use super::files_strip_docked::{strip_middle, strip_top};
use super::*;

/// A press and a let-go at the middle of the control that a script knows by `name`. The elements of this window are not registered with the
/// kit's observation by their ids, so a test finds them by the name that they were drawn under: the frame is drawn again first, so that
/// what it knows is where things are now.
pub(super) fn click_named(window: &mut Window, cx: &mut App, name: &str) {
    let _ = frames_of(window, cx);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// Three turns of a conversation as the window hears it: his message, the answer, the end of the turn and, where `kept`, the line of the files
/// that the turn changed (what it can be taken back by). With those lines his messages are the items 0, 4 and 8; without, 0, 3 and 6.
pub(super) fn three_turns(kept: bool) -> Vec<Event> {
    let mut said = Vec::new();
    for (n, words) in ["first", "second", "third"].into_iter().enumerate() {
        said.push(Event::User { text: words.into(), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        if kept {
            said.push(Event::Checkpoint { turn: n as u32 + 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 });
        }
    }
    said
}

/// What the box that edits his message says now: its message, its words and where the caret is in them (none when it is closed).
pub(super) fn the_edit_of(view: &Entity<ChatView>, cx: &App) -> Option<(usize, String, usize)> {
    let view = view.read(cx);
    let edit = view.editing.as_ref()?;
    let field = edit.field.read(cx);
    Some((edit.ix, field.value().to_string(), field.cursor()))
}

#[gpui_kit::test]
fn a_press_on_his_message_opens_the_box_that_edits_it_in_its_own_place_and_what_is_written_under_the_conversation_stays(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        let at_rest = frames_of(window, cx);
        assert!(at_rest.keys().all(|name| !name.starts_with("msg-edit")), "nothing is open at rest: {:?}", at_rest.keys().collect::<Vec<_>>());
        let card = at_rest["msg-box-3"];
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), Some((3, "second".to_string(), "second".len())), "a press opens the message, the caret at the end of its words");
        let open = frames_of(window, cx);
        for name in ["msg-edit-box-3", "msg-edit-send-3", "msg-edit-attach-3", "msg-box-0", "msg-box-6"] {
            assert!(open.contains_key(name), "missing {name} in {:?}", open.keys().collect::<Vec<_>>());
        }
        // His A1037b: no Cancel (Escape closes the box, and so does a press away from it, `edit_box_twin`).
        assert!(!open.contains_key("msg-edit-cancel-3"), "the box has no Cancel any more: {:?}", open.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        assert!(!open.contains_key("msg-box-3"), "the box that edits stands where the card stood, not beside it");
        let edit = open["msg-edit-box-3"];
        assert!((edit.0 - card.0).abs() <= 1.5 && (edit.2 - card.2).abs() <= 1.5, "as wide as the card was, and where it stood: {edit:?} for {card:?}");
        assert!((edit.1 - card.1).abs() <= 1.5, "it begins at the top that the card had: {edit:?} for {card:?}");
        // The words stand where they stood: the box is the card and one row of the field's controls more, for the text area's own padding is let out over
        // the box's (else the words would drop by it, and a box of one line would be sixteen points higher).
        assert!(((edit.3 - card.3) - (slots::HEIGHT + S2)).abs() <= 3.0, "the box is the card and the row of controls under its words: {edit:?} for {card:?}");
        let (attach, send) = (open["msg-edit-attach-3"], open["msg-edit-send-3"]);
        for control in [attach, send] {
            assert!(
                control.0 >= edit.0 && control.0 + control.2 <= edit.0 + edit.2 + 1.0 && control.1 >= edit.1 && control.1 + control.3 <= edit.1 + edit.3 + 1.0,
                "the controls are inside the box: {control:?} in {edit:?}"
            );
        }
        assert!(send.0 > attach.0 && attach.1 > edit.1 + edit.3 / 2.0 && send.1 > edit.1 + edit.3 / 2.0, "the `+` at the left and the arrow at the right, in the bottom row: {attach:?} {send:?} in {edit:?}");
        assert!((edit.0 + edit.2 - (send.0 + send.2) - field::SIDE_CONTROLS).abs() <= 1.0, "the arrow stands where the field's does, at the right edge of the box: {send:?} in {edit:?}");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "what was written under the conversation is not touched");
        assert!(!open.contains_key("msg-edit-note-3"), "there is no quiet line under the box: {:?}", open.get("msg-edit-note-3"));
        // Another is opened by the way in, not by a press: the first one is as he said it again.
        view.update(cx, |view, cx| {
            assert!(view.open_edit(6, window, cx));
        });
        let last = frames_of(window, cx);
        assert!(last.contains_key("msg-edit-box-6") && !last.contains_key("msg-edit-box-3"), "one box at a time: {:?}", last.keys().collect::<Vec<_>>());
        assert!(!last.contains_key("msg-edit-note-6"), "no quiet line under the box: {:?}", last.keys().collect::<Vec<_>>());
        assert!(last.contains_key("msg-box-3"), "the one that was open is as he said it again");
    })
    .unwrap();
}

/// His words are selected as the agent's are: a drag along them leaves a selection and the bar over it, which quotes them, and the drag is
/// no press, so it opens no box (see `edit_box::is_a_click`); a press that is none, after it, still does.
#[gpui_kit::test]
fn a_drag_over_his_words_selects_them_and_brings_the_bar_that_quotes_them_and_opens_no_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let card = frames_of(window, cx)["msg-box-3"];
        let y = card.1 + card.3 / 2.0;
        // From inside his words to past their end, along their line.
        window.drag(gpui_kit::point(px(card.0 + 18.0), px(y)), gpui_kit::point(px(card.0 + 200.0), px(y)), cx);
        assert!(view.read(cx).his_selects(), "his words took the selection");
        assert!(!gpui_kit::base::TextSelection::has_selection(window, cx), "and the window's own selection has none of it");
    })
    .unwrap();
    // The bar is looked for once the release has had its say: in the next turn of the window.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let words = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar is up over his words");
        assert!(!words.trim().is_empty() && "second".contains(words.trim()), "it holds his words and no others: {words:?}");
        assert_eq!(the_edit_of(&view, cx), None, "a drag is not a press: it opens no box");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the bar is drawn");
        click_named(window, cx, "chat-selection-quote");
        assert!(view.read(cx).draft(cx).starts_with("> "), "the quote is in the field: {:?}", view.read(cx).draft(cx));
        assert!(view.read(cx).picked.is_none(), "and the bar is gone");
        // A press after it, with nothing selected any more, is still the press that edits the message.
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(3), "a press, after it, still opens the box");
    })
    .unwrap();
}

/// A drag over several rows is judged where it is let go (the row under the pointer, `Spans::row_at`): over a tool's row there is no bar,
/// whatever was selected on the way.
#[gpui_kit::test]
fn a_drag_that_is_let_go_over_a_tool_row_brings_no_bar(cx: &mut TestAppContext) {
    let began = |id: &str, title: &str| Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let said = vec![
        Event::User { text: "run the checks".into(), queued: false, files: Vec::new() },
        began("t1", "Run cargo check"),
        Event::ToolEnded { id: "t1".into(), title: "Run cargo check".into(), ok: true, details: vec![Detail::Output("fine\n".into())], stopped: false },
        Event::Said { text: "They pass, and I will tell you what they say about the rest.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let tool = view.read(cx).spans.borrow().span_of(1).expect("the tool was drawn");
        let (_, said) = crate::probe::centre("chat-said-2").expect("the answer is drawn");
        // From the middle of the answer up to the middle of the tool's row, and let go there.
        let from = gpui_kit::point(px(200.0), px(said));
        let to = gpui_kit::point(px(300.0), px((tool.0 + tool.1) / 2.0));
        window.drag(from, to, cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "the words of the answer are selected on the way");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).picked.is_none(), "let go over a tool's row, the drag brings no bar");
        assert!(!frames_of(window, cx).contains_key("chat-selection-menu"));
    })
    .unwrap();
}

/// The kit's selection says what it holds once it has been painted: a drag whose events come one after the other with no frame between
/// them (a script's `drag`, or a flick of the hand within a frame) has no words at the release, and the frames after it have them. The
/// bar waits for them, and then it is there with the words that were selected.
#[gpui_kit::test]
fn a_drag_with_no_frame_between_its_press_and_its_release_has_its_bar_from_the_frames_after_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "say it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let (_, line) = crate::probe::centre("chat-said-1").expect("the answer is drawn");
        let at = |x: f32| gpui_kit::point(px(x), px(line));
        let left = gpui_kit::MouseButton::Left;
        let none = gpui_kit::Modifiers::none();
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: left, position: at(46.0), modifiers: none, click_count: 1, first_mouse: false }), cx);
        for x in [70.0, 100.0, 130.0, 160.0] {
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: at(x), pressed_button: Some(left), modifiers: none }), cx);
        }
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: left, position: at(160.0), modifiers: none, click_count: 1 }), cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the frames after the release bring the bar: {:?}", boxes.keys().collect::<Vec<_>>());
        let text = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).unwrap_or_default();
        assert!(!text.is_empty() && "The answer is forty-two, said plainly.".contains(text.as_str()), "the bar holds words that were selected: {text:?}");
        assert!(text.len() < "The answer is forty-two, said plainly.".len(), "and not the whole answer: {text:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn his_message_is_not_edited_while_the_agent_works_and_a_long_one_then_folds_as_it_did(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "and the tests".into(), queued: false, files: Vec::new() },
    ];
    said.extend([Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 2 }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let busy = frames_of(window, cx);
        assert!(busy.contains_key("msg-fold-0"), "a long message has its press target while the agent works");
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), None, "no box opens while the agent works");
        assert!(view.read(cx).is_open(&user_box::key(0), false), "the press folds the long message as it did");
        view.update(cx, |view, cx| assert!(!view.open_edit(0, window, cx), "nor by any other way in"));
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), None, "nor on the message that the agent works on");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_closes_the_box_which_has_no_cancel_and_what_was_written_in_it_stays_as_its_edit_draft_unless_it_was_emptied_on_purpose(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("something else", window, cx));
        });
        window.press("escape", cx);
        assert_eq!(the_edit_of(&view, cx), None, "Escape closes the box");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "and nothing was cut");
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is back in the field under the conversation");
        let closed = frames_of(window, cx);
        assert!(closed.contains_key("msg-box-3") && !closed.contains_key("msg-edit-box-3"), "his message is as he said it: {:?}", closed.keys().collect::<Vec<_>>());
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "something else".to_string(), 14)),
            "opened again it holds the changed edit draft"
        );
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("", window, cx));
        });
        let open = frames_of(window, cx);
        // His A1037b: the box has no Cancel, Escape is the one way out with the keyboard (and a press away, with the pointer: `edit_box_twin`).
        assert!(!open.contains_key("msg-edit-cancel-3"), "there is no Cancel: {:?}", open.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        window.press("escape", cx);
        assert_eq!(the_edit_of(&view, cx), None, "Escape closes it again");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "second".to_string(), 6)),
            "emptying the box on purpose cleared the edit draft"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn edit_draft_survives_escape_and_click_at_another_message_and_unchanged_leaves_no_trace(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("edit-escape");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);

        // 1. An edit that was not changed leaves no trace on Escape.
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), Some((0, "first".to_string(), 5)));
        window.press("escape", cx);
        assert!(view.read(cx).edit_drafts.is_empty(), "unchanged edit leaves no edit draft");
        let keys = view.read(cx).current_draft_keys(cx);
        assert!(
            crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).is_none(),
            "unchanged edit leaves no file in the draft store"
        );

        // 2. Escape after changing the text keeps it as that message's edit draft.
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("first revised", window, cx));
        });
        window.press("escape", cx);
        assert_eq!(the_edit_of(&view, cx), None);

        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), Some((0, "first revised".to_string(), 13)));

        // 3. Clicking another message keeps the first message's edit draft and opens the other message.
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("first revised again", window, cx));
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), Some((3, "second".to_string(), 6)));
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second revised", window, cx));
        });

        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((0, "first revised again".to_string(), 19)),
            "clicking another message kept the first message's edit draft"
        );
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "second revised".to_string(), 14)),
            "and switching back kept the second message's edit draft"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn open_edit_survives_a_switch_and_a_restart(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("open-edit-switch");
    let mut events = vec![Event::Hello {
        who: "Claude".into(),
        cwd: "/w-edit-persist".into(),
        ready: true,
        session: Some("s-edit-persist".into()),
    }];
    events.extend(three_turns(false));
    let (_guard, handle, terminal1, view1) = chat_window(cx, true, events.clone());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view1.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second in flight", window, cx));
        });
        // Flush on Thread -> Terminal switch (`drop_pane`).
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    // 1. Switching back Terminal -> Thread (new pane 31, resuming `s-edit-persist`) reopens the edit box with its edited words.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let (terminal2, view2) = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 31, Some(PathBuf::from("/w-edit-persist")), None, 100, theme.term, cx);
                t.resumes("s-edit-persist".into());
                let mut replay = vec![Event::Reset];
                replay.extend(events.clone());
                replay.push(Event::Resumed { loaded: true, told: 9 });
                t.hears(&replay, cx);
                t
            });
            let view2 = cx.new(|cx| ChatView::new(terminal2.clone(), theme, "Menlo".into(), true, window, cx));
            (terminal2, view2)
        })
        .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(
            the_edit_of(&view2, cx),
            Some((3, "second in flight".to_string(), 16)),
            "open edit survives the Thread | Terminal switch"
        );
        view2.read(cx).draft_save_now(cx);
        terminal2.read(cx).close();
    })
    .unwrap();

    // 2. Restarting (`revive: Some(31)`) also reopens the edit box with its edited words. Mended to the new fact (`build258`): the window moves the words from the key of pane 31
    // to the key of pane 42 when it restores the layout, the Thread reads its own keys only.
    ChatView::carry_drafts_of_a_restart("", &[(31, 42)]);
    let view3 = cx
        .update_window(handle, |_, window, cx| {
            let terminal3 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 42, Some(PathBuf::from("/w-edit-persist")), None, 100, theme.term, cx);
                t.revive = Some(31);
                t.set_size(80, 24, 8.0, 16.0);
                let mut replay = vec![Event::Reset];
                replay.extend(events);
                t.hears(&replay, cx);
                t
            });
            cx.new(|cx| ChatView::new(terminal3, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(
            the_edit_of(&view3, cx),
            Some((3, "second in flight".to_string(), 16)),
            "open edit survives a restart"
        );
    });
}

#[gpui_kit::test]
fn the_box_goes_when_a_turn_begins_or_the_message_is_taken_back_or_another_is_opened(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert!(the_edit_of(&view, cx).is_some());
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(the_edit_of(&view, cx), None, "a turn that began closed the box");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "ok".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.update(cx, |view, cx| view.open_edit(3, window, cx)));
        view.update(cx, |view, cx| view.revert_to_here(6, false, window, cx));
        assert_eq!(the_edit_of(&view, cx), None, "the arrow on another message closed it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_cuts_the_list_before_the_message_and_says_the_edited_words_in_one_step_with_no_frame_that_shows_the_old_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second, better", window, cx));
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-3");
        // At once: the box is closed, the list ends before the message, and the words were said.
        assert_eq!(the_edit_of(&view, cx), None, "the box closed");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "the list was cut before his message: its words go with the cut");
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second, better"), "the edited words were said");
        assert_eq!(view.read(cx).recall.said.len(), 4, "once");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "and the field under the conversation was not used for it");
        // The first frame after it shows neither the old message nor the box.
        let first = frames_of(window, cx);
        assert!(!first.contains_key("msg-box-3") && !first.keys().any(|name| name.starts_with("msg-edit")), "no flash of the old message or of the box: {:?}", first.keys().collect::<Vec<_>>());
        assert!(first.contains_key("msg-box-0"), "what was before it stays");
        // The agent echoes what it was told; the list goes on from there.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "second, better".into(), queued: false, files: Vec::new() }], cx));
        let items = terminal.read(cx).chat().unwrap().items.clone();
        assert!(matches!(items.get(3), Some(Item::User { text, .. }) if text == "second, better"), "the new message is the next one: {items:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn return_sends_the_box_and_shift_return_begins_another_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        window.press("shift-enter", cx);
        assert!(the_edit_of(&view, cx).is_some_and(|(_, words, _)| words == "second\n"), "Shift and Return add a line: {:?}", the_edit_of(&view, cx));
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "and nothing was sent");
        window.input("again", cx);
        window.press("enter", cx);
    })
    .unwrap();
    // What the field tells of Return reaches the window when the update that pressed it is over.
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(the_edit_of(&view, cx), None, "Return sent it");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3);
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second\nagain"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_words_a_script_types_go_to_the_box_where_the_keyboard_is_and_to_the_field_where_it_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.type_text("under ", window, cx));
        assert_eq!(view.read(cx).draft(cx), "under ", "with no box open the words are the field's");
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| view.type_text(" and more", window, cx));
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.1), Some("second and more".to_string()), "with the box open they are added to its words");
        assert_eq!(view.read(cx).draft(cx), "under ", "and the field under the conversation is left as it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn nothing_is_sent_from_a_box_that_has_nothing_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("  ", window, cx));
        });
        window.press("enter", cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-3");
    })
    .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert!(the_edit_of(&view, cx).is_some(), "the box stays");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "the list is whole");
        assert_eq!(view.read(cx).recall.said.len(), 3, "nothing was said: only the three that were");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_the_turns_after_it_kept_files_send_asks_first_with_three_buttons_and_each_of_them_does_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(4));
        click_named(window, cx, "msg-edit-send-4");
        // Nothing has changed yet: the question comes first, under the box.
        let items = terminal.read(cx).chat().unwrap().items.len();
        assert_eq!(items, 12, "the list is whole until the files are answered");
        assert!(view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 4 && ask.then == Then::Send), "the question is asked for this box");
        assert!(the_edit_of(&view, cx).is_some(), "and the box stays under it");
        let asked = frames_of(window, cx);
        for name in ["msg-revert-yes-4", "msg-revert-keep-4", "msg-revert-cancel-4"] {
            assert!(asked.contains_key(name), "missing {name} in {:?}", asked.keys().collect::<Vec<_>>());
        }
        let edit = asked["msg-edit-box-4"];
        assert!(asked["msg-revert-yes-4"].1 >= edit.1 + edit.3 - 1.0, "the question is under the box: {:?} under {edit:?}", asked["msg-revert-yes-4"]);
        let bar = asked["msg-revert-confirm-4"];
        for name in ["msg-revert-yes-4", "msg-revert-keep-4", "msg-revert-cancel-4"] {
            let one = asked[name];
            assert!(one.0 >= bar.0 && one.0 + one.2 <= bar.0 + bar.2 + 1.0, "{name} is inside the question: {one:?} in {bar:?}");
        }
        // Return does not answer it.
        window.press("enter", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "Return picks none of the three");
        assert!(view.read(cx).revert_ask.is_some() && the_edit_of(&view, cx).is_some(), "the question and the box are as they were");
        // Cancel lets the question go and leaves the box with its words.
        click_named(window, cx, "msg-revert-cancel-4");
        assert!(view.read(cx).revert_ask.is_none(), "Cancel lets the question go: {}", view.read(cx).revert_line());
        assert!(the_edit_of(&view, cx).is_some(), "and leaves the box as it was");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12);
        // Keep the files: the list is cut before the message and the words are said.
        click_named(window, cx, "msg-edit-send-4");
        click_named(window, cx, "msg-revert-keep-4");
        assert_eq!(the_edit_of(&view, cx), None, "the box is gone");
        assert!(view.read(cx).revert_ask.is_none());
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4, "the list ends with the first turn and its line of files");
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second"), "the words were said again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn on_another_computer_send_cuts_and_says_without_asking_about_files(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-4");
        assert!(view.read(cx).revert_ask.is_none(), "files on another computer are not asked about");
        assert_eq!(the_edit_of(&view, cx), None);
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4);
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second"));
    })
    .unwrap();
}

/// The pill under his message when the files of the turns that going back takes cannot be put back (their checkpoints cannot be read): the list is not cut until he says to go on.
fn the_pill_that_says_how_many_turns_are_left(view: &Entity<ChatView>, cx: &App, at: usize) -> String {
    let (ix, keep, lines) = view.read(cx).revert_confirm.clone().expect("the files of two turns cannot be put back: the pill asks before the list is cut");
    assert_eq!((ix, keep), (at, at), "it is the pill of this message, which the cut would take");
    assert_eq!(lines.len(), 1, "one line: {lines:?}");
    lines[0].clone()
}

/// The files are read off the window's thread (b4843), so each press is followed by `run_until_parked`, which lets what was asked of the other thread come back.
#[gpui_kit::test]
fn going_back_over_turns_whose_checkpoints_cannot_be_read_asks_before_the_list_is_cut_and_says_how_many(cx: &mut TestAppContext) {
    // The three turns kept their files in a project that is not there: nothing of the two after his second message can be put back.
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.revert_to_here(4, false, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "the list is whole until he says to go on");
        let said = the_pill_that_says_how_many_turns_are_left(&view, cx, 4);
        assert!(said.contains('2') && said.contains("Go back in the Thread only"), "how many turns, and that only the Thread goes back: {said}");
        // Going on goes back in the Thread only: the turns are not put back, and the list is cut.
        view.update(cx, |view, cx| view.revert_to_here(4, true, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).revert_confirm.is_none());
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4, "his second message and what came after it are cut");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_of_turns_that_cannot_be_put_back_can_be_let_be_and_the_list_stays_whole(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.revert_to_here(8, false, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let said = the_pill_that_says_how_many_turns_are_left(&view, cx, 8);
        assert!(said.contains('1'), "one turn is after his third message: {said}");
        let _ = frames_of(window, cx);
        click_named(window, cx, "revert-cancel-8");
        assert!(view.read(cx).revert_confirm.is_none(), "Cancel lets it be");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "and the list is whole");
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_over_turns_whose_checkpoints_cannot_be_read_asks_before_the_list_is_cut_as_going_back_does(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(4));
        // "Undo files and send": the files of the turns that the cut takes are to go back, and two of them cannot.
        view.update(cx, |view, cx| view.edit_answer(4, true, false, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "the list is whole until he says to go on");
        assert!(the_edit_of(&view, cx).is_some(), "and the box stays, with its words");
        let said = the_pill_that_says_how_many_turns_are_left(&view, cx, 4);
        assert!(said.contains('2'), "{said}");
        // Going on, which is what the pill's button says: the list is cut and the words are said again.
        view.update(cx, |view, cx| view.edit_answer(4, true, true, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(the_edit_of(&view, cx), None, "the box is gone");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4);
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second"), "the words were said again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_of_his_message_ride_above_its_words_and_each_one_comes_off_with_its_x(cx: &mut TestAppContext) {
    let (one, two) = (a_file("one.txt"), a_file("two.txt"));
    let said = vec![
        Event::User { text: "look at these".into(), queued: false, files: vec![one.to_str().unwrap().into(), two.to_str().unwrap().into()] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        let open = frames_of(window, cx);
        let (edit, first, second) = (open["msg-edit-box-0"], open["msg-edit-file-0-0"], open["msg-edit-file-0-1"]);
        assert!(first.1 >= edit.1 - 1.0 && first.1 + first.3 <= edit.1 + edit.3 && second.1 + second.3 <= edit.1 + edit.3, "the chips are in the box: {first:?} {second:?} in {edit:?}");
        // Taking one off leaves the other, and that is what is said.
        view.update(cx, |view, cx| {
            view.edit_drop(0, cx);
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("look at the other one", window, cx));
        });
        let one_left = frames_of(window, cx);
        assert!(one_left.contains_key("msg-edit-file-0-0") && !one_left.contains_key("msg-edit-file-0-1"), "one chip is left: {:?}", one_left.keys().collect::<Vec<_>>());
        click_named(window, cx, "msg-edit-send-0");
        let items = terminal.read(cx).chat().unwrap().items.len();
        assert_eq!(items, 0, "the list is cut before the message that was first");
        assert_eq!(the_edit_of(&view, cx), None);
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("look at the other one"));
        // With neither words nor a file there is nothing to say again.
        view.update(cx, |view, cx| view.edit_send(0, "  ".into(), Vec::new(), window, cx));
        assert_eq!(view.read(cx).recall.said.len(), 2, "the message was said once and the empty one not at all");
    })
    .unwrap();
}

#[gpui_kit::test]
fn opening_the_box_does_not_move_what_is_on_the_screen_of_a_reader_who_scrolled_up(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let row = view.read(cx).list_row_of(30).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let _ = frames_of(window, cx);
        let before = frames_of(window, cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is not at the end");
        let place = before.get("msg-box-30").copied().expect("the message is on the screen");
        // The long message, far above the screen, is opened to be edited, and then closed again.
        view.update(cx, |view, cx| assert!(view.open_edit(0, window, cx)));
        for _ in 0..2 {
            let _ = frames_of(window, cx);
        }
        let during = frames_of(window, cx).get("msg-box-30").copied().expect("still on the screen");
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "opening a box above does not take the reader to the end");
        assert!((during.1 - place.1).abs() <= 1.0, "what is on the screen did not move when the box above it opened: {place:?} then {during:?}");
        view.update(cx, |view, cx| view.close_edit(Some(window), cx));
        for _ in 0..2 {
            let _ = frames_of(window, cx);
        }
        let after = frames_of(window, cx).get("msg-box-30").copied().expect("still on the screen");
        assert!((after.1 - place.1).abs() <= 1.0, "nor when it closed: {place:?} then {after:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_box_that_grows_with_its_words_stops_at_ten_rows_and_scrolls_after_them(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        let _ = frames_of(window, cx);
        let long = frames_of(window, cx)["msg-edit-box-0"];
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("short", window, cx));
        });
        let _ = frames_of(window, cx);
        let short = frames_of(window, cx)["msg-edit-box-0"];
        assert!(long.3 > short.3 + 5.0 * PROSE * PROSE_LINE, "40 lines are a taller box than one: {long:?} and {short:?}");
        assert!(long.3 <= short.3 + 10.0 * PROSE * PROSE_LINE, "but no more than ten rows taller than a line: {long:?} and {short:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_in_the_corner_of_his_box_are_their_own_and_open_no_box_and_the_arrow_still_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-copy-3");
        assert_eq!(the_edit_of(&view, cx), None, "Copy is not a press on the box");
        click_named(window, cx, "msg-revert-3");
        assert_eq!(the_edit_of(&view, cx), None, "nor is the arrow");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "the arrow cut the list before his message, as it did");
        assert!(view.read(cx).draft(cx).contains("second"), "and put his words in the field: {:?}", view.read(cx).draft(cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_prompt_that_sticks_to_the_top_offers_no_edit(cx: &mut TestAppContext) {
    let mut said = Vec::new();
    for turn in 0..6 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            let _ = frames_of(window, cx);
        }
        assert!(boxes_drawn().contains_key("chat-sticky-prompt"), "the prompt sticks: {:?}", boxes_drawn().keys().collect::<Vec<_>>());
        click_named(window, cx, "chat-sticky-prompt");
        assert_eq!(the_edit_of(&view, cx), None, "a press on the card of the prompt that sticks edits nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrow_on_another_message_closes_the_box_and_asks_its_own_question(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(4));
        view.update(cx, |view, cx| view.begin_revert(8, window, cx));
        assert_eq!(the_edit_of(&view, cx), None, "the arrow on the last message closed the box on the second");
        assert!(view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 8 && ask.then == Then::Revert), "and asked its own question, of two buttons");
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("msg-revert-yes-8") && asked.contains_key("msg-revert-cancel-8") && !asked.contains_key("msg-revert-keep-8"), "{:?}", asked.keys().collect::<Vec<_>>());
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "nothing was cut");
    })
    .unwrap();
}

// ---- what stands over the card: the row of chips (the plan, the agents, the queue, the files), the working line, and the cards that the chips open ----

pub(super) type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The window at this width, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn_at(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(820.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What docks to the card, by its name: it is drawn, and it has the card's left edge and the card's width, to the point. The card has no
/// frame, so its edge is the edge of its fill, and nothing that stands over it has a stroke of its own that would take a point of that.
pub(super) fn as_wide_as_the_card(boxes: &Boxes, name: &str, when: &str) {
    let card = boxes["chat-field"];
    let drawn = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", boxes.keys().collect::<Vec<_>>()));
    assert!(
        (drawn.0 - card.0).abs() < 0.5 && (drawn.2 - card.2).abs() < 0.5,
        "{name} is at x {} and {} wide, and the card is at x {} and {} wide, {when}",
        drawn.0,
        drawn.2,
        card.0,
        card.2
    );
}

/// How far the top of the box below is under the bottom of the one above it: nothing where the two dock.
pub(super) fn gap(above: (f32, f32, f32, f32), below: (f32, f32, f32, f32)) -> f32 {
    below.1 - (above.1 + above.3)
}

/// What the agent has said when it is at work with a plan, two agents of its own and two messages that wait for their turn: everything
/// that may stand over the card at once, short of what asks something of the user.
pub(super) fn at_work_with_everything_over_the_card() -> Vec<Event> {
    use crate::acp::plan::{AgentStatus, Glance, Subagent};
    let agent = |id: &str, what: &str, status: AgentStatus| Subagent {
        id: id.into(),
        index: 0,
        agent: "explore".into(),
        source: "bundled".into(),
        description: what.into(),
        status,
        task: "look".into(),
        assignment: String::new(),
        session_file: None,
        parent_call: None,
        detached: false,
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None, ..Default::default() }),
        ..Subagent::default()
    };
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan {
            steps: vec![
                Step { what: "Look at the code".into(), status: StepStatus::Done },
                Step { what: "Change it".into(), status: StepStatus::Doing },
                Step { what: "Run the tests".into(), status: StepStatus::Pending },
            ],
        },
        // The agent has gone on with a long answer since: the card of the plan is scrolled out of sight, which is when the plan is over the field.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Subagents { items: vec![agent("a-1", "Read the parser", AgentStatus::Running), agent("a-2", "Write the tests", AgentStatus::Completed)] },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
        Event::User { text: "and a second one".into(), queued: true, files: Vec::new() },
    ]
}

#[gpui_kit::test]
fn the_plan_the_agents_and_the_queue_are_chips_of_one_row_at_the_cards_edge_and_each_card_opens_over_it_as_wide_as_the_field_and_one_at_a_time(cx: &mut TestAppContext) {
    // Pinned to the new fact (build125, `foot_stack_calm`): what stood over the card as strips and pills one above the other, flush with it and with each other
    // (the roster, the working line, the plan, the queued lines ending in a line on the card), is ONE row of chips; what each strip held is the card of its chip.
    // And to the newer fact (fix206, the owner's way A of 2026-11-05): the row is no row over the card but ONE line on its top edge, half over it, with the working
    // line first, and it has no height and no air of its own. (The working line is the pill, which is drawn where the line under the last row does not say the work, A933a: while
    // the agent waits for its provider, which this Thread is told last.) And to the newest fact (build326, his A948e of 2026-11-17): the line is ONE strip that stands ON the field's
    // top edge, so its bottom is the card's top, and the working line and the chips are in it.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(at_work_with_everything_over_the_card()));
    let cards = [("chat-foot-chip-plan", "plan-strip"), ("chat-foot-chip-agents", "chat-subagents-card"), ("chat-foot-chip-queue", "chat-queued-strip")];
    for appearance in [Appearance::Dark, Appearance::Light] {
        // From 520 points the three chips and the working line stand in the row; under that the last of them are folded behind `+N` (`the_chips_that_do_not_fit...`).
        for width in [520.0f32, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    view.foot_close(cx);
                });
                let boxes = drawn_at(window, cx, width);
                let card = boxes["chat-field"];
                // One strip, as wide as the card, standing on its top edge: the working line at its left end and the chips after it in the order of the row.
                as_wide_as_the_card(&boxes, "chat-foot-row", &when);
                let (row, edge) = (boxes["chat-foot-row"], boxes["chat-edge"]);
                // Mended to the new fact (pack_composer_popups_like_cursor_1127): the row of pills stands over the field and not on it (the band that was docked on it is gone).
                assert!(row.1 + row.3 <= card.1 + 0.5, "the row stands over the card, not on it {when}: {row:?} over {card:?}");
                let chips: Vec<(f32, f32, f32, f32)> = cards.iter().map(|(chip, _)| boxes[*chip]).collect();
                let mut after = edge.0 + edge.2;
                for (at, (chip, _)) in chips.iter().zip(cards) {
                    assert!(at.0 >= after - 0.5, "{chip} stands after what is before it in the row {when}: {at:?} after {after}");
                    // The height of a pill (24 here, a pin of the old chip's look) is deleted with the chip: a pill is a pill of the row if the row holds it.
                    assert!(at.1 >= row.1 - 0.5 && at.1 + at.3 <= row.1 + row.3 + 0.5, "{chip} is a chip of the row {when}: {at:?} in {row:?}");
                    after = at.0 + at.2;
                }
                // While the cards are shut nothing of them is drawn.
                for (_, body) in cards {
                    assert!(!boxes.contains_key(body), "{body} is not drawn while its card is shut {when}");
                }
                assert!(!boxes.contains_key("chat-foot-card"), "there is no card open {when}");
                // Each card opens over the row, as wide as the card of the field, takes no room from the row, and is the only one open.
                for (chip, body) in cards {
                    let boxes = drawn_with_card(window, cx, &view, chip, width);
                    as_wide_as_the_card(&boxes, body, &when);
                    let (shown, now) = (boxes[body], boxes["chat-foot-row"]);
                    assert!(shown.1 + shown.3 <= now.1 + 0.5, "{body} is over the row {when}: {shown:?} over {now:?}");
                    assert!((now.1 - row.1).abs() < 0.5 && (now.3 - row.3).abs() < 0.5, "the row does not move for a card {when}: {row:?} to {now:?}");
                    for (other_chip, other) in cards {
                        if other_chip != chip {
                            assert!(!boxes.contains_key(other), "{other} is not drawn with {body} open {when}");
                        }
                    }
                    for divider in ["plan-divider", "chat-queued-divider"] {
                        assert!(!boxes.contains_key(divider), "a card has no line of its own at its end, {divider} {when}");
                    }
                    if chip == "chat-foot-chip-agents" {
                        // The pin of the head's own width is deleted (`subagent_list`): the head of the list stands inside the room of the card, as the head of every card of the family does.
                        as_wide_as_the_card(&boxes, "chat-subagents-roster", &when);
                    }
                    if chip == "chat-foot-chip-queue" {
                        // A queued line ends as far in from the card's edge as the card's own words are. MENDED to the new fact (build315): the last word of a line is Steer (or Send now), the
                        // quiet word at the edge, and the menu and the cross stand before it; it was the menu that ended the line.
                        let last = boxes["queue-send-now-0"];
                        assert!((card.0 + card.2 - S3 - (last.0 + last.2)).abs() < 0.5, "a queued line ends {} in from the card's edge {when}", card.0 + card.2 - (last.0 + last.2));
                    }
                }
                view.update(cx, |view, cx| view.foot_close(cx));
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_plan_is_over_the_field_only_while_its_card_is_out_of_sight_and_is_gone_when_the_plan_is_done(cx: &mut TestAppContext) {
    let plan = |statuses: [StepStatus; 3]| Event::Plan {
        steps: ["Look at the code", "Change it", "Run the tests"].into_iter().zip(statuses).map(|(what, status)| Step { what: what.into(), status }).collect(),
    };
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        plan([StepStatus::Done, StepStatus::Doing, StepStatus::Pending]),
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let at = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Plan(_))).unwrap());
    // The card of the plan is on screen: it is the one place that says the plan, and nothing over the field says it again.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key(&format!("chat-plan-{at}")), "the card of the plan is in the conversation: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-foot-chip-plan"), "the plan is not a chip over the field while its card is on screen: {:?}", names_with(&boxes, "chat-foot"));
    })
    .unwrap();
    // The agent goes on with a long answer: the card is scrolled out of sight, and the plan is over the field, as wide as the card of the field.
    let long = [Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true }];
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&long, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    // The answer is written with the pace of `chat_ui/reveal`: a long one comes into view over about a second of the clock (a few frames, not the
    // first), and the card is out of sight when it has.
    for _ in 0..14 {
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .unwrap();
    }
    cx.update_window(handle, |_, window, cx| {
        let looked = |window: &mut Window, cx: &mut App| drawn_at(window, cx, 860.0);
        let boxes = looked(window, cx);
        let chip = *boxes.get("chat-foot-chip-plan").unwrap_or_else(|| panic!("the plan is a chip with the card of the plan out of sight: {:?}", names_with(&boxes, "chat-foot")));
        // Pinned to the new fact (fix206): the chip stands on the card's top edge, half over it, and no longer wholly over it. Mended to the newest fact (build326, his A948e of
        // 2026-11-17): the chip is in the strip that stands on the edge, in the middle of it, and none of it is across the edge.
        assert!((chip.1 + chip.3 / 2.0 - strip_middle(boxes["chat-field"])).abs() <= 1.0, "the plan is in the strip on the field's top edge: {chip:?} on {:?}", boxes["chat-field"]);
        // Back at the card, the chip is gone.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(at, cx)));
        let boxes = looked(window, cx);
        assert!(!boxes.contains_key("chat-foot-chip-plan"), "scrolled to its card, the plan is not over the field: {:?}", names_with(&boxes, "chat-foot"));
        // Away again, and the plan is done while the agent still writes: the card says that, and nothing over the field does.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        let boxes = looked(window, cx);
        assert!(boxes.contains_key("chat-foot-chip-plan"), "away from its card, the plan is over the field again");
        terminal.update(cx, |terminal, cx| terminal.hears(&[plan([StepStatus::Done, StepStatus::Done, StepStatus::Done])], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = looked(window, cx);
        assert!(!boxes.contains_key("chat-foot-chip-plan") && !boxes.contains_key("plan-toggle"), "a plan that is done is gone from over the field, with no `Plan done`: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_that_ends_a_stopped_turn_is_in_sight_at_the_end_of_the_thread_and_not_when_the_thread_is_scrolled_away_from_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "slow".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::ToolBegan { id: "t1".into(), title: "Think hard".into(), kind: "think".into(), parent: None, agent: None, args: None },
        Event::Done { how: How::Stopped, words: "Stopped".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    cx.update_window(handle, |_, window, cx| {
        // At the end of the thread the line that says `Stopped` is on screen, so the head of the pane does not say it too.
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key(&format!("chat-stopped-line-{footer}")), "the line of the stop is drawn: {:?}", names_with(&boxes, "chat-stopped"));
        assert!(view.read(cx).end_in_sight(cx), "the line is in sight at the end of the thread");
        // Scrolled to the start of the thread the line is far away, and the head says the word for it.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key(&format!("chat-stopped-line-{footer}")), "the line is not drawn: it is far below");
        assert!(!view.read(cx).end_in_sight(cx), "the line is out of sight when the thread is scrolled away from it");
        // A turn that ended well has no line to wait for: whatever is in sight, the head has no word of the stop to leave to it.
        let next = [
            Event::User { text: "again".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.read(cx).end_in_sight(cx), "the last turn was not stopped");
    })
    .unwrap();
}

/// Types an `@` in the field, which opens the list of what can be named, draws the window at this width, lets `then` look at the boxes,
/// and puts the field back as it was.
pub(super) fn with_the_offers_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, then: impl FnOnce(&Boxes)) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("@", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, width);
        then(&boxes);
        view.update(cx, |view, cx| {
            view.offer_close(cx);
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_offers_stand_8_points_over_the_working_line_that_is_over_the_plan_and_the_queue(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(at_work_with_everything_over_the_card()));
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                // (The line that said the list is as wide as the card is deleted with the width: the list is a small popover at the field's left edge now, and it fixed the look.)
                // The highest of what stands on the card is the strip (the working line, the plan and the queue are in it): the list does not run into it. Mended to the newest fact
                // (build326, his A948e of 2026-11-17): the list ends 8 points over the strip, which stands on the card and is `STRIP` high, and not 8 over the working line that stood half over it.
                let (list, field) = (boxes["chat-offers"], boxes["chat-field"]);
                assert!(
                    (strip_top(field) - (list.1 + list.3) - S2).abs() < 0.5,
                    "the offers end {} over the strip, the highest of what stands on the card, and should end {S2} {when}",
                    strip_top(field) - (list.1 + list.3)
                );
            });
        }
    }
}

/// An agent that is at work and has nothing to dock to the card but the pill that says so: omp is told to wait for its provider, the state in which the line under the last
/// row does not stand and the pill is drawn (A933a).
pub(super) fn at_work_alone() -> Vec<Event> {
    super::pill_goes::with_the_pill(vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ])
}

#[gpui_kit::test]
fn the_working_line_sits_on_the_cards_top_edge_as_far_in_as_the_cards_own_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_alone());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
                let boxes = drawn_at(window, cx, width);
                let (card, edge) = (boxes["chat-field"], boxes["chat-edge"]);
                assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("chat-queued-strip"), "nothing docks to the card {when}");
                // Its middle is the middle of the strip that stands on the card's top edge (mended to the newest fact, build326, his A948e of 2026-11-17: it was on the edge), and it
                // starts as far in as the strip keeps at its end (8 since A1013c, mended to the new fact: `STRIP_SIDE`; it was S3, 12).
                assert!((edge.1 + edge.3 / 2.0 - strip_middle(card)).abs() < 0.75, "the working line's middle is {} from the middle of the strip {when}", edge.1 + edge.3 / 2.0 - strip_middle(card));
                assert!((edge.0 - (card.0 + crate::chat_ui::foot_chips::STRIP_SIDE)).abs() < 0.5, "the working line is {} in from the card's edge {when}", edge.0 - card.0);
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_offers_stand_8_points_over_the_working_line_that_is_half_over_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_alone());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                // The strip stands on the card, so the list stands 8 points over the strip and not over the card: it does not run into it. Mended to the newest fact (build326, his A948e
                // of 2026-11-17): it was 8 over the line that stood half over the card.
                let (list, field) = (boxes["chat-offers"], boxes["chat-field"]);
                assert!(
                    (strip_top(field) - (list.1 + list.3) - S2).abs() < 0.5,
                    "the offers end {} over the strip and should end {S2} {when}",
                    strip_top(field) - (list.1 + list.3)
                );
            });
        }
    }
}

#[gpui_kit::test]
fn the_offers_stand_8_points_over_the_card_when_nothing_is_on_its_edge(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Said { text: "done".into(), fresh: true },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                assert!(!boxes.contains_key("chat-edge"), "nothing is at work {when}");
                let (list, card) = (boxes["chat-offers"], boxes["chat-field"]);
                assert!((gap(list, card) - S2).abs() < 0.5, "the offers end {} over the card and should end {S2} {when}", gap(list, card));
            });
        }
    }
}

#[gpui_kit::test]
fn the_list_of_effort_of_a_model_that_does_not_think_says_so_under_its_two_levels(cx: &mut TestAppContext) {
    use crate::testkit::chat_options::fixtures;
    // omp's catalogue marks DeepSeek-V4.1-Flash as a model that does not reason: its two levels, an Off and an Auto, are the two rows of
    // the list of Effort, and the list says why there is so little to choose.
    let items = fixtures::learned(&fixtures::omp_non_reasoning());
    let at = items.iter().position(|setting| setting.id == "model").expect("omp has a model");
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![]);
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::Settings { items }], cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-model-level"), "a model that does not think has no level after its name");
        window.click(("setting", at), cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(boxes_drawn().contains_key("chat-model-row-effort"), "the first menu has a row for how much it thinks");
        let boxes = open_part(window, cx, "effort");
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in the open list: {boxes:?}")).1;
        let (off, auto, note) = (top("chat-setting-thinking-off"), top("chat-setting-thinking-auto"), top("chat-model-levels-note"));
        assert!(off < auto && auto < note, "the two levels, then the note: {off} {auto} {note}");
        assert!(!boxes.contains_key("chat-setting-thinking-switch") && !boxes.contains_key("chat-level-slider"), "rows, not a switch and not a track: {boxes:?}");
        assert!(!boxes.keys().any(|name| name.starts_with("chat-setting-agent-")), "and no agents under the note: {boxes:?}");
    })
    .unwrap();
}
