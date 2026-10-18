//! The rows of the tools of an open run in a window: one light line each at rest, what a command printed and what an edit changed one press
//! away, the line of a failure under its row where nobody has to look for it. The logic of it is in `tests/light_rows.rs`.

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

#[gpui_kit::test]
fn a_tool_row_at_rest_is_one_light_line_and_the_line_of_a_failure_is_under_its_row_and_in_no_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    for width in [860.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, &view, width);
            let when = format!("at {width}px");
            let body = boxes.keys().filter(|name| name.starts_with("chat-tool-body-")).collect::<Vec<_>>();
            assert!(body.is_empty(), "no box of what a command printed or an edit changed is drawn at rest {when}: {body:?}");
            // What went well is a line: the row of a command and the row of an edit are as high as one line of the list is.
            for ix in [2, 5] {
                let row = boxes[&format!("chat-tool-{ix}")];
                assert!(row.3 <= 30.0, "the row {ix} is one line {when}: {row:?}");
                for name in ["chat-tool-fail-", "chat-tool-exit-", "chat-tool-failed-"] {
                    assert!(!boxes.contains_key(&format!("{name}{ix}")), "{name}{ix} is said of a row that went well {when}");
                }
            }
            // What failed has its word at the end of its row and the last line that it printed under it, in the room of the row.
            for ix in [3, 4] {
                let (row, line) = (boxes[&format!("chat-tool-{ix}")], boxes.get(&format!("chat-tool-fail-{ix}")).copied());
                let line = line.unwrap_or_else(|| panic!("the line of the failure of row {ix} is drawn {when}: {boxes:?}"));
                assert!(line.3 <= 22.0, "the line of the failure is one line {when}: {line:?}");
                assert!(line.1 >= row.1 + 20.0 && line.1 + line.3 <= row.1 + row.3 + 0.5, "the line of the failure is in its row, under its words {when}: {line:?} in {row:?}");
                assert!((line.0 - row.0 - (S2 + 16.0 + S2)).abs() <= 1.0, "the line of the failure begins where the verb does {when}: {line:?} in {row:?}");
                assert!(row.3 > 28.0 && row.3 <= 28.0 + 1.0 + 22.0, "the row is the line and the failure {when}: {row:?}");
            }
            assert!(boxes.contains_key("chat-tool-exit-3") && !boxes.contains_key("chat-tool-failed-3"), "a command that told its code says it {when}");
            assert!(boxes.contains_key("chat-tool-failed-4") && !boxes.contains_key("chat-tool-exit-4"), "a tool that failed with no code says Failed {when}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_press_opens_what_a_row_printed_or_changed_and_a_row_that_has_nothing_more_to_show_does_not_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, &view, 860.0);
        // A command that went well: its output is one press away, in a box that is as high as its lines.
        let opened = pressed(window, cx, "chat-tool-2");
        let body = opened.get("chat-tool-body-2").copied().unwrap_or_else(|| panic!("the output opens on a press: {opened:?}"));
        assert!(body.3 >= 4.0 * 16.0, "all four lines are in it: {body:?}");
        assert!((opened["chat-tool-2"].3 - rest["chat-tool-2"].3).abs() <= 0.5, "the line of the row is the line that it was");
        // A command that failed: the last line that it printed goes as the row opens to all of them, and comes back as it shuts.
        let opened = pressed(window, cx, "chat-tool-3");
        assert!(opened.contains_key("chat-tool-body-3") && !opened.contains_key("chat-tool-fail-3"), "the row opens to all that it printed: {opened:?}");
        assert!(opened.contains_key("chat-tool-exit-3"), "the code stays at the end of the row that is open");
        let shut = pressed(window, cx, "chat-tool-3");
        assert!(!shut.contains_key("chat-tool-body-3") && shut.contains_key("chat-tool-fail-3"), "a row that is shut again says its failure again: {shut:?}");
        // A command that failed with one line has nothing to open to: that line is what the row says, and a press on it opens nothing.
        let pressed_on = pressed(window, cx, "chat-tool-4");
        assert!(!pressed_on.contains_key("chat-tool-body-4") && pressed_on.contains_key("chat-tool-fail-4"), "nothing opens: {pressed_on:?}");
        // An edit opens to its diff.
        let opened = pressed(window, cx, "chat-tool-5");
        assert!(opened.contains_key("chat-tool-body-5"), "the diff opens on a press: {opened:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_a_thought_is_as_wide_as_the_rows_of_the_tools_and_has_its_chevron_at_its_end(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, light_run());
    for width in [860.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, &view, width);
            let (thought, chevron, tool) = (boxes["chat-thought-1"], boxes["chat-thought-chevron-1"], boxes["chat-tool-2"]);
            assert!(((thought.0 + thought.2) - (tool.0 + tool.2)).abs() <= 1.0, "the thought reaches as far as the row of a tool at {width}px: {thought:?} and {tool:?}");
            assert!(((thought.0 + thought.2 - S2) - (chevron.0 + chevron.2)).abs() <= 1.0, "its chevron is at the end of the line at {width}px: {chevron:?} in {thought:?}");
        })
        .unwrap();
    }
}
