//! What a hand meets on a row of the Sessions panel, through the real input path (the third audit's S3-10, S3-11, S3-13, S3-14, S3-15, S3-18
//! and S3-19): where the tip of a button stands, the press that comes with the pointer onto the row, the tip that is open on a line that says
//! something else a moment later, the word of the mark of a session that came back, the words of the fold and of the row's tip.

use super::session_archive_tests::{ROOT, described, key, mark_of, panel, past, point_at, read_again, settle};
use super::*;
use crate::workspace::popover_kit::{click, click_at, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, FontWeight, TestAppContext};

/// The pointer on a place, and the frame after that.
fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The tooltip that comes up when the pointer rests where `at` says, as a hand rests: past the half second that GPUI keeps before it builds
/// a tooltip, and past the time of the window's own clock of motion. Gives its box when one is up. The pointer stays where it is.
pub(super) fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) -> Option<[f32; 4]> {
    point_to(cx, handle, at);
    let time = Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::drawn_of("tooltip").map(|(x, y, w, h, ..)| [x, y, w, h])
    })
    .expect("the window is open")
}

/// The clear space between two boxes (left, top, width, height): along the axis on which they do not meet, nothing when they overlap.
fn gap_between(a: [f32; 4], b: [f32; 4]) -> f32 {
    let along = |a0: f32, a1: f32, b0: f32, b1: f32| (a0 - b1).max(b0 - a1).max(0.0);
    along(a[0], a[0] + a[2], b[0], b[0] + b[2]).max(along(a[1], a[1] + a[3], b[1], b[1] + b[3]))
}

#[gpui_kit::test]
fn the_tip_of_a_button_of_a_row_stands_eight_points_from_the_button_and_not_beside_the_next_row(cx: &mut TestAppContext) {
    let list = vec![past("tip-1", "Fix the loader", 60), past("tip-2", "Write the changelog", 120), past("tip-3", "Tune the build", 180)];
    let (_guard, handle, _view) = panel(cx, 244.0, list);
    settle(cx, handle);
    for name in ["session-archive-0", "session-pin-0", "session-menu-0"] {
        point_at(cx, handle, "session-earlier-0");
        let button = spots(cx, handle, "session-")[name];
        let centre = (button[0] + button[2] / 2.0, button[1] + button[3] / 2.0);
        let tip = rest_on(cx, handle, centre).unwrap_or_else(|| panic!("{name}: the tip comes up when the hand rests on the button"));
        let gap = gap_between(button, tip);
        assert!(
            (gap - crate::widgets::TIP_BESIDE).abs() <= 1.0,
            "{name}: the tip stands {gap} points from its button, the one distance of every icon button is {}: the button is {button:?} and the tip {tip:?}",
            crate::widgets::TIP_BESIDE
        );
        point_to(cx, handle, (600.0, 400.0));
        cx.run_until_parked();
    }
}

/// The row that the pointer has just come onto, as the frames of a test build are slower than the arrival is long: the time of its arrival
/// is put an hour on, and what is checked is the rule and not the speed of the machine.
fn just_arrived(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    view.read_with(cx, |ws, _| {
        let (ix, _) = ws.files.card.arrived.get().expect("the pointer came onto a row");
        ws.files.card.arrived.set(Some((ix, crate::widgets::now() + Duration::from_secs(3600))));
    });
}

#[test]
fn a_press_that_comes_with_the_pointer_is_for_the_row_and_one_that_waited_is_for_the_button() {
    let soon = Duration::from_millis(60);
    assert!(session_buttons::meant_for_the_row(soon, false), "the hand is on its way to the row when the buttons come up");
    assert!(!session_buttons::meant_for_the_row(session_buttons::ARRIVAL, false), "a hand that waited has seen the buttons");
    assert!(!session_buttons::meant_for_the_row(soon, true), "a script's press is always for what it names");
}

#[gpui_kit::test]
fn a_click_where_the_time_was_as_the_pointer_arrives_opens_the_row_and_one_that_waited_opens_the_menu(cx: &mut TestAppContext) {
    let list = vec![past("arrive-1", "Fix the loader", 60), past("arrive-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let (x, y) = crate::probe::centre("session-menu-0").expect("the dots of the pointed row are drawn where the time was");

    // The hand came to the row a moment ago and presses where the time was, which is where the dots are: it means the row.
    just_arrived(cx, &view);
    click_at(cx, handle, x, y);
    assert!(!view.read_with(cx, |ws, _| ws.files.card.has_menu()), "the press was the hand on its way to the row, and opened the menu");
    assert!(view.read_with(cx, |ws, _| ws.files.card.pending.is_some()), "the row took the press: it goes back to its session after the wait for a second click");

    // A hand that has rested on the row has seen the dots, and its press is for them.
    crate::widgets::advance_clock(Duration::from_secs(3600) + session_buttons::ARRIVAL + Duration::from_millis(50));
    click_at(cx, handle, x, y);
    assert!(view.read_with(cx, |ws, _| ws.files.card.has_menu()), "the press of a hand that waited opens the menu");
}

#[gpui_kit::test]
fn the_buttons_of_another_row_do_not_take_the_arrival_of_this_one(cx: &mut TestAppContext) {
    let list = vec![past("other-1", "Fix the loader", 60), past("other-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    // The pointer came onto the second row just now, and the first row is the one whose button is pressed (the hand moved on and a stale
    // arrival is not a reason to take a press away from a button).
    view.read_with(cx, |ws, _| ws.files.card.arrived.set(Some((1, crate::widgets::now() + Duration::from_secs(3600)))));
    let (x, y) = crate::probe::centre("session-menu-0").expect("the dots of the pointed row are drawn");
    click_at(cx, handle, x, y);
    assert!(view.read_with(cx, |ws, _| ws.files.card.has_menu()), "the arrival at row 1 says nothing of a press on row 0");
}

#[gpui_kit::test]
fn a_tip_that_is_open_on_the_line_of_an_agent_is_closed_when_the_line_says_something_else(cx: &mut TestAppContext) {
    let list = vec![past("said-1", "Fix the loader", 60), past("said-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // Mended to the new fact of build164 s1: Claude Code and Codex keep files that are read and have no `Load` line any more, so the
            // line that waits for a press is one of a person's own agent that a package runner fetches.
            ws.candidates = vec![crate::agents::Agent {
                name: "Fetched".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".to_string(),
                listed: true,
                twin: None,
            }];
            ws.found = ["npx"].iter().map(|program| program.to_string()).collect();
            cx.notify();
        })
    });
    let line = spots(cx, handle, "session-")["session-ask-0"];
    let at = (line[0] + line[2] / 2.0, line[1] + line[3] / 2.0);
    assert!(rest_on(cx, handle, at).is_some(), "the line of an agent that is loaded when it is pressed has a tip, and it is open");

    // The agent did not tell: the line says so, and what the hand sees under the pointer is not the tip of the line that was there before.
    let name = view.read_with(cx, |ws, _| ws.card_askers().iter().find(|asker| asker.on_click).expect("an agent that is asked when pressed").name.clone());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.unsaid.insert((name, PathBuf::from(ROOT)), "it did not answer".to_string());
            cx.notify();
        })
    });
    let after = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            crate::probe::drawn_of("tooltip")
        })
        .expect("the window is open");
    assert!(after.is_none(), "the tip of the old line is still open on the new one: {after:?}");
}

#[gpui_kit::test]
fn a_session_that_came_back_says_its_state_in_a_word_that_has_its_room(cx: &mut TestAppContext) {
    let list = vec![past("word-1", "Fix the loader", 60), past("word-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    click(cx, handle, "session-", "session-archive-0");
    let stamp = mark_of(cx, &view, &list[0]).expect("it is archived").hidden_at;
    let mut worked_on = list.clone();
    worked_on[0].at = SystemTime::UNIX_EPOCH + Duration::from_millis(stamp + 1);
    read_again(cx, &view, worked_on);

    assert!(!BACK_WORD.eq_ignore_ascii_case("back"), "beside a list a word that says 'Back' reads as a button that goes back");
    let boxes = spots(cx, handle, "session-");
    let (mark, title, row) = (boxes["session-back-0"], boxes["session-title-0"], boxes["session-earlier-0"]);
    let word = cx.update_window(handle, |_, window, _| calm::text_width(window, BACK_WORD, 11.5, FontWeight::NORMAL)).expect("the window is open");
    assert!(mark[2] >= word + BACK_DOT, "the mark is its dot and its word whole: {mark:?} for a word {word} wide");
    assert!(mark[0] + mark[2] <= row[0] + row[2] + 0.5, "it stands inside its row: {mark:?} in {row:?}");
    assert!(title[0] + title[2] <= mark[0] + 0.5, "the title ends where the mark begins, so that the word is not laid over it: {title:?} and {mark:?}");
}

#[gpui_kit::test]
fn the_open_fold_has_no_paragraph_under_it_and_a_tip_shut_or_open(cx: &mut TestAppContext) {
    let list = vec![past("fold-1", "Fix the loader", 60), past("fold-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[1]), session_marks::Edit::Archive(true), cx)));
    spots(cx, handle, "session-");
    let row_height = calm::session_row_height();
    for open in [false, true] {
        if open {
            click(cx, handle, "session-", "session-hidden");
            assert!(described(cx, &view).contains("sessions foot: Hide archived (1)"), "the fold is open");
        }
        let boxes = spots(cx, handle, "session-");
        let fold = boxes["session-hidden"];
        // The last thing in the list is the fold's line and nothing under it: the open fold used to have its paragraph there.
        let last = view.read_with(cx, |ws, _| {
            let scroll = &ws.files.card.scroll_sessions;
            scroll.bounds_for_item(scroll.children_count() - 1).map(|bounds| f32::from(bounds.size.height))
        });
        let last = last.expect("the list has a last child with a box");
        assert!(last <= fold[3] + 1.0, "open: {open}: what stands at the foot of the list is {last} tall and its line is {} (a row is {row_height})", fold[3]);
        let tip = rest_on(cx, handle, (fold[0] + fold[2] / 2.0, fold[1] + fold[3] / 2.0));
        assert!(tip.is_some(), "open: {open}: the words that were a paragraph are the tip of the fold, shut or open");
        point_to(cx, handle, (600.0, 400.0));
        cx.run_until_parked();
    }
}

#[test]
fn the_row_of_every_folder_says_its_folder_first_and_the_other_rows_say_it_last() {
    let folder = "In ~/projects/alpha.";
    // A row that is not cut and is not back has no tip, except in the list of every folder, where the folder was what its end said.
    assert_eq!(row_tip(false, false, false, "Fix".into(), "", folder), None);
    assert_eq!(row_tip(false, false, true, "Fix".into(), "", folder), Some(("Fix".to_string(), folder.to_string())));
    // A title that is cut says itself whole, and under it what there is to tell: the folder at the end, or at the head in the list of all.
    assert_eq!(row_tip(false, true, false, "A long title".into(), "Recap.", folder), Some(("A long title".to_string(), "Recap. In ~/projects/alpha.".to_string())));
    assert_eq!(row_tip(false, true, true, "A long title".into(), "Recap.", folder), Some(("A long title".to_string(), "In ~/projects/alpha. Recap.".to_string())));
    assert_eq!(row_tip(false, true, true, "A long title".into(), "", folder), Some(("A long title".to_string(), folder.to_string())));
    // A session that came back says why, with its word first.
    let (label, hint) = row_tip(true, false, false, "Fix".into(), "", folder).expect("a session that is back has a tip");
    assert_eq!(label, BACK_WORD);
    assert!(hint.starts_with(BACK_WHY) && hint.ends_with(folder), "{hint}");
    let (label, hint) = row_tip(true, true, true, "A long title".into(), "Recap.", folder).expect("and a long one says its title whole");
    assert_eq!(label, "A long title");
    assert!(hint.starts_with(BACK_WORD) && hint.contains("In ~/projects/alpha. Recap."), "{hint}");
}

#[test]
fn the_button_of_a_session_that_is_put_away_has_the_box_with_the_arrow_out_of_it() {
    assert_eq!(archive_icon(false), assets::ARCHIVE);
    assert_eq!(archive_icon(true), assets::UNARCHIVE, "the pin of a pinned session is a filled one, and this button says 'on' by its own picture too");
    assert_ne!(archive_icon(true), archive_icon(false));
}
