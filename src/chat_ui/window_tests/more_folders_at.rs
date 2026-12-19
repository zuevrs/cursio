//! An `@` in a Thread whose agent has more than one folder names the files of each of them by their own place; a folder that the agent was not told to have is not read, and a Thread that has no other folder is as it was.

use super::mentions_and_drafts::a_project;
use super::*;
use crate::project_folders::reach::{By, Entry, State, Told};
use crate::vendors::session_actions::{Route, Said};

/// What an engine says when it began a session and the agent has the folders in `given`.
pub(super) fn told(given: &[&Path]) -> Event {
    let entries = given
        .iter()
        .enumerate()
        .map(|(ix, place)| Entry { id: format!("fld-given{ix}"), place: place.display().to_string(), state: State::Given, why: None })
        .collect();
    let mut said = Said::starting(1, "claude", Route::Acp);
    said.folders_told = Some(Told { by: By::Request, entries });
    Event::Declared { said }
}

/// The places of the rows that the list of an `@` offers now, as they would be written.
fn places(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| view.read(cx).offering.as_ref().map(|offering| offering.rows.iter().map(Offer::text).collect()).unwrap_or_default())
}

fn type_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text(text, window, cx))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_at_names_the_file_of_each_folder_the_agent_has_by_its_own_place_and_never_a_folder_it_was_not_given(cx: &mut TestAppContext) {
    let (own, web, other) = (a_project("more-at-own"), a_project("more-at-web"), a_project("more-at-other"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![told(&[&web])]);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone()));
    type_at(cx, handle, &view, "see @READ");
    let way = crate::chat_ui::more_files::told_from(&web, &own);
    let offered = places(&view, cx);
    assert_eq!(offered, ["@README.md ".to_string(), format!("@{way}/README.md ")], "the Thread's own file, and then the one of the other folder by its place: {offered:?}");
    assert!(offered.iter().all(|row| !row.contains(&other.file_name().expect("a name").to_string_lossy().to_string())), "a folder that the agent was not given is not offered: {offered:?}");
    // What is chosen is written as the agent reads it from where it works.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), format!("see @{way}/README.md ")));
}

#[gpui_kit::test]
fn a_thread_that_has_no_other_folder_offers_the_files_of_its_own_alone_and_reads_no_other(cx: &mut TestAppContext) {
    let (own, web) = (a_project("more-at-alone-own"), a_project("more-at-alone-web"));
    let _ = web;
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone()));
    type_at(cx, handle, &view, "see @READ");
    assert_eq!(places(&view, cx), ["@README.md "]);
    cx.update(|cx| {
        let elsewhere = &view.read(cx).mentions.elsewhere;
        assert!(elsewhere.read.is_empty() && elsewhere.walking.is_empty(), "no other folder was walked for it");
    });
}

#[gpui_kit::test]
fn an_at_with_nothing_typed_offers_the_own_folders_files_and_no_file_of_another_folder(cx: &mut TestAppContext) {
    let (own, web) = (a_project("more-at-empty-own"), a_project("more-at-empty-web"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![told(&[&web])]);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone()));
    type_at(cx, handle, &view, "see @");
    let way = crate::chat_ui::more_files::told_from(&web, &own);
    let offered = places(&view, cx);
    assert!(offered.contains(&"@README.md ".to_string()), "the list was made, with the Thread's own file: {offered:?}");
    assert!(offered.iter().all(|row| !row.contains(&format!("{way}/"))), "an empty `@` is the Thread's own folder's: {offered:?}");
}

#[gpui_kit::test]
fn a_path_typed_after_an_at_names_the_file_of_another_folder_after_the_one_of_the_own(cx: &mut TestAppContext) {
    let (own, web) = (a_project("more-at-path-own"), a_project("more-at-path-web"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![told(&[&web])]);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(own.clone()));
    // The words are typed in one go: a second `add_text` puts a blank line before what it adds, and the `@` would be left behind.
    type_at(cx, handle, &view, "see @src/li");
    let way = crate::chat_ui::more_files::told_from(&web, &own);
    let offered = places(&view, cx);
    let at = |text: String| offered.iter().position(|row| *row == text);
    let (first, second) = (at("@src/lib.rs ".to_string()), at(format!("@{way}/src/lib.rs ")));
    assert!(first.is_some() && second.is_some() && first < second, "the own file, and then the one of the other folder by its place: {offered:?}");
}
