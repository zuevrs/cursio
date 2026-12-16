//! The window of omp's sessions while its list is read in two parts (`omp_sheets::host::read_sessions`): the newest rows come first and can be picked at once, and the older ones join the end of
//! them when the whole list is read. A test holds the second part back (`hold_the_rest`) to stand between the two, and works the window as a person does, through the keys. No agent runs,
//! and no folder of the person's own is read: omp's home is a folder of this run's.

use super::previews::rested;
use super::*;
use crate::chat_ui::omp_sheets::{forget_previews, hold_the_previews, hold_the_rest, previews_arrived};

/// An omp home with `count` sessions of the folder `/w`, the newest called `Session 00` and each a minute older than the one before it, and one of `/other` that is newer than all but the first.
pub(super) fn long_home(name: &str, count: usize) -> PathBuf {
    titled_home(name, count, |at| format!("Session {at:02}"))
}

/// A home as `long_home` makes it, the session `at` called what `title_of` says of `at`.
pub(super) fn titled_home(name: &str, count: usize, title_of: impl Fn(usize) -> String) -> PathBuf {
    let home = crate::testkit::scratch::fresh(&format!("omp-resume-{name}"));
    let now = crate::sessions::wall_now();
    let write = |folder: &str, id: &str, title: &str, cwd: &str, age: u64| {
        let dir = home.join("sessions").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("2026-10-27T09-00-00-000Z_{id}.jsonl"));
        let lines = [
            format!(r#"{{"type":"title","title":"{title}"}}"#),
            format!(r#"{{"type":"session","id":"{id}","cwd":"{cwd}"}}"#),
            format!(r#"{{"type":"message","message":{{"role":"user","content":"{title}, please"}}}}"#),
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Done."}]}}"#.to_string(),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(age)).unwrap();
    };
    for at in 0..count {
        write("--w--", &format!("s{at:04}"), &title_of(at), "/w", 120 + 60 * at as u64);
    }
    write("--other--", "o0001", "Another project", "/other", 150);
    home
}

/// The file that the session `at` of `long_home` was written to.
pub(super) fn file_of_session(at: usize) -> String {
    format!("2026-10-27T09-00-00-000Z_s{at:04}.jsonl")
}

/// The fields of what the picker says of itself, in order: its title, its state, the scope, the search, how many rows, which is lit ...
pub(super) fn fields(said: &str) -> Vec<&str> {
    said.split(" | ").collect()
}

/// The labels of the rows, in the order they stand.
pub(super) fn rows_of(said: &str) -> Vec<&str> {
    let (_, rows) = said.split_once(" | rows [").expect("a report ends with its rows");
    rows.trim_end_matches(']').split(" | ").filter(|row| !row.is_empty()).collect()
}

#[gpui_kit::test]
fn a_title_of_the_newest_sessions_is_picked_while_the_older_ones_are_still_being_read(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("staged-pick", 60);
    let hold = crate::chat_ui::omp_sheets::hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    let said = report(cx, handle, &view);
    assert_eq!(fields(&said)[1], "ready, older ones coming", "the newest rows are listed and the rest is still being read: {said}");
    assert_eq!(rows_of(&said).len(), crate::chat_ui::omp_sheets::FIRST_SESSIONS, "only the newest are listed so far: {said}");
    assert_eq!(rows_of(&said).first(), Some(&"Session 00"), "{said}");
    assert!(said.contains("lit Session 00") && said.contains("buttons [Scope, Close, New tab, Resume]"), "{said}");
    assert!(cx.update(|cx| view.read(cx).picker_sheet_main_button(cx)).is_some(), "the main button is there");

    press(cx, handle, "down");
    press(cx, handle, "down");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_session(2)], "the program is asked for the third title, though the whole list is not read");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_none(), "and the window is put away")).unwrap();
    drop(hold);
}

#[gpui_kit::test]
fn the_older_sessions_join_the_end_of_the_list_when_the_whole_list_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("staged-rest", 60);
    let hold = crate::chat_ui::omp_sheets::hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    let first = report(cx, handle, &view);
    assert_eq!(fields(&first)[1], "ready, older ones coming", "{first}");
    hold.send(()).unwrap();
    let whole = report(cx, handle, &view);
    assert_eq!(fields(&whole)[1], "ready", "the whole list is read: {whole}");
    assert_eq!(fields(&whole)[4], "60 sessions", "all of /w, and none of /other: {whole}");
    assert_eq!(rows_of(&whole).len(), 60, "{whole}");
    assert_eq!(rows_of(&whole).last(), Some(&"Session 59"), "{whole}");
}

#[gpui_kit::test]
fn a_short_history_is_ready_with_all_its_rows_once_the_whole_list_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("staged-short", 5);
    typed(cx, handle, &view, &home, "/resume");
    let said = report(cx, handle, &view);
    assert_eq!(fields(&said)[1], "ready", "{said}");
    assert_eq!(rows_of(&said).len(), 5, "{said}");
}

#[gpui_kit::test]
fn a_title_is_picked_while_the_previews_of_the_rows_are_still_being_read(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("staged-preview-pick", 60);
    let hold = hold_the_rest();
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    // The light rests, and the preview of the lit row is on its way but has not come: the pane has none, and the rest of the list is not there either.
    let gate = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the preview is read and waits");
    let waiting = report(cx, handle, &view);
    assert!(waiting.contains("| glance none |") && fields(&waiting)[1] == "ready, older ones coming", "{waiting}");
    press(cx, handle, "down");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_session(1)], "the second title is picked, though no preview has come and the older rows have not");
    drop((hold, gate));
}

#[gpui_kit::test]
fn the_window_goes_from_reading_to_the_newest_rows_that_can_be_picked_and_then_to_the_whole_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("staged-states", 60);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    // The window is open and nothing is read yet.
    let reading = cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx)).unwrap().expect("the window is open");
    let newest = report(cx, handle, &view);
    hold.send(()).unwrap();
    let whole = report(cx, handle, &view);
    for (when, said) in [("reading", &reading), ("newest rows", &newest), ("whole list", &whole)] {
        eprintln!("STATE {when}: {said}");
    }
    let states: Vec<&str> = [&reading, &newest, &whole].iter().map(|said| fields(said)[1]).collect();
    assert_eq!(states, ["reading", "ready, older ones coming", "ready"]);
}
