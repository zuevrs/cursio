//! The page of folders and the row that asks for the recent folders of the person's editors (`welcome_ui::editors`): nothing of an editor is read until the row is pressed, what the press adds comes after
//! the folders that the agents' history gave and does not move the tick, a folder that is on the page already is not added a second time, an answer of none is said and is not asked for again, a clean
//! machine can take its first folders from there, and what the page always had (Skip, the system's dialog, the second look at the ticked folder when Continue is pressed) is as it was. The lists of
//! the editors are given to the test (`stand_in_editors`): nothing of this Mac's editors is ever read, and every file is in a home of the test's own.

#![cfg(unix)]

use super::first_thread::{History, first_run_card, go_on, heard_so_far, nothing_written, offered, page_of};
use super::*;
use crate::welcome::folders::{EDITORS, EDITORS_NONE, FIRST, Folder};
use folders_page::{editor_reads, stand_in_editors, stand_in_folders};

/// A folder that an editor listed, made in the home of the test.
fn listed(home: &Path, name: &str, editor: &'static str) -> Folder {
    let path = home.join("code").join(name);
    std::fs::create_dir_all(&path).unwrap();
    Folder::from_editor(&path, Some(home), editor)
}

/// What the editors gave to the cards of this test is taken back when the test ends, for the thread may run another.
struct Editors;

impl Drop for Editors {
    fn drop(&mut self) {
        stand_in_editors(Vec::new());
    }
}

/// The lines of the page that say which folders it offers, and which is ticked.
fn folder_lines(said: &str) -> Vec<String> {
    said.lines().filter(|line| line.trim_start().starts_with("folder ")).map(|line| line.trim().to_string()).collect()
}

/// What the page says of the row of the editors.
fn editors_line(said: &str) -> String {
    said.lines().find_map(|line| line.trim().strip_prefix("editors: ").map(str::to_string)).unwrap_or_default()
}

#[gpui_kit::test]
fn nothing_of_an_editor_is_read_while_the_page_is_shown_and_skip_reads_nothing_either(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-unasked");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    stand_in_editors(vec![listed(&home, "beta", "VS Code")]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "folders", "{said}");
    assert_eq!(editors_line(&said), format!("[{EDITORS}]"), "the row asks, in the words of the page: {said}");
    assert!(drawn(cx, handle).iter().any(|name| name == "welcome-folders-editors"), "the row is drawn");
    assert_eq!(folder_lines(&said).len(), 1, "only the folder that the history gave: {said}");
    assert_eq!(editor_reads(), 0, "no list of an editor was looked at while the page was shown");
    // Skip ends the card with nothing written, and the editors were never asked.
    go_on(cx, handle, &view, "welcome-folders-skip");
    assert_eq!(editor_reads(), 0, "Skip reads nothing of an editor");
    assert!(nothing_written(&home, &places) && heard_so_far(&heard).iter().all(|heard| !matches!(heard, Heard::Started { .. })), "nothing was written or started");
    finish(&home);
}

#[gpui_kit::test]
fn the_press_puts_the_editors_folders_after_the_history_with_the_editor_at_their_end_and_the_tick_stays(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-added");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    stand_in_editors(vec![listed(&home, "gamma", "VS Code"), listed(&home, "delta", "Cursor")]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(folder_lines(&describe(cx, &view))[0].ends_with("[ticked]"));
    click(cx, handle, &view, "welcome-folders-editors");
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert_eq!(editor_reads(), 1, "one press is one read");
    assert_eq!(lines.len(), 4, "{said}");
    assert!(lines[0].contains("alpha") && lines[0].ends_with("[ticked]"), "the tick stays where it was: {lines:?}");
    assert!(lines[1].contains("beta") && lines[2].contains("gamma") && lines[2].contains("VS Code") && lines[3].contains("delta") && lines[3].contains("Cursor"), "after the history, in the order the editors gave: {lines:?}");
    assert_eq!(editors_line(&said), "2 added", "{said}");
    assert!(!drawn(cx, handle).iter().any(|name| name == "welcome-folders-editors"), "the row is gone once the folders are on the page, which say where they came from");
    // The press changed nothing outside the page: nothing was written, trusted or started.
    assert!(nothing_written(&home, &places) && heard_so_far(&heard).is_empty(), "adding rows is not starting in them");
    // Continue goes on with the ticked folder, as it always did, and the review says what will be done.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review");
    assert!(describe(cx, &view).contains("alpha"), "{}", describe(cx, &view));
    finish(&home);
}

#[gpui_kit::test]
fn a_folder_that_the_page_has_already_is_not_added_a_second_time(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-twice");
    folder_of(&home, Agent::Claude);
    let alpha = offered(&home, "alpha");
    stand_in_folders(vec![alpha.clone()]);
    let _history = History;
    // The editor lists the same folder, and another one.
    stand_in_editors(vec![Folder::from_editor(&alpha.path, Some(home.as_path()), "VS Code"), listed(&home, "beta", "VS Code")]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-editors");
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert_eq!(lines.len(), 2, "{said}");
    assert!(lines[0].contains("alpha") && lines[0].contains("Claude") && lines[1].contains("beta"), "the history's row of the folder stays as it was: {lines:?}");
    assert_eq!(editors_line(&said), "1 added", "{said}");
    finish(&home);
}

#[gpui_kit::test]
fn an_answer_of_none_is_said_and_the_editors_are_not_asked_again(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-none");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    stand_in_editors(Vec::new());
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-editors");
    let said = describe(cx, &view);
    assert_eq!(editors_line(&said), EDITORS_NONE, "{said}");
    assert_eq!(folder_lines(&said).len(), 1, "the page is as it was: {said}");
    assert!(drawn(cx, handle).iter().any(|name| name == "welcome-folders-editors"), "the answer stays where the question was");
    // The row is no longer a button: another press reads nothing.
    click(cx, handle, &view, "welcome-folders-editors");
    assert_eq!(editor_reads(), 1, "asked once");
    assert_eq!(editors_line(&describe(cx, &view)), EDITORS_NONE);
    finish(&home);
}

#[gpui_kit::test]
fn a_clean_machine_takes_its_first_folders_from_the_editors_and_keeps_skip_and_the_systems_dialog(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-clean");
    folder_of(&home, Agent::Claude);
    let _history = History;
    stand_in_editors(vec![listed(&home, "gamma", "VS Code")]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    let before = describe(cx, &view);
    assert!(before.contains(&format!("[{FIRST}]")) && folder_lines(&before).is_empty(), "no history: the page's own button is the dialog: {before}");
    assert_eq!(editors_line(&before), format!("[{EDITORS}]"), "the row is offered on a clean machine too: {before}");
    assert_eq!(editor_reads(), 0);
    click(cx, handle, &view, "welcome-folders-editors");
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert_eq!(lines.len(), 1, "{said}");
    assert!(lines[0].contains("gamma") && lines[0].contains("VS Code") && lines[0].ends_with("[ticked]"), "{lines:?}");
    let names = drawn(cx, handle);
    for want in ["welcome-folders-skip", "welcome-folders-other", "welcome-folders-start", "welcome-back"] {
        assert!(names.iter().any(|name| name == want), "{want} is not drawn: {names:?}");
    }
    assert!(said.contains("[Continue]") && !said.contains(&format!("[{FIRST}]")), "the foot's button goes on with the folder now: {said}");
    finish(&home);
}

#[gpui_kit::test]
fn a_folder_chosen_by_hand_afterwards_goes_to_the_top_and_the_editors_folders_stay(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-by-hand");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    stand_in_editors(vec![listed(&home, "gamma", "JetBrains")]);
    let _editors = Editors;
    let by_hand = home.join("mine");
    std::fs::create_dir_all(&by_hand).unwrap();
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-editors");
    click(cx, handle, &view, "welcome-folders-other");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    let given = by_hand.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![given.clone()]));
    cx.run_until_parked();
    let lines = folder_lines(&describe(cx, &view));
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].contains("mine") && lines[0].ends_with("[ticked]"), "the chosen folder is first and ticked: {lines:?}");
    assert!(lines[1].contains("alpha") && lines[2].contains("gamma") && lines[2].contains("JetBrains"), "what the history and the editors gave stays: {lines:?}");
    finish(&home);
}

#[gpui_kit::test]
fn a_folder_of_an_editor_that_is_gone_when_continue_is_pressed_is_said_and_taken_off_and_the_others_stay(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-gone");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let gamma = listed(&home, "gamma", "VS Code");
    stand_in_editors(vec![gamma.clone(), listed(&home, "delta", "VS Code")]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-editors");
    click(cx, handle, &view, "welcome-folder-1");
    assert!(folder_lines(&describe(cx, &view))[1].ends_with("[ticked]"));
    // The folder goes between the read and Continue: it is looked at once more, and not trusted because an editor listed it.
    std::fs::remove_dir_all(&gamma.path).unwrap();
    go_on(cx, handle, &view, "welcome-folders-start");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "folders", "the card stays on the page: {said}");
    assert!(said.contains("  refused: "), "{said}");
    let lines = folder_lines(&said);
    assert_eq!(lines.len(), 2, "the folder that is gone is off the page and the rest stay: {lines:?}");
    assert!(lines.iter().all(|line| !line.contains("gamma")) && lines.iter().any(|line| line.contains("delta")), "{lines:?}");
    finish(&home);
}

#[gpui_kit::test]
fn the_row_and_its_answer_are_in_the_language_of_the_window(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let (home, places) = home_of("editors-russian");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    stand_in_editors(Vec::new());
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    click(cx, handle, &view, "welcome-next");
    assert_eq!(editors_line(&describe(cx, &view)), "[Добавить недавние папки из ваших редакторов]");
    click(cx, handle, &view, "welcome-folders-editors");
    assert_eq!(editors_line(&describe(cx, &view)), "В ваших редакторах нет недавних папок.");
    finish(&home);
}

#[gpui_kit::test]
fn late_history_keeps_the_reviewed_editor_folder_even_when_history_lists_it_too(cx: &mut TestAppContext) {
    let (home, places) = home_of("editors-late-history");
    folder_of(&home, Agent::Claude);
    let _history = History;
    stand_in_folders(Vec::new());
    let chosen = listed(&home, "delta", "Cursor");
    stand_in_editors(vec![listed(&home, "gamma", "Cursor"), chosen.clone()]);
    let _editors = Editors;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-editors");
    click(cx, handle, &view, "welcome-folder-1");
    go_on(cx, handle, &view, "welcome-folders-start");
    let recent = Folder { agent: Some(crate::sessions::Product::Claude), editor: None, ..chosen.clone() };
    let history = vec![offered(&home, "alpha"), recent];
    cx.update(|cx| view.update(cx, |view, cx| view.folders_read(history, cx)));
    cx.update(|cx| assert_eq!(view.read(cx).selected_folder(), Some(chosen.path.clone())));
    assert!(heard_so_far(&heard).is_empty());
    finish(&home);
}
