//! A project's heading folds on a press (`build130_tab_list_one_list`, group 5, his A555 «формат скрытий и отображения не как рекс»): the press puts away
//! the quiet tabs of the project but the one in front and the ones that wait for the person, a second press lists them all again, the chevron that says
//! so is drawn under the pointer only, and the fold is the layout's own (`State.folded`, which the strip's chips share). A window of GPUI's test
//! platform with stand-in panes whose agents are set as the server tells them; the rule of what stays is `sidebar/fold_tests.rs`.

use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set, Opened};
use super::*;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::settle;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9301;
const AT_WORK: PaneId = 9302;
const ASKS: PaneId = 9303;
const BETA_ONE: PaneId = 9304;
const BETA_TWO: PaneId = 9305;
const LOOSE: PaneId = 9306;

const ALPHA: &str = "/work/alpha";
const BETA: &str = "/work/beta";

/// Six tabs: three of the project `alpha` (the first in front, the second at work, the third asking), two of `beta` and one that is in no project.
fn six(cx: &mut TestAppContext) -> Opened {
    let opened = open(cx, &[(FRONT, "front"), (AT_WORK, "works"), (ASKS, "asks"), (BETA_ONE, "beta one"), (BETA_TWO, "beta two"), (LOOSE, "loose")], false);
    let view = opened.2.clone();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (ix, root) in [Some(ALPHA), Some(ALPHA), Some(ALPHA), Some(BETA), Some(BETA), None].into_iter().enumerate() {
                ws.tabs[ix].kept_with = root.map(PathBuf::from);
            }
            cx.notify();
        })
    });
    set(cx, &view, AT_WORK, agent(AgentState::Working, Some("Reading src/lib.rs")));
    set(cx, &view, ASKS, agent(AgentState::Waiting, Some("Run `ls`?")));
    opened
}

/// The places of the tabs that a frame draws a row for.
fn drawn_tabs(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut places: Vec<usize> = spots(cx, handle, "side-tab-").into_keys().filter_map(|name| name.strip_prefix("side-tab-")?.parse().ok()).collect();
    places.sort_unstable();
    places
}

/// The numbers of the headings that have a mark of this word (`chevron`, `away`) in a frame drawn now. The marks are `side-fold-*`, not
/// `side-heading-*`: the tests and scripts that count the headings by that prefix (`move_tab_tests::headings`) must not count a chevron as one.
fn marked(cx: &mut TestAppContext, handle: AnyWindowHandle, word: &str) -> Vec<String> {
    let prefix = format!("side-fold-{word}-");
    spots(cx, handle, "side-fold-").into_keys().filter_map(|name| name.strip_prefix(&prefix).map(str::to_string)).collect()
}

fn described(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

#[gpui_kit::test]
fn a_press_on_a_heading_folds_its_project_to_the_tab_in_front_and_the_tabs_that_ask_and_a_second_press_lists_them_all(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "every tab is listed to begin with");
    click(cx, handle, "side-heading-", "side-heading-0");
    settle(cx, handle);
    assert_eq!(drawn_tabs(cx, handle), [0, 2, 3, 4, 5], "the tab at work is put away; the tab in front and the tab that asks stay, and the other projects are whole");
    let said = described(cx, &view);
    assert!(said.contains("heading alpha [folded, 1 away]"), "the list says what it put away:\n{said}");
    assert!(said.contains("heading beta\n"), "another project is as it was:\n{said}");
    click(cx, handle, "side-heading-", "side-heading-0");
    settle(cx, handle);
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "a second press lists them all again");
    assert!(described(cx, &view).contains("heading alpha\n"), "and the heading no longer says it is folded");
}

#[gpui_kit::test]
fn a_tab_that_begins_to_ask_comes_back_into_a_folded_project_and_the_tab_in_front_stays_where_the_person_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    click(cx, handle, "side-heading-", "side-heading-0");
    settle(cx, handle);
    assert_eq!(drawn_tabs(cx, handle), [0, 2, 3, 4, 5]);
    // The agent that was at work asks: it stands in the list again, with its project folded.
    set(cx, &view, AT_WORK, agent(AgentState::Waiting, Some("Allow the edit?")));
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5], "a tab that waits is never put away");
    assert!(described(cx, &view).contains("heading alpha [folded]"), "nothing is away, and it still says it is folded");
    // The person goes to a tab of the other project: the one in front of alpha is quiet and is put away, the two that ask stay.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(3, window, cx))).expect("the window is open");
    assert_eq!(drawn_tabs(cx, handle), [1, 2, 3, 4, 5], "the tab that was in front is quiet and goes; the one that is now in front is listed");
}

#[gpui_kit::test]
fn the_fold_is_the_layouts_own_and_a_folded_project_with_no_tab_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "nothing is folded to begin with");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(cx.update(|cx| view.read(cx).state(cx).folded), [PathBuf::from(ALPHA)], "the press is kept in the layout, which is where the strip keeps its chips");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "and the second press takes it out");
}

#[gpui_kit::test]
fn the_chevron_is_drawn_under_the_pointer_only(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "at rest no heading has a chevron");
    let (x, y) = middle_of(cx, handle, "side-heading-0");
    point_at(cx, handle, x, y);
    // MENDED to the new fact: the chevron comes in and goes out over the 120 ms of the list's own head (`quiet::reveal`), so the time of it passes before it is read.
    settle(cx, handle);
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the heading that the pointer is on has its chevron, and no other");
    click(cx, handle, "side-heading-", "side-heading-0");
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the pointer stays on the heading that was pressed");
    point_at(cx, handle, 900.0, 600.0);
    settle(cx, handle);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "the pointer is away and so is the chevron");
}

#[gpui_kit::test]
fn the_heading_of_the_tabs_in_no_project_has_no_chevron_and_a_press_on_it_folds_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    // The heading of the tabs that are in no project is the third.
    let (x, y) = middle_of(cx, handle, "side-heading-2");
    point_at(cx, handle, x, y);
    // MENDED to the new fact: a chevron that is brought comes in over the 120 ms of the list's own head (`quiet::reveal`) and is not drawn until some of that time has passed, so a read
    // before it could not see one that was wrongly brought here.
    settle(cx, handle);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "no folder, nothing to fold by, nothing to say");
    click(cx, handle, "side-heading-", "side-heading-2");
    assert!(cx.update(|cx| view.read(cx).state(cx).folded.is_empty()), "a press on it is not a fold");
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5]);
}

/// The names of the plus buttons that a frame drew on the headings (`side-project-new-N`).
fn plus_names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-project-new-").into_keys().collect()
}

/// A folder of its own in the temp folder, the folder of a project that the window remembers, so that a tab opened in it stands with the tabs of that project (`open_tab_with_program` asks
/// `find_project`). The temp folder of a Mac is a link (`/var` is `/private/var`), so the folder is told as the system tells it, as the window gets it from a dialog or a shell.
fn a_project_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let root = base.join(format!("cursio-heading-plus-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).expect("a folder");
    root
}

/// `six`, with its first project standing in the real folder `root` (the window remembers it as a project) and a new tab being `opens`. A stand-in agent is the one a Thread takes
/// (the built-in ones are not looked for): a program every Mac has, which the closed session of the test never starts.
fn six_in(cx: &mut TestAppContext, root: &Path, opens: crate::config::NewTabOpens) -> Opened {
    let opened = six(cx);
    let (view, root) = (opened.2.clone(), root.to_path_buf());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for tab in &mut ws.tabs[..3] {
                tab.kept_with = Some(root.clone());
            }
            ws.projects.recents = projects::Recents::new(&[root]);
            ws.config.new_tab = Some(opens);
            ws.config.builtin_agents = Some(false);
            ws.config.own_acp = vec![crate::config::AcpAgentConfig { name: "Alpha".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() }];
            ws.config.default_chat_agent = Some("Alpha".to_string());
            cx.notify();
        })
    });
    opened
}

/// His A858, the study `research95`, R7: the heading of a project has a plus under the pointer, as it has its chevron, and no heading has one at rest; the heading of the tabs that
/// are in no project has none (there is no folder to open a tab in).
#[gpui_kit::test]
fn a_plus_is_drawn_on_the_heading_of_a_project_under_the_pointer_and_on_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    assert_eq!(plus_names(cx, handle), Vec::<String>::new(), "at rest no heading has a plus");
    let (x, y) = middle_of(cx, handle, "side-heading-0");
    point_at(cx, handle, x, y);
    // MENDED to the new fact: the plus comes in and goes out over the 120 ms of the list's own head (`quiet::reveal`), so the time of it passes before it is read.
    settle(cx, handle);
    assert_eq!(plus_names(cx, handle), ["side-project-new-0"], "the heading that the pointer is on has its plus, and no other");
    let seen = spots(cx, handle, "side-");
    let (heading, plus) = (seen["side-heading-0"], seen["side-project-new-0"]);
    let line = sidebar::HEADING - sidebar::HEADING_TOP;
    assert!((plus[2] - line).abs() < 0.5 && (plus[3] - line).abs() < 0.5, "the plus fills the line of the heading: {plus:?} in a line of {line}");
    assert!(plus[0] >= heading[0] && plus[0] + plus[2] <= heading[0] + heading[2], "inside the heading: {plus:?} in {heading:?}");
    assert!(plus[1] >= heading[1] && plus[1] + plus[3] <= heading[1] + heading[3], "and on its line: {plus:?} in {heading:?}");
    let chevron = seen["side-fold-chevron-0"];
    assert!(chevron[0] + chevron[2] <= plus[0], "after the chevron, at the end of the heading: {chevron:?} {plus:?}");
    // The heading of the tabs in no project is the third: no folder, nothing to open a tab in.
    let (x, y) = middle_of(cx, handle, "side-heading-2");
    point_at(cx, handle, x, y);
    settle(cx, handle);
    assert_eq!(plus_names(cx, handle), Vec::<String>::new(), "no project, no plus");
    point_at(cx, handle, 900.0, 600.0);
    settle(cx, handle);
    assert_eq!(plus_names(cx, handle), Vec::<String>::new(), "the pointer is away and so is the plus");
}

/// A press on the plus opens a Terminal where a new tab is a Terminal, in the folder of the project and not in that of the tab in front, among the tabs of that project; and it is
/// not a press on the heading, which folds.
#[gpui_kit::test]
fn a_press_on_the_plus_of_a_heading_opens_a_terminal_in_the_projects_folder_among_its_tabs_and_folds_nothing(cx: &mut TestAppContext) {
    let root = a_project_folder("terminal");
    let (_guard, handle, view, _clock) = six_in(cx, &root, crate::config::NewTabOpens::Terminal);
    let (x, y) = middle_of(cx, handle, "side-heading-0");
    point_at(cx, handle, x, y);
    settle(cx, handle);
    click(cx, handle, "side-project-new-", "side-project-new-0");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 7, "one tab was opened");
        assert_eq!(ws.active, 3, "after the last tab of the project, and it is the tab in front");
        let pane = &ws.panes[&ws.tabs[3].focused];
        assert_eq!(pane.terminal.read(cx).cwd.as_deref(), Some(root.as_path()), "in the folder of the project, not the folder of the tab that was in front (it has none)");
        assert_eq!(ws.tab_group(&ws.tabs[3]), Some(root.as_path()), "and it stands with the project");
        assert!(ws.state(cx).folded.is_empty(), "the press on the plus is not a press on the heading");
    });
    assert_eq!(drawn_tabs(cx, handle), [0, 1, 2, 3, 4, 5, 6], "every tab is listed");
    let _ = std::fs::remove_dir_all(&root);
}

/// Where a new tab is a Thread (what a window has unless the config says `terminal`) the plus opens what the plus of the foot opens, the page of tiles, in the folder of the project.
#[gpui_kit::test]
fn where_a_new_tab_is_a_thread_the_plus_of_a_heading_opens_the_page_of_tiles_in_the_projects_folder(cx: &mut TestAppContext) {
    let root = a_project_folder("thread");
    let (_guard, handle, view, _clock) = six_in(cx, &root, crate::config::NewTabOpens::Thread);
    let (x, y) = middle_of(cx, handle, "side-heading-0");
    point_at(cx, handle, x, y);
    settle(cx, handle);
    click(cx, handle, "side-project-new-", "side-project-new-0");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 7, "one tab was opened");
        let pane = &ws.panes[&ws.tabs[ws.active].focused];
        assert!(pane.page, "the page of tiles, as the plus of the foot opens it");
        assert_eq!(pane.terminal.read(cx).cwd.as_deref(), Some(root.as_path()), "in the folder of the project");
        assert_eq!(ws.tab_group(&ws.tabs[ws.active]), Some(root.as_path()), "and it stands with the project");
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// A key goes down in the window as the system hands it over, and the frame after it is drawn: the last thing that came to the window is a key.
fn a_key_goes_down(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        let event = KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("f13").unwrap(), is_held: false, prefer_character_input: false };
        let _ = window.dispatch_event(gpui_kit::PlatformInput::KeyDown(event), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the pointer on a heading brings the keyboard on the list brings: the arrow of the heading of the project that the list has picked a tab of (the tab in front), and no other heading's; it goes when the
/// keyboard goes. A person with no pointer sees that the folder folds.
#[gpui_kit::test]
fn the_keyboard_on_the_list_brings_the_arrow_of_the_heading_of_the_project_of_the_tab_it_has_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "at rest no heading has a chevron");
    // The keyboard comes to the row of the tab in front, which is the first of the project `alpha`, and the last thing that came to the window is a key.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let front = ws.active;
            ws.card_stop_handle(&format!("side-tab-{front}"), cx).focus(window, cx);
        });
    })
    .expect("the window is open");
    a_key_goes_down(cx, handle);
    settle(cx, handle);
    assert_eq!(marked(cx, handle, "chevron"), ["0"], "the keyboard is on the project alpha's tab: its heading has its arrow, and no other");
    // The keyboard leaves the list: the arrow goes as it does when the pointer leaves.
    cx.update_window(handle, |_, window, cx| window.blur(cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(marked(cx, handle, "chevron"), Vec::<String>::new(), "the keyboard is away and so is the arrow");
}
