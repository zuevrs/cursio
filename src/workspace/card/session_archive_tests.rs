//! Archive and Pin on the rows of the Sessions panel, through the real input path: the buttons of a pointed row, the foot of the list
//! that counts what was archived, the mark of a session that came back, and what a title is left when the buttons stand in the slot.
//! The pure rules are with their code (`session_marks`, `session_buttons`, `arrange`); these say that the window does what they say.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, MouseMoveEvent, TestAppContext};

/// The letters of a title that a pointed row shows at least, at any width the panel can have, with a pin before the title or none:
/// five (the narrowest panel, a pinned row: "Refac..."), and seven where there is no pin.
const LETTERS_LEAST: usize = 5;

/// The folder the panel is of. It need not exist: nothing here goes back to a session. It is a whole path where the test runs, which is what a folder that
/// an agent's file names must be to be read (`/tmp/..` has no drive, so on Windows it is no whole path and the session would name no folder).
#[cfg(not(windows))]
pub(super) const ROOT: &str = "/tmp/sessions-archive-on-hover";
#[cfg(windows)]
pub(super) const ROOT: &str = r"C:\tmp\sessions-archive-on-hover";

/// A session of Claude Code that was last at work `minutes` ago. Each test gives its sessions ids of its own: the marks file of a test
/// run is one for the whole process, and a mark that one test made must not be read by another.
pub(super) fn past(id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past {
        product: sessions::Product::Claude,
        id: id.into(),
        title: title.into(),
        cwd: PathBuf::from(ROOT),
        at: SystemTime::now() - Duration::from_secs(60 * minutes),
        file: None,
        named: false,
        archived: false,
    }
}

pub(super) fn key(past: &sessions::Past) -> String {
    sessions::name_key(past.product, &past.id)
}

/// A window whose panel at the left is `width` points wide and lists `list` (newest first, as it is read).
pub(super) fn panel(cx: &mut TestAppContext, width: f32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.sessions.open = true;
        ws.files.sessions.width = Some(width);
        ws.files.card.set_test_earlier(root, list);
        ws
    })
}

/// The list that the agents' own files tell of, read again: what the window sees when an agent has written to a session.
pub(super) fn read_again(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<sessions::Past>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.set_test_earlier(PathBuf::from(ROOT), list);
            cx.notify();
        })
    });
}

/// The pointer on the middle of the row of this name, as a hand that moves over it puts it, and the frames after that: the slot of a
/// pointed row is as wide as its buttons by the layout of the frame that comes after the one that found the row pointed at. The hand
/// then rests there for longer than a press on a button is taken for the hand that came to the row (`session_buttons::ARRIVAL`): the
/// frames of a test build take as long as that, or not, from one run to the next, and a test that presses a button means the button.
pub(super) fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "session-earlier-");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", drawn(cx, handle, "session-earlier-")));
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    crate::widgets::advance_clock(session_buttons::ARRIVAL * 2);
}

/// A panel that has opened and has the width it was given: what arrives (a panel opening) is drawn once, left to arrive, and drawn twice
/// more, as the hit lint does it.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    spots(cx, handle, "session-");
    crate::widgets::advance_clock(Duration::from_millis(600));
    for _ in 0..2 {
        spots(cx, handle, "session-");
    }
}

/// How many letters of `title` a box `room` points wide shows before its ellipsis, in the size and weight a title is set in.
pub(super) fn letters_in(cx: &mut TestAppContext, handle: AnyWindowHandle, title: &str, room: f32) -> usize {
    cx.update_window(handle, |_, window, _| {
        let width = |text: &str| calm::text_width(window, text, 13.0, gpui_kit::FontWeight::MEDIUM);
        let ellipsis = width("\u{2026}");
        let mut letters = 0;
        for (at, letter) in title.char_indices() {
            if width(&title[..at + letter.len_utf8()]) + ellipsis > room {
                break;
            }
            letters += 1;
        }
        letters
    })
    .expect("the window is open")
}

/// What the harness tells of the list of sessions (`sessions_describe`).
pub(super) fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).sessions_describe(&mut out, cx);
        out
    })
}

/// The row of a session in the harness's words: the line that starts `session N:` and has its title.
pub(super) fn line_of(described: &str, title: &str) -> String {
    described.lines().find(|line| line.starts_with("session ") && line.contains(title)).unwrap_or_default().to_string()
}

pub(super) fn mark_of(cx: &mut TestAppContext, view: &Entity<Workspace>, past: &sessions::Past) -> Option<session_marks::Mark> {
    cx.update(|cx| view.read(cx).files.card.marks.get(&key(past)).cloned())
}

/// A mark with the moment it was made at taken out: what is left says what was done, and not when.
fn what_was_done(mark: Option<session_marks::Mark>) -> Option<session_marks::Mark> {
    mark.map(|mut mark| {
        assert!(mark.at > 0, "a change is stamped");
        mark.at = 0;
        mark.hidden_at = u64::from(mark.hidden_at > 0);
        mark
    })
}

#[gpui_kit::test]
fn archive_and_pin_on_hover_do_what_the_menu_lines_do(cx: &mut TestAppContext) {
    let list = vec![
        past("on-hover-1", "Fix the loader", 60),
        past("on-hover-2", "Write the changelog", 120),
        past("on-hover-3", "Tune the build", 180),
        past("on-hover-4", "Add the cache", 240),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    // A pointed row has its two buttons and the dots, in the order they stand, each 24 points; the thread is a line of the menu.
    point_at(cx, handle, "session-earlier-2");
    let at = spots(cx, handle, "session-");
    assert!(!at.contains_key("session-chat-2"), "the thread is no button of a row: {:?}", at.keys().collect::<Vec<_>>());
    let buttons = ["session-archive-2", "session-pin-2", "session-menu-2"];
    for name in buttons {
        assert!(at.contains_key(name), "{name} is not drawn in {:?}", at.keys().collect::<Vec<_>>());
        assert!(at[name][2] >= 24.0 && at[name][3] >= 24.0, "{name} is {} x {}: a button is 24 points", at[name][2], at[name][3]);
    }
    let order = buttons.map(|name| at[name][0]);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "Archive, Pin, the menu, from the left: {order:?}");

    // Archive: the button of the first row, and the menu's line for the second. The same mark is made, and both leave the list.
    click(cx, handle, "session-", "session-archive-0");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let seen = Seen::File(list[1].clone());
            let item = Item::of(&seen);
            ws.session_do(SessionDo::Archive, &item, &seen, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    let (by_button, by_menu) = (mark_of(cx, &view, &list[0]), mark_of(cx, &view, &list[1]));
    assert!(by_button.as_ref().is_some_and(|mark| mark.hidden && mark.hidden_at > 0), "the button archived it: {by_button:?}");
    assert_eq!(what_was_done(by_button), what_was_done(by_menu), "the button and the menu line put away alike");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 2 (0 pinned, 2 more archived)"), "{out}");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"], "two rows are left");

    // Pin: the button of the second row, and the menu's line for the first. Both are pinned alike, and both stand at the top.
    click(cx, handle, "session-", "session-pin-1");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let seen = Seen::File(list[2].clone());
            let item = Item::of(&seen);
            ws.session_do(SessionDo::Pin, &item, &seen, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    let (by_button, by_menu) = (mark_of(cx, &view, &list[3]), mark_of(cx, &view, &list[2]));
    assert!(by_button.as_ref().is_some_and(|mark| mark.pinned && !mark.hidden), "the button pinned it: {by_button:?}");
    assert_eq!(what_was_done(by_button), what_was_done(by_menu), "the button and the menu line pin alike");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 2 (2 pinned, 2 more archived)"), "{out}");
    assert!(out.contains("session 0: pinned") && out.contains("session 1: pinned"), "both stand at the top: {out}");

    // Pressed again, the pin button lets go of it.
    click(cx, handle, "session-", "session-pin-0");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 2 (1 pinned, 2 more archived)"), "{out}");
}

#[gpui_kit::test]
fn the_foot_counts_the_archived_a_press_lists_them_dimmed_and_unarchive_brings_one_back(cx: &mut TestAppContext) {
    let list = vec![past("foot-1", "Fix the loader", 60), past("foot-2", "Write the changelog", 120), past("foot-3", "Tune the build", 180)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    assert!(drawn(cx, handle, "session-hidden").is_empty(), "no foot while nothing is archived");
    assert!(!described(cx, &view).contains("sessions foot"), "{}", described(cx, &view));

    // One is archived: it leaves the list and the foot says how many there are, not which.
    click(cx, handle, "session-", "session-archive-1");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"]);
    assert_eq!(drawn(cx, handle, "session-hidden"), ["session-hidden"], "the foot is there");
    let out = described(cx, &view);
    assert!(out.contains("sessions foot: Archived (1)") && out.contains("sessions listed: 2 (0 pinned, 1 more archived)"), "{out}");
    assert!(line_of(&out, "Write the changelog").is_empty(), "it is not in the list: {out}");

    // A press on the foot lists them, where they were, and the foot says how to put them away again. It is a fold and not a filter.
    click(cx, handle, "session-hidden", "session-hidden");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 3);
    let out = described(cx, &view);
    assert!(out.contains("sessions foot: Hide archived (1)") && out.contains("archived listed"), "{out}");
    assert!(line_of(&out, "Write the changelog").contains("archived"), "the row is marked archived in the list: {out}");
    assert!(!line_of(&out, "Fix the loader").contains("archived") && !line_of(&out, "Tune the build").contains("archived"), "{out}");

    // Its Archive button (lit: it is archived) takes it out of the fold; the foot is gone with nothing left to count.
    let ix = out.lines().filter(|line| line.starts_with("session ")).position(|line| line.contains("Write the changelog")).expect("the row is listed");
    // Its button stands where the first press was, and a press that comes at once there is the second of a double click (`row_buttons_held`):
    // the hand has gone to the foot and back, and rests for the hold, as a person's does.
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", &format!("session-archive-{ix}"));
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 3 (0 pinned, 0 more archived)"), "{out}");
    assert!(!line_of(&out, "Write the changelog").contains("archived"), "{out}");
    assert!(drawn(cx, handle, "session-hidden").is_empty(), "no foot while nothing is archived");
    assert!(mark_of(cx, &view, &list[1]).is_none(), "unarchiving leaves nothing of the mark");
}

#[gpui_kit::test]
fn an_archived_session_comes_back_into_the_list_with_its_mark_when_its_agent_works_on_it_again(cx: &mut TestAppContext) {
    let list = vec![past("back-1", "Fix the loader", 60), past("back-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    // The pointer is on the row first, as a hand's is before it presses a button of the row.
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"]);
    assert!(drawn(cx, handle, "session-back-").is_empty());
    let stamp = mark_of(cx, &view, &list[0]).expect("it is archived").hidden_at;

    // Its agent wrote to the session a moment after it was put away: the file says a later time, and the row is in the list again.
    let mut worked_on = list.clone();
    worked_on[0].at = SystemTime::UNIX_EPOCH + Duration::from_millis(stamp + 1);
    read_again(cx, &view, worked_on.clone());
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"], "the session is back in the list");
    assert_eq!(drawn(cx, handle, "session-back-"), ["session-back-0"], "and says so where the time is");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 2 (0 pinned, 0 more archived)"), "a session that is back is not counted by the foot: {out}");
    assert!(line_of(&out, "Fix the loader").contains("back"), "{out}");
    assert!(drawn(cx, handle, "session-hidden").is_empty(), "nothing is left to fold");
    // The mark stays until it is opened or archived again.
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden));

    // Opened, it is taken up again: no mark at all (opening goes through `resume_session` and `resume_asked`, which say this).
    cx.update(|cx| view.update(cx, |ws, cx| ws.session_taken_up(&key(&list[0]), cx)));
    let after = spots(cx, handle, "session-");
    assert!(!after.keys().any(|name| name.starts_with("session-back-")), "no mark on a session that was opened: {:?}", after.keys().collect::<Vec<_>>());
    assert!(mark_of(cx, &view, &list[0]).is_none(), "nothing is left of what was done to it");
    assert!(!line_of(&described(cx, &view), "Fix the loader").contains("back"));

    // Archived again from its row, it is put away from that moment on: it stays away until its agent writes to it once more.
    std::thread::sleep(Duration::from_millis(5));
    // The same spot as the first press: a press that comes at once is the second of a double click and is not meant (`row_buttons_held`),
    // so the hand rests for the hold first, as a person's does.
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click(cx, handle, "session-", "session-archive-0");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 1 (0 pinned, 1 more archived)"), "archived again, it is out: {out}");
}

#[gpui_kit::test]
fn a_session_whose_folder_is_gone_is_not_opened_and_so_is_not_taken_out_of_the_fold(cx: &mut TestAppContext) {
    // `resume_session` is where every way of opening a session ends (a click, a key, a line of the menu). A session whose folder
    // is not there any more is not opened, and so is not taken out of the fold either.
    let list = vec![past("gone-1", "Fix the loader", 60)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.resume_session(&list[0], false, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "it is still archived: the folder it was in is not there");
}

#[gpui_kit::test]
fn the_title_is_left_its_least_at_every_width_and_the_buttons_that_do_not_fit_are_not_drawn(cx: &mut TestAppContext) {
    let long = "Refactor the parser so it keeps going after an error in the middle of a file";
    let list = vec![past("least-1", long, 60), past("least-2", long, 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    // The older session is pinned: the list is the pinned row and, under it, the other. A pinned row has a pin before its title.
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key(&list[1]), cx)));
    let all = ["session-archive-", "session-pin-", "session-chat-", "session-menu-"];
    let (archive, pin, menu) = (all[0], all[1], all[3]);
    // The narrowest panel is 180, the one that begins is 244: what each width has, pinned or not. The thread is never one of them.
    for (width, pinned, unpinned) in [
        (180.0, vec![archive, menu], vec![archive, menu]),
        (200.0, vec![archive, menu], vec![archive, pin, menu]),
        (216.0, vec![archive, pin, menu], vec![archive, pin, menu]),
        (244.0, vec![archive, pin, menu], vec![archive, pin, menu]),
        (340.0, vec![archive, pin, menu], vec![archive, pin, menu]),
    ] {
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                ws.files.sessions.width = Some(width);
                cx.notify();
            })
        });
        settle(cx, handle);
        for (row, wanted, lead) in [(0usize, &pinned, controls::ICON_SMALL + design::XS), (1, &unpinned, 0.0)] {
            let at = spots(cx, handle, "session-");
            let panel = at[&format!("session-row-{row}")][2] + 2.0 * calm::LIST_EDGE;
            let rest = at[&format!("session-title-{row}")][2];
            point_at(cx, handle, &format!("session-earlier-{row}"));
            let at = spots(cx, handle, "session-");
            let pointed = at[&format!("session-title-{row}")][2];
            let drawn_here: Vec<&str> = all.iter().copied().filter(|button| at.contains_key(&format!("{button}{row}"))).collect();
            assert_eq!(&drawn_here, wanted, "{width} wide (panel {panel}), row {row}: the buttons that are drawn");
            for button in wanted {
                let name = format!("{button}{row}");
                assert!(at[&name][2] >= controls::HIT && at[&name][3] >= controls::HIT, "{width} wide: {name} is under 24 points");
            }
            // the cover (build4_left_sidebar): the title keeps the room it has at rest, pointed at or not, and the buttons lie over its end as
            // one piece. What stays in view of the title is what lies before the fade that begins the piece: the room that the slot as wide
            // as the buttons would have left it, the number that the grown slot of the old panel gave.
            let at_rest = calm::title_room(panel, calm::SLOT, lead);
            assert!((rest - at_rest).abs() < 0.5, "{width} wide (panel {panel}), row {row}: at rest the title has {rest}, the rule says {at_rest}");
            assert!((pointed - rest).abs() < 0.5, "{width} wide (panel {panel}), row {row}: the title has {pointed} pointed at and {rest} at rest: it gives way");
            let (title_left, cover_left) = (at[&format!("session-title-{row}")][0], at[&format!("session-cover-{row}")][0]);
            let in_view = cover_left - calm::COVER_FADE - title_left;
            let by_rule = calm::title_room(panel, session_buttons::pointed_slot(calm::SLOT, wanted.len()), lead);
            assert!((in_view - by_rule).abs() < 0.5, "{width} wide (panel {panel}), row {row}: {in_view} of the title is in view of the cover, the rule says {by_rule}");
            assert!(
                in_view >= session_buttons::TITLE_LEAST.min(at_rest) - 0.5,
                "{width} wide (panel {panel}), row {row}: {in_view} points of the title are in view beside {} buttons (at rest it has {at_rest})",
                wanted.len()
            );
            // In letters: what the person reads of a pointed row at the narrowest panel, with a pin before the title and with none.
            let letters = letters_in(cx, handle, long, in_view);
            assert!(letters >= LETTERS_LEAST, "{width} wide, row {row}: {letters} letters of the title are read in {in_view} points");
        }
    }
}

#[gpui_kit::test]
fn a_running_row_has_no_archive_or_pin_button(cx: &mut TestAppContext) {
    // A Thread at work in a pane is a Running row of the panel, not a session of the list: nothing of Archive or Pin is put on it, and
    // with no session in the list, a button of either kind would be the Running row's.
    let (_guard, handle, view) = panel(cx, 244.0, Vec::new());
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.cwd = Some(PathBuf::from(ROOT));
            terminal.status = Some(crate::wire::PaneStatus {
                state: crate::wire::AgentState::Working,
                message: Some("Writing src/lib.rs".into()),
                serial: 1,
                task: Some("Fix the loader".into()),
                activity: None,
                agent: Some("Claude".into()),
                subagents: Vec::new(),
                session: Some("running-1".into()),
                doing: None,
            });
        });
        view.update(cx, |_, cx| cx.notify());
    });
    let names = drawn(cx, handle, "session-");
    assert!(names.iter().any(|name| name.starts_with("session-running-")), "the Thread at work is a Running row: {names:?}");
    assert!(
        !names.iter().any(|name| name.starts_with("session-archive-") || name.starts_with("session-pin-")),
        "a Running row is never archived or pinned from the list: {names:?}"
    );
}

#[gpui_kit::test]
fn the_menu_of_a_row_has_a_pin_line_and_an_archive_line_and_the_archive_line_archives(cx: &mut TestAppContext) {
    let list = vec![past("menu-1", "Fix the loader", 60), past("menu-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    click(cx, handle, "session-", "session-menu-0");
    cx.executor().run_until_parked();
    let lines = drawn(cx, handle, "session-menu-");
    for line in ["session-menu-pin", "session-menu-hide"] {
        assert!(lines.iter().any(|name| name == line), "{line} is not in the menu of the row (the probe key `hide` is the one the Archive line always had): {lines:?}");
    }
    click(cx, handle, "session-menu-", "session-menu-hide");
    cx.executor().run_until_parked();
    let mark = mark_of(cx, &view, &list[0]);
    assert!(mark.is_some_and(|mark| mark.hidden && mark.hidden_at > 0), "the line archived the session of the row");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "and the row left the list");
}

#[gpui_kit::test]
fn a_row_shows_two_buttons_on_hover_archive_and_pin_and_then_the_dots_and_nothing_at_rest(cx: &mut TestAppContext) {
    let list = vec![past("two-1", "Fix the loader", 60), past("two-2", "Write the changelog", 120)];
    let (_guard, handle, _view) = panel(cx, 244.0, list);
    settle(cx, handle);
    let named = |at: &std::collections::BTreeMap<String, [f32; 4]>, row: usize| -> Vec<String> {
        ["archive", "pin", "chat", "menu"].iter().map(|kind| format!("session-{kind}-{row}")).filter(|name| at.contains_key(name)).collect()
    };
    point_at(cx, handle, "session-earlier-1");
    let at = spots(cx, handle, "session-");
    assert_eq!(named(&at, 1), ["session-archive-1", "session-pin-1", "session-menu-1"], "two buttons and the dots, and no thread button");
    for name in named(&at, 1) {
        assert!(at[&name][2] >= controls::HIT && at[&name][3] >= controls::HIT, "{name} is under 24 points");
    }
    let (archive, pin, menu) = (at["session-archive-1"], at["session-pin-1"], at["session-menu-1"]);
    assert!(archive[0] + archive[2] <= pin[0] && pin[0] + pin[2] <= menu[0], "Archive, Pin, the dots, from the left, and no two over each other");
    // The pointer is taken off the panel: the row is as it was, with its time where the buttons stood.
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(900.0), gpui_kit::px(400.0));
        window.dispatch_event(MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let at = spots(cx, handle, "session-");
    let rest = at["session-title-1"][2];
    assert!((rest - calm::title_room(244.0, calm::SLOT, 0.0)).abs() < 0.5, "at rest the title has what the slot of the time leaves it: {rest}");
}

#[gpui_kit::test]
fn open_as_thread_is_a_line_of_the_menu_in_its_own_words_and_it_goes_to_the_session(cx: &mut TestAppContext) {
    let list = vec![past("thread-1", "Fix the loader", 60)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(text) = event {
                told.borrow_mut().push(text.clone());
            }
        })
        .detach();
    });
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    assert!(!spots(cx, handle, "session-").contains_key("session-chat-0"), "the row has no thread button");

    // The dots open the menu, and the line is there, in the words the button's tip had.
    click(cx, handle, "session-", "session-menu-0");
    cx.executor().run_until_parked();
    let lines = drawn(cx, handle, "session-menu-");
    // Thread has its capital (fix6_thread_capital).
    assert!(lines.iter().any(|name| name == "session-menu-chat"), "Open as Thread is not in the menu of the row: {lines:?}");
    let words = menu_lines(true, true, true, false, false, false).into_iter().find(|line| line.1 == "chat").map(|line| line.0);
    assert_eq!(words, Some("Open as Thread"));

    // The line goes to the session as a thread. The folder of this one is not there, so it is not opened and the window says so: the
    // line got to `resume_session`, where every way of opening a session ends.
    click(cx, handle, "session-menu-", "session-menu-chat");
    cx.executor().run_until_parked();
    assert!(told.borrow().iter().any(|text| text.contains("is not there any more")), "the line did not go to the session: {:?}", told.borrow());
}

#[gpui_kit::test]
fn a_title_that_fits_the_room_of_the_pointed_row_is_not_cut_at_the_width_the_panel_begins_at(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, vec![past("fits-1", "x", 60)]);
    // The longest title of these words that is 96 points wide or less: more than the 72 that four buttons left, less than the 100 that two
    // and the dots leave.
    let (title, text) = cx
        .update_window(handle, |_, window, _| {
            let width = |text: &str| calm::text_width(window, text, 13.0, gpui_kit::FontWeight::MEDIUM);
            let sentence = "Fix the flaky retry test in the loader now";
            let mut title = String::new();
            for (at, letter) in sentence.char_indices() {
                if width(&sentence[..at + letter.len_utf8()]) > 96.0 {
                    break;
                }
                title = sentence[..at + letter.len_utf8()].trim_end().to_string();
            }
            let text = width(&title);
            (title, text)
        })
        .expect("the window is open");
    assert!(text > 72.0 && text <= 96.0, "{title:?} is {text} points");
    read_again(cx, &view, vec![past("fits-1", &title, 60)]);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let at = spots(cx, handle, "session-");
    let pointed = at["session-title-0"][2];
    assert!(pointed >= text, "the title {title:?} needs {text} points and the pointed row leaves it {pointed}: it would be cut");
    assert!((pointed - text).abs() < 1.0, "a title that fits is as wide as its text ({text}) and not as wide as the room: {pointed}");
    // the cover (build4_left_sidebar): the buttons lie over the end of the title's room and not over the words of a title that fits it:
    // the fade of the cover begins after the last of its letters.
    let (title_left, cover_left) = (at["session-title-0"][0], at["session-cover-0"][0]);
    assert!(cover_left - calm::COVER_FADE >= title_left + text - 0.5, "the fade of the cover begins at {} and the title {title:?} ends at {}", cover_left - calm::COVER_FADE, title_left + text);
    assert!(
        !described(cx, &view).contains("session 0:") || line_of(&described(cx, &view), &title).contains(&title),
        "the title is said whole: {}",
        described(cx, &view)
    );
}

#[gpui_kit::test]
fn the_middle_of_a_pointed_row_is_never_a_button_at_any_width_so_a_click_there_goes_back_to_the_session(cx: &mut TestAppContext) {
    // The scripts press a row where `ctl session-earlier-N` does: the middle of its box, after the pointer came on it.
    let long = "Refactor the parser so it keeps going after an error in the middle of a file";
    let list = vec![past("middle-1", long, 60), past("middle-2", long, 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.toggle_session_pin(&key(&list[1]), cx)));
    let mut widths: Vec<f32> = (180..=340).step_by(4).map(|width| width as f32).collect();
    widths.extend([199.0, 200.0, 215.0, 216.0, 243.0, 244.0, 245.0]);
    for width in widths {
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                ws.files.sessions.width = Some(width);
                cx.notify();
            })
        });
        settle(cx, handle);
        for row in 0..2 {
            point_at(cx, handle, &format!("session-earlier-{row}"));
            let at = spots(cx, handle, "session-");
            let [x, y, w, h] = at[&format!("session-earlier-{row}")];
            let (middle_x, middle_y) = (x + w / 2.0, y + h / 2.0);
            for kind in ["archive", "pin", "chat", "menu"] {
                let Some(button) = at.get(&format!("session-{kind}-{row}")) else { continue };
                let inside = middle_x >= button[0] && middle_x < button[0] + button[2] && middle_y >= button[1] && middle_y < button[1] + button[3];
                assert!(!inside, "{width} wide, row {row}: the middle of the row ({middle_x}, {middle_y}) is on its {kind} button {button:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn seeded_panel_rows_stay_fresh_past_twenty_seconds_of_wall_clock_and_start_no_disk_read(cx: &mut TestAppContext) {
    let list = vec![past("seeded-1", "Fix the loader", 60), past("seeded-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let now = Instant::now();
    view.read_with(cx, |ws, _| {
        let card = &ws.files.card;
        assert!(card.reading.is_none(), "a seeded test panel must not spawn a background disk read of its earlier sessions");
        assert!(card.hearing.is_none(), "a seeded test panel must not spawn a background agent session check");
        // MENDED by build280_subscriptions_place: the third read that stood here (`spending`, the token scan of the Usage foot) is gone with the foot; the Subscriptions page reads it when it is opened.
        assert!(
            card.earlier.as_ref().is_some_and(|earlier| earlier.at > now + Duration::from_secs(1800)),
            "seeded earlier rows stay fresh past EARLIER_FOR (20 s) under gate load"
        );
        assert!(
            card.heard.as_ref().is_some_and(|heard| heard.at > now + Duration::from_secs(1800)),
            "seeded heard state stays fresh past HEARD_FOR (20 s) under gate load"
        );
        assert!(
            card.marks_at.is_some_and(|at| at > now + Duration::from_secs(1800)),
            "seeded marks timestamp stays fresh past MARKS_FOR (3 s) under gate load"
        );
    });
}

