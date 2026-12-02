//! The rows of the tools of an open run in a window: one light line each at rest, a failed one too (Cursor's way, `fix7_thread_look`: no
//! word at the end of it and no line under it), what a command printed and what an edit changed one press away. The logic of it is in
//! `tests/light_rows.rs`.

use super::*;

/// The conversation of a run: his message (item 0), a thought (1), a command that went well (2), one that failed with its code (3), one that
/// failed with one line and no code (4) and an edit (5).
fn light_run() -> Vec<Event> {
    let began = |id: &str, title: &str, kind: &str| Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None };
    let ended = |id: &str, title: &str, ok: bool, details: Vec<Detail>| Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped: false };
    let out = |text: &str| Detail::Output(text.into());
    vec![
        Event::User { text: "check the parser".into(), queued: false, files: Vec::new() },
        Event::Thought { text: "**Reading how a run is drawn**\n\nThe rows hold a picture, a verb and an object.".into() },
        began("t1", "Run cargo test --release chat_ui::rich", "execute"),
        ended("t1", "Run cargo test --release chat_ui::rich", true, vec![out("running 3 tests"), out("test a ... ok"), out("test b ... ok"), out("test result: ok. 3 passed")]),
        began("t2", "Run cargo test --release chat_ui::turn", "execute"),
        ended(
            "t2",
            "Run cargo test --release chat_ui::turn",
            false,
            vec![out("running 3 tests"), out("test c ... FAILED"), out("error: test failed, to rerun pass `--bin cursio`"), Detail::Exit(101)],
        ),
        began("t3", "Run ls missing", "execute"),
        ended("t3", "Run ls missing", false, vec![out("ls: missing: No such file or directory")]),
        began("t4", "Edit src/chat_ui/rich.rs", "edit"),
        ended(
            "t4",
            "Edit src/chat_ui/rich.rs",
            true,
            vec![Detail::File("src/chat_ui/rich.rs".into()), Detail::Removed("let old = 1;".into()), Detail::Added("let new = 2;".into()), Detail::Added("let more = 3;".into())],
        ),
    ]
}

/// The window drawn until it settles at `width`, with the run open, and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, width: f32) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(width), px(1000.0)));
    window.bounds_changed(cx);
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        cx.notify();
    });
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn pressed(window: &mut Window, cx: &mut App, name: &str) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

// Cursor's way (fix7_thread_look): a failure is not drawn red. A call that failed is one light line like the rest. Mended to the new fact:
// the row of a command that ended with a code says nothing of it (the code is the last line of what it printed, in its open card), so what is pinned here is that
// no red word and no line under the row says a failure.
#[gpui_kit::test]
fn every_tool_row_at_rest_is_one_light_line_and_one_that_failed_has_no_red_word_at_its_end_and_no_line_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    for width in [860.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, &view, width);
            let when = format!("at {width}px");
            let body = boxes.keys().filter(|name| name.starts_with("chat-tool-body-")).collect::<Vec<_>>();
            assert!(body.is_empty(), "no box of what a command printed or an edit changed is drawn at rest {when}: {body:?}");
            // The row of a command that went well, of the two that failed (one with its code, one with a line and no code) and of an edit
            // are as high as one line of the list is, and none of them has a box of a failure: the code of the first is the chip of its row.
            for ix in [2, 3, 4, 5] {
                let row = boxes[&format!("chat-tool-{ix}")];
                assert!(row.3 <= 30.0, "the row {ix} is one line {when}: {row:?}");
                for name in ["chat-tool-fail-", "chat-tool-exit-", "chat-tool-failed-"] {
                    assert!(!boxes.contains_key(&format!("{name}{ix}")), "{name}{ix} is said of a row {when}");
                }
            }
        })
        .unwrap();
    }
}

// Cursor's way (fix7_thread_look): the line that a failed row said of itself is gone, so what it printed is one press away, also when it is one line.
#[gpui_kit::test]
fn a_press_opens_what_a_row_printed_or_changed_and_a_call_that_failed_opens_as_the_others_do(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, &view, 860.0);
        // A command that went well: its output is one press away, in a box that is as high as its lines.
        let opened = pressed(window, cx, "chat-tool-2");
        let body = opened.get("chat-tool-body-2").copied().unwrap_or_else(|| panic!("the output opens on a press: {opened:?}"));
        assert!(body.3 >= 4.0 * 16.0, "all four lines are in it: {body:?}");
        assert!((opened["chat-tool-2"].3 - rest["chat-tool-2"].3).abs() <= 0.5, "the line of the row is the line that it was");
        // A command that failed: it opens to all that it printed, with no red word at the end of its row, and shuts again to the line it was.
        let opened = pressed(window, cx, "chat-tool-3");
        assert!(opened.contains_key("chat-tool-body-3") && !opened.contains_key("chat-tool-fail-3"), "the row opens to all that it printed: {opened:?}");
        assert!(!opened.contains_key("chat-tool-exit-3"), "and there is no code in red at the end of the row that is open");
        let shut = pressed(window, cx, "chat-tool-3");
        assert!(!shut.contains_key("chat-tool-body-3") && !shut.contains_key("chat-tool-fail-3"), "a row that is shut again says nothing of its failure: {shut:?}");
        assert!((shut["chat-tool-3"].3 - rest["chat-tool-3"].3).abs() <= 0.5, "and is the line that it was");
        // A command that failed with one line opens to that line: it is not said under the row, so it is one press away.
        let opened = pressed(window, cx, "chat-tool-4");
        assert!(opened.contains_key("chat-tool-body-4") && !opened.contains_key("chat-tool-fail-4"), "the one line opens: {opened:?}");
        // An edit opens to its diff.
        let opened = pressed(window, cx, "chat-tool-5");
        assert!(opened.contains_key("chat-tool-body-5"), "the diff opens on a press: {opened:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_a_thought_is_as_wide_as_the_rows_of_the_tools_and_has_its_chevron_right_after_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    for width in [860.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, &view, width);
            let (thought, words, chevron, tool) = (boxes["chat-thought-1"], boxes["chat-thinking-label-1"], boxes["chat-thought-chevron-1"], boxes["chat-tool-2"]);
            assert!(((thought.0 + thought.2) - (tool.0 + tool.2)).abs() <= 1.0, "the thought reaches as far as the row of a tool at {width}px: {thought:?} and {tool:?}");
            // As Cursor sets it, and as the line of a run does: the chevron stands one word space (`S1`) after the last word of the line and not at its far end, which is where it
            // stands only for words that fill the line (`rows_two_levels`).
            assert!((chevron.0 - (words.0 + words.2) - S1).abs() <= 1.0, "its chevron is right after its words at {width}px: {chevron:?} after {words:?}");
        })
        .unwrap();
    }
}
