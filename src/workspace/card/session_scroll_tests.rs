//! Which rows of the earlier sessions are built while the list is scrolled. The list of the Sessions panel is ONE scroll area and the rows of
//! the agents at work stand over the earlier sessions in it: the rows that are seen must be built wherever the section begins (the third
//! audit's F3-8: a constant of 120 points for what stood over the section left a blank gap above the first earlier row once twelve
//! sessions were at work).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{drawn, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The folder the panel is of. It need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/sessions-scroll-at-the-join";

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

#[test]
fn a_measured_section_is_seen_where_it_is_in_the_list() {
    // Twelve rows of Running and their head stand over it: 418 points. The list is scrolled to 1,000, so the seen part of the section
    // begins 582 points down it, and the room built beyond it is the overscan on both sides.
    let (top, bottom) = seen_of_section(1000.0, 500.0, Some(418.0), 64.0);
    assert_eq!((top, bottom), (518.0, 1146.0));
    // The constant that the list used (120 points of Running, whatever stood there) began the build at 816 and left 298 points empty.
    assert!(top <= 1000.0 - 418.0, "what is seen begins at 582 and the build begins before it");
    assert!(bottom >= 1000.0 - 418.0 + 500.0, "and ends after what is seen");
}

#[test]
fn a_section_under_the_foot_of_the_viewport_builds_nothing_and_one_at_the_top_builds_from_its_top() {
    // Scrolled to the top with 800 points over it: nothing of the section is near the viewport.
    let (_, bottom) = seen_of_section(0.0, 500.0, Some(800.0), 64.0);
    assert!(bottom < 0.0, "the section is under the foot of the viewport, so no row of it is built: {bottom}");
    // Scrolled less than what stands over it: what is seen is above the section, and the build begins at its top, never above it.
    let (top, bottom) = seen_of_section(200.0, 500.0, Some(418.0), 64.0);
    assert_eq!(top, 0.0);
    assert_eq!(bottom, 200.0 - 418.0 + 500.0 + 64.0);
}

#[test]
fn a_section_whose_place_is_not_known_is_built_from_its_top_down_to_the_foot_of_what_could_be_seen() {
    // It may begin anywhere from the top of the list: the least that is safe is from its own top to where the foot of the viewport is if
    // nothing stood over it.
    assert_eq!(seen_of_section(0.0, 500.0, None, 64.0), (0.0, 564.0));
    assert_eq!(seen_of_section(1000.0, 500.0, None, 64.0), (0.0, 1564.0));
}

/// A window whose panel at the left lists `list` under `agents` Threads at work in the folder, each in a tab of its own.
fn panel_with_agents_at_work(cx: &mut TestAppContext, agents: PaneId, list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        for pane in 1..=agents {
            tab_of(&mut ws, &[pane], &format!("agent {pane}"), window, cx);
        }
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.files.sessions.open = true;
        ws.files.sessions.width = Some(244.0);
        // All that were read are listed (b3722: `more` is how many rows were asked for, so it is as many as can be read): the list has to be long enough to scroll
        // past twelve rows of Running.
        ws.files.card.more = READ_ALL;
        ws.files.card.set_test_earlier(root, list);
        ws
    });
    cx.update(|cx| {
        for pane in 1..=agents {
            let terminal = view.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.cwd = Some(PathBuf::from(ROOT));
                terminal.status = Some(crate::wire::PaneStatus {
                    state: crate::wire::AgentState::Working,
                    message: Some("Writing src/lib.rs".into()),
                    serial: 1,
                    task: Some(format!("Task {pane}")),
                    activity: None,
                    agent: Some("Claude".into()),
                    subagents: Vec::new(),
                    session: Some(format!("scroll-running-{pane}")),
                    doing: None,
                });
            });
        }
        view.update(cx, |_, cx| cx.notify());
    });
    (guard, handle, view)
}

/// The list scrolled to `scroll` points, and the frames after that.
fn scroll_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, scroll: f32) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, _| ws.files.card.scroll_sessions.set_offset(gpui_kit::point(px(0.0), px(-scroll))));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_first_earlier_rows_are_drawn_when_the_list_is_scrolled_to_the_join_under_twelve_running_sessions(cx: &mut TestAppContext) {
    let list: Vec<sessions::Past> = (0..40u64).map(|n| past(&format!("join-{n}"), &format!("Earlier task {n}"), 10 + n)).collect();
    let (_guard, handle, view) = panel_with_agents_at_work(cx, 12, list);
    // Two frames at rest: the first knows nothing of where the section begins, and the second reads it from the layout of the first.
    spots(cx, handle, "session-");
    // (Each row has a place for its rename too: `session-running-rename-N` is not a row.)
    let running: std::collections::BTreeMap<String, [f32; 4]> =
        spots(cx, handle, "session-running-").into_iter().filter(|(name, _)| !name.contains("rename")).collect();
    assert_eq!(running.len(), 12, "twelve sessions at work are twelve rows of Running: {:?}", running.keys());
    let list_top = spots(cx, handle, "card-sessions-list")["card-sessions-list"][1];
    let running_foot = running.values().map(|spot| spot[1] + spot[3]).fold(0.0f32, f32::max);
    let row_h = calm::session_row_height();

    // The join: the list is scrolled so that the foot of the rows at work is a little over its top, and the first rows of the earlier
    // sessions are what is seen there.
    scroll_to(cx, handle, &view, running_foot - list_top - 16.0);
    let rows = spots(cx, handle, "session-earlier-");
    let first = rows.get("session-earlier-0").unwrap_or_else(|| panic!("the first earlier row is not drawn, only {:?}", rows.keys().collect::<Vec<_>>()));
    assert!(
        first[1] - list_top < 3.0 * row_h,
        "the first earlier row stands {} points down the list: the rows over it are an empty gap",
        first[1] - list_top
    );
    // And the rows go on to the foot of the list's box, with none left out between them.
    let names = drawn(cx, handle, "session-earlier-");
    let mut numbers: Vec<usize> = names.iter().filter_map(|name| name.strip_prefix("session-earlier-")?.parse().ok()).collect();
    numbers.sort_unstable();
    assert!(numbers.len() >= 5, "the viewport shows more than a few rows: {names:?}");
    assert_eq!(numbers, (0..numbers.len()).collect::<Vec<_>>(), "the rows drawn are the first ones, one after the other: {names:?}");
}
