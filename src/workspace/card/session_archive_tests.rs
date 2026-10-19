//! Archive and Pin on the rows of the Sessions panel, through the real input path: the buttons of a pointed row, the foot of the list
//! that counts what was archived, the mark of a session that came back, and what a title is left when the buttons stand in the slot.
//! The pure rules are with their code (`session_marks`, `session_buttons`, `arrange`); these say that the window does what they say.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, MouseMoveEvent, TestAppContext};

/// The letters of a title that a pointed row shows at least, at any width the panel can have, with a pin before the title or none:
/// five (the narrowest panel, a pinned row: "Refac..."), and seven where there is no pin. At the width the panel begins at it is six and
/// eight with four buttons.
const LETTERS_LEAST: usize = 5;

/// The folder the panel is of. It need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/sessions-archive-on-hover";

/// A session of Claude Code that was last at work `minutes` ago. Each test gives its sessions ids of its own: the marks file of a test
/// run is one for the whole process, and a mark that one test made must not be read by another.
fn past(id: &str, title: &str, minutes: u64) -> sessions::Past {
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

fn key(past: &sessions::Past) -> String {
    sessions::name_key(past.product, &past.id)
}

/// A window whose panel at the left is `width` points wide and lists `list` (newest first, as it is read).
fn panel(cx: &mut TestAppContext, width: f32, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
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
fn read_again(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<sessions::Past>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.set_test_earlier(PathBuf::from(ROOT), list);
            cx.notify();
        })
    });
}

/// The pointer on the middle of the row of this name, as a hand that moves over it puts it, and the frames after that: the slot of a
/// pointed row is as wide as its buttons by the layout of the frame that comes after the one that found the row pointed at.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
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
}

/// A panel that has opened and has the width it was given: what arrives (a panel opening) is drawn once, left to arrive, and drawn twice
/// more, as the hit lint does it.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    spots(cx, handle, "session-");
    crate::widgets::advance_clock(Duration::from_millis(600));
    for _ in 0..2 {
        spots(cx, handle, "session-");
    }
}

/// How many letters of `title` a box `room` points wide shows before its ellipsis, in the size and weight a title is set in.
fn letters_in(cx: &mut TestAppContext, handle: AnyWindowHandle, title: &str, room: f32) -> usize {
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
fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).sessions_describe(&mut out, cx);
        out
    })
}

/// The row of a session in the harness's words: the line that starts `session N:` and has its title.
fn line_of(described: &str, title: &str) -> String {
    described.lines().find(|line| line.starts_with("session ") && line.contains(title)).unwrap_or_default().to_string()
}

fn mark_of(cx: &mut TestAppContext, view: &Entity<Workspace>, past: &sessions::Past) -> Option<session_marks::Mark> {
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
    // A pointed row has its four buttons, in the order they stand, each 24 points.
    point_at(cx, handle, "session-earlier-2");
    let at = spots(cx, handle, "session-");
    let buttons = ["session-archive-2", "session-pin-2", "session-chat-2", "session-menu-2"];
    for name in buttons {
        assert!(at.contains_key(name), "{name} is not drawn in {:?}", at.keys().collect::<Vec<_>>());
        assert!(at[name][2] >= 24.0 && at[name][3] >= 24.0, "{name} is {} x {}: a button is 24 points", at[name][2], at[name][3]);
    }
    let order = buttons.map(|name| at[name][0]);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "Archive, Pin, the thread, the menu, from the left: {order:?}");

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
    click(cx, handle, "session-", "session-archive-0");
    let out = described(cx, &view);
    assert!(out.contains("sessions listed: 1 (0 pinned, 1 more archived)"), "archived again, it is out: {out}");
}

#[gpui_kit::test]
fn a_session_whose_folder_is_gone_is_not_opened_and_so_is_not_taken_out_of_the_fold(cx: &mut TestAppContext) {
    // `resume_session` is where every way of opening a session ends (a click, a key, the menu, the thread button). A session whose folder
    // is not there any more is not opened, and so is not taken out of the fold either.
    let list = vec![past("gone-1", "Fix the loader", 60)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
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
    // The narrowest panel is 180, the one that begins is 244: what each width has, pinned or not.
    for (width, pinned, unpinned) in [
        (180.0, vec![all[0], all[3]], vec![all[0], all[3]]),
        (200.0, vec![all[0], all[3]], vec![all[0], all[1], all[3]]),
        (244.0, all.to_vec(), all.to_vec()),
        (340.0, all.to_vec(), all.to_vec()),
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
            // What the title has: at rest what the slot leaves it, and pointed at what the slot leaves it as wide as its buttons.
            let at_rest = calm::title_room(panel, calm::SLOT, lead);
            assert!((rest - at_rest).abs() < 0.5, "{width} wide (panel {panel}), row {row}: at rest the title has {rest}, the rule says {at_rest}");
            let by_rule = calm::title_room(panel, session_buttons::pointed_slot(calm::SLOT, wanted.len()), lead);
            assert!((pointed - by_rule).abs() < 0.5, "{width} wide (panel {panel}), row {row}: the title has {pointed}, the slot that grew leaves {by_rule}");
            assert!(
                pointed >= session_buttons::TITLE_LEAST.min(at_rest) - 0.5,
                "{width} wide (panel {panel}), row {row}: the title has {pointed} points beside {} buttons (at rest it has {at_rest})",
                wanted.len()
            );
            // In letters: what the person reads of a pointed row at the narrowest panel, with a pin before the title and with none.
            let letters = letters_in(cx, handle, long, pointed);
            assert!(letters >= LETTERS_LEAST, "{width} wide, row {row}: {letters} letters of the title are read in {pointed} points");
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
