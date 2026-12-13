//! The line of a tool's row is ONE line (the owner's "why is the text crooked in the rows", 2026-10-21, `fix18_row_look`: the first word of
//! the object was bold and the rest of it smaller and higher, two sizes on two baselines), and only a path is set as a path. What has no
//! window is `tests/row_look.rs`.
//!
//! A baseline cannot be read from a box, but the cause of two of them can: the pieces of a line of text that have one size and one line
//! height, in one row that is centred, have one box each, the same top and the same height, and so stand on one baseline; a piece of
//! another size has another height. So each piece of the line is named (`chat-line-…`) and the test reads its top and its height to
//! the thousandth of a point (`boxes_drawn` gives whole points), against the verb's.

use super::*;
use crate::chat::How;
use std::hash::{Hash, Hasher};

/// A call that began and ended, as the agent said it.
fn call(id: &str, title: &str, kind: &str, args: Option<&str>, details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: args.map(str::to_string) },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false },
    ]
}

/// The calls of the turn, by the ids that the tests name them with, and the pieces of the line that each draws and does not draw:
/// `object` is the slot of its words, `path` and `note` are the file and what is said after it, `chip-N` is the Nth word after the object,
/// `time` is how long it took, `server`, `name` and `args` are the pieces of a call of a tool of a server.
const ROWS: &[(&str, &[&str], &[&str])] = &[
    // The owner's rows: `Read agent_start docs` and `Editing Starting first omp agent` are sentences, one run each.
    ("docs", &["object", "chip-0"], &["path", "note"]),
    ("intent", &["object"], &["path", "note", "chip-0"]),
    ("file", &["object", "path", "note", "chip-0"], &[]),
    ("edit", &["object", "path", "chip-0"], &["note"]),
    ("renamed", &["object", "path", "note", "chip-0"], &[]),
    ("server", &["object", "server", "name", "args"], &["path", "note"]),
    ("search", &["object", "chip-0"], &["path", "note"]),
    ("command", &["object", "time"], &["path", "note", "chip-0"]),
    ("fetch", &["object", "chip-0"], &["path", "note"]),
    ("plain", &["object", "chip-0"], &["path", "note"]),
];

fn every_kind_of_row() -> Vec<Event> {
    let numbered = |n: usize| (1..=n).map(|at| Detail::Output(format!("{at}\tline {at} of the file"))).collect::<Vec<_>>();
    let mut said = vec![Event::User { text: "start the helpers".into(), queued: false, files: Vec::new() }];
    said.extend(call("docs", "Read agent_start docs", "read", None, numbered(3)));
    said.extend(call("intent", "Starting first omp agent", "edit", None, Vec::new()));
    said.extend(call("file", "Read src/main.rs (lines 1-40)", "read", None, numbered(3)));
    said.extend(call("edit", "Edit src/lib.rs", "edit", None, vec![Detail::File("src/lib.rs".into()), Detail::Removed("fn old() {}".into()), Detail::Added("fn new() {}".into())]));
    said.extend(call("renamed", "Rename the helper", "edit", None, vec![Detail::File("src/util.rs".into()), Detail::Added("fn help() {}".into())]));
    // A tool of Cursio's own server that is no deed of one agent to another (those say a deed and the agent, and have no two names), so that this is the row of a tool of a server.
    said.extend(call("server", "mcp__cursio__pane_list", "other", Some("{\"agent\": \"omp\"}"), numbered(1)));
    said.extend(call("search", "grep agent_start", "search", None, vec![Detail::Output("src/main.rs:12:agent_start".into())]));
    said.extend(call("command", "Run ls -la", "execute", None, numbered(2)));
    said.extend(call("fetch", "Fetch https://example.com/docs/agents", "fetch", None, numbered(2)));
    said.extend(call("plain", "Waiting for the helper", "other", None, vec![Detail::Added("one more line".into())]));
    said.push(Event::Said { text: "The helpers are started.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// Where a call sits among the items of the Thread.
fn place_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"))
}

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> Option<(f32, f32, f32, f32)> {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h))
}

/// The name of a piece of the line of the row at `ix`.
fn piece_name(piece: &str, ix: usize) -> String {
    format!("chat-line-{}", piece.strip_prefix("chip-").map_or_else(|| format!("{piece}-{ix}"), |at| format!("chip-{ix}-{at}")))
}

/// The turn drawn with its run of work open, and the command said to have taken three seconds (a row has a time only when its tool took
/// one, and no stand-in agent takes one in a test).
fn drawn_open(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) {
    let command = place_of(terminal, cx, "command");
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        "command".to_string().hash(&mut hasher);
        view.took.insert(command, rows::Took { took: Some(std::time::Duration::from_secs(3)), ..rows::Took::begun(hasher.finish(), std::time::Instant::now(), false) });
        cx.notify();
    });
    drawn_at(window, cx, width);
}

#[gpui_kit::test]
fn every_piece_of_the_line_of_a_row_has_the_top_and_the_height_of_its_verb_so_that_it_stands_on_one_baseline(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, every_kind_of_row());
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 420.0] {
            drawn_open(window, cx, &terminal, &view, width);
            let mut read = 0;
            for (id, drawn, _) in ROWS {
                let ix = place_of(&terminal, cx, id);
                // MENDED to the new fact (b2486): a row whose words have no verb (`Waiting for the helper`) draws no box for one, since an empty box would set its object in by the gap that
                // follows it, and the object is the first piece of its line: the others are read against it.
                let (verb, first) = match exact(&format!("chat-verb-{ix}")) {
                    Some(verb) => (verb, false),
                    None => (exact(&piece_name("object", ix)).unwrap_or_else(|| panic!("the row of {id} is drawn at {width} wide: {:?}", names_with(&boxes_drawn(), "chat-"))), true),
                };
                for piece in *drawn {
                    let name = piece_name(piece, ix);
                    let at = exact(&name).unwrap_or_else(|| panic!("{name} ({piece} of {id}) is drawn at {width} wide: {:?}", names_with(&boxes_drawn(), "chat-line-")));
                    assert!((at.1 - verb.1).abs() < 0.05, "{name} is at y {} and the verb of {id} at y {}, at {width} wide: two baselines", at.1, verb.1);
                    assert!((at.3 - verb.3).abs() < 0.05, "{name} is {} high and the verb of {id} {} high, at {width} wide: two sizes", at.3, verb.3);
                    assert!(first && *piece == "object" || at.0 >= verb.0 + verb.2 - 0.05, "{name} follows the verb of {id} along its line, at {width} wide");
                    read += 1;
                }
            }
            assert!(read >= 25, "the pieces of the line were read ({read} of them), not a few: the table of rows says which are drawn");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn only_a_path_is_set_as_a_path_and_what_is_a_sentence_is_one_run_with_no_link_and_no_rest(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, every_kind_of_row());
    cx.update_window(handle, |_, window, cx| {
        drawn_open(window, cx, &terminal, &view, 900.0);
        for (id, drawn, not_drawn) in ROWS {
            let ix = place_of(&terminal, cx, id);
            for piece in *drawn {
                assert!(exact(&piece_name(piece, ix)).is_some(), "the line of {id} has its {piece}");
            }
            for piece in *not_drawn {
                assert!(exact(&piece_name(piece, ix)).is_none(), "the line of {id} has no {piece}: {:?}", names_with(&boxes_drawn(), "chat-line-"));
            }
        }
        // A file and what is said after it stand side by side, in that order, with the gap of a word between them.
        for id in ["file", "renamed"] {
            let ix = place_of(&terminal, cx, id);
            let (path, note) = (exact(&piece_name("path", ix)).unwrap(), exact(&piece_name("note", ix)).unwrap());
            assert!(note.0 >= path.0 + path.2 - 0.05 && note.0 - (path.0 + path.2) < 12.0, "the rest of {id} follows its file closely: path {path:?}, rest {note:?}");
        }
        // A sentence has no link of its own: a press on it is the row's, which opens and shuts.
        let intent = place_of(&terminal, cx, "intent");
        assert!(exact(&format!("chat-tool-{intent}")).is_some(), "the row of the sentence is drawn, and it is the one thing to press");
    })
    .unwrap();
}

/// The head of the card of a plan is `Plan` and how far it has gone (`3/5`): two pieces of one line, so of one size. The count was a
/// point smaller than the word beside it and stood a third of a point off its baseline.
#[gpui_kit::test]
fn the_head_of_a_plan_and_its_count_are_of_one_size_and_stand_in_one_line(cx: &mut TestAppContext) {
    let steps = ["Look at the code", "Change it", "Run the tests"]
        .into_iter()
        .zip([StepStatus::Done, StepStatus::Doing, StepStatus::Pending])
        .map(|(what, status)| Step { what: what.into(), status })
        .collect();
    let events = vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Event::Plan { steps },
        Event::Said { text: "Planned.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        let log = terminal.read(cx).chat().expect("a conversation");
        let ix = log.items.iter().position(|item| matches!(item, Item::Plan(_))).expect("the plan is an item of the Thread");
        let _ = &view;
        let (title, count) = (
            exact(&format!("chat-line-plan-title-{ix}")).unwrap_or_else(|| panic!("the plan's head is drawn: {:?}", names_with(&boxes_drawn(), "chat-"))),
            exact(&format!("chat-line-plan-count-{ix}")).expect("the plan's count is drawn"),
        );
        assert!((title.1 - count.1).abs() < 0.05, "`Plan` is at y {} and its count at y {}: two baselines", title.1, count.1);
        assert!((title.3 - count.3).abs() < 0.05, "`Plan` is {} high and its count {} high: two sizes", title.3, count.3);
        assert!(count.0 >= title.0 + title.2 - 0.05, "the count follows the word along the line");
    })
    .unwrap();
}
