//! The note on a session: the quiet line under its row and what it costs the list, the field that writes it (Return keeps, Escape does
//! not, an empty one takes the note away), the lines of the row's menu, the palette's `Session note`, and that the Sessions search and the
//! one search find a session by its note. The file the notes are kept in is tested with it (`session_notes`).

use super::session_archive_tests::{described, key, line_of, panel, past, settle};
use super::session_note_rows::{visible_run, NOTE_FIELD_ROOM, NOTE_FOOT, NOTE_LINE, NOTE_PULL, NOTE_ROOM};
use super::*;
use crate::session_notes::{self, Notes};
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A key pressed where the keyboard is, and the frames after it.
fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A note written on a session through the window, as the field writes it (`None` takes it away).
fn write_note(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past, text: Option<&str>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.write_session_note(&key(session), text.map(str::to_string), cx)));
}

/// The note that the window knows of a session.
fn note_of(cx: &mut TestAppContext, view: &Entity<Workspace>, session: &sessions::Past) -> Option<String> {
    cx.update(|cx| view.read(cx).session_note(&key(session)).map(str::to_string))
}

/// What the file says of a session, read as another window would read it.
fn file_says(session: &sessions::Past) -> Option<String> {
    session_notes::load(&session_notes::path()).get(None, &key(session)).map(str::to_string)
}

/// The name of the field is put in the field that the row is given, and Return or Escape is pressed.
fn type_into_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.naming_field_here().expect("a field is open for the note");
        field.update(cx, |field, cx| field.preset(text, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The program of the pane in front is over: the session it was in is held by none, and its row is back among the earlier ones (fix216, A596).
fn end_the_pane(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[ws.active].focused;
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.exited = Some(0));
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// A pane whose agent said which session it is: gone back to from the list, and told its name.
fn give_session(cx: &mut TestAppContext, view: &Entity<Workspace>, id: &str) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[ws.active].focused;
            let status = crate::wire::PaneStatus {
                state: crate::wire::AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            };
            let pane = ws.panes.get_mut(&pane).expect("a pane of the window");
            pane.terminal.update(cx, |terminal, _| {
                terminal.status = Some(status);
                terminal.resumes(id.to_string());
            });
            cx.notify();
        })
    });
}

/// What the window tells the person in a line at the foot (`WorkspaceEvent::Tell`), from now on.
fn told_from_now_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                sink.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

fn is_noting(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).files.card.naming_field_here().is_some())
}

// ---- the pure part ------------------------------------------------------------------------------------------------------

#[test]
fn counting_rows_by_their_heights_is_the_old_count_when_they_are_all_one_height() {
    let row = 32.0f32;
    for count in [0usize, 1, 2, 7, 40, 200] {
        let heights = vec![row; count];
        let (mut top, mut bottom) = (0.0f32, 0.0f32);
        for step in 0..60 {
            top = step as f32 * 17.5 - 50.0;
            bottom = top + 100.0 + (step % 7) as f32 * 61.0;
            assert_eq!(
                visible_run(&heights, top, bottom),
                super::ship_view::visible_group_rows(top, bottom, row, count),
                "{count} rows, from {top} to {bottom}"
            );
        }
        // Exactly on an edge of a row, above the run and below it.
        for edge in [0.0, row, 3.0 * row, count as f32 * row, count as f32 * row + 10.0] {
            assert_eq!(visible_run(&heights, edge, edge + row), super::ship_view::visible_group_rows(edge, edge + row, row, count), "{count} rows, edge {edge}");
        }
        let _ = (top, bottom);
    }
}

#[test]
fn a_taller_row_moves_the_rows_that_are_seen_and_the_room_of_the_ones_that_are_not_built_is_their_own_height() {
    // Rows of 32 with a note of 16 on the second and fourth.
    let heights = [32.0, 48.0, 32.0, 48.0, 32.0, 32.0];
    // The part from 70 to 120: the second row spans 32..80, the third 80..112, the fourth 112..160.
    assert_eq!(visible_run(&heights, 70.0, 120.0), (1, 4));
    // From the very top to just inside the second row.
    assert_eq!(visible_run(&heights, 0.0, 33.0), (0, 2));
    // Past the end: nothing is built and all of it is room.
    assert_eq!(visible_run(&heights, 500.0, 600.0), (6, 6));
    assert_eq!(super::session_note_rows::run_height(&heights, 0, 6), 224.0);
    assert_eq!(super::session_note_rows::run_height(&heights, 4, 6), 64.0);
    assert_eq!(super::session_note_rows::run_height(&heights, 2, 2), 0.0);
    assert_eq!(super::session_note_rows::run_height(&heights, 5, 99), 32.0, "a range that runs past the end is cut to it");
    // The note's room is what the row grows by.
    assert_eq!(NOTE_ROOM, NOTE_LINE - NOTE_PULL + NOTE_FOOT);
}

#[test]
fn the_menu_has_a_line_that_writes_the_note_and_for_a_noted_session_one_that_takes_it_away() {
    let plain = super::session_note_rows::note_lines(false);
    assert_eq!(plain.iter().map(|line| (line.0, line.1)).collect::<Vec<_>>(), [("Add note\u{2026}", "note")]);
    let noted = super::session_note_rows::note_lines(true);
    assert_eq!(noted.iter().map(|line| (line.0, line.1)).collect::<Vec<_>>(), [("Edit note\u{2026}", "note"), ("Remove note", "note-remove")]);
    assert!(matches!(noted[0].2, SessionDo::Note) && matches!(noted[1].2, SessionDo::RemoveNote));
}

/// A file of notes in a folder of this test, with `text` on the session of `agent` and `id`.
fn notes_with(agent_key: &str, text: &str) -> Notes {
    // The key of a session is `agent:id`, and a folder of Windows has no `:` in its name.
    let dir = std::env::temp_dir().join(format!("cursio-note-arrange-{}-{}", std::process::id(), agent_key.replace(':', "-")));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (notes, saved) = session_notes::edit(&dir.join(session_notes::FILE), None, agent_key, Some(text), 1);
    saved.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    notes.unwrap()
}

#[test]
fn the_sessions_search_looks_through_the_notes_and_a_note_of_another_computer_is_not_looked_through() {
    let items = vec![
        Item { key: "claude:a1".into(), agent: "Claude Code".into(), title: "Fix the loader".into(), cwd: PathBuf::from("/work/api"), at: None, untitled: false, pr: None },
        Item { key: "claude:a2".into(), agent: "Claude Code".into(), title: "Add the cache".into(), cwd: PathBuf::from("/work/api"), at: None, untitled: false, pr: None },
    ];
    let notes = notes_with("claude:a2", "waiting for the review of the migration");
    let search = |words: &str, machine: Option<&str>| {
        let filter = Filter { text: words.to_string(), ..Filter::default() };
        let out = arrange_noted(&items, &Marks::default(), &notes, machine, &filter, None);
        out.rest.iter().map(|&at| items[at].key.clone()).collect::<Vec<_>>()
    };
    assert_eq!(search("migration", None), ["claude:a2"], "a word of the note finds the session");
    assert_eq!(search("review migration", None), ["claude:a2"], "every word is looked for, in any order");
    assert!(search("migration", Some("studio")).is_empty(), "the note is of a session here, and the session on a computer is another one");
    assert_eq!(search("loader", None), ["claude:a1"], "the title is looked through as before");
    assert!(search("zebra", None).is_empty());
}

#[test]
fn the_one_search_says_the_start_of_the_note_in_the_quiet_line_of_a_session_and_finds_it_by_all_its_words() {
    use crate::palette::goto::{rank, Cand};
    let list = [past("note-find-1", "Fix the loader", 30), past("note-find-2", "Write the changelog", 90)];
    let heard: Vec<crate::workspace::goto::Heard> =
        list.iter().map(|past| crate::workspace::goto::Heard { past: past.clone(), root: std::path::PathBuf::from("/work/api") }).collect();
    let given = |past: &sessions::Past| crate::workspace::goto::Given {
        note: (past.id == "note-find-2").then(|| "the release is blocked on legal".to_string()),
        ..Default::default()
    };
    let entries = crate::workspace::goto::session_entries_of(&heard, given, crate::projects::name_of, SystemTime::now());
    let detail = |at: usize| entries[at].detail.clone().unwrap_or_default();
    assert!(!detail(0).contains("legal"), "a session with no note says what it always said: {}", detail(0));
    assert!(detail(0).starts_with("Claude Code \u{b7} api \u{b7} "), "that is whose it is, where and how long ago: {}", detail(0));
    // The line keeps the right edge of the row and the palette does not know how narrow the window is: the note is cut short, so that the
    // title keeps its room, and how long ago stays; the words of the line it takes the place of are still searched.
    assert!(detail(1).starts_with("the release is block\u{2026} \u{b7} ") && detail(1).ends_with(" ago"), "the note is first, cut, then how long ago: {}", detail(1));
    assert!(!detail(1).contains("Claude Code"), "{}", detail(1));
    assert!(entries[1].keywords.contains("Claude Code \u{b7} api"), "whose it is is still searched: {}", entries[1].keywords);
    // The one search matches a word of the quieter lines that the query begins (`goto::rank`), as it does for everything else.
    let ranked = rank("legal", entries.iter().map(|entry| Cand { title: &entry.title, detail: entry.detail.as_deref().unwrap_or(""), keywords: &entry.keywords }), 5);
    assert_eq!(ranked.best.iter().map(|hit| hit.at).collect::<Vec<_>>(), [1], "only the session with that note is found by it");
    let none = rank("legal", entries.iter().take(1).map(|entry| Cand { title: &entry.title, detail: entry.detail.as_deref().unwrap_or(""), keywords: &entry.keywords }), 5);
    assert!(none.best.is_empty());
}

#[test]
fn a_note_of_twenty_characters_is_said_whole_and_a_longer_one_is_cut_at_a_whole_cluster() {
    let one = past("note-cut-1", "Fix the loader", 30);
    let line = |note: &str| crate::palette::Entry::session(&one, "Fix the loader", "api", "2h ago").with_note(Some(note)).detail.unwrap_or_default();
    assert_eq!(line("abcdefghijklmnopqrst"), "abcdefghijklmnopqrst \u{b7} 2h ago", "twenty characters are said whole");
    assert_eq!(line("abcdefghijklmnopqrstu"), "abcdefghijklmnopqrst\u{2026} \u{b7} 2h ago", "one more is cut and says so");
    assert_eq!(line("  on hold  "), "on hold \u{b7} 2h ago", "the spaces around a note are not said");
    // A family of four is seven chars joined: the cut leaves it out whole, never a part of it.
    let family = line(&format!("{}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} and more", "a".repeat(19)));
    assert_eq!(family, format!("{}\u{2026} \u{b7} 2h ago", "a".repeat(19)), "{family}");
    assert!(!family.contains('\u{200d}') && !family.contains('\u{1f468}'), "{family}");
    let bare = crate::palette::Entry::session(&one, "Fix the loader", "api", "2h ago");
    assert_eq!(bare.clone().with_note(None).detail, bare.detail, "no note leaves the line as it was");
    assert_eq!(bare.clone().with_note(Some("   ")).detail, bare.detail, "and so does a note of spaces only");
}

// ---- the window ----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_note_stands_under_its_row_and_only_that_row_is_taller_and_the_rows_after_it_move_by_the_line(cx: &mut TestAppContext) {
    let list = vec![past("note-row-1", "Fix the loader", 30), past("note-row-2", "Write the changelog", 90), past("note-row-3", "Tune the build", 150)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    let before = spots(cx, handle, "session-earlier-");
    let row = calm::session_row_height();
    assert_eq!(before["session-earlier-1"][1] - before["session-earlier-0"][1], row, "rows are one line each");

    write_note(cx, &view, &list[1], Some("  waits for the migration  "));
    settle(cx, handle);
    let after = spots(cx, handle, "session-");
    for ix in 0..3 {
        // Mended to the new fact (b3719): the box of a session's row is its pitch less the point of room that stands under it.
        assert_eq!(after[&format!("session-earlier-{ix}")][3] + calm::ROW_SPACE, row, "the row itself is still one line: row {ix}");
    }
    assert_eq!(after["session-earlier-0"][1], before["session-earlier-0"][1], "the rows above do not move");
    assert_eq!(after["session-earlier-1"][1], before["session-earlier-1"][1], "nor does its own row");
    assert_eq!(after["session-earlier-2"][1] - after["session-earlier-1"][1], row + NOTE_ROOM, "the row after it is moved by the line and the room it takes");
    let note = after["session-note-1"];
    let own = after["session-earlier-1"];
    assert_eq!(note[3], NOTE_LINE);
    assert!(note[1] >= own[1] + own[3] - 6.0 && note[1] < own[1] + own[3], "the line stands at the foot of its row, drawn a little up into it: {note:?} under {own:?}");
    assert_eq!((note[0], note[2]), (own[0], own[2]), "and is as wide as the row, with its words set in from the picture: {note:?} {own:?}");
    assert!(!after.contains_key("session-note-0") && !after.contains_key("session-note-2"), "a session with no note has no line");
    assert_eq!(note_of(cx, &view, &list[1]).as_deref(), Some("waits for the migration"), "the note is kept as one clean line");
    let said = described(cx, &view);
    assert!(line_of(&said, "Write the changelog").ends_with("note \"waits for the migration\""), "the harness tells the note of the row: {said}");
    assert!(!line_of(&said, "Fix the loader").contains("note"), "{said}");

    // Taken away, the list is as it was.
    write_note(cx, &view, &list[1], None);
    settle(cx, handle);
    let gone = spots(cx, handle, "session-");
    assert!(!gone.contains_key("session-note-1"));
    assert_eq!(gone["session-earlier-2"][1], before["session-earlier-2"][1], "the rows are where they were");
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn a_note_is_in_the_file_and_another_window_reads_it_and_it_stays_when_the_session_is_gone_back_to(cx: &mut TestAppContext) {
    let list = vec![past("note-file-1", "Fix the loader", 30)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    write_note(cx, &view, &list[0], Some("to hand over on Friday"));
    assert_eq!(file_says(&list[0]).as_deref(), Some("to hand over on Friday"), "the note is in the file of Cursio's own, under the agent and the id");
    // A note written by another window comes here with the next reading of the marks.
    let other = past("note-file-2", "Another session", 60);
    session_notes::edit(&session_notes::path(), None, &key(&other), Some("written elsewhere"), session_notes::now_ms()).1.unwrap();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.marks_at = None;
            ws.card_read_marks(cx);
        })
    });
    assert_eq!(note_of(cx, &view, &other).as_deref(), Some("written elsewhere"));
    assert_eq!(note_of(cx, &view, &list[0]).as_deref(), Some("to hand over on Friday"), "and what this window wrote is still there");
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn the_row_menu_writes_the_note_in_a_field_under_the_row_and_return_keeps_it_and_escape_does_not_and_an_empty_one_takes_it_away(cx: &mut TestAppContext) {
    let list = vec![past("note-menu-1", "Fix the loader", 30), past("note-menu-2", "Write the changelog", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    click(cx, handle, "session-", "session-menu-0");
    cx.executor().run_until_parked();
    let lines = drawn(cx, handle, "session-menu-");
    assert!(lines.iter().any(|name| name == "session-menu-note"), "the menu has the line: {lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-note-remove"), "a session with no note has no line to take it away: {lines:?}");
    let order = ["session-menu-rename", "session-menu-note", "session-menu-pin"];
    let at = spots(cx, handle, "session-menu-");
    let ys: Vec<f32> = order.iter().map(|name| at[*name][1]).collect();
    assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "the note's line stands under Rename and over Pin: {ys:?}");

    click(cx, handle, "session-menu-", "session-menu-note");
    cx.executor().run_until_parked();
    assert!(is_noting(cx, &view), "the line opened the field");
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-naming-field"), "and it is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    let own = boxes["session-earlier-0"];
    let field = boxes["session-naming-field"];
    assert!(field[1] >= own[1] + own[3] - 1.0, "the field is under the row, where the note will be: {field:?} under {own:?}");
    assert_eq!(boxes["session-earlier-1"][1] - own[1], calm::session_row_height() + NOTE_FIELD_ROOM, "the row has the room of the field while the note is typed");

    // Return keeps what was typed.
    type_into_the_field(cx, handle, &view, "  first words  ");
    press_key(cx, handle, "enter");
    assert!(!is_noting(cx, &view), "Return ends it");
    assert_eq!(note_of(cx, &view, &list[0]).as_deref(), Some("first words"));
    assert_eq!(file_says(&list[0]).as_deref(), Some("first words"));
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-note-0"), "the note is under the row: {:?}", boxes.keys().collect::<Vec<_>>());
    assert_eq!(boxes["session-earlier-1"][1] - boxes["session-earlier-0"][1], calm::session_row_height() + NOTE_ROOM);

    // Escape does not: the note stays what it was.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.start_session_note(&key(&list[0]), window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert!(is_noting(cx, &view));
    type_into_the_field(cx, handle, &view, "other words");
    press_key(cx, handle, "escape");
    assert!(!is_noting(cx, &view), "Escape ends it");
    assert_eq!(note_of(cx, &view, &list[0]).as_deref(), Some("first words"), "and keeps nothing of what was typed");
    assert_eq!(file_says(&list[0]).as_deref(), Some("first words"));

    // The menu of a noted row says Edit and has the line that takes it away, and that line does.
    click(cx, handle, "session-", "session-menu-0");
    cx.executor().run_until_parked();
    let lines = drawn(cx, handle, "session-menu-");
    assert!(lines.iter().any(|name| name == "session-menu-note") && lines.iter().any(|name| name == "session-menu-note-remove"), "{lines:?}");
    click(cx, handle, "session-menu-", "session-menu-note-remove");
    cx.executor().run_until_parked();
    assert_eq!(note_of(cx, &view, &list[0]), None);
    assert_eq!(file_says(&list[0]), None);

    // And a note typed to nothing takes the note away.
    write_note(cx, &view, &list[1], Some("short lived"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.start_session_note(&key(&list[1]), window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
    type_into_the_field(cx, handle, &view, "   ");
    press_key(cx, handle, "enter");
    assert_eq!(note_of(cx, &view, &list[1]), None, "an empty note is no note");
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn a_long_note_is_one_line_cut_by_the_row_with_its_whole_words_in_a_tip_and_the_filter_finds_the_session_by_it(cx: &mut TestAppContext) {
    let list = vec![past("note-long-1", "Fix the loader", 30), past("note-long-2", "Write the changelog", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    let long = "this is a long note about the migration that is blocked on legal and on the review of the schema change in the other repository, and about what to ask first";
    write_note(cx, &view, &list[1], Some(long));
    assert!(note_of(cx, &view, &list[1]).is_some_and(|note| note.chars().count() <= session_notes::MOST_CHARS), "a note is at most 160 characters");
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    let row = boxes["session-earlier-1"];
    let note = boxes["session-note-1"];
    assert_eq!(note[3], NOTE_LINE, "it is one line, however long: {note:?}");
    assert!(note[0] + note[2] <= row[0] + row[2] + 0.5, "and it stays inside the row's width: {note:?} {row:?}");

    // The filter of the panel looks through the notes: "schema" is in no title and in one note.
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset("schema", window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    let listed = drawn(cx, handle, "session-earlier-");
    assert_eq!(listed.len(), 1, "the one session that has the word in its note is listed: {listed:?}");
    let said = described(cx, &view);
    assert!(said.contains("sessions listed: 1 "), "{said}");
    assert!(said.contains("Write the changelog"), "{said}");
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn the_palettes_session_note_writes_the_note_of_the_session_in_the_pane_in_front_and_is_offered_only_where_there_is_one(cx: &mut TestAppContext) {
    let list = vec![past("note-cmd-1", "Fix the loader", 30), past("note-cmd-2", "Write the changelog", 90)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    let offered = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| matches!(&entry.choice, crate::palette::Choice::Command(crate::palette::Command::SessionNote))))
    };
    assert!(!offered(cx), "a pane with no session has none to put a note on");

    // A pane whose agent said which session it is (here: gone back to from the list, and told its name).
    give_session(cx, &view, "note-cmd-1");
    assert!(offered(cx), "the pane has a session now");
    assert_eq!(cx.update(|cx| view.read(cx).focused_session_key(cx)), Some(key(&list[0])));

    // MENDED to the new fact (fix216, A596): a pane that is in a session is at work in it, so the session has no row among the earlier ones and no
    // note to write until the pane has ended (before, only a session gone back to from the list was held back). The program of this pane ends first.
    end_the_pane(cx, &view);
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.session_note_command(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(is_noting(cx, &view), "the field is open in the row of that session");
    type_into_the_field(cx, handle, &view, "from the palette");
    press_key(cx, handle, "enter");
    assert_eq!(note_of(cx, &view, &list[0]).as_deref(), Some("from the palette"));
    assert_eq!(note_of(cx, &view, &list[1]), None, "and no other session has it");

    // A session that the list does not have has no row to write in: nothing opens.
    give_session(cx, &view, "not-in-the-list");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.session_note_command(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!is_noting(cx, &view), "no field is left open where it cannot be drawn");
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn the_palettes_session_note_says_when_the_session_is_running_in_its_pane_and_has_no_row_yet_and_when_the_list_does_not_have_it(cx: &mut TestAppContext) {
    let list = vec![past("note-run-1", "Fix the loader", 30)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    let told = told_from_now_on(cx, &view);
    let run = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.session_note_command(window, cx))).expect("the window is open");
        cx.run_until_parked();
    };

    // Gone back to from the list and at work: the list shows it as an agent that runs, not among the earlier ones.
    give_session(cx, &view, "note-run-1");
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            let pane = ws.tabs[ws.active].focused;
            ws.files.card.resumed.push(("note-run-1".to_string(), pane));
        })
    });
    run(cx);
    assert!(!is_noting(cx, &view), "a running session has no row to write in");
    assert_eq!(told.borrow().last().map(String::as_str), Some("This session is running in its pane: its row takes a note when it has ended"));

    // A session that the list does not have, and that no pane is at work in: the agent has not written it down.
    // MENDED to the new fact (fix216, A596): the pane in front is in a session, so it is at work in it and the message above is what it says (before,
    // only a session gone back to from the list was held back). The program of this pane ends first, so that its new session is held by none.
    end_the_pane(cx, &view);
    give_session(cx, &view, "note-run-2");
    run(cx);
    assert!(!is_noting(cx, &view));
    assert_eq!(told.borrow().last().map(String::as_str), Some("This session is not in the Sessions list yet: its agent has not saved it"));
    let _ = std::fs::remove_file(session_notes::path());
}

#[gpui_kit::test]
fn a_session_on_a_computer_keeps_its_note_in_this_windows_file_under_the_computers_name(cx: &mut TestAppContext) {
    let list = vec![past("note-far-1", "Fix the loader", 30)];
    let (_guard, _handle, view) = panel(cx, 244.0, list.clone());
    // This window shows a computer: its sessions' notes are of that computer.
    cx.update(|cx| view.update(cx, |ws, _| ws.machine = Some("studio".to_string())));
    write_note(cx, &view, &list[0], Some("on the studio"));
    let notes = session_notes::load(&session_notes::path());
    assert_eq!(notes.get(Some("studio"), &key(&list[0])), Some("on the studio"));
    assert_eq!(notes.get(None, &key(&list[0])), None, "the same id on this computer has no note");
    assert_eq!(note_of(cx, &view, &list[0]).as_deref(), Some("on the studio"));
    cx.update(|cx| view.update(cx, |ws, _| ws.machine = None));
    assert_eq!(note_of(cx, &view, &list[0]), None, "back on this computer it is another session");
    let _ = std::fs::remove_file(session_notes::path());
}
