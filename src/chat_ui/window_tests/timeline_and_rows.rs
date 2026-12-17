use super::*;

#[gpui_kit::test]
fn the_ring_is_drawn_over_the_edge_of_the_field_only_while_the_keyboard_has_it_and_takes_no_room(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        let draw = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            boxes_drawn()
        };
        let press = |window: &mut Window, cx: &mut App| {
            let keystroke = gpui_kit::Keystroke::parse("right").unwrap();
            let key = gpui_kit::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
            window.dispatch_event(gpui_kit::PlatformInput::KeyDown(key), cx);
        };
        let point = |window: &mut Window, cx: &mut App| {
            let moved = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(10.0), px(10.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        };

        // The pane opened with the focus in the field and nothing but the mouse was used: a field that is pointed at has no ring.
        let rest = draw(window, cx);
        assert!(focus.is_focused(window), "the field has the focus when the pane opens");
        assert!(!rest.contains_key("chat-ring"), "a field that opened with the focus has no ring: {:?}", rest.keys().collect::<Vec<_>>());

        // A key: the ring is drawn over the edge of the card, and nothing inside the card moved for it.
        press(window, cx);
        let typed = draw(window, cx);
        let card = typed["chat-field"];
        let ring = typed.get("chat-ring").copied().expect("the keyboard has the field: its ring is drawn");
        assert!((ring.0 - (card.0 + 1.0)).abs() <= 0.5 && (ring.1 - (card.1 + 1.0)).abs() <= 0.5, "the ring is at the edge of the card: {ring:?} in {card:?}");
        assert!((ring.2 - (card.2 - 2.0)).abs() <= 0.5 && (ring.3 - (card.3 - 2.0)).abs() <= 0.5, "the ring is the card's size, less its own line: {ring:?} in {card:?}");
        // (Mended to the new fact, the owner's A959, P2: nothing is written, so the round button in Send's place is the microphone.)
        for name in ["chat-field", "chat-input", "chat-voice"] {
            assert!(same_box(rest[name], typed[name]), "{name} moved for the ring: {:?} then {:?}", rest[name], typed[name]);
        }

        // The mouse is used: the ring is gone, and the field keeps the focus.
        point(window, cx);
        assert!(!draw(window, cx).contains_key("chat-ring"), "pointing at anything takes the ring away");
        assert!(focus.is_focused(window), "the field keeps the focus: only the ring is gone");

        // A key brings it back, and a field that lost the focus has none, whatever was typed last.
        press(window, cx);
        assert!(draw(window, cx).contains_key("chat-ring"), "a key brings the ring back");
        window.blur(cx);
        assert!(!focus.is_focused(window));
        assert!(!draw(window, cx).contains_key("chat-ring"), "a field that lost the focus has no ring");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_click_round_the_one_line_of_text_gives_the_field_the_focus(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let focus = view.read(cx).focus.clone();
        let draw = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            boxes_drawn()
        };
        let click = |window: &mut Window, cx: &mut App, x: f32, y: f32| {
            let position = gpui_kit::point(px(x), px(y));
            let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
            let down = gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false };
            window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
            let up = gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 };
            window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        };
        let boxes = draw(window, cx);
        let (card, input) = (boxes["chat-field"], boxes["chat-input"]);
        let middle = card.0 + card.2 / 2.0;

        // The twelve points above the text are the card's, not the text's: a click there is still a click on the field.
        window.blur(cx);
        assert!(!focus.is_focused(window));
        click(window, cx, middle, card.1 + field::TOP / 2.0);
        assert!(focus.is_focused(window), "a click above the text gives the field the focus");

        // So are the eight between the text and the controls.
        window.blur(cx);
        assert!(!focus.is_focused(window));
        click(window, cx, middle, input.1 + input.3 + field::GAP / 2.0);
        assert!(focus.is_focused(window), "a click between the text and the controls gives the field the focus");
        assert!(!draw(window, cx).contains_key("chat-ring"), "a click is the mouse: the focus it gives has no ring");
    })
    .unwrap();
}

#[gpui_kit::test]
fn inline_hunk_accept_reject_and_turn_changes_summary_bar_work_in_window(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("hunk-win");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let file_path = dir.join("src/parser.rs");
    std::fs::write(
        &file_path,
        "pub fn parse(input: &str) {\n    step_one_v2(input);\n}\n\npub fn finish() {\n    step_two_v2();\n}\n",
    )
    .unwrap();

    let said = vec![
        Event::Hello {
            who: "Claude Code".into(),
            cwd: dir.to_string_lossy().into_owned(),
            ready: true,
            session: Some("s-hunks".into()),
        },
        Event::User { text: "update parser".into(), queued: false, files: Vec::new() },
        Event::ToolBegan {
            id: "t42".into(),
            title: "Edit src/parser.rs".into(),
            kind: "edit".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t42".into(),
            title: "Edit src/parser.rs".into(),
            ok: true,
            details: vec![
                Detail::File("src/parser.rs".into()),
                Detail::Same("pub fn parse(input: &str) {".into()),
                Detail::Removed("    step_one_v1(input);".into()),
                Detail::Added("    step_one_v2(input);".into()),
                Detail::Same("}".into()),
                Detail::Skip(2),
                Detail::Same("pub fn finish() {".into()),
                Detail::Removed("    step_two_v1();".into()),
                Detail::Added("    step_two_v2();".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Updated both steps.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            // An edit is a line until it is pressed: its hunks are in what it opens to.
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-hunk-accept-t42-0:"), "missing chat-hunk-accept-t42-0 in:\n{all}");
        assert!(all.contains("chat-hunk-reject-t42-0:"), "missing chat-hunk-reject-t42-0 in:\n{all}");
        assert!(all.contains("chat-hunk-accept-t42-1:"), "missing chat-hunk-accept-t42-1 in:\n{all}");
        assert!(all.contains("chat-hunk-reject-t42-1:"), "missing chat-hunk-reject-t42-1 in:\n{all}");
        assert!(all.contains("turn-changes-3:"), "missing turn-changes-3 in:\n{all}");
        assert!(all.contains("turn-keep-all-3:"), "missing turn-keep-all-3 in:\n{all}");
        assert!(all.contains("turn-revert-3:"), "missing turn-revert-3 in:\n{all}");
        assert!(all.contains("turn-open-changes-3:"), "missing turn-open-changes-3 in:\n{all}");

        // Rejecting hunk 0 reverts only hunk 0 on disk.
        view.update(cx, |view, cx| {
            view.reject_hunk("t42".into(), 0, 1, cx);
            assert_eq!(view.hunk_state("t42", 0), chat_tools::HunkState::Rejected);
            assert_eq!(view.hunk_state("t42", 1), chat_tools::HunkState::Pending);
        });
        let content_after_reject0 = std::fs::read_to_string(&file_path).unwrap();
        assert_eq!(
            content_after_reject0,
            "pub fn parse(input: &str) {\n    step_one_v1(input);\n}\n\npub fn finish() {\n    step_two_v2();\n}\n"
        );

        // Reverting the turn reverts the remaining non-rejected hunk (hunk 1).
        view.update(cx, |view, cx| {
            view.revert_turn_changes(3, window, cx);
            assert_eq!(view.turn_change_state(3), chat_tools::HunkState::Rejected);
            assert_eq!(view.hunk_state("t42", 1), chat_tools::HunkState::Rejected);
        });
        let content_after_turn_revert = std::fs::read_to_string(&file_path).unwrap();
        assert_eq!(
            content_after_turn_revert,
            "pub fn parse(input: &str) {\n    step_one_v1(input);\n}\n\npub fn finish() {\n    step_two_v1();\n}\n"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn his_message_has_the_arrow_and_no_pencil_no_send_again_and_no_fork_where_the_answer_has_the_fork(cx: &mut TestAppContext) {
    let said = vec![
        Event::Forkable { can: true },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        for name in ["msg-copy-0", "msg-revert-0", "msg-fork-1"] {
            assert!(all.contains(&format!("{name}:")), "missing {name} in:\n{all}");
        }
        for name in ["msg-edit-0", "msg-again-0", "msg-fork-0", "msg-quote-0", "msg-quote-1", "msg-edit-1", "msg-again-1", "msg-revert-1"] {
            assert!(!all.contains(&format!("{name}:")), "unexpected {name} in:\n{all}");
        }
        assert!(view.read(cx).terminal.read(cx).chat().is_some_and(|log| log.can_fork), "the agent can fork, and still his message has no fork");
    })
    .unwrap();
}

#[gpui_kit::test]
fn revert_to_here_rolls_back_transcript_and_checkpoints_with_dirty_conflict_pill(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("revert-win");
    let file_path = dir.join("app.rs");
    std::fs::write(&file_path, "fn main() {\n    v2();\n}\n").unwrap();

    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-rev".into()) },
        Event::Forkable { can: true },
        Event::User { text: "First turn".into(), queued: false, files: Vec::new() },
        Event::Said { text: "First reply.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "Second turn with edit".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t-edit".into(), title: "Editing app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t-edit".into(),
            title: "Edited app.rs".into(),
            ok: true,
            details: vec![
                Detail::File("app.rs".into()),
                Detail::Same("fn main() {".into()),
                Detail::Removed("    v1();".into()),
                Detail::Added("    v2();".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Second reply.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        // User messages expose msg-revert-{ix} and no fork; assistant messages expose msg-fork-{ix} without msg-revert-{ix}.
        assert!(all.contains("msg-revert-0:"), "missing msg-revert-0 in:\n{all}");
        assert!(!all.contains("msg-fork-0:"), "his message has no fork, in:\n{all}");
        assert!(!all.contains("msg-revert-1:"), "unexpected msg-revert-1 in:\n{all}");
        assert!(all.contains("msg-fork-1:"), "missing msg-fork-1 in:\n{all}");
        assert!(all.contains("msg-revert-3:"), "missing msg-revert-3 in:\n{all}");
        assert!(!all.contains("msg-fork-3:"), "his message has no fork, in:\n{all}");
        assert!(!all.contains("msg-revert-5:"), "unexpected msg-revert-5 in:\n{all}");
        assert!(all.contains("msg-fork-5:"), "missing msg-fork-5 in:\n{all}");
        // Synthesized model/agent switch chip is present.
        assert!(all.contains("chat-setting-model:"), "missing chat-setting-model in:\n{all}");

        // Make app.rs dirty on disk so `Go back to here` triggers the conflict confirmation pill first.
        std::fs::write(&file_path, "fn main() {\n    dirty_edit();\n}\n").unwrap();
        view.update(cx, |view, cx| {
            view.revert_to_here(3, false, window, cx);
            let (_, _, conflicts) = view.revert_confirm.as_ref().expect("dirty file should trigger confirmation pill");
            // Mended for T3-10: the note said "(Revert transcript only)"; going back in a Thread is no longer called Revert. Mended again to the new fact: the note ends with what going on does
            // (`going_on_words`), and no longer with the parenthesis `(Go back in the Thread only)`, which read as one more fault of the file.
            assert!(conflicts[0].ends_with(crate::chat_checkpoint::going_on_words()), "expected the note of what going on does in the conflict: {conflicts:?}");
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all_confirm = crate::probe::all();
        assert!(all_confirm.contains("revert-confirm-3:"), "missing revert-confirm-3 in:\n{all_confirm}");
        assert!(all_confirm.contains("revert-cancel-3:"), "missing revert-cancel-3 in:\n{all_confirm}");
        // The question is under the box of his message, and the buttons of it are in the box.
        let drawn = boxes_drawn();
        let (card, pill) = (drawn["msg-box-3"], drawn["revert-confirm-3"]);
        assert!(pill.1 >= card.1 + card.3 - 1.0, "the question is under the box: {pill:?} under {card:?}");

        // Restore clean post-turn file content and revert to turn 1 (the first assistant reply, keeping items 0..3).
        std::fs::write(&file_path, "fn main() {\n    v2();\n}\n").unwrap();
        view.update(cx, |view, cx| {
            view.revert_to_here(1, false, window, cx);
            assert!(view.revert_confirm.is_none());
        });
        assert_eq!(std::fs::read_to_string(&file_path).unwrap(), "fn main() {\n    v1();\n}\n");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "transcript rolled back to end of turn 1");
    })
    .unwrap();
}

#[gpui_kit::test]
fn queued_message_editor_and_env_diagnostics_pill_work_in_window(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        Event::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() },
        Event::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // The queued lines are the card of the chip `Queue` (build125): it is opened to see them.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        let all = crate::probe::all();
        assert!(!all.contains("chat-env-pill:"), "chat-env-pill is gone in:\n{all}");
        assert!(!all.contains("chat-env-"), "chat-env-* rows are gone in:\n{all}");
        assert!(!all.contains("chat-footer-env:"), "a local chat has no chat-footer-env in:\n{all}");
        assert!(!all.contains("chat-footer-branch:"), "chat-footer-branch is gone in:\n{all}");
        // The button that opens the find is a sign in the head of the pane now (design19_find_strip): the Thread draws no strip for it.
        assert!(!all.contains("chat-find-open:"), "the Thread has no find button of its own in:\n{all}");
        // A row of the queue offers the one next thing and a menu for the rest; what the menu holds is drawn when it is open.
        for i in [0, 1] {
            assert!(all.contains(&format!("queue-send-now-{i}:")), "missing queue-send-now-{i} in:\n{all}");
            assert!(all.contains(&format!("queue-more-{i}:")), "missing queue-more-{i} in:\n{all}");
        }

        // Reordering: move item 1 up to 0.
        view.update(cx, |view, cx| {
            view.queue_move(1, 0, cx);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items[1], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
            assert_eq!(log.items[2], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
        }

        // The program tells of the move that was made, which the window had made already.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 1, to: 0 }], cx));
        // Send now on the message at place 1 ("First queued follow-up") is said to the program, which moves it to the front and tells the
        // window; the window moves nothing by itself.
        view.update(cx, |view, cx| {
            view.queue_send_now(1, "First queued follow-up".into(), cx);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items[1], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
        }
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 1, to: 0 }], cx));
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items.len(), 3, "both queued items remain in transcript across Send now");
            assert_eq!(log.items[1], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
            assert_eq!(log.items[2], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
        }
        view.update(cx, |view, cx| {
            view.queue_move(1, 0, cx);
        });

        // Editing item 0 pulls it out of the queue and into the composer.
        view.update(cx, |view, cx| {
            view.queue_edit(0, "Second queued follow-up".into(), Vec::new(), window, cx);
            assert_eq!(view.composer.read(cx).value().as_ref(), "Second queued follow-up");
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items.len(), 2);
            assert_eq!(log.items[1], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
        }

        // Removing the remaining queued item clears the queue.
        view.update(cx, |view, cx| {
            view.unqueue(0, "First queued follow-up".into(), cx);
        });
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_local_chat_with_nothing_to_report_has_no_strip_and_a_remote_chat_draws_its_computer_chip_only_while_its_link_is_down(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-env-pill"), "chat-env-pill is gone: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-footer-bar"), "an empty local chat with plain tools has no strip: {:?}", boxes.keys().collect::<Vec<_>>());
        // Mended to the new fact (design19_find_strip): the strip that held only the find button is gone from the Thread, and the button is a
        // sign in the head of the pane (`workspace::pane_view::find_tests`).
        assert!(!boxes.contains_key("chat-find-open"), "the Thread has no find button of its own: {:?}", boxes.keys().collect::<Vec<_>>());

        // Table over config levels ("no key = on", explicit "panes", "none", and non-default "read"). Mended to the new fact (the Tools chip is a chip of the foot row, and no strip hangs under it):
        // the chip stood in the strip, so the table said whether the strip was there.
        for (toml_text, expect_chip) in [
            ("", false),
            ("chat_tools = \"panes\"", false),
            ("chat_tools = \"none\"", true),
            ("chat_tools = \"read\"", true),
            ("[tools]\nset = \"look\"\n", false),
        ] {
            let cfg = crate::config::Config::parse(toml_text).unwrap();
            let plain = crate::config::ChatTools::of(cfg.tools.set);
            view.update(cx, |view, cx| {
                view.tools = super::cursor::tools_words(cfg.chat_tools());
                view.plain_tools = super::cursor::tools_words(plain);
                cx.notify();
            });
            let boxes = drawn_boxes(window, cx);
            assert!(!boxes.contains_key("chat-footer-bar"), "{toml_text:?}: no strip, whatever the level");
            assert_eq!(boxes.contains_key("chat-footer-tools"), expect_chip, "{toml_text:?}");
            if expect_chip {
                let (tools, line) = (boxes["chat-footer-tools"], boxes["chat-field"]);
                assert!(tools.1 >= line.1 - 1.0 && tools.1 + tools.3 <= line.1 + line.3 + 1.0, "{toml_text:?}: the chip is in the card's bar: {tools:?} in {line:?}");
            }
        }

        // Restore plain tools and switch to remote.
        view.update(cx, |view, cx| {
            view.tools = view.plain_tools.clone();
            view.local = false;
            view.set_machine(Some("devbox".to_string()), cx);
        });
        // Mended to the new fact (his A1109: a computer whose link is up is named by the chain and the chip of the place in the foot row): a remote chat has no strip while its link is up, and draws its
        // computer in one while the link is on its way back.
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-footer-bar") && !boxes.contains_key("chat-footer-env"), "a remote chat whose link is up has no strip: {:?}", boxes.keys().collect::<Vec<_>>());
        terminal.update(cx, |terminal, _| terminal.reconnecting = true);
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-footer-bar"), "a remote chat whose link is on its way back draws the strip");
        assert!(boxes.contains_key("chat-footer-env"), "and its computer in it, as chat-footer-env");
    })
    .unwrap();

    // Audit `Config::load()` calls in window-reachable GUI modules: `ChatView::new` must not call `Config::load()` in tests.
    let chat_ui_src = include_str!("../../chat_ui.rs");
    let unguarded: Vec<&str> = chat_ui_src
        .lines()
        .filter(|line| line.contains("Config::load()") && !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(
        unguarded.len(),
        1,
        "only config_of_the_thread under #[cfg(not(test))] may call Config::load() in chat_ui.rs: {unguarded:?}"
    );
    // Allowed window-side Config::load() sites and why they are fine in window tests:
    // - src/terminal.rs: clipboard_setting() (only when OSC 52 is written) and transient_prompts (a bool that does not affect chat layout)
    // - src/chat_ui/omp_settings/sheet.rs: only when opening a remote omp settings sheet (`!self.local`)
    // - src/session.rs: only when connecting a live session socket
    // - src/app.rs: only in `app::run()`
}

#[gpui_kit::test]
fn dashed_context_suggestion_pills_attach_file_and_insert_error_and_working_spinner_renders(cx: &mut TestAppContext) {
    let choose = |value: &str, name: &str| chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    // Mended with `fix5_undo_data` (T3-2): a suggestion pill attaches only a file that is there, looked for from the folder the Thread works
    // in, so the two files are made in a throwaway folder and the Thread says it works in it.
    let dir = crate::testkit::scratch::fresh("suggest-pills");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/chat_ui.rs"), "// one file\n").unwrap();
    std::fs::write(dir.join("src/chat.rs"), "// another file\n").unwrap();
    let said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-suggest".into()) },
        Event::Settings {
            items: vec![chat::Setting {
                id: "mode".into(),
                name: "Mode".into(),
                category: "mode".into(),
                current: "plan".into(),
                choices: vec![choose("default", "Default"), choose("plan", "Plan Mode"), choose("auto", "Auto")],
                note: String::new(),
            }],
        },
        Event::User { text: "Check chat_ui".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Running checks".into()), secs: 2 },
        Event::ToolBegan {
            id: "t-read".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t-read".into(),
            title: "Read src/chat_ui.rs".into(),
            ok: true,
            details: vec![Detail::File("src/chat_ui.rs".into())],
            stopped: false,
        },
        Event::ToolBegan {
            id: "t-exec".into(),
            title: "cargo test --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t-exec".into(),
            title: "cargo test --locked".into(),
            ok: false,
            details: vec![Detail::Exit(101)],
            stopped: false,
        },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.set_suggested_files(vec!["src/chat_ui.rs".into(), "src/chat.rs".into()], cx);
        });
        // The suggestions are the card of the chip `Files` (build125): it is opened to see the chips.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        let all = crate::probe::all();
        assert!(all.contains("chat-suggest-file-0:"), "missing chat-suggest-file-0 in:\n{all}");
        assert!(all.contains("chat-suggest-file-1:"), "missing chat-suggest-file-1 in:\n{all}");
        assert!(all.contains("chat-suggest-error:"), "missing chat-suggest-error in:\n{all}");
        assert!(all.contains("chat-stop:"), "missing chat-stop in:\n{all}");
        assert!(!all.contains("chat-stop-spinner:"), "working stop button has no second spinner in:\n{all}");

        let boxes: std::collections::BTreeMap<String, (f32, f32, f32, f32)> = all
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
            })
            .collect();
        let stop_box = boxes.get("chat-stop").expect("chat-stop bounds");
        // Mended with the Stop that lost its word: it was a pill that was at least 72 wide, and is the round button of Send, as wide as it is high.
        assert!((stop_box.3 - slots::HEIGHT).abs() <= 1.0 && (stop_box.2 - slots::HEIGHT).abs() <= 1.0, "expected a round stop button as high and as wide as the bar's controls ({}), got {stop_box:?}", slots::HEIGHT);

        // Clicking `chat-suggest-file-0` attaches `src/chat_ui.rs` (as the path found from the Thread's folder) into `self.files` and turns it
        // into `chat-file-0`.
        let (x, y) = crate::probe::centre("chat-suggest-file-0").expect("chat-suggest-file-0 position");
        let pos = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: pos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: pos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert_eq!(view.read(cx).attached(), vec![dir.join("src/chat_ui.rs").to_string_lossy().into_owned()]);
        let after_attach = crate::probe::all();
        assert!(after_attach.contains("chat-file-0:"), "expected solid attached chat-file-0 after clicking suggestion:\n{after_attach}");

        // Clicking `chat-suggest-error` inserts the failed command into the composer draft and dismisses the error pill.
        let (ex, ey) = crate::probe::centre("chat-suggest-error").expect("chat-suggest-error position");
        let epos = gpui_kit::point(px(ex), px(ey));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: epos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: epos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(view.read(cx).draft(cx).contains("cargo test --locked"), "draft should include failed command: {}", view.read(cx).draft(cx));
        assert!(!crate::probe::all().contains("chat-suggest-error:"), "error suggestion pill should be dismissed after click");
    })
    .unwrap();
}

#[gpui_kit::test]
fn todos_phase_drawer_and_subagents_roster_render_and_steer_cancel_in_window(cx: &mut TestAppContext) {
    use crate::acp::plan::{AgentStatus, Glance, Phase, Subagent, Todo, TodoStatus};

    let phases = vec![
        Phase {
            name: "Phase 1: Setup".into(),
            tasks: vec![
                Todo {
                    content: "Inspect chat_ui".into(),
                    status: TodoStatus::Completed,
                    notes: Vec::new(),
                    blocker: None,
                    details: None,
                },
                Todo {
                    content: "Wire capsule suggestions".into(),
                    status: TodoStatus::InProgress,
                    notes: vec!["Cap at 3 pills".into()],
                    blocker: None,
                    details: Some("Dashed border".into()),
                },
            ],
        },
        Phase {
            name: "Phase 2: Verification".into(),
            tasks: vec![Todo {
                content: "Run integration gate".into(),
                status: TodoStatus::Blocked,
                notes: vec!["Waiting on build lock".into()],
                blocker: Some("lock held".into()),
                details: None,
            }],
        },
    ];
    let subagents = vec![
        Subagent {
            id: "sub-1".into(),
            index: 0,
            agent: "explore".into(),
            source: "bundled".into(),
            description: "Find composer controls".into(),
            status: AgentStatus::Running,
            task: "search".into(),
            assignment: String::new(),
            session_file: None,
            parent_call: None,
            detached: false,
            glance: Some(Glance {
                tool_count: 4,
                tokens: 1850,
                millis: 1200,
                tool: Some("rg".into()),
                intent: Some("Locate composer".into()),
                ..Default::default()
            }),
            ..Subagent::default()
        },
        Subagent {
            id: "sub-2".into(),
            index: 1,
            agent: "task".into(),
            source: "bundled".into(),
            description: "Verify plan parser".into(),
            status: AgentStatus::Completed,
            task: "verify".into(),
            assignment: String::new(),
            session_file: None,
            parent_call: None,
            detached: false,
            glance: Some(Glance {
                tool_count: 2,
                tokens: 920,
                millis: 600,
                tool: None,
                intent: None,
                ..Default::default()
            }),
            ..Subagent::default()
        },
    ];

    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        // The agent runs over omp's RPC, which is what takes the steering and the cancelling of a subagent.
        Event::Steerable { can: true },
        Event::Todos { phases },
        Event::Subagents { items: subagents },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // The tray of the to-dos is shut until it is pressed: it is opened to see the rows.
        view.update(cx, |view, cx| view.toggle_todos(cx));
        // The roster is the card of the chip `Agents` (build125): it is opened to see the rows.
        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-agents");
        let all = crate::probe::all();

        // Todos drawer and phase/task rows are rendered.
        assert!(all.contains("chat-todos-drawer:"), "missing chat-todos-drawer in:\n{all}");
        assert!(all.contains("chat-todos-toggle:"), "missing chat-todos-toggle in:\n{all}");
        assert!(all.contains("chat-todo-phase-0:"), "missing chat-todo-phase-0 in:\n{all}");
        assert!(all.contains("chat-todo-phase-1:"), "missing chat-todo-phase-1 in:\n{all}");
        assert!(all.contains("chat-todo-task-0-0:"), "missing chat-todo-task-0-0 in:\n{all}");
        assert!(all.contains("chat-todo-task-0-1:"), "missing chat-todo-task-0-1 in:\n{all}");
        assert!(all.contains("chat-todo-task-1-0:"), "missing chat-todo-task-1-0 in:\n{all}");

        // Subagents pill, roster, rows, and running subagent steer/cancel buttons are rendered.
        assert!(all.contains("chat-subagents-pill:"), "missing chat-subagents-pill in:\n{all}");
        assert!(all.contains("chat-subagents-roster:"), "missing chat-subagents-roster in:\n{all}");
        assert!(all.contains("chat-subagent-row-sub-1:"), "missing chat-subagent-row-sub-1 in:\n{all}");
        assert!(all.contains("chat-subagent-row-sub-2:"), "missing chat-subagent-row-sub-2 in:\n{all}");
        assert!(all.contains("chat-subagent-steer-sub-1:"), "missing chat-subagent-steer-sub-1 in:\n{all}");
        assert!(all.contains("chat-subagent-cancel-sub-1:"), "missing chat-subagent-cancel-sub-1 in:\n{all}");
        assert!(!all.contains("chat-subagent-steer-sub-2:"), "completed subagent should not have steer button");

        // Clicking `chat-subagent-steer-sub-1` populates the steer prompt in the composer and posts a steering note.
        let (sx, sy) = crate::probe::centre("chat-subagent-steer-sub-1").expect("chat-subagent-steer-sub-1 position");
        let spos = gpui_kit::point(px(sx), px(sy));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: spos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: spos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        assert!(view.read(cx).draft(cx).contains("Steer explore#sub-1"), "draft should contain steer prefix: {}", view.read(cx).draft(cx));

        // Clicking `chat-subagent-cancel-sub-1` posts a cancellation note and transitions sub-1 out of running.
        let (cx_pt, cy_pt) = crate::probe::centre("chat-subagent-cancel-sub-1").expect("chat-subagent-cancel-sub-1 position");
        let cpos = gpui_kit::point(px(cx_pt), px(cy_pt));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: cpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: cpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let after_cancel = crate::probe::all();
        assert!(!after_cancel.contains("chat-subagent-cancel-sub-1:"), "cancelled subagent should no longer show cancel button:\n{after_cancel}");
        let log_desc = terminal.read(cx).chat().unwrap().describe();
        assert!(log_desc.iter().any(|l| l.contains("Stopped subagent explore#sub-1")), "expected cancellation note in {log_desc:?}");

        // Clicking `chat-todos-toggle` collapses the phase tasks, and clicking again re-expands them.
        let (tx, ty) = crate::probe::centre("chat-todos-toggle").expect("chat-todos-toggle position");
        let tpos = gpui_kit::point(px(tx), px(ty));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: tpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: tpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    // The body goes the way it came, which takes a moment where motion is wanted (the move runs on the clock of the machine, as the window's
    // frames do, and not on the one of the test): after it, the rows are gone.
    std::thread::sleep(widgets::Dur::DRAWER + widgets::Dur::SLOWER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!crate::probe::all().contains("chat-todo-phase-0:"), "todos drawer should collapse phase rows on toggle");
    })
    .unwrap();
}

/// A server that the agent's calls named, with its calls, as the Thread's cache holds it.
fn seen(server: &str, calls: usize) -> super::super::tools_list::Seen {
    super::super::tools_list::Seen { server: server.to_string(), calls }
}

#[gpui_kit::test]
fn header_bar_caches_branch_and_mcp_servers_across_renders(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = super::with_test_chat_tools(
        crate::config::ChatTools::None,
        crate::config::ChatTools::Panes,
        || {
            chat_window(
                cx,
                true,
                vec![Event::ToolBegan {
                    id: "t1".into(),
                    title: "mcp__github__search".into(),
                    kind: "other".into(),
                    parent: None,
                    agent: None,
                    args: None,
                }],
            )
        },
    );
    handle
        .update(cx, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).cached_branch.as_ref().map(|(cwd, _)| cwd.as_str()), Some("/w"));
            // Mended to the new fact: the view keeps a tally of the rows (`tools_list::Tally`), whose count of rows read stands where the old cache's length did.
            assert_eq!(view.read(cx).tool_calls.upto(), 1);
            assert_eq!(view.read(cx).tool_calls.seen(), vec![seen("github", 1)]);

            // Appending another MCP tool reads only the newly appended row.
            terminal.update(cx, |term, cx| {
                term.hears(
                    &[Event::ToolBegan {
                        id: "t2".into(),
                        title: "mcp__exa__web_search".into(),
                        kind: "other".into(),
                        parent: None,
                        agent: None,
                        args: None,
                    }],
                    cx,
                );
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).tool_calls.upto(), 2);
            assert_eq!(view.read(cx).tool_calls.seen(), vec![seen("github", 1), seen("exa", 1)]);

            // Mended to the new fact: what the cache holds is what the calls named and nothing else (the seed `cursio mcp` that made Cursio's own server two rows is gone);
            // Cursio's server is the first row of the list because of the level of the Thread, and a server is a row once. The old pin of the list's height (three rows of 28 points) was
            // a pin of a look and is deleted.
            view.update(cx, |view, cx| {
                view.tools = Some("panes and tabs (read only)".into());
                cx.notify();
            });
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-tools"));
            assert_eq!(view.read(cx).tool_calls.seen(), vec![seen("github", 1), seen("exa", 1)]);
            click_on(window, cx, "chat-footer-tools");
            let boxes = drawn_boxes(window, cx);
            let (own, github, exa) = (boxes["chat-footer-tools-cursio"], boxes["chat-footer-tools-github"], boxes["chat-footer-tools-exa"]);
            assert!(own.1 < github.1 && github.1 < exa.1, "Cursio first, then the servers in the order of their first call: {own:?} {github:?} {exa:?}");
            assert!(!boxes.contains_key("chat-footer-tools-cursio-mcp"), "Cursio's server is one row, not two");
            assert!(boxes.contains_key("chat-footer-tools-settings"), "the last row is the way to the page where the level is set");
        })
        .unwrap();
}

#[gpui_kit::test]
fn accept_suggested_file_resolves_relative_path_against_session_cwd(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("suggest-cwd");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let target = dir.join("src/widget.rs");
    std::fs::write(&target, "pub fn widget() {}\n").unwrap();

    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    handle
        .update(cx, |_, window, cx| {
            terminal.update(cx, |term, cx| {
                term.hears(
                    &[Event::Hello {
                        who: "Claude".into(),
                        cwd: dir.to_string_lossy().into_owned(),
                        ready: true,
                        session: Some("s1".into()),
                    }],
                    cx,
                );
            });
            view.update(cx, |v, cx| {
                v.suggested_files = vec!["src/widget.rs".into()];
                v.accept_suggested_file("src/widget.rs".into(), cx);
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).files.len(), 1);
            assert_eq!(view.read(cx).files[0].path, target.to_string_lossy().as_ref());
            assert_eq!(view.read(cx).files[0].size, 19);
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_card_of_a_turn_has_its_places_and_names_and_the_commit_is_over_the_field_only_while_that_card_is_out_of_sight(cx: &mut TestAppContext) {
    let edit = |id: &str, path: &str| {
        [
            Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: id.into(),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())],
                stopped: false,
            },
        ]
    };
    let mut said = vec![Event::User { text: "fix it".into(), queued: false, files: Vec::new() }];
    said.extend(edit("t1", "src/app.rs"));
    said.extend(edit("t2", "web/app.tsx"));
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    for width in [360.0f32, 860.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            // The card of the turn is on screen: it has the files, the numbers and the three things to do, and nothing over the field says
            // them a second time (not the numbers, which were a pill of their own, and not the commit).
            for gone in ["chat-above-changes", "chat-above-commit"] {
                assert!(!boxes.contains_key(gone), "{gone} is not drawn while the card of the changes is on screen, at {width}px: {:?}", names_with(&boxes, "chat-above"));
            }
            // The card of the turn: its names, and the head (the title at the left; Undo all, Keep all and Review at the right) over the rows.
            let at = boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
            let card = boxes[&format!("chat-turn-edits-{at}")];
            for old in ["turn-changes", "turn-keep-all", "turn-revert", "turn-open-changes", "chat-review"] {
                assert!(boxes.contains_key(&format!("{old}-{at}")), "{old}-{at} is still there at {width}px");
            }
            let (title, keep, revert, open) = (
                boxes[&format!("turn-changes-{at}")],
                boxes[&format!("turn-edits-keep-{at}")],
                boxes[&format!("turn-edits-revert-{at}")],
                boxes[&format!("turn-edits-open-{at}")],
            );
            assert_eq!(open, boxes[&format!("turn-open-changes-{at}")], "the two names of Review are one control");
            let rows: Vec<_> = (0..2).map(|row| boxes[&format!("chat-edit-{at}-{row}")]).collect();
            // MENDED to the new fact (pack_thread_blocks_like_cursor_1129), as Cursor draws it: the title and the three quiet words are the head, over the first row, the words at the right of
            // the title and from the left to the right, Undo all, Keep all, Review; there is no foot under the rows (Undo all and Keep all stood there).
            assert!(title.1 + title.3 <= rows[0].1 + 0.5 && [revert, keep, open].iter().all(|control| control.1 + control.3 <= rows[0].1 + 0.5), "the title and the three words are the head, over the rows at {width}px: {title:?} {revert:?} {keep:?} {open:?} {:?}", rows[0]);
            assert!(revert.0 >= title.0 + title.2 - 1.0, "the words are at the right of the title at {width}px: {revert:?} {title:?}");
            assert!(revert.0 + revert.2 <= keep.0 + 1.0 && keep.0 + keep.2 <= open.0 + 1.0, "Undo all, Keep all and Review run left to right at {width}px: {revert:?} {keep:?} {open:?}");
            for (name, control) in [("keep", keep), ("revert", revert), ("review", open)] {
                assert!(control.0 >= card.0 - 1.0 && control.0 + control.2 <= card.0 + card.2 + 1.0, "{name} is in the card at {width}px: {control:?} {card:?}");
                assert!(control.3 <= 28.0, "{name} is a control of the ladder (20, 24, 28, 32) at {width}px: {control:?}");
            }
            // It is open at rest and does not fold: a row for each file, each as high as the card's row is, and no row to open more of two files.
            for (row, line) in rows.iter().enumerate() {
                assert!(line.3 >= 24.0 && line.3 <= 40.0, "a file's row is a row at {width}px: {line:?}");
                assert!(line.0 >= card.0 - 1.0 && line.0 + line.2 <= card.0 + card.2 + 1.0, "file {row} is in the card at {width}px");
            }
            assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "two files have no row that shows more at {width}px");
        })
        .unwrap();
    }
    // The next turn is a long answer: the card of the changes is scrolled out of sight, and the one thing that it does not have, the
    // commit, is over the field at the left, in the width of the field. The numbers are still not there.
    let next = [
        Event::User { text: "and now tell me about it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    for width in [360.0f32, 860.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            let field = boxes["chat-field"];
            assert!(!boxes.contains_key("chat-above-changes"), "the numbers of the changes are in the card and not over the field, at {width}px");
            let commit = *boxes.get("chat-above-commit").unwrap_or_else(|| panic!("the commit is over the field when the card is out of sight, at {width}px: {:?}", names_with(&boxes, "chat-")));
            // The pill over the field is found in 24 points (T12 read the 22 of a dump, which names the inside of a 1 pt border, as under 24).
            assert!(commit.3 >= 24.0, "the commit over the field is found in 24 points at {width}px: {commit:?}");
            // Mended by fix206 (the owner's way A): the chips are ONE line on the card's top edge, half over it, so the commit's middle is on the edge.
            // Mended to the newest fact (build326, his A948e of 2026-11-17): the commit is in the strip that stands ON the field's top edge, in the middle of it.
            assert!((commit.1 + commit.3 / 2.0 - super::files_strip_docked::strip_middle(field)).abs() <= 1.0, "the commit is in the strip on the field's top edge at {width}px: {commit:?} {field:?}");
            assert!(commit.0 >= field.0 - 1.0 && commit.0 + commit.2 <= field.0 + field.2 + 1.0, "it is inside the width of the field at {width}px");
            // Since build125 the commit is a chip of the row (the chip of the changes holds it): the row begins at the left of the field, and what is
            // before the commit in the row, the files that are offered, takes the room from its left edge.
            let (row, chip) = (boxes["chat-foot-row"], boxes["chat-foot-chip-changes"]);
            assert!((row.0 - field.0).abs() <= 1.0, "the row begins at the left of the field at {width}px: {row:?} {field:?}");
            assert!(commit.0 >= chip.0 - 1.0 && commit.0 + commit.2 <= chip.0 + chip.2 + 1.0, "the commit is the chip of the changes at {width}px: {commit:?} {chip:?}");
            assert!(commit.1 >= row.1 - 1.0 && commit.1 + commit.3 <= row.1 + row.3 + 1.0, "and it is in the row at {width}px: {commit:?} {row:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_card_of_more_than_five_files_lists_four_and_a_row_like_theirs_that_lists_the_rest(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "touch them all".into(), queued: false, files: Vec::new() }];
    for file in 0..7 {
        let path = format!("src/part{file}.rs");
        said.extend([
            Event::ToolBegan { id: format!("t{file}"), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: format!("t{file}"),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.clone()), Detail::Removed("old".into()), Detail::Added("new".into())],
                stopped: false,
            },
        ]);
    }
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let frames = |window: &mut Window, cx: &mut App| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1400.0)));
        window.bounds_changed(cx);
        let boxes = frames(window, cx);
        let at = boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
        let ix: usize = at.parse().expect("the card is named by the place of its end of turn");
        let card = boxes[&format!("chat-turn-edits-{at}")];
        // Four files have a row, and the row after them says how many more there are and looks like a file's row.
        for row in 0..4 {
            assert!(boxes.contains_key(&format!("chat-edit-{at}-{row}")), "file {row} has a row");
        }
        assert!(!boxes.contains_key(&format!("chat-edit-{at}-4")), "the fifth place is the row that shows more, not a file");
        let (file, more) = (boxes[&format!("chat-edit-{at}-3")], boxes[&format!("chat-edits-more-{at}")]);
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        assert!(near(more.3, file.3), "the row that shows more is as high as a file's row: {more:?} {file:?}");
        assert!(near(more.3, crate::chat_ui::thread_card::Seat::Turn.measures().row), "and it is a row of the card's height, the height of its seat: {more:?}");
        // MENDED (pack_thread_blocks_like_cursor_1129): Undo all and Keep all are in the head, so the row that shows more is a row of the list and ends where the files' rows end.
        assert!(near(more.0, file.0) && near(more.0 + more.2, file.0 + file.2), "and it begins where a file's row does and ends where it ends: {more:?} {file:?}");
        assert!(more.1 >= file.1 + file.3 - 1.0, "and it comes after the four: {more:?} {file:?}");
        assert!(more.1 + more.3 <= card.1 + card.3 + 1.0, "and it is in the card: {more:?} {card:?}");
        // Pressed, the other three have a row and the row that showed them is gone.
        view.update(cx, |view, cx| view.toggle(&format!("edits-more-{ix}"), ix, cx));
        let boxes = frames(window, cx);
        for row in 0..7 {
            assert!(boxes.contains_key(&format!("chat-edit-{at}-{row}")), "file {row} has a row once the rest is shown");
        }
        assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "the row that shows more is gone once it has");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_prompt_that_is_being_answered_sticks_to_the_top_with_the_drawer_of_todos_docked_under_it(cx: &mut TestAppContext) {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    let task = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let mut said = Vec::new();
    for turn in 0..6 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said.push(Event::Todos { phases: vec![Phase { name: "Phase 1".into(), tasks: vec![task("One", TodoStatus::Completed), task("Two", TodoStatus::Pending)] }] });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let frames = |window: &mut Window, cx: &mut App| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        // At the end of the conversation, the answer in sight is a long one, and its prompt is above it.
        let boxes = frames(window, cx);
        let (card, revert, drawer) = (boxes["chat-sticky-prompt"], boxes["chat-sticky-revert"], boxes["chat-todos-drawer"]);
        let list = boxes["chat-transcript"];
        assert!(card.1 <= list.1 + 16.0 && card.1 >= list.1, "the card is at the top of the list: {card:?} {list:?}");
        assert!(card.2 <= COLUMN + 1.0, "the card is as wide as a line is read at ease: {card:?}");
        assert!(card.3 <= 4.0 * 19.0 + 40.0, "the card is at most four lines high: {card:?}");
        assert!(revert.0 + revert.2 <= card.0 + card.2 + 1.0 && revert.1 + revert.3 <= card.1 + card.3 + 1.0, "the arrow is in the card: {revert:?} {card:?}");
        assert!(revert.0 > card.0 + card.2 / 2.0 && revert.1 + revert.3 >= card.1 + card.3 - 16.0, "the arrow is at the bottom right of the card: {revert:?} {card:?}");
        assert!(drawer.1 >= card.1 + card.3 - 1.0 && drawer.1 - (card.1 + card.3) <= 8.0, "the drawer is docked under the card: {drawer:?} {card:?}");
        assert!((drawer.0 - card.0).abs() <= 1.0 && (drawer.2 - card.2).abs() <= 1.0, "the drawer is as wide as the card: {drawer:?} {card:?}");
        // At the beginning, the first prompt is in sight where it stands: nothing sticks. The list was told after the last turn's footer, as a word
        // of that turn, so it is not drawn over the first turn: this was the one place where the drawer stood at the top alone, over the turn of
        // which it knew nothing (b630, `fix171`: a list belongs to the turn that told it, and is not hung at the top of whichever turn the Thread
        // was scrolled to). It stays at the top alone over a Thread of one turn, which is the turn that told it.
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_item(0, cx);
            });
        });
        let boxes = frames(window, cx);
        assert!(!boxes.contains_key("chat-sticky-prompt"), "the prompt can be read where it stands: {:?}", boxes.keys().filter(|name| name.starts_with("chat-sticky")).collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-todos-drawer"), "the list of the last turn is not over the first: {:?}", boxes.keys().filter(|name| name.starts_with("chat-todo")).collect::<Vec<_>>());
        // And it is back, docked under the card, where the last turn is in sight again (the end of the list: a row of the list is no item, and
        // an answer as long as these is one row for each of its blocks).
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_end(cx);
            });
        });
        let boxes = frames(window, cx);
        let (card, drawer) = (boxes["chat-sticky-prompt"], boxes["chat-todos-drawer"]);
        assert!(drawer.1 >= card.1 + card.3 - 1.0 && drawer.1 - (card.1 + card.3) <= 8.0, "the drawer is docked under the card again: {drawer:?} {card:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_drawer_of_todos_is_at_the_top_alone_over_a_thread_of_the_one_turn_that_told_it(cx: &mut TestAppContext) {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    let task = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let said = vec![
        Event::User { text: "Prompt number 0: please do the thing".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Answer 0\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Todos { phases: vec![Phase { name: "Phase 1".into(), tasks: vec![task("One", TodoStatus::Completed), task("Two", TodoStatus::Pending)] }] },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_item(0, cx);
            });
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-sticky-prompt"), "the prompt can be read where it stands");
        let (drawer, list) = (boxes["chat-todos-drawer"], boxes["chat-transcript"]);
        assert!(drawer.1 <= list.1 + 16.0, "the drawer is at the top of the list on its own: {drawer:?} {list:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_selection_has_a_bar_over_the_pointer_whose_two_ways_quote_and_copy_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let click = |window: &mut Window, cx: &mut App, name: &str| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-selection-menu"), "nothing is selected, so there is no menu");
        // The pointer was let go over the row of the answer (the first row is the question, the second the answer).
        let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(400.0), px((top + bottom) / 2.0));
        let select = |view: &mut ChatView, cx: &mut Context<ChatView>| {
            view.picked = Some(cursor::Picked::new("forty-two", at));
            cx.notify();
        };
        view.update(cx, select);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        let menu = boxes["chat-selection-menu"];
        for name in ["chat-selection-quote", "chat-selection-copy"] {
            let button = boxes[name];
            assert!(button.0 >= menu.0 - 1.0 && button.0 + button.2 <= menu.0 + menu.2 + 1.0, "{name} is in the menu: {button:?} {menu:?}");
        }
        assert!(!boxes.contains_key("chat-selection-ask"), "the agent is not asked on his behalf: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(menu.1 + menu.3 <= f32::from(at.y) + 1.0, "the menu floats over the pointer: {menu:?} {at:?}");
        assert!(menu.0 >= 0.0 && menu.0 + menu.2 <= 860.0, "the menu is inside the window: {menu:?}");
        // Quote in reply keeps the words as a chip of a citation among the files of the message, with the place they stand in, and the menu is gone. (Mended to the new fact: the words stand whole in
        // the answer, so they are no longer put, quoted, into the words of the field; words that stand in no message still are, see `at_citations`.)
        click(window, cx, "chat-selection-quote");
        let chips = view.read(cx).attached();
        assert_eq!(chips.len(), 1, "the quote is a chip of a citation: {chips:?}");
        assert_eq!(crate::chat_ui::thread_refs::cite::read(&chips[0]).map(|made| made.cited.text), Some("forty-two".to_string()), "and it holds the words that were selected");
        assert!(view.read(cx).draft(cx).is_empty(), "the field's own words are as they were: {:?}", view.read(cx).draft(cx));
        assert!(view.read(cx).picked.is_none(), "the menu is let go of once it was used");
        // A script is told what was drawn last (`controls`): a bar that is gone is not listed where it was, with nothing forgetting it for the script.
        assert!(!crate::probe::all().contains("chat-selection-"), "the controls list no bar once it is gone:\n{}", crate::probe::all());
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-selection-menu"), "the menu is gone");
        // Copy puts them on the clipboard.
        view.update(cx, select);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        click(window, cx, "chat-selection-copy");
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("forty-two"));
        assert!(view.read(cx).picked.is_none());
    })
    .unwrap();
}

/// What `Spans` says of a row is where the row is: the release of a drag is judged by it (`look_at_selection`), and his one line of words is
/// no more than one row high. (The mark that records a row was an absolute child with no inset, which stands where it would have stood in the
/// flow: under the row, one row's height too low.)
#[gpui_kit::test]
fn a_row_is_recorded_where_it_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        for (item, name) in [(0, "msg-box-0"), (1, "chat-said-1"), (3, "msg-box-3"), (4, "chat-said-4")] {
            let (top, bottom) = view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn"));
            let drawn = boxes[name];
            assert!(top <= drawn.1 + 1.0 && drawn.1 + drawn.3 <= bottom + 1.0, "{name} is in the row of its item {item}: {drawn:?} in {top}..{bottom}");
            let middle = drawn.1 + drawn.3 / 2.0;
            assert_eq!(view.read(cx).spans.borrow().row_at(middle), Some(item), "the row at the height of {name}");
        }
    })
    .unwrap();
}

/// A conversation of sixteen turns with a bar of the selection up over the answer of the one that was scrolled to: where the list is when
/// the bar comes up, and the point (over the answer's row) that it floats at.
pub(super) fn a_bar_over_a_long_conversation(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> gpui_kit::Point<gpui_kit::Pixels> {
    let _ = frames_of(window, cx);
    let row = view.read(cx).list_row_of(31).expect("a row");
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
    let _ = frames_of(window, cx);
    let (top, bottom) = view.read(cx).spans.borrow().span_of(31).expect("the answer is in sight");
    let at = gpui_kit::point(px(400.0), px((top + bottom) / 2.0));
    view.update(cx, |view, cx| {
        view.picked = Some(cursor::Picked::new("Paragraph 10", at));
        cx.notify();
    });
    let boxes = frames_of(window, cx);
    assert!(boxes.contains_key("chat-selection-menu"), "the bar is up over the answer: {:?}", boxes.keys().collect::<Vec<_>>());
    at
}

pub(super) fn sixteen_turns() -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn the_bar_over_a_selection_goes_when_the_list_scrolls_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, sixteen_turns());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = a_bar_over_a_long_conversation(&view, window, cx);
        // At rest it stays: nothing moved, so the words are where the bar was put.
        let _ = frames_of(window, cx);
        assert!(view.read(cx).picked.is_some(), "the bar stays while the list is still");
        // The list is scrolled by a row: the words are somewhere else, and the bar over a point of the window says nothing of them.
        let row = view.read(cx).list_row_of(33).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let boxes = frames_of(window, cx);
        assert!(view.read(cx).picked.is_none(), "the list scrolled and the bar is let go of");
        assert!(!boxes.contains_key("chat-selection-menu"), "and it is not drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_takes_the_bar_away_and_is_not_the_stop_of_the_agent_until_it_is_gone(cx: &mut TestAppContext) {
    let mut said = sixteen_turns();
    said.extend([Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 2 }]);
    // The server is down, so that a stop that is told is a note that says it did not go (see `notes`).
    let (_guard, handle, terminal, view) = chat_window(cx, false, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = a_bar_over_a_long_conversation(&view, window, cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press("escape", cx);
        assert!(view.read(cx).picked.is_none(), "Escape takes the bar away");
        assert!(notes(&terminal, cx).is_empty(), "and it did not stop the agent: {:?}", notes(&terminal, cx));
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-selection-menu"), "the bar is gone");
        // With no bar it is the stop, as it was.
        window.press("escape", cx);
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the next Escape stops the agent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn undo_all_on_an_ended_turn_restores_the_project_from_its_checkpoint_with_no_config_key_and_touches_no_branch_index_or_stash(cx: &mut TestAppContext) {
    let Some(git) = crate::disk::git() else {
        return;
    };
    let dir = crate::testkit::scratch::fresh("undo-all-no-config");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let cfg_path = dir.join("empty-cursio.toml");
    std::fs::write(&cfg_path, "").unwrap();
    let cfg = crate::config::Config::parse(&std::fs::read_to_string(&cfg_path).unwrap()).unwrap();
    assert!(cfg.checkpoints_in_chats(), "with no checkpoints key in config, a Thread keeps checkpoints by default");

    let run = |args: &[&str]| -> String {
        let mut cmd = std::process::Command::new(&git);
        cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir);
        let out = crate::testkit::git::hermetic(&mut cmd).output().unwrap();
        assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };

    run(&["init", "-q", "-b", "main"]);
    // An undo puts the files back as the git of the machine writes them, with its `core.autocrlf` (Git for Windows sets it on): the test reads its own bytes.
    run(&["config", "core.autocrlf", "false"]);
    let tracked = dir.join("src/app.rs");
    let staged = dir.join("src/staged.rs");
    std::fs::write(&tracked, "pub fn answer() -> u32 {\n    41\n}\n").unwrap();
    std::fs::write(&staged, "pub const STAGE: u32 = 1;\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "initial"]);

    // Create a git stash entry and a staged index change before the turn begins.
    std::fs::write(&tracked, "pub fn answer() -> u32 {\n    99\n}\n").unwrap();
    run(&["stash", "push", "-q", "-m", "user-wip"]);
    std::fs::write(&staged, "pub const STAGE: u32 = 2;\n").unwrap();
    run(&["add", "src/staged.rs"]);
    let _ = run(&["status", "--porcelain"]);

    let git_state = || {
        (
            run(&["rev-parse", "HEAD"]),
            run(&["symbolic-ref", "HEAD"]),
            run(&["for-each-ref", "refs/heads", "refs/tags", "refs/stash"]),
            run(&["stash", "list"]),
            std::fs::read(dir.join(".git/index")).unwrap(),
        )
    };
    let before = git_state();

    // A turn in a Thread takes a start checkpoint, edits src/app.rs and creates src/added.rs, and takes an end checkpoint.
    let scope = "chat-no-config";
    let limits = crate::checkpoint::Limits::from_config(&cfg);
    let start = crate::checkpoint::on_turn_start_with(scope, &dir, &limits).unwrap().unwrap();
    std::fs::write(&tracked, "pub fn answer() -> u32 {\n    42\n}\n").unwrap();
    let added = dir.join("src/added.rs");
    std::fs::write(&added, "pub const EXTRA: bool = true;\n").unwrap();
    let end = crate::checkpoint::on_turn_end_with(scope, &dir, &limits).unwrap().unwrap();
    let changed = crate::checkpoint::turn_diff(&dir, &start.tree, &end.tree).unwrap().len();
    assert_eq!(changed, 2);
    assert_eq!(before, git_state(), "taking the turn's checkpoints did not touch HEAD, branches, stash, or the index");

    let said = vec![
        Event::Hello { who: "Claude".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("no-config".into()) },
        Event::User { text: "update answer".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit src/app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edited src/app.rs".into(),
            ok: true,
            details: vec![
                Detail::File(tracked.to_string_lossy().into_owned()),
                Detail::Same("pub fn answer() -> u32 {".into()),
                Detail::Removed("    41".into()),
                Detail::Added("    42".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Updated.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint {
            turn: end.turn.unwrap(),
            scope: scope.into(),
            root: dir.to_string_lossy().into_owned(),
            files: changed,
        },
    ];

    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let ix = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let at = boxes.keys().find_map(|name| name.strip_prefix("turn-revert-")).expect("Undo All button is drawn on the ended turn card").to_string();
            let ix: usize = at.parse().unwrap();
            edit_and_revert::click_named(window, cx, &format!("turn-revert-{ix}"));
            ix
        })
        .unwrap();
    // The files go back off the thread of the window (b4843): git is asked and they are written there, and the press only begins it.
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).turn_change_state(ix), chat_tools::HunkState::Rejected, "the turn's changes are marked undone");
        assert!(
            terminal.read(cx).chat().unwrap().items.iter().any(|item| matches!(item, Item::Undone { turn: 1, words, .. } if words == "2 files restored")),
            "the checkpoint undo recorded the restored files in the transcript"
        );
    })
    .unwrap();

    assert_eq!(std::fs::read_to_string(&tracked).unwrap(), "pub fn answer() -> u32 {\n    41\n}\n", "the edited file is back on disk");
    assert!(!added.exists(), "the file created during the turn was removed by Undo All");
    assert_eq!(std::fs::read_to_string(&staged).unwrap(), "pub const STAGE: u32 = 2;\n", "the user's staged file is untouched");
    assert_eq!(before, git_state(), "Undo All did not touch HEAD, the branch, the staged index, or the git stash");
    assert_eq!(run(&["--no-optional-locks", "status", "--porcelain", "--ignored"]), "M  src/staged.rs");
}
