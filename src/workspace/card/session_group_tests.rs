//! The group `Earlier` as way C has it (`design61_sessions_one_column`, his A900b, A902 and A904): the list of tabs is ONE list and its last group is the ONE door to the
//! sessions, which GROWS IN PLACE. Open, it shows under its word the body of the Sessions panel (the filter and its funnel, the older sessions, and at their end `Show N more`)
//! and no card stands beside the column; shut, it is one heading with the count behind it. It has NO group `Running` (the sessions that run and that no pane of this window holds
//! are left out of its rows while they run, and are ordinary rows once they stop), no row of the other place and no `Archived (N)`: the funnel holds the two places and the switch
//! `Show archived`. The keys step back one at a time, and a narrow column gives the well of the filter less room and never cuts the funnel. `list_earlier_tests` has the rest of
//! the group, and what way C mended in it.

use super::list_earlier_tests::{column, described, filter_has_the_keyboard, keyboard_in_the_pane, press, rows, sessions_of, sessions_open, stop, window_at};
use super::session_archive_tests::{described as panel_says, settle, ROOT};
use super::super::running_group::{since_words, Found};
use super::*;
use crate::config::TabsLayout;
use crate::sessions::{Known, Product, Running};
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::{Entity, TestAppContext};

/// A session of Claude Code that runs now in the folder of the project, as the pid file of the agent says.
fn running_session(id: &str, title: &str) -> Running {
    let now = sessions::wall_now();
    Running { product: Product::Claude, id: id.into(), folder: PathBuf::from(ROOT), title: title.into(), since: Some(now - Duration::from_secs(120)), at: now, known: Known::Pid, file: None, doing: None }
}

/// What the readers are said to have found for the project, believed for the next few seconds. No test has the homes of an agent, so no reader answers over it.
fn plant(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<Running>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let now = sessions::wall_now();
            let words = list.iter().map(|one| since_words(now, one.since)).collect();
            ws.files.card.running.found = Some(Found { root: PathBuf::from(ROOT), all: false, list, words, at: Instant::now() });
            cx.notify();
        })
    });
}

/// Whether the box `inner` lies inside the box `outer`, in x and y, within half a point.
fn within(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

// ---- the group grows in place -------------------------------------------------------------------------------------------------------------

/// s1, the whole of it: shut, the group is the one heading with the count (`Earlier 20`); open, the filter with its funnel, the older sessions and `Show 8 more` are in the
/// column of the list, inside the body that stands under the word, and nothing stands beside the column: no card at the left, no group `Running`, no row of the other place and no
/// foot of the archived ones.
#[gpui_kit::test]
fn the_open_group_grows_in_place_with_no_card_beside_the_column_and_shut_it_is_one_heading_with_its_count(cx: &mut TestAppContext) {
    // Twenty sessions: twelve are listed at first and the other eight are behind `Show 8 more`.
    let (_guard, handle, view) = column(cx, false, sessions_of("grow", 20));
    settle(cx, handle);
    let shut = spots(cx, handle, "");
    assert_eq!(rows(cx, handle), ["side-earlier-head"], "shut, the group is one heading");
    assert!(shut.contains_key("side-earlier-count"), "and it says how many sessions are behind it: {:?}", shut.keys().collect::<Vec<_>>());
    for gone in ["session-filter", "sessions-filter", "session-more", "side-earlier-body"] {
        assert!(!shut.contains_key(gone), "{gone} is not drawn while the group is shut");
    }
    assert!(view.read_with(cx, |ws, _| ws.describe_panels()).contains("sessions closed"));
    // A press on the word opens it where it stands.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    let all = spots(cx, handle, "");
    let (side, body) = (all["side-list"], all["side-earlier-body"]);
    for name in ["session-filter", "sessions-filter", "session-earlier-0", "session-earlier-11", "session-more"] {
        let one = all.get(name).copied().unwrap_or_else(|| panic!("{name} is drawn in the open group: {:?}", all.keys().collect::<Vec<_>>()));
        assert!(within(one, [side[0], body[1], side[2], body[3]]), "{name} is in the column and in the body: {side:?} {body:?} {one:?}");
    }
    assert!(!all.contains_key("session-earlier-12"), "twelve rows and `Show 8 more` under them, as the panel lists");
    assert!(all.contains_key("side-earlier-count"), "the heading still says how many there are");
    // MENDED to the new fact (his A1028, rule 8): the head of the panel ends in `sessions-close` where the plus (`session-new`) stood, so it is the cross that is not drawn with the panel.
    for gone in ["sessions-project", "sessions-close", "session-scope", "session-hidden"] {
        assert!(!all.contains_key(gone), "{gone} is not drawn: no panel beside the column, no row of the other place, no foot of the archived ones");
    }
    assert!(all.keys().all(|name| !name.starts_with("sessions-running")), "no group `Running` is drawn: {:?}", all.keys().collect::<Vec<_>>());
    let panels = view.read_with(cx, |ws, _| ws.describe_panels());
    assert!(panels.contains("sessions in the list") && !panels.contains(" wide"), "no card has a width beside the panes: {panels}");
}

/// s4: a window that was left with the Sessions open simply has the group open where the list of tabs is, and the panel where there is none, and the clock sign of the bar is
/// there only with the strip (one door for the sessions, and no card beside the column at 800 points either). MENDED to the new fact (`build_horizontal_sessions_door`, his A983c,
/// rule 8): `build311_horizontal_project_chip` had drawn the clock nowhere, and the strip has it again.
#[gpui_kit::test]
fn a_window_left_with_the_sessions_open_has_the_group_open_in_a_list_and_the_panel_and_the_clock_in_a_strip(cx: &mut TestAppContext) {
    for (layout, width, in_list) in [(TabsLayout::Vertical, 1280.0, true), (TabsLayout::Vertical, 800.0, true), (TabsLayout::Horizontal, 1280.0, false)] {
        let (_guard, handle, view) = window_at(cx, width, layout, true, 3, sessions_of("left", 3));
        settle(cx, handle);
        let all = spots(cx, handle, "");
        let panels = view.read_with(cx, |ws, _| ws.describe_panels());
        assert_eq!(all.contains_key("side-earlier-body"), in_list, "{layout:?} at {width}: the group is the body of the list, or there is none: {:?}", all.keys().collect::<Vec<_>>());
        assert_eq!(all.contains_key("sessions-project"), !in_list, "{layout:?} at {width}: the panel stands beside the panes only with the strip: {panels}");
        assert_eq!(all.contains_key("sessions"), !in_list, "{layout:?} at {width}: the clock sign is the strip's: {:?}", all.keys().collect::<Vec<_>>());
        assert_eq!(panels.contains("sessions in the list"), in_list, "{layout:?} at {width}: {panels}");
    }
}

#[test]
fn the_row_that_lists_the_rest_says_show_n_more_in_the_group_and_keeps_the_panels_words() {
    assert_eq!(more_words(8, true), "Show 8 more");
    assert_eq!(more_words(8, false), "More sessions (8)", "the panel keeps its words");
}

/// `Show 2 more` lists the rest where it stands, in the list, and the row that goes back, `Show fewer`, takes its place.
#[gpui_kit::test]
fn show_n_more_lists_the_rest_in_place_and_show_fewer_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = column(cx, true, sessions_of("page", 14));
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 12, "the word and twelve sessions");
    assert!(spots(cx, handle, "session-").contains_key("session-more"), "with `Show 2 more` under them");
    click(cx, handle, "session-", "session-more");
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 14, "the rest is listed in place");
    let all = spots(cx, handle, "session-");
    assert!(all.contains_key("session-fewer") && !all.contains_key("session-more"), "and the way back takes the place of the row: {:?}", all.keys().collect::<Vec<_>>());
    click(cx, handle, "session-", "session-fewer");
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 12, "`Show fewer` goes back to the first twelve");
}

// ---- no group Running ---------------------------------------------------------------------------------------------------------------------

/// A session that runs in another terminal and that no pane of this window holds is no row of the open group while it runs, no group `Running` is drawn for it, and a script is
/// told of none; it is an ordinary row again once it stops. The word counts the rows the body lists.
#[gpui_kit::test]
fn a_session_that_runs_and_no_pane_holds_is_no_row_of_the_open_group_and_no_group_running_is_drawn(cx: &mut TestAppContext) {
    let list = sessions_of("run", 4);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 4, "four sessions are rows");
    plant(cx, &view, vec![running_session(&list[1].id, "Second")]);
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).running_ids(Path::new(ROOT), cx)), [list[1].id.clone()], "what runs is read for the open group");
    assert_eq!(rows(cx, handle).len(), 1 + 3, "and its session is left out of the rows while it runs");
    assert!(!panel_says(cx, &view).contains("Session run 1"), "{}", panel_says(cx, &view));
    let all = spots(cx, handle, "");
    assert!(all.keys().all(|name| !name.starts_with("sessions-running")), "no group `Running` is drawn: {:?}", all.keys().collect::<Vec<_>>());
    assert!(described(cx, &view).contains("earlier: open | 3 sessions"), "the word counts the rows the body lists: {}", described(cx, &view));
    let told = cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).running_describe(Path::new(ROOT), &mut out, cx);
        out
    });
    assert!(told.is_empty(), "a script is told of no group: {told}");
    // It stops: the readers say so, and its row is back.
    plant(cx, &view, Vec::new());
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 1 + 4, "an ordinary row once it stops");
    assert!(described(cx, &view).contains("earlier: open | 4 sessions"), "{}", described(cx, &view));
}

// ---- the funnel ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_funnels_switch_is_there_where_some_are_archived_or_it_is_on_and_only_in_the_group() {
    let place = |every, word, on| Funnel::Place { every, word, on };
    let project = Some(("This project", false));
    let lines = |archived, on| funnel_lines_in_list(project, Vec::new(), false, archived, on);
    // Some are archived: the two places, then the switch.
    assert_eq!(lines(Some(3), false), [place(false, "This project", true), place(true, "All folders", false), Funnel::Archived { count: 3, on: false }]);
    // None are and the switch is off: no line. On, the line stays, so that it can be turned off.
    assert_eq!(lines(Some(0), false), [place(false, "This project", true), place(true, "All folders", false)]);
    assert_eq!(lines(Some(0), true).last(), Some(&Funnel::Archived { count: 0, on: true }));
    // The panel has the fold at its foot: no line of the funnel's, whatever the switch says.
    assert_eq!(lines(None, true), lines(None, false));
    assert!(lines(None, true).iter().all(|line| !matches!(line, Funnel::Archived { .. })));
    // On another computer there are no places: the switch alone is a funnel.
    assert_eq!(funnel_lines_in_list(None, Vec::new(), false, Some(2), false), [Funnel::Archived { count: 2, on: false }]);
}

/// s4: a narrow column gives the well of the filter less room and cuts the funnel last: the funnel is as wide at every width and inside the column, the well ends before it.
#[gpui_kit::test]
fn a_narrow_column_gives_the_well_less_room_and_keeps_the_funnel_whole(cx: &mut TestAppContext) {
    let mut sizes = Vec::new();
    for width in [crate::sidebar::LEAST, crate::sidebar::WIDTH, 320.0] {
        let (_guard, handle, view) = column(cx, true, sessions_of("narrow", 3));
        cx.update(|cx| view.update(cx, |ws, cx| { ws.sidebar.width = Some(width); cx.notify(); }));
        settle(cx, handle);
        let all = spots(cx, handle, "");
        let (side, well, funnel) = (all["side-list"], all["session-filter"], all["sessions-filter"]);
        assert!(within(funnel, [side[0], funnel[1], side[2], funnel[3]]), "the funnel is inside the column at {width}: {side:?} {funnel:?}");
        assert!(well[2] > 40.0 && well[0] + well[2] <= funnel[0] + 0.5, "the well has room and ends before the funnel at {width}: {well:?} {funnel:?}");
        sizes.push((funnel[2], well[2]));
    }
    assert!(sizes.windows(2).all(|pair| (pair[0].0 - pair[1].0).abs() < 0.5), "the funnel is as wide at every width: {sizes:?}");
    assert!(sizes[0].1 < sizes[1].1 && sizes[1].1 < sizes[2].1, "the well is what gives way: {sizes:?}");
}

// ---- the keys -----------------------------------------------------------------------------------------------------------------------------

/// s3: ⌥⌘S opens the group and puts the keyboard in the filter; Escape there gives it back to the word of the group and what was typed stays; a second Escape folds the group and
/// the keyboard stays on the word; a third gives it to the pane.
#[gpui_kit::test]
fn escape_steps_back_one_at_a_time_from_the_filter_to_the_word_then_folds_the_group_then_gives_the_pane_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("steps", 6));
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    press(cx, handle, "cmd-alt-s");
    settle(cx, handle);
    assert!(sessions_open(cx, &view) && filter_has_the_keyboard(cx, handle, &view), "the command opened the group and put the keyboard in its filter");
    // Something is typed there.
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the group has its filter");
        field.update(cx, |field, cx| field.preset("steps 2", window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
    // The first Escape: the keyboard goes to the word of the group, and the words stay.
    press(cx, handle, "escape");
    assert!(!filter_has_the_keyboard(cx, handle, &view), "the keyboard left the filter");
    assert_eq!(stop(cx, handle).as_deref(), Some("side-earlier-head"), "the word of the group is the stop of the list that has it");
    assert_eq!(cx.update(|cx| view.read(cx).areas.earlier()), Some(0), "with the word of the group picked");
    assert!(sessions_open(cx, &view), "the group is still open");
    assert_eq!(cx.update(|cx| view.read(cx).session_query(cx)), "steps 2", "and what was typed stays");
    // The second folds the group, and the keyboard stays on its word.
    press(cx, handle, "escape");
    assert!(!sessions_open(cx, &view), "the second Escape folded the group");
    assert_eq!(stop(cx, handle).as_deref(), Some("side-earlier-head"), "the keyboard stays on the word, in the list");
    assert_eq!(cx.update(|cx| view.read(cx).areas.earlier()), Some(0), "on the word");
    // The third gives it to the pane.
    press(cx, handle, "escape");
    assert_ne!(stop(cx, handle).as_deref(), Some("side-earlier-head"), "the third Escape gave the keyboard to the pane");
    assert_eq!(cx.update(|cx| view.read(cx).areas.earlier()), None);
}
