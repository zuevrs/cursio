//! The panel at the right turned to a repository that the Thread in front works in (`project_repos.rs`): which repositories a Thread offers, that a choice holds only for the pane it was made for and for a
//! folder that the agent has, and that nothing in the panel is asked of the agent's line for a repository that is not the agent's own. The windows are GPUI's test platform whose session is closed.

use super::project_repos::{Turned, kept_turn, repos_of};
use super::thread_export_tests::{a_terminal_and_a_thread, hears, show};
use super::*;
use crate::chat::Event;
use crate::project_folders::reach::{By, Entry, State, Told, Why};
use crate::vendors::session_actions::{Route, Said};
use gpui_kit::TestAppContext;

fn places(words: &[&str]) -> Vec<PathBuf> {
    words.iter().map(PathBuf::from).collect()
}

/// What an engine says when it began a session and the agent has the folders in `given` and was held back from the ones in `held`.
pub(super) fn told(given: &[&str], held: &[&str]) -> Event {
    let mut entries: Vec<Entry> = given
        .iter()
        .enumerate()
        .map(|(ix, place)| Entry { id: format!("fld-given{ix}"), place: (*place).to_string(), state: State::Given, why: None })
        .collect();
    entries.extend(held.iter().enumerate().map(|(ix, place)| Entry { id: format!("fld-held{ix}"), place: (*place).to_string(), state: State::Held, why: Some(Why::Missing) }));
    let mut said = Said::starting(1, "claude", Route::Acp);
    said.folders_told = Some(Told { by: By::Request, entries });
    Event::Declared { said }
}

pub(super) fn opens() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w/app".into(), ready: true, session: Some("s-repos".into()) }]
}

#[test]
fn a_thread_with_one_folder_has_no_row_and_one_with_more_names_its_own_first() {
    let own = Path::new("/w/app");
    assert!(repos_of(own, &[]).is_empty(), "nothing to choose between");
    assert!(repos_of(own, &places(&["/w/app"])).is_empty(), "its own folder told again is still one folder");
    let repos = repos_of(own, &places(&["/w/web", "/w/api", "/w/web"]));
    let told: Vec<(&str, bool)> = repos.iter().map(|repo| (repo.label.as_str(), repo.own)).collect();
    assert_eq!(told, [("app", true), ("web", false), ("api", false)], "its own first, the others as they were told, each once");
    assert_eq!(repos[1].place, PathBuf::from("/w/web"), "the place is what the panel is turned to");
}

#[test]
fn two_repositories_that_end_in_the_same_word_are_told_apart_by_their_places() {
    let repos = repos_of(Path::new("/w/shop/app"), &places(&["/w/blog/app", "/w/api"]));
    let words: Vec<&str> = repos.iter().map(|repo| repo.label.as_str()).collect();
    assert_eq!(words, ["/w/shop/app", "/w/blog/app", "api"], "the name that two of them share is not enough, and the one that is alone keeps its short one");
}

#[test]
fn a_choice_holds_for_the_pane_it_was_made_for_and_for_a_folder_that_the_agent_has() {
    let turned = Turned { pane: 3, place: PathBuf::from("/w/web") };
    let has = places(&["/w/web", "/w/api"]);
    assert_eq!(kept_turn(Some(&turned), Some(3), &has), Some(PathBuf::from("/w/web")));
    assert_eq!(kept_turn(None, Some(3), &has), None, "no choice, the panel follows the pane");
    assert_eq!(kept_turn(Some(&turned), Some(4), &has), None, "another pane is in front: the choice was for the first");
    assert_eq!(kept_turn(Some(&turned), None, &has), None, "no pane in front");
    assert_eq!(kept_turn(Some(&turned), Some(3), &places(&["/w/api"])), None, "the agent does not have the folder any more");
    assert_eq!(kept_turn(Some(&turned), Some(3), &[]), None);
}

#[gpui_kit::test]
fn the_panel_is_turned_to_a_repository_the_agent_has_and_goes_back_to_the_folder_of_the_pane_when_it_no_longer_holds(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let own = std::env::temp_dir();
    let follows = |cx: &mut TestAppContext| workspace.update(cx, |ws, cx| ws.panel_directory(cx));
    assert!(cx.update(|cx| workspace.read(cx).thread_repos(cx)).is_empty(), "a Thread that has been told nothing offers no repository");
    let mut events = opens();
    events.push(told(&["/w/web", "/w/api"], &["/w/gone"]));
    hears(cx, &workspace, thread, events);
    let repos = cx.update(|cx| workspace.read(cx).thread_repos(cx));
    assert_eq!(repos.len(), 3, "its own and the two that the agent has; the one it was held back from is not a repository of this Thread");
    assert!(repos[0].own && repos[0].place == own);
    assert_eq!(follows(cx), Some(own.clone()), "no choice yet: the panel is where the pane is");

    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/web")), cx));
    assert_eq!(follows(cx), Some(PathBuf::from("/w/web")));
    assert!(workspace.update(cx, |ws, _| ws.panel_is_turned()));
    let said = cx.update(|cx| {
        let mut out = String::new();
        workspace.read(cx).repos_describe(&mut out, cx);
        out
    });
    assert!(said.starts_with("repos: ") && said.contains("*web") && !said.contains("*api") && !said.contains("*app"), "{said}");

    workspace.update(cx, |ws, cx| ws.turn_panel_to(None, cx));
    assert_eq!(follows(cx), Some(own.clone()), "the Thread's own folder is a choice too");
    assert!(!workspace.update(cx, |ws, _| ws.panel_is_turned()));

    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/api")), cx));
    hears(cx, &workspace, thread, vec![told(&["/w/web"], &[])]);
    assert_eq!(follows(cx), Some(own.clone()), "the agent says it does not have the folder: the panel goes back");
    assert!(!workspace.update(cx, |ws, _| ws.panel_is_turned()), "and the choice is let go, not kept for when the folder comes back");

    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/web")), cx));
    show(cx, handle, &workspace, 0);
    let terminal_folder = cx.update(|cx| workspace.read(cx).panes[&terminal].terminal.read(cx).cwd.clone());
    assert_eq!(follows(cx), terminal_folder.or_else(|| workspace.update(cx, |ws, cx| ws.current_directory(cx))), "another pane is in front: the panel follows that pane");
    assert!(!workspace.update(cx, |ws, _| ws.panel_is_turned()));
}

#[gpui_kit::test]
fn a_computer_other_than_this_one_offers_no_repository_and_a_pane_that_is_no_thread_offers_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let mut events = opens();
    events.push(told(&["/w/web"], &[]));
    hears(cx, &workspace, thread, events);
    assert_eq!(cx.update(|cx| workspace.read(cx).thread_repos(cx)).len(), 2);
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    assert!(cx.update(|cx| workspace.read(cx).thread_repos(cx)).is_empty(), "the folders are of this Mac: the panel of a window that is on another Computer shows what is over there");
    workspace.update(cx, |ws, _| ws.machine = None);
    show(cx, handle, &workspace, 0);
    assert!(cx.update(|cx| workspace.read(cx).thread_repos(cx)).is_empty(), "a pane that is no Thread has no folders besides its own");
}
