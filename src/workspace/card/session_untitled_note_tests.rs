//! The sessions with no title that an agent has and that the list does not show (the newest `asked::FOLD_AFTER` of each agent are shown):
//! the panel says so in ONE quiet line that is no row, under the one row that is pressed, `More sessions`. (The owner, 2026-10-23, with a
//! picture: "why are there two `more` here, and the second one cannot be clicked": the line was drawn with the dots and the height of a
//! row, as `More sessions (27)` is, and nothing happened when it was pressed.) The words are with their code (`untitled_words`); these say
//! what the window draws and what a press does.

use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The agent that is asked by itself in these windows. Its program is one that no computer has, so that nothing the window does can start a
/// real agent (and the window is given what it said, which it is not asked for again for an hour).
fn sample() -> crate::agents::Agent {
    crate::agents::Agent { name: "Sample".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Sample\" -- sample-agent".to_string(), listed: true, twin: None }
}

/// An agent that is asked only when its line is pressed (a package runner fetches it): its line, `Load`, stands under the note.
fn fetched() -> crate::agents::Agent {
    crate::agents::Agent { name: "Fetched".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".to_string(), listed: true, twin: None }
}

/// What `Sample` said it had in the project: `untitled` sessions with no title a minute apart, and one with a title that is older than all.
fn answer(untitled: usize) -> asked::Cache {
    let now = asked::unix_now();
    let told = |id: String, title: Option<&str>, at: u64| asked::Said { agent: "Sample".to_string(), id, cwd: ROOT.to_string(), title: title.map(str::to_string), at: Some(at) };
    let mut sessions: Vec<asked::Said> = (0..untitled).map(|n| told(format!("sample-u{n:02}"), None, now - 60 * (n as u64 + 1))).collect();
    sessions.push(told("sample-titled".to_string(), Some("Tidy the sources"), now - 86_400));
    asked::Cache { agent: "Sample".to_string(), root: ROOT.to_string(), machine: None, when: now, sessions }
}

/// The agents are given the answer to what they were asked: `untitled` sessions with no title. The list reads it as it reads what a real
/// agent answered (`heard`), and it is fresh, so nothing is asked again while the test runs.
fn hear(cx: &mut TestAppContext, view: &Entity<Workspace>, askers: Vec<crate::agents::Agent>, untitled: usize) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let found: Vec<String> = askers.iter().filter_map(|agent| agent.needs().map(str::to_string)).collect();
            ws.candidates = askers;
            ws.found = found.into_iter().collect();
            let heard = ws.files.card.heard.as_mut().expect("the panel was given what its agents said");
            heard.of = ws.candidates.iter().map(|agent| agent.name.clone()).collect();
            heard.caches = vec![answer(untitled)];
            heard.id = NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        })
    });
}

/// A panel 380 points wide (a width at which the words of the line are one line) that lists `files` sessions that files tell of, and whose
/// agents have said that they have `untitled` with no title. It has opened and has the width it was given, as the boxes are read after.
fn panel_with(cx: &mut TestAppContext, files: usize, untitled: usize, askers: Vec<crate::agents::Agent>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let list: Vec<sessions::Past> = (0..files).map(|n| past(&format!("untitled-note-{n}"), &format!("Session number {n}"), 10 + n as u64)).collect();
    let (guard, handle, view) = panel(cx, 380.0, list);
    hear(cx, &view, askers, untitled);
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
fn the_words_count_the_sessions_in_the_singular_and_the_plural_and_never_say_more() {
    assert_eq!(untitled_words(1), "1 session with no title is not listed");
    assert_eq!(untitled_words(2), "2 sessions with no title are not listed");
    assert_eq!(untitled_words(19), "19 sessions with no title are not listed");
    for count in [1, 2, 9, 19, 1_000] {
        let words = untitled_words(count);
        assert!(words.starts_with(&count.to_string()), "it begins with what it counts: {words}");
        // "more" is the word of the one row that is pressed: said by a line that is not, it reads as a second one of them.
        assert!(!words.to_lowercase().contains("more"), "{words}");
    }
}

#[gpui_kit::test]
fn the_panel_has_one_row_that_is_pressed_for_more_and_the_sessions_with_no_title_are_a_quiet_line_below_it_that_is_not(cx: &mut TestAppContext) {
    // Fourteen sessions that files tell of, and twelve of the agent's with no title: the newest eight of those are rows and four are not
    // listed; with the one it titled, the list is twenty-three rows and it shows the first twelve until `More sessions` is pressed.
    let (_guard, handle, view) = panel_with(cx, 14, 12, vec![sample(), fetched()]);
    let boxes = spots(cx, handle, "session-");
    let presses: Vec<&String> = boxes.keys().filter(|name| name.starts_with("session-more")).collect();
    assert_eq!(presses, ["session-more"], "ONE row says more, and it is the one that lists the rest: {boxes:?}");
    let (more, load) = (boxes["session-more"], boxes["session-ask-0"]);
    let note = box_of(cx, handle, "state-sessions-untitled");

    // The line is under that row and over the line of the agent that is loaded when it is pressed, and it is no row: a row of the list is
    // 32 high (`fold_row`, which has the dots), and the line is as high as its words.
    assert!(note[1] >= more[1] + more[3] - 0.5, "under More sessions: {note:?} and {more:?}");
    assert!(note[1] + note[3] <= load[1] + 0.5, "over the line of the agent that is loaded: {note:?} and {load:?}");
    assert!(note[3] < more[3], "the line is lower than a row, which has the dots: {note:?} and {more:?}");

    // It says what it is, in the same words that the dump of the harness has.
    let said = dumped(cx, &view);
    assert!(said.contains("sessions folded: 4\n") && said.contains("sessions note: 4 sessions with no title are not listed\n"), "{said}");

    // A key walks to the row that is pressed and the line of the agent, and does not stop at the line.
    assert_eq!(stops(cx, &view), [Tail::More, Tail::Ask("Fetched".to_string())]);

    // A press on the line does nothing: the list is as long, the row is still there to be pressed, and nothing was asked.
    let (rows, asked_for) = (drawn(cx, handle, "session-earlier-"), cx.update(|cx| view.read(cx).files.card.asking.len()));
    click(cx, handle, "state-sessions-", "state-sessions-untitled");
    assert!(!cx.update(|cx| view.read(cx).files.card.more), "the line did not list the rest");
    assert_eq!(drawn(cx, handle, "session-earlier-"), rows, "nor did it change a row");
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"], "and the row that does is still there");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.asking.len()), asked_for, "and it asked nobody");

    // A press on the row lists the rest. The line is a fact of the agent and stays; in the place where the row was there is `Show fewer`.
    click(cx, handle, "session-", "session-more");
    assert!(cx.update(|cx| view.read(cx).files.card.more), "the row listed the rest");
    assert!(drawn(cx, handle, "session-more").is_empty(), "and it is not needed any more");
    assert_eq!(drawn(cx, handle, "state-sessions-untitled"), ["state-sessions-untitled"], "the line stays: those are not among the rows that came");
    // Mended to the NEW fact of build164 s4: the row that was pressed is not gone from the walk, it says `Show fewer` now (the same stop, which
    // folds the list back); it used to be gone because nothing was left to press in its place.
    assert_eq!(stops(cx, &view), [Tail::More, Tail::Ask("Fetched".to_string())], "the row that was pressed stays in the walk, as `Show fewer`");
    assert_eq!(drawn(cx, handle, "session-fewer"), ["session-fewer"]);
}

#[gpui_kit::test]
fn without_older_sessions_the_line_stays_under_the_last_session_and_there_is_no_row_that_says_more(cx: &mut TestAppContext) {
    // Two and nine are eleven rows, which the list shows whole: no `More sessions`; the agent still has four it does not list.
    let (_guard, handle, view) = panel_with(cx, 2, 12, vec![sample()]);
    let rows = spots(cx, handle, "session-earlier-");
    assert_eq!(rows.len(), 11, "eleven rows: {rows:?}");
    assert!(drawn(cx, handle, "session-more").is_empty(), "nothing is left out of the days, so no row to press for it");
    let last = rows.values().map(|at| at[1] + at[3]).fold(0.0_f32, f32::max);
    let note = box_of(cx, handle, "state-sessions-untitled");
    assert!((note[1] - last).abs() < 1.0, "the line is where the row would have been, under the last session: {note:?}, the last row ends at {last}");
    assert!(dumped(cx, &view).contains("sessions note: 4 sessions with no title are not listed\n"));
    assert_eq!(stops(cx, &view), Vec::<Tail>::new(), "and a key has nowhere to stop under the sessions");
}

#[gpui_kit::test]
fn one_session_that_is_not_listed_is_said_in_the_singular(cx: &mut TestAppContext) {
    // Nine with no title: the agent is shown the newest eight, and one is not listed.
    let (_guard, handle, view) = panel_with(cx, 2, asked::FOLD_AFTER + 1, vec![sample()]);
    assert_eq!(drawn(cx, handle, "state-sessions-untitled"), ["state-sessions-untitled"]);
    let said = dumped(cx, &view);
    assert!(said.contains("sessions folded: 1\n") && said.contains("sessions note: 1 session with no title is not listed\n"), "{said}");
}

#[gpui_kit::test]
fn when_nothing_is_folded_there_is_no_line_and_the_dump_has_none(cx: &mut TestAppContext) {
    // Eight with no title are all shown: the agent is not over the number that the list shows of them.
    let (_guard, handle, view) = panel_with(cx, 2, asked::FOLD_AFTER, vec![sample()]);
    assert!(drawn(cx, handle, "state-sessions-untitled").is_empty(), "nothing to say: {:?}", drawn(cx, handle, "state-sessions-"));
    let said = dumped(cx, &view);
    assert!(!said.contains("sessions folded") && !said.contains("sessions note"), "{said}");
    // And one that has none at all.
    hear(cx, &view, vec![sample()], 0);
    assert!(drawn(cx, handle, "state-sessions-untitled").is_empty());
}
