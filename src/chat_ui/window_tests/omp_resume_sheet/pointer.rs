//! The window of omp's sessions as a hand works it: the wheel turned over the list, the pointer rested on a row, a press and a second press. The previews come late (a test holds the first of them at the gate,
//! `hold_the_previews`), the older rows join the end of the list (`hold_the_rest`), the list is read again for the other scope, and a file that cannot be read is read again; and what the person aimed at
//! stays what they get: no row moves under the pointer, a press lands on the row that stood there, the preview that is read first is the pressed row's, and the session that is opened is that row's.
//! No agent runs, and no folder of the person's own is read: omp's home is a folder of this run's.

use super::growth::{click_at, drawn_at};
use super::previews::{read_files, rested};
use super::staged::{fields, file_of_session, long_home, rows_of};
use super::*;
use crate::chat_ui::omp_sheets::{FIRST_SESSIONS, forget_previews, hold_the_previews, hold_the_rest, previews_arrived};

/// A turn of the wheel over the list at `at`, `down` points towards its end, as the window gets it from a hand.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32), down: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1)),
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down))),
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The pointer comes to rest at `at`.
fn rest_pointer(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
}

/// Two presses at a place of the window, the second saying that it is the second.
fn double_click_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        for click_count in [1, 2] {
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count, first_mouse: false }),
                cx,
            );
            window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count }), cx);
        }
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// How far the list is scrolled from its top, in points.
fn offset_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_scrolled(cx)
    })
    .unwrap()
    .expect("the window is open")
}

/// Where a row of the list is drawn now: `(left, top, width, height)`.
fn box_of(row: usize) -> (f32, f32, f32, f32) {
    crate::probe::drawn_of(&format!("omp-resume-row-{row}")).map(|(x, y, w, h, ..)| (x, y, w, h)).unwrap_or_else(|| panic!("row {row} is drawn"))
}

/// What a person who looks at the first `rows` rows sees: the box of each, and how far the list is scrolled.
type Standing = (Vec<(f32, f32, f32, f32)>, f32);

fn standing(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, rows: usize) -> Standing {
    let offset = offset_of(cx, handle, view);
    ((0..rows).map(box_of).collect(), offset)
}

/// Nothing that a person sees moved between `then` and `now`.
fn assert_still(then: &Standing, now: &Standing, when: &str) {
    assert!((then.1 - now.1).abs() < 0.5, "{when}: the list was scrolled {} points and is scrolled {}", then.1, now.1);
    for (row, (was, is)) in then.0.iter().zip(&now.0).enumerate() {
        let moved = (was.0 - is.0).abs() > 0.5 || (was.1 - is.1).abs() > 0.5 || (was.2 - is.2).abs() > 0.5 || (was.3 - is.3).abs() > 0.5;
        assert!(!moved, "{when}: row {row} stood at {was:?} and stands at {is:?}");
    }
}

/// The row among the first `rows` that is drawn under `at`.
fn row_under(at: (f32, f32), rows: usize) -> Option<usize> {
    (0..rows).find(|row| {
        let (x, y, w, h) = box_of(*row);
        at.0 >= x && at.0 < x + w && at.1 >= y && at.1 < y + h
    })
}

/// Where the box of the list stands in the window, `(top, bottom)`. It is read while the list is not scrolled: the mark that names the list is a child of it, and scrolls with its rows.
fn list_box(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let (_, top, _, height, ..) = crate::probe::drawn_of("omp-resume-list").expect("the list is drawn");
    (top, top + height)
}

/// How a row stands in the box of the list: whole, partly, or out of it (a row that touches its edge counts as partly, which is no row to take a stand on).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    Whole,
    Partly,
    Out,
}

fn seen(row: usize, (top, bottom): (f32, f32)) -> Seen {
    let (_, y, _, h) = box_of(row);
    let end = y + h;
    if y >= top && end <= bottom {
        Seen::Whole
    } else if end < top - 1.0 || y > bottom + 1.0 {
        Seen::Out
    } else {
        Seen::Partly
    }
}

/// The rows among the first `rows` that stand whole in the box of the list, as `(row, the middle of it)`, the one nearest the middle of the box first.
fn whole_rows(cx: &mut TestAppContext, handle: AnyWindowHandle, rows: usize, list: (f32, f32)) -> Vec<(usize, (f32, f32))> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let middle = (list.0 + list.1) / 2.0;
    let mut whole: Vec<(usize, (f32, f32))> = (0..rows)
        .filter(|row| seen(*row, list) == Seen::Whole)
        .map(|row| {
            let (x, y, w, h) = box_of(row);
            (row, (x + w / 2.0, y + h / 2.0))
        })
        .collect();
    whole.sort_by(|a, b| (a.1 .1 - middle).abs().total_cmp(&(b.1 .1 - middle).abs()));
    whole
}

/// The session of the row that a label of `long_home` names (`Session 07`), as the file it was written to.
fn file_of_label(label: &str) -> String {
    file_of_session(label.strip_prefix("Session ").unwrap_or_else(|| panic!("{label} is a session of the folder")).parse().unwrap())
}

#[gpui_kit::test]
fn late_previews_and_the_older_rows_leave_a_hand_scrolled_list_where_it_stands_and_a_press_lands_on_the_row_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-late", 90);
    let hold = hold_the_rest();
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    let first = report(cx, handle, &view);
    assert_eq!(rows_of(&first).len(), FIRST_SESSIONS, "{first}");
    // The preview of the lit row is read and waits at the gate: the pane has none, and the previews of the rows round it come late, behind it.
    let gate = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the first preview waits at the gate");
    // A hand turns the wheel over the list and rests the pointer on the row that stands whole nearest the middle of it.
    let list = drawn_at(cx, handle, "omp-resume-list");
    let bounds = list_box(cx, handle);
    wheel(cx, handle, list, 713.0);
    let (under, pointer) = whole_rows(cx, handle, FIRST_SESSIONS, bounds).first().copied().expect("a row stands whole");
    rest_pointer(cx, handle, pointer);
    let before = standing(cx, handle, &view, FIRST_SESSIONS);
    assert!(before.1 > 600.0, "the hand took the list far from its top: {}", before.1);
    assert_eq!(row_under(pointer, FIRST_SESSIONS), Some(under), "the pointer rests on the row that was chosen");

    // The late previews of the rows that the hand left behind come in.
    gate.send(()).unwrap();
    report(cx, handle, &view);
    assert_eq!(previews_arrived().len(), 12, "the round of the first row came in whole, though its rows are out of view now");
    assert_still(&before, &standing(cx, handle, &view, FIRST_SESSIONS), "previews that came late");
    assert_eq!(row_under(pointer, FIRST_SESSIONS), Some(under), "the same row is under the pointer");

    // The older rows join the end of the list.
    hold.send(()).unwrap();
    let whole = report(cx, handle, &view);
    assert_eq!(rows_of(&whole).len(), 90, "{whole}");
    assert_still(&before, &standing(cx, handle, &view, FIRST_SESSIONS), "older rows that joined");
    assert_eq!(row_under(pointer, 90), Some(under), "the same row is under the pointer");

    // A press lands on that row, and its preview is read first, late too: the rows that are in view have theirs behind it.
    let late = hold_the_previews();
    forget_previews();
    click_at(cx, handle, pointer);
    let label = format!("Session {under:02}");
    let pressed = report(cx, handle, &view);
    assert!(pressed.contains(&format!("| lit {label} |")), "the press lit the row that stood under the pointer: {pressed}");
    assert!(pressed.contains("| glance none |"), "its preview has not come: {pressed}");
    assert_still(&before, &standing(cx, handle, &view, FIRST_SESSIONS), "a press");
    late.send(()).unwrap();
    let read = report(cx, handle, &view);
    assert!(read.contains(&format!("| glance {label} |")), "the preview came for the row that was pressed: {read}");
    assert_eq!(read_files().first(), Some(&file_of_session(under)), "and it was the first that was read");
    assert_still(&before, &standing(cx, handle, &view, FIRST_SESSIONS), "previews of the rows in view that came late");

    // Return opens the session of that row.
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_session(under)], "the Thread goes to the session whose row was under the pointer");
}

#[gpui_kit::test]
fn a_preview_that_comes_late_for_the_row_that_was_lit_does_not_take_the_pane_from_the_row_pressed_since(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-overtaken", 60);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    // The preview of the first row is read and waits at the gate; the hand scrolls away and presses a row, whose round overtakes it.
    let gate = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the first preview waits at the gate");
    let list = drawn_at(cx, handle, "omp-resume-list");
    let bounds = list_box(cx, handle);
    wheel(cx, handle, list, 713.0);
    let (under, pointer) = whole_rows(cx, handle, 40, bounds).first().copied().expect("a row stands whole");
    let label = format!("Session {under:02}");
    click_at(cx, handle, pointer);
    let pressed = report(cx, handle, &view);
    assert!(pressed.contains(&format!("| lit {label} |")) && pressed.contains(&format!("| glance {label} |")), "the pane has the preview of the row that was pressed: {pressed}");
    // The preview that was late is let go: nothing of the first row reaches the pane, and the pane stays the pressed row's.
    let _ = gate.send(());
    let after = report(cx, handle, &view);
    assert!(read_files().iter().all(|file| *file != file_of_session(0)), "the first row's preview, late as it was, handed nothing in: {:?}", read_files());
    assert!(after.contains(&format!("| glance {label} |")), "{after}");
    // The light goes back to the first row, an arrow at a time (Home and End are the search line's own): its preview is asked for again, and read.
    for _ in 0..under {
        press(cx, handle, "up");
    }
    rested(cx);
    let back = report(cx, handle, &view);
    assert!(back.contains("| lit Session 00 |") && back.contains("| glance Session 00 |"), "the first row has its preview when the light comes back to it: {back}");
}

#[gpui_kit::test]
fn a_press_on_a_hand_scrolled_list_reads_the_pressed_row_first_and_the_rows_in_view_before_those_beyond_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-order", 90);
    let hold = hold_the_rest();
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    rested(cx);
    assert_eq!(read_files().len(), 12, "the first round: the rows at the top");
    // A hand turns the wheel and presses the row that stands lowest whole in the box of the list: the rows below it are as near as the rows above it, and the rows above it are in view.
    let list = drawn_at(cx, handle, "omp-resume-list");
    let bounds = list_box(cx, handle);
    wheel(cx, handle, list, 713.0);
    let (lit, pointer) = whole_rows(cx, handle, FIRST_SESSIONS, bounds).into_iter().max_by_key(|(row, _)| *row).expect("a row stands whole");
    forget_previews();
    click_at(cx, handle, pointer);
    report(cx, handle, &view);
    let read = read_files();
    assert_eq!(read.first(), Some(&file_of_session(lit)), "the row that was pressed is read first: {read:?}");
    // The rows that a round may reach (12 places from the lit one, and not read yet), by how they stand in the box.
    let reach = |wanted: Seen| -> Vec<usize> { (12..FIRST_SESSIONS).filter(|row| *row != lit && row.abs_diff(lit) <= 12 && seen(*row, bounds) == wanted).collect() };
    let (whole_in_reach, out_of_view) = (reach(Seen::Whole), reach(Seen::Out));
    let farthest_whole = whole_in_reach.iter().map(|row| row.abs_diff(lit)).max().expect("rows in view are in reach");
    let nearest_out = out_of_view.iter().map(|row| row.abs_diff(lit)).min().expect("rows out of view are in reach");
    assert!(nearest_out < farthest_whole, "the rows out of view stand nearer to the lit one than the farthest row in view, or this does not tell a round by view from a round by distance");
    // A row out of view is read only after every row that is in view and in reach.
    for row in &out_of_view {
        let Some(at) = read.iter().position(|file| *file == file_of_session(*row)) else { continue };
        for whole in &whole_in_reach {
            assert!(read[..at].contains(&file_of_session(*whole)), "row {row} is out of view and was read before row {whole}, which is in view: {read:?}");
        }
    }
    // A round holds twelve rows: where the rows in view and in reach fill it with the pressed one, no row out of view is read at all.
    if whole_in_reach.len() >= 11 {
        let read_out_of_view: Vec<&usize> = out_of_view.iter().filter(|row| read.contains(&file_of_session(**row))).collect();
        assert!(read_out_of_view.is_empty(), "rows out of view were read in a round that the rows in view fill: {read_out_of_view:?} in {read:?}");
    }
    drop(hold);
}

#[gpui_kit::test]
fn a_press_after_the_list_was_read_again_opens_the_session_of_the_row_under_the_pointer_though_its_preview_is_late(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-refresh", 30);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    // A round of previews of the folder's list is held at the gate, and a hand has scrolled that list.
    let stale = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the first preview waits at the gate");
    let list = drawn_at(cx, handle, "omp-resume-list");
    let bounds = list_box(cx, handle);
    wheel(cx, handle, list, 300.0);
    // The list is read again for all projects: a list that stands in place of the one that was scrolled, with the other project's session among the folder's.
    press(cx, handle, "tab");
    let all = report(cx, handle, &view);
    assert!(all.contains("scope all") && all.contains("| 31 sessions |"), "{all}");
    let _ = stale.send(());
    report(cx, handle, &view);
    assert!(previews_arrived().is_empty(), "what the round of the list that was let go read reaches nobody");
    // A hand scrolls the new list, rests the pointer on a row, and presses it while its preview is late.
    wheel(cx, handle, list, 500.0);
    let (under, pointer) = whole_rows(cx, handle, 31, bounds).first().copied().expect("a row stands whole");
    rest_pointer(cx, handle, pointer);
    let label = rows_of(&all)[under].to_string();
    assert!(label.starts_with("Session "), "the row under the pointer is a session of the folder: {label}");
    let late = hold_the_previews();
    click_at(cx, handle, pointer);
    let pressed = report(cx, handle, &view);
    assert!(pressed.contains(&format!("| lit {label} |")) && pressed.contains("| glance none |"), "the press lit the row under the pointer, and its preview is late: {pressed}");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_label(&label)], "the session that the row under the pointer names is opened, though no preview has come");
    drop(late);
}

#[gpui_kit::test]
fn two_presses_on_a_row_of_a_list_that_was_read_again_open_its_session_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-double", 30);
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    press(cx, handle, "tab");
    press(cx, handle, "tab");
    let again = report(cx, handle, &view);
    assert!(again.contains("scope folder") && again.contains("| 30 sessions |"), "the list was read again, and is the folder's once more: {again}");
    let list = drawn_at(cx, handle, "omp-resume-list");
    let bounds = list_box(cx, handle);
    wheel(cx, handle, list, 400.0);
    let (under, pointer) = whole_rows(cx, handle, 30, bounds).first().copied().expect("a row stands whole");
    forget_told();
    double_click_at(cx, handle, pointer);
    assert_eq!(asked_to_open(), [file_of_session(under)], "the second press opens the session of the row that stood under the pointer");
    cx.update_window(handle, |_, _, cx| assert!(view.read(cx).picker_sheet_report(cx).is_none(), "and the window is put away")).unwrap();
}

/// The list as it stands whole while the older rows are still being read, scrolled as far as it goes (the place of the older rows is the last of it); then the older rows
/// come, and nothing that a person sees moves, whether there are none, or fewer of them than that place has room for.
fn the_end_of_the_list_stays_where_it_stands(cx: &mut TestAppContext, count: usize) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home(&format!("pointer-end-{count}"), count);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    let first = report(cx, handle, &view);
    assert_eq!(fields(&first)[1], "ready, older ones coming", "{first}");
    let listed = rows_of(&first).len();
    let list = drawn_at(cx, handle, "omp-resume-list");
    wheel(cx, handle, list, 100_000.0);
    let before = standing(cx, handle, &view, listed);
    assert!(before.1 > 0.0, "the list is scrolled to its end: {}", before.1);
    hold.send(()).unwrap();
    let after = report(cx, handle, &view);
    assert_eq!(fields(&after)[1], "ready", "{after}");
    assert_eq!(rows_of(&after).len(), count, "{after}");
    assert_still(&before, &standing(cx, handle, &view, listed), "the older rows came to a list that was scrolled to its end");
}

#[gpui_kit::test]
fn a_list_scrolled_to_its_end_does_not_slide_when_no_older_row_comes(cx: &mut TestAppContext) {
    the_end_of_the_list_stays_where_it_stands(cx, 30);
}

#[gpui_kit::test]
fn a_list_scrolled_to_its_end_does_not_slide_when_fewer_older_rows_come_than_their_place_has_room_for(cx: &mut TestAppContext) {
    the_end_of_the_list_stays_where_it_stands(cx, FIRST_SESSIONS + 1);
}

/// The file that the session `at` of `long_home` was written to, in the home `home`.
fn path_of_session(home: &Path, at: usize) -> PathBuf {
    home.join("sessions").join("--w--").join(file_of_session(at))
}

/// What the pane says of the lit row besides its facts, as `(who, what)` of each turn.
fn pane_turns(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<(String, String)> {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_pane_turns(cx)).unwrap().expect("the pane has a preview for the lit row")
}

/// The pane of a file that could not be read says that in one line that nobody said; the pane of one that was read has what was asked first and what was said last, as the file has them
/// (`long_home`: the session `at` was asked `Session NN, please`, and the answer was `Done.`).
fn unreadable(turns: &[(String, String)]) -> bool {
    matches!(turns, [(who, why)] if who.is_empty() && !why.is_empty())
}

fn words_of(turns: &[(String, String)]) -> Vec<&str> {
    turns.iter().map(|(_, what)| what.as_str()).collect()
}

fn read_words(at: usize) -> [String; 2] {
    [format!("Session {at:02}, please"), "Done.".to_string()]
}

#[gpui_kit::test]
fn a_row_whose_file_cannot_be_read_says_so_and_still_opens_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-failed-open", 30);
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    // The file goes after the list was read (a disk that comes and goes, a session that omp is rewriting), and before the preview of its row is.
    std::fs::remove_file(path_of_session(&home, 4)).unwrap();
    for _ in 0..4 {
        press(cx, handle, "down");
    }
    rested(cx);
    let said = report(cx, handle, &view);
    assert!(said.contains("| lit Session 04 |"), "{said}");
    assert!(unreadable(&pane_turns(cx, handle, &view)), "the pane says that the file could not be read: {:?}", pane_turns(cx, handle, &view));
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_session(4)], "the session of the row is asked for all the same: the program says what it makes of it");
}

#[gpui_kit::test]
fn a_preview_that_could_not_be_read_is_read_again_when_the_light_comes_back_to_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-failed-keys", 30);
    let file = path_of_session(&home, 4);
    let content = std::fs::read(&file).unwrap();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    std::fs::remove_file(&file).unwrap();
    for _ in 0..4 {
        press(cx, handle, "down");
    }
    rested(cx);
    assert!(report(cx, handle, &view).contains("| lit Session 04 |"));
    assert!(unreadable(&pane_turns(cx, handle, &view)), "the file could not be read: {:?}", pane_turns(cx, handle, &view));
    // The file is there again (the disk is back, omp is done writing), and the light goes away from the row and comes back to it.
    std::fs::write(&file, content).unwrap();
    press(cx, handle, "down");
    rested(cx);
    press(cx, handle, "up");
    rested(cx);
    let back = report(cx, handle, &view);
    assert!(back.contains("| lit Session 04 |"), "{back}");
    assert_eq!(words_of(&pane_turns(cx, handle, &view)), read_words(4), "the preview is read again, and it is the session's now");
}

#[gpui_kit::test]
fn a_press_on_a_row_whose_preview_could_not_be_read_asks_for_it_again_and_the_press_still_opens_the_row_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("pointer-failed-press", 30);
    let file = path_of_session(&home, 4);
    let content = std::fs::read(&file).unwrap();
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    std::fs::remove_file(&file).unwrap();
    let pointer = drawn_at(cx, handle, "omp-resume-row-4");
    click_at(cx, handle, pointer);
    assert!(report(cx, handle, &view).contains("| lit Session 04 |"));
    assert!(unreadable(&pane_turns(cx, handle, &view)), "the file could not be read: {:?}", pane_turns(cx, handle, &view));
    // The file is back, and the row that is lit is pressed again: its preview is asked for at once.
    std::fs::write(&file, content).unwrap();
    forget_previews();
    click_at(cx, handle, pointer);
    assert_eq!(read_files().first(), Some(&file_of_session(4)), "the press asks for the preview of the row that failed, first");
    assert_eq!(words_of(&pane_turns(cx, handle, &view)), read_words(4), "and the pane has it now");
    forget_told();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(asked_to_open(), [file_of_session(4)]);
}
