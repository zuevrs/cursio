//! The row of a command at work is the row it was: its words and nothing at the end of it, however long the command has run. His word of 2026-11-17 (A948c): the three extras that
//! were put on it, the dim line of what the command is for, the seconds with a `Stop command`, and the line that says a program left running has ended, came from a study's ideas
//! and not from anything he asked for, and he has seen them in no other program. They come back only if he asks, and then this test is changed on purpose; until then it stands so
//! that no later change brings them back unseen.

use super::*;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// The call `id` at `ix` has been at work for `secs`, as the window saw it.
fn been_at_work(view: &Entity<ChatView>, cx: &mut App, ix: usize, id: &str, secs: u64) {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.to_string().hash(&mut hasher);
    view.update(cx, |view, cx| {
        view.took.insert(ix, rows::Took::begun(hasher.finish(), Instant::now() - Duration::from_secs(secs), false));
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_command_that_has_run_for_six_seconds_has_no_seconds_no_stop_command_and_no_line_of_what_it_is_for(cx: &mut TestAppContext) {
    // The words that the dim line used to say came to the window as an `Assigned` of the command's call: they are told here. MENDED to his A1038a: the row says them in the place of its command
    // line now (`Running Builds the binary the end to end run needs`, pinned in `command_card`), and what is pinned here is what he cut: no second line under it, no seconds and no Stop.
    let said = vec![
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "b1".into(), title: "cargo build --release".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Assigned { id: "b1".into(), text: "Builds the binary the end to end run needs".into() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let ix = {
                let log = terminal.read(cx).chat().expect("a conversation");
                log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == "b1")).expect("b1 is an item of the Thread")
            };
            been_at_work(&view, cx, ix, "b1", 6);
            for width in [300.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let row = *boxes.get(&format!("chat-tool-{ix}")).unwrap_or_else(|| panic!("the row of the command is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
                assert!(boxes.contains_key(&format!("chat-line-object-{ix}")), "at {width}: the command's words are in the row: {:?}", names_with(&boxes, "chat-line-"));
                assert!(row.3 <= 30.0, "at {width}: the row is ONE line: {row:?}");
                for extra in ["chat-command-", "chat-stop-command", "chat-run-ended"] {
                    assert!(names_with(&boxes, extra).is_empty(), "at {width}: nothing named {extra}* is drawn six seconds into a command: {:?}", names_with(&boxes, "chat-"));
                }
            }
        })
        .unwrap();
}
