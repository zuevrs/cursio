//! A banner about a Thread when Threads that are called alike live in more than one window: the first window and the windows of the agents that were taken out of it
//! (`workspace/banner_address.rs`, `agent_window.rs`). The Threads are stand-ins and nothing is posted: the window's own words and what a press does to each window are read.
//! These read identity and order, never how a word looks; what the shell does with its own window is in `shell/banner_windows_tests.rs`.

use super::agent_window_move_tests::{a_session, give_a_thread, move_it, seat_of};
use super::agent_window_tests::{a_first_window, give_a_tab};
use super::*;
use crate::notify::address::Anchor;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const API_WORK: &str = "/w/work/api";
const API_OSS: &str = "/w/oss/api";
/// The same twins where the folders above them begin with the same long run of letters, and one whose folder above is an email address.
const ACME_EU: &str = "/w/acme-corporation-eu/api";
const ACME_US: &str = "/w/acme-corporation-us/api";
const API_OF_ME: &str = "/w/me@work.com/api";

/// A Thread of the project `api` in `work`, a Thread of `api` in `oss` and a screen that is in no project. Both Threads are named as the person named them alike, so that nothing
/// but the folder above the project tells a banner of the one from a banner of the other.
const LOGIN: PaneId = 1;
const TIDY: PaneId = 2;
const NOTES: PaneId = 3;
/// A screen that the person opens in the window of the agent.
const SHELL: PaneId = 9;

type Windows = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, AnyWindowHandle, Entity<Workspace>);

fn before(line: &str, first: &str, second: &str) -> bool {
    matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
}

/// The first window with the two Threads and the screen, the tab of the screen in front.
fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    scene_of(cx, [API_WORK, API_OSS])
}

/// `scene` with the two Threads kept with the projects at `roots`, which are called alike where the folders above them are not.
fn scene_of(cx: &mut TestAppContext, roots: [&str; 2]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, first) = a_first_window(cx);
    give_a_thread(cx, handle, &first, LOGIN, a_session("login-thread"));
    give_a_thread(cx, handle, &first, TIDY, a_session("tidy-thread"));
    give_a_tab(cx, handle, &first, NOTES);
    cx.update(|cx| {
        first.update(cx, |ws, _| {
            for (ix, root) in roots.into_iter().enumerate() {
                ws.tabs[ix].name = Some("fix login".to_string());
                ws.tabs[ix].kept_with = Some(PathBuf::from(root));
            }
            ws.active = 2;
        })
    });
    (guard, handle, first)
}

/// `scene`, with the agent of `api` in `oss` taken out into a window of its own, which is the second pair.
fn scene_out(cx: &mut TestAppContext) -> Windows {
    scene_out_of(cx, [API_WORK, API_OSS])
}

/// `scene_of`, with the agent of the second root taken out into a window of its own.
fn scene_out_of(cx: &mut TestAppContext, roots: [&str; 2]) -> Windows {
    let (guard, handle, first) = scene_of(cx, roots);
    assert!(move_it(cx, handle, &first, TIDY), "the agent is out in a window of its own");
    let (agent_handle, agent) = seat_of(cx, &first, TIDY);
    (guard, handle, first, agent_handle, agent)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, told: PaneId, anchor: Option<&Anchor>) -> bool {
    let reached = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal_banner(told, anchor, window, cx))).expect("the window is open");
    cx.run_until_parked();
    reached
}

fn lead_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).banner_lead(pane, cx))
}

/// What the first window makes of the line that the window of the pane told: the line again with the twin told apart, where there is one.
fn among(cx: &mut TestAppContext, first: &Entity<Workspace>, told: &str, pane: PaneId) -> Option<String> {
    cx.update(|cx| first.read(cx).told_apart_anywhere(pane, told, cx))
}

fn front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The quiet line of the pane in front of the window.
fn quiet_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, words: &str) {
    let chat = cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"));
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
}

fn field(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread").read(cx).draft(cx))
}

fn unread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, on: bool) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane").attention = on));
}

fn is_unread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].attention)
}

/// Whether the keyboard is in the pane, in the window `handle` is of.
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].focus_handle(cx).is_focused(window)).expect("the window is open")
}

// ---- the words ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_banner_tells_its_project_from_a_twin_that_lives_in_the_window_of_an_agent(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, agent) = scene_out(cx);
    let (here, there) = (lead_in(cx, &first, LOGIN), lead_in(cx, &agent, TIDY));
    // Each window knows its own tabs only, and in each the name of the project is its own.
    assert!(!here.contains("work") && !there.contains("oss"), "{here} / {there}");
    let (work, oss) = (among(cx, &first, &here, LOGIN).expect("a twin of `api` is in another window"), among(cx, &first, &there, TIDY).expect("and so it is for the other one"));
    assert!(before(&work, "api", "work") && before(&work, "work", "fix login"), "{work}");
    assert!(before(&oss, "api", "oss") && before(&oss, "oss", "fix login"), "{oss}");
    assert_ne!(work, oss, "two Threads of one name in two windows are not told alike");
}

#[gpui_kit::test]
fn what_is_not_the_line_of_the_pane_or_has_no_twin_is_left_as_it_is(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, _agent) = scene_out(cx);
    let here = lead_in(cx, &first, LOGIN);
    assert_eq!(among(cx, &first, "some other words", LOGIN), None, "a note that does not begin as the pane's banner does is not remade");
    assert_eq!(among(cx, &first, &here, 99), None, "and a pane that no window holds has no line to remake");
    let notes = lead_in(cx, &first, NOTES);
    assert_eq!(among(cx, &first, &notes, NOTES), None, "a pane that is in no project has no twin");
}

#[gpui_kit::test]
fn with_the_agent_in_a_tab_the_window_tells_a_twin_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, _handle, first) = scene(cx);
    let here = lead_in(cx, &first, LOGIN);
    assert!(before(&here, "api", "work"), "the tabs of one window are told apart by the window itself: {here}");
    assert_eq!(among(cx, &first, &here, LOGIN), None, "and there is nothing more to tell");
}

#[gpui_kit::test]
fn the_place_of_an_ask_in_either_window_tells_the_twin_apart_and_keeps_its_own_thread(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, _agent) = scene_out(cx);
    let place = |cx: &mut TestAppContext, pane| cx.update(|cx| first.read(cx).banner_place_anywhere(pane, cx)).expect("a window holds the pane");
    let ((work, work_anchor), (oss, oss_anchor)) = (place(cx, LOGIN), place(cx, TIDY));
    assert!(before(&work, "api", "work") && before(&oss, "api", "oss"), "{work} / {oss}");
    assert_eq!(work_anchor.and_then(|anchor| anchor.thread), Some("login-thread".to_string()));
    assert_eq!(oss_anchor.and_then(|anchor| anchor.thread), Some("tidy-thread".to_string()), "the Thread of the window of the agent is its own");
}

/// Folders that begin with the same long run of letters: a cut at the start of the folder leaves the same words for both, so what tells them apart is the end of it (`address::place_of`).
#[gpui_kit::test]
fn twins_in_folders_that_begin_alike_are_told_apart_by_the_end_of_the_folder_in_either_window(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, agent) = scene_out_of(cx, [ACME_EU, ACME_US]);
    let (here, there) = (lead_in(cx, &first, LOGIN), lead_in(cx, &agent, TIDY));
    let (eu, us) = (among(cx, &first, &here, LOGIN).expect("a twin of `api` is in another window"), among(cx, &first, &there, TIDY).expect("and so it is for the other one"));
    assert!(eu.contains("-eu") && !eu.contains("-us"), "{eu}");
    assert!(us.contains("-us") && !us.contains("-eu"), "{us}");
    for line in [&eu, &us] {
        assert!(line.chars().count() <= crate::notify_verb::TITLE_LETTERS && line.ends_with("fix login"), "the tab still ends a line that Windows keeps whole: {line}");
    }
    // The ask of either begins as the banner of the news does, and what a press comes back to is what the banner kept, never the words that were cut for it.
    let place = |cx: &mut TestAppContext, pane| cx.update(|cx| first.read(cx).banner_place_anywhere(pane, cx)).expect("a window holds the pane");
    let ((eu_ask, eu_anchor), (us_ask, us_anchor)) = (place(cx, LOGIN), place(cx, TIDY));
    assert_eq!((eu_ask, us_ask), (eu, us));
    assert_eq!(eu_anchor, Some(Anchor { project: Some(PathBuf::from(ACME_EU)), thread: Some("login-thread".to_string()), recipient: None }));
    assert_eq!(us_anchor, Some(Anchor { project: Some(PathBuf::from(ACME_US)), thread: Some("tidy-thread".to_string()), recipient: None }));
}

/// A folder that is an email address is a mask in the line, as it is on a tab, and a mask before anything is cut, so that no half of an address is left in what is said.
#[gpui_kit::test]
fn a_folder_that_is_an_email_address_is_a_mask_in_the_line_while_the_window_hides_what_is_private(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, _agent) = scene_out_of(cx, [API_OF_ME, API_OSS]);
    let here = lead_in(cx, &first, LOGIN);
    let shown = among(cx, &first, &here, LOGIN).expect("a twin of `api` is in another window");
    assert!(shown.contains("me@work"), "what is not hidden is said as it is: {shown}");
    cx.update(|cx| first.update(cx, |ws, _| ws.config.hide_private = true));
    let hidden = among(cx, &first, &here, LOGIN).expect("and so it is while it is hidden");
    assert!(!hidden.contains("me@") && hidden.contains(crate::privacy::EMAIL_MASK), "{hidden}");
}

// ---- where a press comes to --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_the_banner_of_an_agent_in_a_window_of_its_own_shows_its_tab_there_and_changes_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, first, agent_handle, agent) = scene_out(cx);
    // The person opened a screen in that window and is in it; the agent's tab is behind it and has not been read.
    give_a_tab(cx, agent_handle, &agent, SHELL);
    cx.update(|cx| agent.update(cx, |ws, _| ws.active = 1));
    unread(cx, &agent, TIDY, true);
    unread(cx, &first, LOGIN, true);
    write(cx, handle, &first, LOGIN, "login words");
    write(cx, agent_handle, &agent, TIDY, "tidy words");
    let anchor = Anchor { project: Some(PathBuf::from(API_OSS)), thread: Some("tidy-thread".to_string()), recipient: None };
    assert!(press(cx, handle, &first, TIDY, Some(&anchor)), "the window that holds the Thread is brought forward");
    assert_eq!(front(cx, &agent), TIDY, "with the tab of the Thread in front of the screen the person opened there");
    assert!(keyboard_in(cx, agent_handle, &agent, TIDY), "and the keyboard in its field");
    assert!(!is_unread(cx, &agent, TIDY), "what the person came to read is read");
    assert!(is_unread(cx, &first, LOGIN), "and the twin in the first window, which the press was not about, is not");
    assert_eq!(front(cx, &first), NOTES, "the first window is left where it was");
    assert_eq!((field(cx, &first, LOGIN), field(cx, &agent, TIDY)), ("login words".to_string(), "tidy words".to_string()), "the words of both fields are untouched");
    assert_eq!(quiet_line(cx, &agent), None, "a press that found its Thread has nothing to say");
}

#[gpui_kit::test]
fn a_press_on_the_banner_of_a_tab_comes_to_that_tab_while_the_twin_waits_in_its_window(cx: &mut TestAppContext) {
    let (_guard, handle, first, agent_handle, agent) = scene_out(cx);
    unread(cx, &agent, TIDY, true);
    write(cx, handle, &first, LOGIN, "login words");
    write(cx, agent_handle, &agent, TIDY, "tidy words");
    unread(cx, &first, LOGIN, true);
    let anchor = Anchor { project: Some(PathBuf::from(API_WORK)), thread: Some("login-thread".to_string()), recipient: None };
    assert!(press(cx, handle, &first, LOGIN, Some(&anchor)));
    assert_eq!(front(cx, &first), LOGIN, "the tab of the Thread that was named is in front");
    assert!(keyboard_in(cx, handle, &first, LOGIN));
    assert!(!is_unread(cx, &first, LOGIN));
    assert!(is_unread(cx, &agent, TIDY), "the twin in the other window is as unread as it was");
    assert_eq!(front(cx, &agent), TIDY);
    assert_eq!((field(cx, &first, LOGIN), field(cx, &agent, TIDY)), ("login words".to_string(), "tidy words".to_string()));
}

#[gpui_kit::test]
fn a_second_press_on_the_same_banner_comes_to_the_same_place_and_reads_nothing_more(cx: &mut TestAppContext) {
    let (_guard, handle, first, _agent_handle, agent) = scene_out(cx);
    let anchor = Anchor { project: Some(PathBuf::from(API_WORK)), thread: Some("login-thread".to_string()), recipient: None };
    assert!(press(cx, handle, &first, LOGIN, Some(&anchor)));
    // The twin asks for a look after the first press, and the same banner is pressed again.
    unread(cx, &agent, TIDY, true);
    assert!(press(cx, handle, &first, LOGIN, Some(&anchor)), "a banner is never lost for being pressed late or twice");
    assert_eq!(front(cx, &first), LOGIN);
    assert!(is_unread(cx, &agent, TIDY), "the second press took nothing of the twin's");
    assert_eq!(quiet_line(cx, &first), None, "and said nothing");
}

#[gpui_kit::test]
fn a_banner_whose_thread_is_gone_comes_to_the_project_tab_in_a_window_of_an_agent_and_says_so_there(cx: &mut TestAppContext) {
    let (_guard, handle, first, agent_handle, agent) = scene_out(cx);
    give_a_tab(cx, agent_handle, &agent, SHELL);
    cx.update(|cx| agent.update(cx, |ws, _| ws.active = 1));
    // The banner was told for a Thread of `oss` in a pane that is closed since: the Thread is held by none of the windows, and the project's only tab is the agent's in its window.
    let anchor = Anchor { project: Some(PathBuf::from(API_OSS)), thread: Some("closed-thread".to_string()), recipient: None };
    assert!(!press(cx, handle, &first, 77, Some(&anchor)), "there is no pane of it to bring in front");
    assert_eq!(front(cx, &agent), TIDY, "the project's tab, in the window that has it, is shown");
    assert!(quiet_line(cx, &agent).is_some(), "and a quiet line there says that the tab was closed");
    assert_eq!(front(cx, &first), NOTES, "the first window, which has nothing of the project, is left as it was");
    assert_eq!(quiet_line(cx, &first), None, "and is not talked in");
}

#[gpui_kit::test]
fn a_banner_whose_thread_is_gone_still_comes_to_the_project_tab_of_the_first_window(cx: &mut TestAppContext) {
    let (_guard, handle, first, _agent_handle, agent) = scene_out(cx);
    let anchor = Anchor { project: Some(PathBuf::from(API_WORK)), thread: Some("closed-thread".to_string()), recipient: None };
    assert!(!press(cx, handle, &first, 77, Some(&anchor)));
    assert_eq!(front(cx, &first), LOGIN, "the tab of the project is in front");
    assert!(quiet_line(cx, &first).is_some(), "with the line that its Thread is closed");
    assert_eq!(quiet_line(cx, &agent), None, "the other window says nothing");
}

#[gpui_kit::test]
fn a_banner_of_a_project_that_has_no_tab_in_any_window_says_so_and_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, first, _agent_handle, agent) = scene_out(cx);
    let anchor = Anchor { project: Some(PathBuf::from("/w/other/api")), thread: Some("closed-thread".to_string()), recipient: None };
    assert!(!press(cx, handle, &first, 77, Some(&anchor)));
    assert_eq!((front(cx, &first), front(cx, &agent)), (NOTES, TIDY), "neither window moves");
    assert!(quiet_line(cx, &first).is_some(), "the window that was pressed says that the tab is gone");
}

#[gpui_kit::test]
fn what_a_press_will_come_to_is_told_before_it_is_made(cx: &mut TestAppContext) {
    let (_guard, _handle, first, _agent_handle, _agent) = scene_out(cx);
    let arrives = |cx: &mut TestAppContext, told: PaneId, project: &str, thread: &str| {
        let anchor = Anchor { project: Some(PathBuf::from(project)), thread: Some(thread.to_string()), recipient: None };
        cx.update(|cx| first.read(cx).banner_arrives_in_a_window(told, Some(&anchor), cx))
    };
    assert!(arrives(cx, TIDY, API_OSS, "tidy-thread"), "the Thread of the agent that is out");
    assert!(arrives(cx, 77, API_OSS, "tidy-thread"), "wherever the pane it was told for is, the Thread is held in the window");
    assert!(arrives(cx, 77, API_OSS, "closed-thread"), "and so is the project, once its Thread is gone");
    assert!(!arrives(cx, LOGIN, API_WORK, "login-thread"), "a tab of the first window is no window of an agent");
    assert!(!arrives(cx, 77, API_WORK, "closed-thread"), "nor is the project that only the first window has");
    assert!(!arrives(cx, 77, "/w/other/api", "closed-thread"), "nor is one that no window has");
    assert!(!cx.update(|cx| first.read(cx).banner_arrives_in_a_window(77, None, cx)), "a banner that kept nothing names a pane that is nowhere");
    assert!(cx.update(|cx| first.read(cx).banner_arrives_in_a_window(TIDY, None, cx)), "and one that names the agent that is out comes to its window");
}
