//! The sessions that their agent never gave a title (`design26_sessions_door` s2 and s3, his A668 and A682: `25 sessions with no title are not listed` and `Session 296319af…`
//! as a title were the two things the panel said of them). They are no row of the run: each is called by its agent, and ALL of them wait behind ONE row, `No title (N)`, which
//! is pressed as `Archived (N)` is. (This file replaces `session_untitled_note_tests.rs`, which pinned the quiet sentence of 2026-10-23 and the fold of all but the newest
//! eight, both gone.) The words are with their code (`untitled_foot_words`); these say what the window draws and what a press does.

use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The agent that is asked by itself in these windows. Its program is one that no computer has, so that nothing the window does can start a
/// real agent (and the window is given what it said, which it is not asked for again for an hour).
fn sample() -> crate::agents::Agent {
    crate::agents::Agent { name: "Sample".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Sample\" -- sample-agent".to_string(), listed: true, twin: None }
}

/// An agent that is asked only when its line is pressed (a package runner fetches it): its line, `Load`, stands above the row of the sessions with no title.
fn fetched() -> crate::agents::Agent {
    crate::agents::Agent { name: "Fetched".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".to_string(), listed: true, twin: None }
}

/// What `Sample` said it had in the project: `untitled` sessions with no title a minute apart and, when `titled`, one with a title that is older than all.
fn answer(untitled: usize, titled: bool) -> asked::Cache {
    let now = asked::unix_now();
    let told = |id: String, title: Option<&str>, at: u64| asked::Said { agent: "Sample".to_string(), id, cwd: ROOT.to_string(), title: title.map(str::to_string), at: Some(at) };
    let mut sessions: Vec<asked::Said> = (0..untitled).map(|n| told(format!("1f2e3d4c-{n:04}-aaaa-bbbb-0123456789ab"), None, now - 60 * (n as u64 + 1))).collect();
    if titled {
        sessions.push(told("sample-titled".to_string(), Some("Tidy the sources"), now - 86_400));
    }
    asked::Cache { agent: "Sample".to_string(), root: ROOT.to_string(), machine: None, when: now, sessions }
}

/// The agents are given the answer to what they were asked. The list reads it as it reads what a real agent answered (`heard`), and it is fresh, so
/// nothing is asked again while the test runs.
fn hear(cx: &mut TestAppContext, view: &Entity<Workspace>, askers: Vec<crate::agents::Agent>, said: asked::Cache) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let found: Vec<String> = askers.iter().filter_map(|agent| agent.needs().map(str::to_string)).collect();
            ws.candidates = askers;
            ws.found = found.into_iter().collect();
            let heard = ws.files.card.heard.as_mut().expect("the panel was given what its agents said");
            heard.of = ws.candidates.iter().map(|agent| agent.name.clone()).collect();
            heard.caches = vec![said];
            heard.id = NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        })
    });
}

/// A panel 380 points wide that lists `files` sessions that files tell of, and whose agents have said that they have `said`. It has opened and has the width it was given,
/// as the boxes are read after.
fn panel_with(cx: &mut TestAppContext, files: usize, said: asked::Cache, askers: Vec<crate::agents::Agent>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let list: Vec<sessions::Past> = (0..files).map(|n| past(&format!("no-title-{n}"), &format!("Session number {n}"), 10 + n as u64)).collect();
    let (guard, handle, view) = panel(cx, 380.0, list);
    hear(cx, &view, askers, said);
    settle(cx, handle);
    (guard, handle, view)
}

/// The last drawn box (left, top, width, height) of the control of this name.
fn box_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    let found = spots(cx, handle, name);
    found.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", found.keys().collect::<Vec<_>>()))
}

/// What the harness's `describe` says of the panel at the left, after the frames of the list: the lines that scripts read.
fn dumped(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).card_describe(View::Sessions, &mut out, cx);
        out
    })
}

/// The stops that a key walks to at the foot of the list.
fn stops(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Tail> {
    let root = PathBuf::from(ROOT);
    cx.update(|cx| view.update(cx, |ws, cx| ws.sessions_tail(&root, cx)))
}

#[test]
fn the_row_counts_them_and_says_how_to_fold_them_again_and_no_sentence_says_they_are_not_listed() {
    assert_eq!(untitled_foot_words(1, false), "No title (1)");
    assert_eq!(untitled_foot_words(25, false), "No title (25)");
    assert_eq!(untitled_foot_words(25, true), "Hide no title (25)");
    for words in [untitled_foot_words(3, false), untitled_foot_words(3, true)] {
        assert!(!words.contains("not listed") && !words.to_lowercase().contains("more"), "{words}");
    }
}

#[gpui_kit::test]
fn the_sessions_with_no_title_are_not_in_the_run_and_all_wait_behind_one_row_that_is_no_sentence(cx: &mut TestAppContext) {
    // Fourteen sessions that files tell of, twelve of the agent's with no title and the one it titled: the run is the fifteen that have a title (twelve show, `More sessions (3)`
    // lists the rest), and the twelve are ONE row at the foot, under the line of the agent that is loaded when it is pressed.
    let (_guard, handle, view) = panel_with(cx, 14, answer(12, true), vec![sample(), fetched()]);
    let said = dumped(cx, &view);
    assert!(said.contains("sessions listed: 15 (0 pinned, 0 more archived)\n"), "{said}");
    assert!(said.contains("sessions no title: No title (12)\n"), "the row is told to the scripts: {said}");
    assert!(!said.contains("sessions folded") && !said.contains("sessions note"), "and the old sentence has no line: {said}");
    assert!(!said.contains("\"Sample\" (Sample,"), "no session of the twelve is a row of the run: {said}");

    let boxes = spots(cx, handle, "session-");
    let (more, load, row) = (boxes["session-more"], boxes["session-ask-0"], box_of(cx, handle, "session-untitled"));
    assert_eq!(drawn(cx, handle, "session-untitled"), ["session-untitled"], "ONE row");
    assert!(drawn(cx, handle, "state-sessions-untitled").is_empty(), "and no line that says they are not listed");
    assert!(load[1] >= more[1] + more[3] - 0.5 && row[1] >= load[1] + load[3] - 0.5, "More sessions, then the line of the agent, then this row: {more:?} {load:?} {row:?}");
    assert!((row[3] - more[3]).abs() < 0.5, "it is a row of the same height as `More sessions`, which is pressed: {row:?} and {more:?}");

    // A key walks to it after the line of the agent.
    assert_eq!(stops(cx, &view), [Tail::More, Tail::Ask("Fetched".to_string()), Tail::Untitled]);
}

#[gpui_kit::test]
fn a_press_on_the_row_lists_them_among_the_others_by_time_each_called_by_its_agent_and_a_press_again_folds_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_with(cx, 2, answer(12, true), vec![sample()]);
    let before = dumped(cx, &view);
    assert!(before.contains("sessions listed: 3 ") && before.contains("sessions no title: No title (12)\n"), "{before}");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 3, "the two and the one the agent titled");

    click(cx, handle, "session-", "session-untitled");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.show_untitled), "the press opened the fold");
    let open = dumped(cx, &view);
    assert!(open.contains("sessions listed: 15 ") && open.contains("sessions no title: Hide no title (12)\n"), "{open}");
    assert_eq!(open.matches("\"Sample\" (Sample, ").count(), 12, "each of the twelve is called by its agent, and by nothing of its id: {open}");
    // Twelve rows are drawn of the fifteen, as for any long list (`More sessions (3)` lists the rest): they are rows among the others now.
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 12, "the first twelve are drawn");
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"]);

    click(cx, handle, "session-", "session-untitled");
    settle(cx, handle);
    let folded = dumped(cx, &view);
    assert!(folded.contains("sessions listed: 3 ") && folded.contains("sessions no title: No title (12)\n"), "a press on it again folds them: {folded}");
    assert!(!cx.update(|cx| view.read(cx).files.card.show_untitled));
}

#[gpui_kit::test]
fn when_every_session_of_the_project_has_no_title_the_row_is_all_the_list_has_and_nothing_is_said_to_be_archived(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_with(cx, 0, answer(3, false), vec![sample()]);
    let said = dumped(cx, &view);
    assert!(said.contains("sessions listed: 0 (0 pinned, 0 more archived)\n") && said.contains("sessions no title: No title (3)\n"), "{said}");
    assert_eq!(drawn(cx, handle, "session-untitled"), ["session-untitled"]);
    assert!(drawn(cx, handle, "session-hidden").is_empty(), "nothing is archived");
    assert_eq!(stops(cx, &view), [Tail::Untitled]);
}

/// `design26_sessions_door` s3: no place calls a session by a piece of its id. The places are the title (`title_said`), the way back (`past`), the arranging (`Item::of`) and the
/// report of every row that the scripts read (`sessions earlier:`).
#[gpui_kit::test]
fn no_place_calls_a_session_by_a_piece_of_its_id(cx: &mut TestAppContext) {
    let id = "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab";
    let said = asked::Said { agent: "Sample".into(), id: id.into(), cwd: ROOT.into(), title: None, at: Some(asked::unix_now() - 60) };
    assert_eq!(said.title_said(), "Sample");
    assert_eq!(said.past(sessions::Product::Cursor).title, sessions::Product::Cursor.name());
    let item = Item::of(&Seen::Said(said.clone()));
    assert_eq!((item.title.as_str(), item.untitled), ("Sample", true));
    let titled = Item::of(&Seen::Said(asked::Said { title: Some("Tidy the sources".into()), ..said }));
    assert_eq!((titled.title.as_str(), titled.untitled), ("Tidy the sources", false));

    let (_guard, _handle, view) = panel_with(cx, 1, answer(2, true), vec![sample()]);
    let report = dumped(cx, &view);
    assert_eq!(report.matches("[Sample] Sample").count(), 2, "the two with no title are called by their agent: {report}");
    assert!(!report.contains("[Sample] Session ") && !report.contains("1f2e3d4c"), "no row is named by its id: {report}");
}
