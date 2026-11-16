//! What a running command says it is FOR (`b2041`, R10 of the study `research105a_thread_work_rows_vs_all`, sketch 11): ONE dim line at the end of the command's own row, in the
//! agent's words, only while the command runs and only where the call carried a description. It is no new row (the row is as tall as any), it has no ink of its own (the
//! quiet one of the row's other words), and it never pushes the command out of its place: the command comes first and the words are cut where the row ends.

use super::*;

/// A turn whose agent is running `cargo build --release`, with what it said it is for where `purpose` has it.
fn a_command_at_work(purpose: Option<&str>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "b1".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    said.extend(purpose.map(|words| Event::Assigned { id: "b1".into(), text: words.into() }));
    said
}

/// Where a call sits among the items of the Thread.
fn place_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"))
}

/// Whether the box `inner` lies inside `outer`, to a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 1.0 && inner.1 >= outer.1 - 1.0 && inner.0 + inner.2 <= outer.0 + outer.2 + 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

#[gpui_kit::test]
fn a_running_command_that_says_what_it_is_for_shows_the_words_after_the_command_in_the_same_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_command_at_work(Some("Builds the binary the e2e run needs")));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            for width in [420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: String| *boxes.get(&name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
                let (row, verb, object, command, words) = (get(format!("chat-tool-{ix}")), get(format!("chat-verb-{ix}")), get(format!("chat-line-object-{ix}")), get(format!("chat-command-text-{ix}")), get(format!("chat-command-for-{ix}")));
                assert!(inside(words, object), "at {width}: the words are in the row's own object, not under it: {words:?} {object:?}");
                assert!(inside(command, object), "at {width}: and so is the command: {command:?} {object:?}");
                assert!(command.0 + command.2 <= words.0 + 0.5, "at {width}: the command comes first and the words after it: {command:?} {words:?}");
                for (what, part) in [("command", command), ("words", words)] {
                    assert!((part.1 - verb.1).abs() < 0.5 && (part.3 - verb.3).abs() < 0.5, "at {width}: the {what} has the top and the height of the verb, so it stands on its baseline: {part:?} {verb:?}");
                }
                assert!(row.3 <= 30.0, "at {width}: still one line of a row, no new row and no second line: {row:?}");
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn words_that_are_longer_than_the_row_are_cut_where_it_ends_and_never_make_it_taller(cx: &mut TestAppContext) {
    let long = "Builds the binary that the end to end run needs, and the one that the golden check needs, and the one that the installer is made of".repeat(3);
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_command_at_work(Some(&long)));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let row = boxes[&format!("chat-tool-{ix}")];
                assert!(row.3 <= 30.0, "at {width}: one line: {row:?}");
                assert!(row.0 + row.2 <= width + 0.5, "at {width}: inside the pane: {row:?}");
                if let Some(words) = boxes.get(&format!("chat-command-for-{ix}")) {
                    assert!(words.0 + words.2 <= row.0 + row.2 + 0.5, "at {width}: the words end where the row does: {words:?} {row:?}");
                }
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_command_that_said_nothing_of_its_purpose_has_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_command_at_work(None));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                assert!(boxes.contains_key(&format!("chat-tool-{ix}")), "at {width}: the row is drawn");
                assert!(!boxes.contains_key(&format!("chat-command-for-{ix}")), "at {width}: with nothing said there is nothing to show: {:?}", names_with(&boxes, "chat-command"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_line_is_gone_when_the_command_ends_since_its_row_then_says_how_it_went(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_command_at_work(Some("Builds the binary the e2e run needs")));
    handle
        .update(cx, |_, window, cx| {
            let ix = place_of(&terminal, cx, "b1");
            assert!(drawn_at(window, cx, 700.0).contains_key(&format!("chat-command-for-{ix}")), "it is there while the command runs");
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::ToolEnded { id: "b1".into(), title: "cargo build --release".into(), ok: true, details: Vec::new(), stopped: false }], cx);
                cx.notify();
            });
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key(&format!("chat-tool-{ix}")), "the row is still there");
            assert!(!boxes.contains_key(&format!("chat-command-for-{ix}")), "and the words of what it was for are not: {:?}", names_with(&boxes, "chat-command"));
        })
        .unwrap();
}
