//! The Undo on the line that follows Archive in the Sessions panel (the third audit's S3-1): what it puts back, that each press has a line
//! of its own, that the line goes by itself, and that it is not taken from under a pointer that is on it. The first tests are the rule of
//! what is put back, in the marks and the arranging with no window; the others are the window doing what that rule says, through the real
//! input path.

use super::session_archive_tests::{described, key, line_of, mark_of, panel, past, point_at, settle};
use super::*;
use crate::workspace::notice::UNDO_LINE;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, MouseMoveEvent, TestAppContext};
use std::time::UNIX_EPOCH;

/// The sentence of the line, which the Undo does not change.
const SAID: &str = "Archived, not deleted: it is under Archived at the foot of the list.";

/// The time (ms) the marks below are made at: later than every session of `sessions()`, so that an archived one stays archived until a
/// test says its agent worked on it.
const MADE_AT: u64 = 1_000_000_000;

/// Five sessions of one agent in one folder, newest first: the first, a pinned one, one in the middle, a renamed one, and the last.
fn sessions() -> Vec<Item> {
    ["Fix the loader", "Write the changelog", "Tune the build", "Add the cache", "Plan the release"]
        .iter()
        .enumerate()
        .map(|(at, title)| Item {
            key: session_marks::key_of("Claude Code", &format!("undo-rule-{at}")),
            agent: "Claude Code".to_string(),
            title: title.to_string(),
            cwd: PathBuf::from("/work/api"),
            at: Some(UNIX_EPOCH + Duration::from_secs(900 - 100 * at as u64)),
            untitled: false,
            pr: None,
        })
        .collect()
}

/// What the list shows of `items` under `marks`: the titles of the pinned rows, of the others, and how many the foot counts.
fn shape(items: &[Item], marks: &Marks) -> (Vec<String>, Vec<String>, usize) {
    let out = arrange(items, marks, &Filter::default(), None);
    let titles = |at: &[usize]| at.iter().map(|&at| items[at].title.clone()).collect::<Vec<_>>();
    (titles(&out.pinned), titles(&out.rest), out.archived)
}

#[test]
fn undoing_an_archive_puts_each_session_back_in_its_place_with_its_pin_and_its_name() {
    let items = sessions();
    let mut marks = Marks::default();
    marks.apply(&items[1].key, &Edit::Pin(true), MADE_AT);
    marks.apply(&items[3].key, &Edit::Name(Some("the release notes".into())), MADE_AT);
    let was = shape(&items, &marks);
    assert_eq!(was.0, ["Write the changelog"], "the pinned one is over the others");
    assert_eq!(was.1, ["Fix the loader", "Tune the build", "Add the cache", "Plan the release"]);
    assert_eq!(was.2, 0);

    // Each one in turn: the first, the pinned one, one in the middle, the renamed one and the last.
    for item in &items {
        let (pinned, name) = (marks.pinned(&item.key), marks.name(&item.key).map(str::to_string));
        let then = marks.archiving(&item.key);
        marks.apply(&item.key, &Edit::Archive(true), MADE_AT + 1);
        let away = shape(&items, &marks);
        assert!(!away.0.contains(&item.title) && !away.1.contains(&item.title), "{}: archived, it is out of the list", item.title);
        assert_eq!(away.2, 1, "{}: and the foot counts it", item.title);
        marks.apply(&item.key, &Edit::Archiving(then), MADE_AT + 2);
        assert_eq!(shape(&items, &marks), was, "{}: the Undo puts it back where it was, and the foot counts nothing", item.title);
        assert_eq!((marks.pinned(&item.key), marks.name(&item.key).map(str::to_string)), (pinned, name), "{}: its pin and its name", item.title);
        assert_eq!(marks.standing(&item.key, item.at), Standing::Listed);
    }
}

#[test]
fn a_session_that_was_never_marked_is_left_with_no_mark_at_all_by_the_undo() {
    let items = sessions();
    let mut marks = Marks::default();
    let then = marks.archiving(&items[2].key);
    assert_eq!(then, Archiving::default(), "what a session that was never put away was");
    marks.apply(&items[2].key, &Edit::Archive(true), MADE_AT);
    assert_eq!(marks.len(), 1);
    marks.apply(&items[2].key, &Edit::Archiving(then), MADE_AT + 1);
    assert_eq!(marks.len(), 0, "nothing of it is kept, as when it is unarchived by hand");
}

#[test]
fn a_session_that_had_come_back_comes_back_again_with_its_mark_and_not_as_a_plain_row() {
    let mut items = sessions();
    let mut marks = Marks::default();
    marks.apply(&items[0].key, &Edit::Archive(true), MADE_AT);
    // Its agent worked on it after it was put away: it is in the list with the mark that says so.
    items[0].at = Some(UNIX_EPOCH + Duration::from_millis(MADE_AT + 1));
    assert_eq!(marks.standing(&items[0].key, items[0].at), Standing::Back);
    let then = marks.archiving(&items[0].key);
    // Archived again, from now: out of the list. Then undone.
    marks.apply(&items[0].key, &Edit::Archive(true), MADE_AT + 2);
    assert_eq!(marks.standing(&items[0].key, items[0].at), Standing::Archived);
    let mut by_hand = marks.clone();
    by_hand.apply(&items[0].key, &Edit::Archive(false), MADE_AT + 3);
    assert_eq!(by_hand.standing(&items[0].key, items[0].at), Standing::Listed, "unarchiving alone would drop the mark of its coming back");
    marks.apply(&items[0].key, &Edit::Archiving(then), MADE_AT + 3);
    assert_eq!(marks.standing(&items[0].key, items[0].at), Standing::Back, "the Undo gives it back as it was");
    assert_eq!(marks.get(&items[0].key).map(|mark| mark.hidden_at), Some(MADE_AT), "with the time it was first put away at");
}

#[test]
fn what_was_done_to_the_pin_and_the_name_since_the_archive_is_left_alone_by_the_undo() {
    let items = sessions();
    let mut marks = Marks::default();
    let then = marks.archiving(&items[2].key);
    marks.apply(&items[2].key, &Edit::Archive(true), MADE_AT);
    // In the fold it was pinned and named (the archived rows can be, once the foot is opened).
    marks.apply(&items[2].key, &Edit::Pin(true), MADE_AT + 1);
    marks.apply(&items[2].key, &Edit::Name(Some("the build".into())), MADE_AT + 2);
    marks.apply(&items[2].key, &Edit::Archiving(then), MADE_AT + 3);
    assert!(marks.pinned(&items[2].key) && marks.name(&items[2].key) == Some("the build"));
    assert_eq!(marks.standing(&items[2].key, items[2].at), Standing::Listed);
    assert_eq!(shape(&items, &marks).0, ["Tune the build"], "it is listed, pinned, over the others");
}

// ---- the window ---------------------------------------------------------------------------------------------------------------

/// What the window says of the line at its foot (`notice_report`): nothing when none is up.
fn line_at_the_foot(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).notice_report())
}

/// Time goes by: the clock of the window's motion and the executor's, where the timers of the window are.
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The pointer on a place, and the frame after that.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The Undo of the line is pressed, as the mouse would.
fn press_undo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click(cx, handle, "session-archive-undo", "session-archive-undo");
}

/// How clear the line at the foot is drawn, after a frame that forgets what was drawn before.
fn clearness(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    spots(cx, handle, "window-notice");
    crate::probe::drawn_of("window-notice").map(|(.., opacity, _, _)| opacity).expect("the line is drawn")
}

fn four(prefix: &str) -> Vec<sessions::Past> {
    vec![
        past(&format!("{prefix}-1"), "Fix the loader", 60),
        past(&format!("{prefix}-2"), "Write the changelog", 120),
        past(&format!("{prefix}-3"), "Tune the build", 180),
        past(&format!("{prefix}-4"), "Add the cache", 240),
    ]
}

#[gpui_kit::test]
fn archive_says_so_with_an_undo_and_a_press_on_it_puts_the_session_back_in_its_place(cx: &mut TestAppContext) {
    let list = four("undo-win-a");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    let before = described(cx, &view);
    assert!(drawn(cx, handle, "session-archive-undo").is_empty(), "no line, no button");
    assert!(before.contains("sessions listed: 4 (0 pinned, 0 more archived)"), "{before}");

    // The second row is put away, by its button.
    point_at(cx, handle, "session-earlier-1");
    click(cx, handle, "session-", "session-archive-1");
    let out = described(cx, &view);
    assert!(out.contains("sessions foot: Archived (1)") && line_of(&out, "Write the changelog").is_empty(), "it is out of the list: {out}");

    // The line says what it said, and has one button, named for a script and as big as any control.
    assert_eq!(line_at_the_foot(cx, &view), format!("window notice: \"{SAID}\", button \"Undo\"\n"));
    let at = spots(cx, handle, "session-archive-undo");
    assert_eq!(at.keys().map(String::as_str).collect::<Vec<_>>(), ["session-archive-undo"]);
    let button = at["session-archive-undo"];
    assert!(button[2] >= crate::controls::HIT && button[3] >= crate::controls::HIT, "the button is {} x {}: a control is {} points", button[2], button[3], crate::controls::HIT);
    let line = spots(cx, handle, "window-notice")["window-notice"];
    assert!(button[0] >= line[0] && button[0] + button[2] <= line[0] + line[2], "the button is in the line: {line:?} {button:?}");

    // Pressed, it puts the row back where it was, and says nothing more: the line is gone with its button, and the foot with the count.
    press_undo(cx, handle);
    let out = described(cx, &view);
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 4, "the row is back: {out}");
    assert_eq!(
        out.lines().filter(|line| line.starts_with("session ")).collect::<Vec<_>>(),
        before.lines().filter(|line| line.starts_with("session ")).collect::<Vec<_>>(),
        "the same rows in the same order"
    );
    assert!(out.contains("sessions listed: 4 (0 pinned, 0 more archived)") && !out.contains("sessions foot"), "the foot counts nothing and is gone: {out}");
    assert!(drawn(cx, handle, "session-hidden").is_empty());
    assert_eq!(line_at_the_foot(cx, &view), "", "the row coming back is the whole answer");
    assert!(drawn(cx, handle, "window-notice").is_empty() && drawn(cx, handle, "session-archive-undo").is_empty());
    assert!(mark_of(cx, &view, &list[1]).is_none(), "nothing of a mark is left of a session that was only put away and brought back");
    // A second press finds nothing to press.
    assert!(spots(cx, handle, "session-archive-undo").is_empty());
}

#[gpui_kit::test]
fn the_line_goes_by_itself_in_five_seconds_and_leaves_no_button_behind(cx: &mut TestAppContext) {
    let list = four("undo-win-b");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    assert!(!spots(cx, handle, "session-archive-undo").is_empty(), "the button is up");

    // b3724 mends the times of these tests to the new fact: the line stays five seconds (`UNDO_LINE`), where it stayed the two and a half of any words (`SETTLED`).
    wait(cx, UNDO_LINE - Duration::from_millis(200));
    assert!(!line_at_the_foot(cx, &view).is_empty() && !spots(cx, handle, "session-archive-undo").is_empty(), "the line stays for the five seconds of an Undo");
    wait(cx, Duration::from_millis(300));
    assert_eq!(line_at_the_foot(cx, &view), "", "its time is up: the line is gone");
    assert!(spots(cx, handle, "window-notice").is_empty(), "no line is drawn");
    assert!(spots(cx, handle, "session-archive-undo").is_empty(), "and no button is left over the panes");
    // A script's `ctl session-archive-undo` looks at the last box that was drawn: a frame that has no button forgets it.
    assert!(crate::probe::centre("session-archive-undo").is_none(), "no stale box of a button that is not there");
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "the line going is no Undo: the session stays put away");
}

#[gpui_kit::test]
fn the_line_is_not_taken_from_under_the_pointer_and_goes_two_seconds_after_it_leaves(cx: &mut TestAppContext) {
    let list = four("undo-win-c");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    assert!(!line_at_the_foot(cx, &view).contains("[kept]"), "the pointer is not on it");
    let button = spots(cx, handle, "session-archive-undo")["session-archive-undo"];
    let on_it = (button[0] + button[2] / 2.0, button[1] + button[3] / 2.0);

    // The pointer comes onto the line, and its time runs out under it: it stays, clear and not fading.
    point_to(cx, handle, on_it);
    assert!(line_at_the_foot(cx, &view).contains("[kept]"), "the pointer on it holds it: {}", line_at_the_foot(cx, &view));
    wait(cx, UNDO_LINE + Duration::from_millis(500));
    assert!(!spots(cx, handle, "session-archive-undo").is_empty(), "past its time, with the pointer on it, the button is still there");
    assert!((clearness(cx, handle) - 1.0).abs() < 0.001, "and it is drawn clear, as a line that is not about to go");
    wait(cx, Duration::from_secs(30));
    assert!(!spots(cx, handle, "session-archive-undo").is_empty(), "for as long as the pointer is on it");

    // The pointer leaves: it has the time that leaving gives, and no more.
    point_to(cx, handle, (20.0, 20.0));
    wait(cx, Duration::from_millis(1500));
    assert!(!spots(cx, handle, "session-archive-undo").is_empty(), "the hand may go back to it");
    wait(cx, Duration::from_millis(600));
    assert_eq!(line_at_the_foot(cx, &view), "", "two seconds after the pointer left, it is gone");
    assert!(spots(cx, handle, "session-archive-undo").is_empty());
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "and the session stays put away");
}

#[gpui_kit::test]
fn a_pointer_that_leaves_before_the_time_is_up_leaves_the_line_its_time(cx: &mut TestAppContext) {
    let list = four("undo-win-d");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    let button = spots(cx, handle, "session-archive-undo")["session-archive-undo"];
    point_to(cx, handle, (button[0] + button[2] / 2.0, button[1] + button[3] / 2.0));
    wait(cx, Duration::from_millis(500));
    point_to(cx, handle, (20.0, 20.0));
    assert!(!line_at_the_foot(cx, &view).contains("[kept]"), "left, and not past its time: it is as if nothing touched it");
    wait(cx, UNDO_LINE - Duration::from_millis(500) + Duration::from_millis(100));
    assert_eq!(line_at_the_foot(cx, &view), "", "it goes with its own time, not two seconds later");
}

#[gpui_kit::test]
fn each_press_has_a_line_of_its_own_and_the_one_on_screen_undoes_the_last_press(cx: &mut TestAppContext) {
    let list = four("undo-win-e");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    // The next press comes from the same spot, after the hold that keeps a double click from being two presses.
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", "session-archive-0");
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden) && mark_of(cx, &view, &list[1]).is_some_and(|mark| mark.hidden), "two are put away");
    assert!(described(cx, &view).contains("sessions foot: Archived (2)"));

    // One line is up, and it is the second press's: its Undo brings back the second session and leaves the first where it was put.
    press_undo(cx, handle);
    assert!(mark_of(cx, &view, &list[1]).is_none(), "the second press is undone");
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "the first stays put away");
    let out = described(cx, &view);
    assert!(out.contains("sessions foot: Archived (1)") && !line_of(&out, "Write the changelog").is_empty() && line_of(&out, "Fix the loader").is_empty(), "{out}");
    assert_eq!(line_at_the_foot(cx, &view), "", "the first press's line was taken by the second's: nothing is left to press");
}

#[gpui_kit::test]
fn a_pinned_and_renamed_session_comes_back_pinned_and_with_its_name(cx: &mut TestAppContext) {
    let list = four("undo-win-f");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.mark_session(&key(&list[2]), session_marks::Edit::Pin(true), cx);
            ws.mark_session(&key(&list[2]), session_marks::Edit::Name(Some("the release notes".into())), cx);
        })
    });
    settle(cx, handle);
    let before = described(cx, &view);
    assert!(before.contains("sessions listed: 4 (1 pinned, 0 more archived)") && line_of(&before, "the release notes").contains("pinned"), "{before}");
    // The pinned row stands first.
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    assert!(line_of(&described(cx, &view), "the release notes").is_empty(), "it is out of the list");
    press_undo(cx, handle);
    let out = described(cx, &view);
    assert_eq!(line_of(&out, "the release notes"), line_of(&before, "the release notes"), "the same row, pinned, with its name");
    assert!(out.contains("sessions listed: 4 (1 pinned, 0 more archived)"), "{out}");
    let mark = mark_of(cx, &view, &list[2]).expect("its pin and its name are kept");
    assert!(mark.pinned && !mark.hidden && mark.name.as_deref() == Some("the release notes"), "{mark:?}");
}

#[gpui_kit::test]
fn the_menu_line_archives_with_the_same_undo(cx: &mut TestAppContext) {
    let list = four("undo-win-g");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let seen = Seen::File(list[2].clone());
            let item = Item::of(&seen);
            ws.session_do(SessionDo::Archive, &item, &seen, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(line_at_the_foot(cx, &view), format!("window notice: \"{SAID}\", button \"Undo\"\n"));
    assert!(mark_of(cx, &view, &list[2]).is_some_and(|mark| mark.hidden));
    press_undo(cx, handle);
    assert!(mark_of(cx, &view, &list[2]).is_none(), "the Undo of the menu's Archive is the same");
    assert_eq!(described(cx, &view).lines().filter(|line| line.starts_with("session ")).count(), 4);
}

#[gpui_kit::test]
fn taking_a_session_out_of_the_fold_says_nothing_and_offers_no_undo(cx: &mut TestAppContext) {
    let list = four("undo-win-h");
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-1");
    click(cx, handle, "session-", "session-archive-1");
    // The line of that press has gone by its time; the foot is opened and the row's own button takes it out of the fold again.
    wait(cx, UNDO_LINE + Duration::from_millis(100));
    assert_eq!(line_at_the_foot(cx, &view), "");
    click(cx, handle, "session-hidden", "session-hidden");
    let out = described(cx, &view);
    let ix = out.lines().filter(|line| line.starts_with("session ")).position(|line| line.contains("Write the changelog")).expect("listed in the fold");
    // The hand rests for the hold, as a person's does, before it presses on the spot where the rows moved.
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", &format!("session-archive-{ix}"));
    assert!(mark_of(cx, &view, &list[1]).is_none(), "it is out of the fold");
    assert_eq!(line_at_the_foot(cx, &view), "", "it is the way back, and says nothing");
    assert!(spots(cx, handle, "session-archive-undo").is_empty(), "no Undo for a press that unarchives");
}
