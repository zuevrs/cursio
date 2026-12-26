//! What a banner about a pane begins with, who and what it says under that, and where a press on it comes to, as the window decides them
//! (`workspace/banner_address.rs`, over the plain words and rules of `notify::address`). Nothing is drawn or posted: the window's own events are read, and "away" is
//! `notify::pretend_active(Some(false))`. These read order and identity, never how a word looks, so what a Mac and what Windows show of the same words is in
//! `notify/address_tests.rs`.

use super::agent_window_move_tests::{move_it, seat_of, three_tabs};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::notify::address::Anchor;
use crate::notify::{Kind, Note};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

const API_WORK: &str = "/w/work/api";
const API_OSS: &str = "/w/oss/api";
const DOCS: &str = "/w/work/docs";

/// The tab `fix login` of a Thread in `API_WORK`, the tab `tidy` of a Thread in `API_OSS`, the tab `guide` of a Thread in `DOCS`, and a shell in a tab of no project.
const LOGIN: PaneId = 41;
const TIDY: PaneId = 42;
const GUIDE: PaneId = 43;
const SCRATCH: PaneId = 44;
/// The tab of the same project that stands before the Thread's own after its agent was switched, and the pane that took the Thread's place (`switch_the_agent_of_login`).
const OTHER: PaneId = 62;
const WENT_ON: PaneId = 63;

type Told = Rc<RefCell<Vec<Note>>>;

/// The window is said to be away for as long as this lives.
struct Away;

impl Away {
    fn begin() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

fn before(line: &str, first: &str, second: &str) -> bool {
    matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
}

fn hold_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, session: &str) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.process = Some("cursio".to_string());
            // A Thread is told from its beginning: a `Hello` with no `Reset` before it is a part of a conversation that the pane asks to hear again.
            let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) };
            terminal.hears(&[Event::Reset, hello], cx);
        });
    });
}

/// A tab that is kept with a project: where the window groups it whatever its shell's folder says (a stand-in pane is in the folder `/tmp/project`, which the window reads
/// again whenever a shell speaks, so the pane's own project is no fixed fact of a test).
fn tab_in(ws: &mut Workspace, ids: &[PaneId], name: &str, root: Option<&str>, window: &mut Window, cx: &mut Context<Workspace>) {
    tab_of(ws, ids, name, window, cx);
    ws.tabs.last_mut().expect("the tab was made").kept_with = root.map(PathBuf::from);
}

/// A pane that is in no project at this moment: what its folder says, which a banner that is made now reads before anything else runs.
fn no_project(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&pane).expect("the pane").project = None));
}

/// The pane is in `session` and has the talk of `carried` above it, as the pane that took a Thread's place when its agent was switched has (`replace_chat_in_pane`).
fn goes_on_from(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, session: &str, carried: &[&str]) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let terminal = ws.panes.get(&pane).expect("the pane is there").terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.resumes(session.to_string());
                terminal.carries_sessions(carried.iter().map(|id| id.to_string()).collect());
            });
            cx.notify();
        })
    });
}

/// The agent of the Thread of `LOGIN` is switched: its pane is let go of, and its tab goes on in a pane of a new number, `WENT_ON`, in the new agent's session, which carries the
/// session of the agent before. Another tab of the same project, `OTHER`, stands before it and holds a Thread of its own, so the project's first tab is not where this Thread is.
fn switch_the_agent_of_login(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, tab_name: &str) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.tabs.retain(|tab| tab.focused != LOGIN);
            ws.panes.remove(&LOGIN);
            tab_in(ws, &[OTHER], "docs again", Some(API_WORK), window, cx);
            tab_in(ws, &[WENT_ON], tab_name, Some(API_WORK), window, cx);
            ws.active = 0;
        });
    })
    .unwrap();
    hold_thread(cx, workspace, OTHER, "Claude Code", "other-thread");
    goes_on_from(cx, workspace, WENT_ON, "login-thread-on-codex", &["login-thread"]);
}

fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Told, Away) {
    let away = Away::begin();
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_in(&mut ws, &[LOGIN], "fix login", Some(API_WORK), window, cx);
        tab_in(&mut ws, &[TIDY], "tidy", Some(API_OSS), window, cx);
        tab_in(&mut ws, &[GUIDE], "guide", Some(DOCS), window, cx);
        tab_in(&mut ws, &[SCRATCH], "scratch", None, window, cx);
        ws.active = 3;
        ws
    });
    hold_thread(cx, &workspace, LOGIN, "Claude Code", "login-thread");
    hold_thread(cx, &workspace, TIDY, "Codex", "tidy-thread");
    hold_thread(cx, &workspace, GUIDE, "Claude Code", "guide-thread");
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) = event {
                log.borrow_mut().push(note.clone());
            }
        })
        .detach();
    });
    (guard, handle, workspace, told, away)
}

fn attend(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, kind: Kind, words: Option<&str>, text: Option<&str>) {
    let (words, text) = (words.map(str::to_string), text.map(str::to_string));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.attend(pane, kind, words, text, window, cx))).unwrap();
    cx.run_until_parked();
}

fn lead_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).banner_lead(pane, cx))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, told: PaneId, anchor: Option<&Anchor>) -> bool {
    let reached = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.reveal_banner(told, anchor, window, cx))).unwrap();
    cx.run_until_parked();
    reached
}

fn front_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

fn quiet_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let id = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&id)?.note.as_ref().map(|note| note.text.clone())
    })
}

// ---- the words -------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_banner_of_a_pane_begins_with_its_project_and_its_tab_and_says_who_and_what_under_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, LOGIN, Kind::Finished, None, Some("Finished after 4 min"));
    attend(cx, handle, &workspace, LOGIN, Kind::Waiting, None, Some("Permission: Run `ls`"));
    attend(cx, handle, &workspace, LOGIN, Kind::Failed, None, None);
    attend(cx, handle, &workspace, LOGIN, Kind::Bell, None, None);
    let notes = told.borrow();
    assert_eq!(notes.len(), 4, "{notes:?}");
    for note in notes.iter() {
        assert_eq!(note.pane, LOGIN);
        assert!(before(&note.title, "api", "fix login"), "the project is said before the tab: {}", note.title);
        assert!(!note.body.contains("fix login") && !note.body.contains("api"), "what is said under the line does not say where again: {}", note.body);
        assert!(note.body.starts_with("Claude Code"), "the agent is said first under it: {}", note.body);
    }
    assert!(notes[0].body.ends_with("Finished after 4 min") && notes[1].body.ends_with("Permission: Run `ls`"), "what happened ends it: {:?}", notes);
    assert!(notes.iter().all(|note| note.title == notes[0].title), "every kind of banner of a pane begins alike");
    assert_eq!(notes[2].body.matches("Claude Code").count(), 1, "an agent that failed is not given a line of its own words that the window made up");
}

#[gpui_kit::test]
fn a_program_that_speaks_for_itself_is_not_given_the_name_of_an_agent_and_its_own_title_is_the_first_of_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, LOGIN, Kind::Told, Some("Deploy"), Some("staging is up"));
    no_project(cx, &workspace, SCRATCH);
    attend(cx, handle, &workspace, SCRATCH, Kind::Told, None, Some("tests are green"));
    let notes = told.borrow();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(before(&notes[0].title, "api", "fix login"), "{}", notes[0].title);
    assert!(before(&notes[0].body, "Deploy", "staging is up") && !notes[0].body.contains("Claude Code"), "{}", notes[0].body);
    assert_eq!(notes[1].body, "tests are green", "a shell has no agent to name, and words that came are said as they came");
    assert!(notes[1].title.ends_with("scratch"), "a tab that is in no project still ends the first line: {}", notes[1].title);
    assert_eq!(notes[1].anchor, None, "and a pane with no project and no Thread has nothing to find again");
}

#[gpui_kit::test]
fn two_projects_called_alike_are_told_apart_by_the_folder_above_them_and_a_project_called_alone_is_said_by_its_name(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _told, _away) = scene(cx);
    let (work, oss, docs) = (lead_of(cx, &workspace, LOGIN), lead_of(cx, &workspace, TIDY), lead_of(cx, &workspace, GUIDE));
    assert_ne!(work, oss, "the same name twice is not what a person can tell apart");
    assert!(before(&work, "api", "work") && before(&work, "work", "fix login"), "{work}");
    assert!(before(&oss, "api", "oss") && before(&oss, "oss", "tidy"), "{oss}");
    assert!(!docs.contains("work") && before(&docs, "docs", "guide"), "a name that is only one's own has nothing beside it: {docs}");
    // The other of the two is gone, and what is left is called by its own name again.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.tabs.retain(|tab| tab.focused != TIDY);
            ws.active = 0;
        })
    });
    let alone = lead_of(cx, &workspace, LOGIN);
    assert!(!alone.contains("work") && before(&alone, "api", "fix login"), "{alone}");
}

#[gpui_kit::test]
fn a_pane_of_another_computer_says_the_computer_between_its_project_and_its_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _told, _away) = scene(cx);
    let here = lead_of(cx, &workspace, GUIDE);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".to_string())));
    let there = lead_of(cx, &workspace, GUIDE);
    assert_ne!(here, there, "a banner of a project that is on another computer says so");
    assert!(before(&there, "docs", "devbox") && before(&there, "devbox", "guide"), "{there}");
}

#[gpui_kit::test]
fn a_tab_that_was_renamed_is_called_by_its_new_name_in_the_next_banner(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, GUIDE, Kind::Finished, None, Some("Finished after 2 min"));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[2].name = Some("release notes".to_string())));
    attend(cx, handle, &workspace, GUIDE, Kind::Waiting, None, Some("Permission: Run `ls`"));
    let notes = told.borrow();
    assert!(notes[0].title.contains("guide") && notes[1].title.contains("release notes"), "{:?}", notes.iter().map(|note| &note.title).collect::<Vec<_>>());
    assert_eq!(notes[0].anchor, notes[1].anchor, "and it is the same Thread and the same project that a press looks for");
}

#[gpui_kit::test]
fn what_a_person_hides_is_a_mask_in_the_first_line_as_it_is_on_the_tab(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, _told, _away) = scene(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].name = Some("me@work.com".to_string())));
    assert!(lead_of(cx, &workspace, LOGIN).contains("me@work.com"), "what is not hidden is said as it is");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.hide_private = true));
    let hidden = lead_of(cx, &workspace, LOGIN);
    assert!(!hidden.contains("me@work.com") && hidden.contains(crate::privacy::EMAIL_MASK), "{hidden}");
}

#[gpui_kit::test]
fn a_tab_that_is_muted_says_nothing_and_a_tab_that_is_not_still_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    let tab = cx.update(|cx| workspace.read(cx).tabs[0].id);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_tab_muted(tab, true, cx)));
    attend(cx, handle, &workspace, LOGIN, Kind::Waiting, None, Some("Permission: Run `ls`"));
    assert!(told.borrow().is_empty(), "the muted tab is quiet whatever its banner would begin with: {:?}", told.borrow());
    attend(cx, handle, &workspace, GUIDE, Kind::Waiting, None, Some("Permission: Run `ls`"));
    assert_eq!(told.borrow().len(), 1, "a tab beside it is not");
}

#[gpui_kit::test]
fn a_banner_keeps_the_project_and_the_thread_of_its_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, TIDY, Kind::Finished, None, Some("Finished after 4 min"));
    let notes = told.borrow();
    assert_eq!(notes[0].anchor, Some(Anchor { project: Some(PathBuf::from(API_OSS)), thread: Some("tidy-thread".to_string()), recipient: None }));
}

// ---- where a press comes to --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_comes_to_the_thread_where_it_went_when_the_number_of_its_pane_is_not_the_one_it_was_told_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, LOGIN, Kind::Finished, None, Some("Finished after 4 min"));
    let anchor = told.borrow()[0].anchor.clone();
    // The Thread is carried to another pane, in another tab of the same project, and the pane of the number now holds another conversation.
    let moved_to: PaneId = 61;
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| tab_in(ws, &[moved_to], "again", Some(API_WORK), window, cx));
    })
    .unwrap();
    hold_thread(cx, &workspace, moved_to, "Claude Code", "login-thread");
    hold_thread(cx, &workspace, LOGIN, "Claude Code", "another-thread");
    assert!(press(cx, handle, &workspace, LOGIN, anchor.as_ref()), "the pane that holds the Thread is reached");
    assert_eq!(front_pane(cx, &workspace), moved_to, "and it is the one in front, not the pane of the number");
}

#[gpui_kit::test]
fn a_press_comes_to_the_tab_of_the_project_when_its_thread_has_gone_and_says_that_the_tab_was_closed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, LOGIN, Kind::Finished, None, Some("Finished after 4 min"));
    let anchor = told.borrow()[0].anchor.clone();
    // The Thread's tab is closed, and a tab of the same project is left.
    let other: PaneId = 62;
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.tabs.retain(|tab| tab.focused != LOGIN);
            ws.panes.remove(&LOGIN);
            tab_in(ws, &[other], "docs again", Some(API_WORK), window, cx);
            ws.active = 0;
        });
    })
    .unwrap();
    assert!(!press(cx, handle, &workspace, LOGIN, anchor.as_ref()), "there is nothing of the pane to reach");
    assert_eq!(front_pane(cx, &workspace), other, "the project's own tab is shown");
    assert!(quiet_line(cx, &workspace).is_some(), "and a quiet line says that the tab is gone");
}

#[gpui_kit::test]
fn a_press_comes_to_the_pane_that_took_the_thread_over_when_its_agent_was_switched(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, LOGIN, Kind::Finished, None, Some("Finished after 4 min"));
    let anchor = told.borrow()[0].anchor.clone();
    switch_the_agent_of_login(cx, handle, &workspace, "fix login");
    assert!(press(cx, handle, &workspace, LOGIN, anchor.as_ref()), "the pane that took the Thread over is reached");
    assert_eq!(front_pane(cx, &workspace), WENT_ON, "and it is the one in front, not the first tab of the project");
    assert_eq!(quiet_line(cx, &workspace), None, "a Thread that went on is no tab that was closed");
}

#[gpui_kit::test]
fn a_banner_told_while_what_is_private_is_hidden_finds_the_thread_after_its_agent_was_switched(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.tabs[0].name = Some("me@work.com".to_string());
            ws.config.hide_private = true;
        })
    });
    attend(cx, handle, &workspace, LOGIN, Kind::Waiting, None, Some("Permission: Run `ls`"));
    let (title, anchor) = {
        let notes = told.borrow();
        (notes[0].title.clone(), notes[0].anchor.clone())
    };
    assert!(!title.contains("me@work.com") && title.contains(crate::privacy::EMAIL_MASK), "the first line of the banner is a mask: {title}");
    switch_the_agent_of_login(cx, handle, &workspace, "me@work.com");
    assert!(press(cx, handle, &workspace, LOGIN, anchor.as_ref()), "the pane that took the Thread over is reached");
    assert_eq!(front_pane(cx, &workspace), WENT_ON);
    assert_eq!(quiet_line(cx, &workspace), None);
}

#[gpui_kit::test]
fn a_press_on_a_banner_whose_pane_project_and_thread_are_all_gone_changes_nothing_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, GUIDE, Kind::Finished, None, Some("Finished after 4 min"));
    let anchor = told.borrow()[0].anchor.clone();
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.tabs.retain(|tab| tab.focused != GUIDE);
            ws.panes.remove(&GUIDE);
            ws.active = 0;
        })
    });
    let before_press = front_pane(cx, &workspace);
    assert!(!press(cx, handle, &workspace, GUIDE, anchor.as_ref()));
    assert_eq!(front_pane(cx, &workspace), before_press, "the window is left as it is");
    assert!(quiet_line(cx, &workspace).is_some(), "and says that the tab is gone");
}

#[gpui_kit::test]
fn a_banner_that_kept_nothing_goes_to_the_number_it_was_told_for_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _told, _away) = scene(cx);
    assert!(press(cx, handle, &workspace, TIDY, None), "an older banner finds its pane");
    assert_eq!(front_pane(cx, &workspace), TIDY);
    assert!(!press(cx, handle, &workspace, 99, None), "and one whose pane is gone finds none");
}

#[gpui_kit::test]
fn a_press_with_the_thread_still_where_it_was_comes_to_that_pane_and_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx);
    attend(cx, handle, &workspace, GUIDE, Kind::Finished, None, Some("Finished after 4 min"));
    let anchor = told.borrow()[0].anchor.clone();
    assert!(press(cx, handle, &workspace, GUIDE, anchor.as_ref()));
    assert_eq!(front_pane(cx, &workspace), GUIDE);
    assert_eq!(quiet_line(cx, &workspace), None, "a press that found its Thread has nothing to say");
}

// ---- an agent that works in a window of its own ------------------------------------------------------------------------

#[gpui_kit::test]
fn the_ask_of_an_agent_in_a_window_of_its_own_begins_where_that_window_says_it_is_and_keeps_its_thread(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let in_a_tab = cx.update(|cx| first.read(cx).banner_place_anywhere(2, cx)).expect("the window holds the pane");
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    cx.update(|cx| assert!(first.read(cx).banner_place(2, &[], cx).is_none(), "the window it came from does not hold it any more"));
    let (_, there) = seat_of(cx, &first, 2);
    let place = cx.update(|cx| first.read(cx).banner_place_anywhere(2, cx)).expect("the window of the agent says where it is");
    assert!(!place.0.trim().is_empty(), "it begins with a first line of its own");
    assert_eq!(cx.update(|cx| there.read(cx).banner_place(2, &[], cx)), Some(place.clone()), "which is its own window's");
    let thread = |place: &(String, Option<Anchor>)| place.1.as_ref().and_then(|anchor| anchor.thread.clone());
    assert_eq!(thread(&place), Some("session-two".to_string()), "and it keeps the Thread that the agent holds");
    assert_eq!(thread(&place), thread(&in_a_tab), "the same one that it held as a tab");
}

#[gpui_kit::test]
fn a_press_finds_a_thread_in_the_window_of_its_agent_when_the_pane_the_banner_was_told_for_holds_none(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    // The banner was told for the screen in pane 1 and kept the Thread that the agent of pane 2 holds, which is taken out into a window of its own.
    let anchor = Anchor { project: None, thread: Some("session-two".to_string()), recipient: None };
    assert!(move_it(cx, handle, &first, 2), "the agent is out");
    let before_press = cx.update(|cx| {
        let ws = first.read(cx);
        ws.tabs[ws.active].focused
    });
    let reached = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.reveal_banner(1, Some(&anchor), window, cx))).expect("the first window is open");
    cx.run_until_parked();
    assert!(reached, "the window that holds the Thread is brought forward");
    let after_press = cx.update(|cx| {
        let ws = first.read(cx);
        ws.tabs[ws.active].focused
    });
    assert_eq!(after_press, before_press, "and the pane of the number that the banner was told for is not shown in its place");
}
