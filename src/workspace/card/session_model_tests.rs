//! The line under the title of an earlier session in the Sessions panel (`list_rows = "with_model"`, `build138_thread_send_models` t3): the default row is the one
//! line it always was, the other has the agent and the model under the title, is as much taller as the room says, is counted by the height it has (so the rows
//! stand one under the other with no gap and no overlap, also with a note under one of them) and says its line in the harness's words.

use super::session_archive_tests::{described, key, panel, past, settle};
use super::*;
use crate::config::ListRows;
use crate::sessions::{ByModel, Digest, Usage};
use crate::workspace::popover_kit::spots;
use gpui_kit::{Entity, TestAppContext};

fn four() -> Vec<sessions::Past> {
    vec![
        past("model-1", "Fix the loader", 30),
        past("model-2", "Write the changelog", 60 * 26),
        past("model-3", "Tune the build", 60 * 24 * 3),
        past("model-4", "Rename the parser", 60 * 24 * 30),
    ]
}

fn choose(cx: &mut TestAppContext, view: &Entity<Workspace>, rows: ListRows) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.list_rows = rows;
            cx.notify();
        })
    });
}

/// What the file of a session said it ran on, as the panel reads it a little after the list.
fn read(cx: &mut TestAppContext, view: &Entity<Workspace>, id: &str, model: &str) {
    let digest = Digest {
        usage: None,
        models: vec![ByModel { model: Some(model.to_string()), usage: Usage { fresh: 900, out: 10, cached: 0, ..Default::default() } }],
        recap: None,
        cost_nanos: 0,
    };
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.earlier.as_mut().expect("the panel has a list").digests.insert(id.to_string(), digest);
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn the_default_rows_are_the_one_line_they_always_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 300.0, four());
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    let row_h = calm::session_row_height();
    for n in 0..4 {
        let row = boxes[&format!("session-earlier-{n}")];
        // Mended to the new fact (b3719): the box of a session's row is its pitch less the point of room that stands under it.
        assert!((row[3] + calm::ROW_SPACE - row_h).abs() < 0.5, "row {n} is one line, {row_h} points with its room: {row:?}");
    }
    assert!(!boxes.keys().any(|name| name.starts_with("session-model-")), "no line is drawn: {:?}", boxes.keys());
    assert!(!described(cx, &view).contains("[model line"), "the report of the panel says nothing of a line");
}

#[gpui_kit::test]
fn with_the_choice_each_row_has_its_line_inside_it_under_the_title_and_is_taller_by_the_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 300.0, four());
    choose(cx, &view, ListRows::WithModel);
    // The file of the first session said Sonnet; the others have not been read, so they say their agent alone.
    read(cx, &view, "model-1", "claude-sonnet-4-5-20250929");
    // A note under the second: its room is its own and comes after the line's, so the two rooms add for that row.
    let list = four();
    cx.update(|cx| view.update(cx, |ws, cx| ws.write_session_note(&key(&list[1]), Some("keep the parser lenient".to_string()), cx)));
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    let (row_h, room) = (calm::session_row_height(), crate::model_line::session_room());
    let rows: Vec<[f32; 4]> = (0..4).map(|n| boxes[&format!("session-earlier-{n}")]).collect();
    let note_room = super::super::session_note_rows::NOTE_ROOM;
    for (n, row) in rows.iter().enumerate() {
        // The note stands under the row's own box, in the room the list keeps for it (see the spacing below), so a row's box is the same with or without one.
        // Mended to the new fact (b3719): the box is the pitch less the point of room under it.
        assert!((row[3] + calm::ROW_SPACE - (row_h + room)).abs() < 0.5, "row {n} is taller by the room: {row:?}");
        let line = *boxes.get(&format!("session-model-{n}")).unwrap_or_else(|| panic!("row {n} has its line: {:?}", boxes.keys()));
        assert!(line[1] >= row[1] - 0.5 && line[1] + line[3] <= row[1] + row[3] + 0.5, "the line {line:?} is inside its row {row:?}");
        let title = boxes[&format!("session-title-{n}")];
        assert!(title[1] + title[3] <= line[1] + 0.5, "the line is under the title: {title:?} {line:?}");
    }
    for (n, pair) in rows.windows(2).enumerate() {
        let note = if n == 1 { note_room } else { 0.0 };
        assert!((pair[1][1] - pair[0][1] - (row_h + room + note)).abs() < 0.5, "rows {n} and {} stand a tall row apart, and a note's room where it is: {pair:?}", n + 1);
    }
    let said = described(cx, &view);
    assert!(said.contains("\"Fix the loader\" (Claude Code, ") && said.contains(" [model line: Claude Code, Sonnet 4.5]\n"), "{said}");
    assert!(said.contains("\"Write the changelog\"") && said.matches("[model line: Claude Code]").count() == 3, "the three that were not read say their agent alone: {said}");
    // And back: the rows are one line again, the line is gone, and the report says nothing of it.
    choose(cx, &view, ListRows::Title);
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    for n in 0..4 {
        assert!((boxes[&format!("session-earlier-{n}")][3] + calm::ROW_SPACE - row_h).abs() < 0.5, "row {n} is one line again");
    }
    let (second, third) = (boxes["session-earlier-1"], boxes["session-earlier-2"]);
    assert!((third[1] - second[1] - (row_h + note_room)).abs() < 0.5, "the note under the second keeps its room: {second:?} {third:?}");
    assert!(!boxes.keys().any(|name| name.starts_with("session-model-")));
    assert!(!described(cx, &view).contains("[model line"));
}
