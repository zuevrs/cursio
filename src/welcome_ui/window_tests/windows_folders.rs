//! The page of folders of the first run on Windows, where the names of a folder are not told apart by their letters, a person's folders may be spelled with letters that are not English, and the system's
//! dialog may give a folder in a spelling that the history of the agents does not use: the folder that the dialog gives is the row that the history has when they are one folder, a folder with
//! Russian names is the folder that the Thread opens in, and a dialog that gives nothing, a file or a folder that is gone changes neither the page nor the choice. Every file is in a home of the
//! test's own, no program is run and the system's dialog is a stand-in that answers what the test says.

#![cfg(windows)]

use super::first_thread::{History, choose, fetched, first_run_card, go_on, heard_so_far, nothing_written, offered, page_of};
use super::*;
use folders_page::stand_in_folders;

/// The folder spelled as Windows takes for the same one: in capitals, with `/` between its names.
fn spelled_otherwise(folder: &Path) -> PathBuf {
    PathBuf::from(folder.to_string_lossy().to_uppercase().replace('\\', "/"))
}

/// The lines of the page that say which folders it offers, and which is ticked.
fn folder_lines(said: &str) -> Vec<String> {
    said.lines().filter(|line| line.trim_start().starts_with("folder ")).map(|line| line.trim().to_string()).collect()
}

/// The line of the page that says which agent the first Thread is with. The test asks that it is the same line before and after, and that it names the agent, and does not hold the card to its words.
fn first_thread_line(said: &str) -> Option<String> {
    said.lines().map(str::trim).find(|line| line.starts_with("first thread:")).map(str::to_string)
}

/// A press on `Choose another folder...` and the dialog's answer.
fn ask_the_dialog(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, answer: Option<Vec<PathBuf>>) {
    click(cx, handle, view, "welcome-folders-other");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files && !options.multiple, "one folder: {options:?}");
        answer.clone()
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_folder_that_the_dialog_gives_in_another_spelling_is_the_row_of_the_history_that_is_ticked_and_not_a_second_row(cx: &mut TestAppContext) {
    let (home, places) = home_of("win-spelled");
    folder_of(&home, Agent::Claude);
    let (alpha, beta) = (offered(&home, "alpha"), offered(&home, "beta"));
    let beta_path = beta.path.clone();
    stand_in_folders(vec![alpha, beta]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    assert_eq!(before.len(), 2, "{before:?}");
    // The dialog gives `beta` as the system may spell it when the history spelled it another way: it is the second row, and it is ticked.
    ask_the_dialog(cx, handle, &view, Some(vec![spelled_otherwise(&beta_path)]));
    let said = describe(cx, &view);
    let after = folder_lines(&said);
    assert_eq!(after.len(), 2, "one folder is one row: {after:?}");
    assert!(after[1].starts_with("folder 2: beta,") && after[1].ends_with("[ticked]") && !after[0].ends_with("[ticked]"), "{after:?}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "the dialog selects, and does not start");
    // The review says it, and the Thread opens in the folder as the history had it.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review");
    assert!(describe(cx, &view).contains("  folder: beta ("), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == beta_path), "{heard:?}");
    finish(&home);
}

#[gpui_kit::test]
fn a_folder_with_russian_names_that_the_dialog_gives_is_the_folder_that_the_review_names_and_the_thread_opens_in(cx: &mut TestAppContext) {
    let (home, places) = home_of("win-russian");
    folder_of(&home, Agent::Claude);
    let work = home.join("Проекты").join("Тест");
    std::fs::create_dir_all(&work).unwrap();
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    // A clean machine: the one button of the page is the dialog.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    let given = work.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![given.clone()]));
    cx.run_until_parked();
    let said = describe(cx, &view);
    assert!(said.contains("  folder 1: Тест,") && said.contains("[ticked]") && !said.contains("  refused: "), "{said}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(review.contains("  agent: Claude Code (") && review.contains("  folder: Тест ("), "{review}");
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), told: Some(_), note: true }] if *folder == work), "{heard:?}");
    assert!(home.join(".claude/settings.json").exists(), "{:?}", files_under(&home, &places));
    finish(&home);
}

#[gpui_kit::test]
fn a_dialog_that_gives_nothing_a_file_or_a_folder_that_is_gone_changes_neither_the_page_nor_the_choice(cx: &mut TestAppContext) {
    let (home, places) = home_of("win-dialog-nothing");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folder-1");
    let before = describe(cx, &view);
    let rows = folder_lines(&before);
    assert!(rows[1].ends_with("[ticked]"), "{before}");
    let first_thread = first_thread_line(&before);
    assert!(first_thread.as_deref().is_some_and(|line| line.contains(Agent::Codex.title())), "{before}");
    let a_file = home.join("notes.txt");
    std::fs::write(&a_file, "not a folder").unwrap();
    let files_before = files_under(&home, &places);
    let gone = home.join("work").join("gone");
    // Cancelled, answered with no folder, a file, and a folder that is not there: the page and the agent are as they were. (A folder on a share of another computer is not asked for here: the test
    // asks the disk about nothing that is not in its own home.)
    for (what, answer) in [("cancelled", None), ("no folder", Some(vec![])), ("a file", Some(vec![a_file])), ("a folder that is gone", Some(vec![gone]))] {
        ask_the_dialog(cx, handle, &view, answer);
        let said = describe(cx, &view);
        assert_eq!(folder_lines(&said), rows, "{what}: {said}");
        assert_eq!(first_thread_line(&said), first_thread, "{what}: the agent that was chosen is still the one: {said}");
        assert_eq!(page_of(cx, &view), "folders", "{what}");
        assert_eq!(said.contains("  refused: "), !matches!(what, "cancelled" | "no folder"), "{what}: only a folder that cannot be opened is said on the page: {said}");
    }
    // The file that was given as an answer is the test's own, and it is the only file in the home.
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty(), "nothing was started or fetched");
    assert_eq!(files_under(&home, &places), files_before, "and nothing was written");
    // The folder that was ticked is the one that the review names.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(describe(cx, &view).contains("  folder: beta ("), "{}", describe(cx, &view));
    finish(&home);
}
