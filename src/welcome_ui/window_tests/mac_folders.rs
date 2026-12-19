//! The page of folders of the first run on a Mac, where a person's folders have blanks and Russian names, the disk takes a letter written whole and the same letter written as a letter and a mark
//! for one (`ё` is one character, or `е` and a mark over it), and the system may refuse to let a folder be read: the folder that the dialog gives is the folder that the review names and the Thread
//! opens in, a folder that the history has in the other spelling of its letters is that row and not a second one, and a folder that cannot be read changes neither the page nor the choice and is
//! taken once it can be. Every file is in a home of the test's own, no program is run and the system's dialog is a stand-in that answers what the test says.

#![cfg(unix)]

use super::first_thread::{History, fetched, first_run_card, go_on, heard_so_far, nothing_written, offered, page_of};
use super::*;
use folders_page::stand_in_folders;

/// A folder as a person's keyboard names it: a blank, and the letters `ё` and `й` each as one character.
const COMPOSED: &str = "Тёмный й проект";
/// The same name with the two letters as a letter and a mark over it, as an older disk, a download or another program may have written it.
#[cfg(target_os = "macos")]
const DECOMPOSED: &str = "Те\u{308}мный и\u{306} проект";

/// The lines of the page that say which folders it offers, and which is ticked.
pub(super) fn folder_lines(said: &str) -> Vec<String> {
    said.lines().filter(|line| line.trim_start().starts_with("folder ")).map(|line| line.trim().to_string()).collect()
}

/// A press on `Choose another folder...` and the dialog's answer.
pub(super) fn ask_the_dialog(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, answer: Option<Vec<PathBuf>>) {
    click(cx, handle, view, "welcome-folders-other");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files && !options.multiple, "one folder: {options:?}");
        answer.clone()
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_folder_with_blanks_and_russian_names_that_the_dialog_gives_is_the_folder_that_the_review_names_and_the_thread_opens_in(cx: &mut TestAppContext) {
    let (home, places) = home_of("mac-russian");
    folder_of(&home, Agent::Claude);
    let work = home.join("Мои проекты").join(COMPOSED);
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
    assert!(said.contains(&format!("  folder 1: {COMPOSED},")) && said.contains("[ticked]") && !said.contains("  refused: "), "{said}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "the dialog selects, and does not start");
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    // The review says the folder whole, with its blank and the folder it stands in.
    let line = review.lines().find(|line| line.trim_start().starts_with("folder: ")).unwrap_or_default();
    assert!(review.contains("  agent: Claude Code (") && line.contains(COMPOSED) && line.contains("Мои проекты"), "{review}");
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), told: Some(_), note: true }] if *folder == work), "{heard:?}");
    assert!(home.join(".claude/settings.json").exists(), "{:?}", files_under(&home, &places));
    finish(&home);
}

/// The history of an agent that was run from a shell that typed the name with its marks apart has the folder that the dialog gives in the other spelling: a Mac's disk takes them for one folder,
/// so the page has one row for it, with what the history says of it, ticked.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_folder_that_the_dialog_gives_in_the_other_spelling_of_its_letters_is_the_row_of_the_history_that_is_ticked_and_not_a_second_row(cx: &mut TestAppContext) {
    use crate::welcome::folders::Folder;
    let (home, places) = home_of("mac-spelled");
    folder_of(&home, Agent::Claude);
    let parent = home.join("Мои проекты");
    let work = parent.join(COMPOSED);
    std::fs::create_dir_all(&work).unwrap();
    let spelled_apart = parent.join(DECOMPOSED);
    assert_ne!(spelled_apart, work, "the two spellings are two paths");
    if !spelled_apart.is_dir() {
        // A disk that tells the two apart has two folders, and there is nothing to say of it here.
        finish(&home);
        return;
    }
    let history = Folder {
        path: spelled_apart.clone(),
        name: DECOMPOSED.to_string(),
        shown: format!("/Мои проекты/{DECOMPOSED}"),
        agent: Some(crate::sessions::Product::Claude),
        ago: "1h ago".to_string(),
        editor: None,
    };
    stand_in_folders(vec![offered(&home, "alpha"), history]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(folder_lines(&describe(cx, &view)).len(), 2, "{}", describe(cx, &view));
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let after = folder_lines(&describe(cx, &view));
    assert_eq!(after.len(), 2, "one folder is one row: {after:?}");
    assert!(after[1].ends_with("[ticked]") && !after[0].ends_with("[ticked]"), "the row of the history is the ticked one: {after:?}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "the dialog selects, and does not start");
    // The Thread opens in the folder that the history named, which is the folder that the dialog gave.
    go_on(cx, handle, &view, "welcome-folders-start");
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == spelled_apart), "{heard:?}");
    assert_eq!(crate::os_fs::canonical(&spelled_apart).unwrap(), crate::os_fs::canonical(&work).unwrap(), "it is the one folder");
    finish(&home);
}

/// A folder that the dialog gives and the system will not let be read (what a refused grant looks like to a program that is not let into a place) is said on the page and STAYS there, ticked at the
/// top, over the rows that were there, with the agent and the files as they were; Continue says the same of it, and the same folder, once it may be read, is taken and is the Thread's folder.
///
/// MENDED to the new fact (the folder that was chosen stays through a refusal that the person can mend, `Refused::stays`): this test used to have the refused folder left off the page and Continue go on
/// with the folder that was ticked before, which left a person who had just allowed the folder with no row to press Continue on and a dialog to walk through again, for a path that may be long.
#[gpui_kit::test]
fn a_folder_that_the_system_will_not_let_be_read_is_said_on_the_page_and_the_same_folder_is_taken_once_it_may_be(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (home, places) = home_of("mac-refused");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let shut = home.join("Закрытая папка");
    std::fs::create_dir_all(&shut).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&shut).is_ok() {
        // Whoever may read everything is no test of a refusal.
        finish(&home);
        return;
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = describe(cx, &view);
    let rows = folder_lines(&before);
    assert_eq!(rows.len(), 2, "{before}");
    let files_before = files_under(&home, &places);
    ask_the_dialog(cx, handle, &view, Some(vec![shut.clone()]));
    let said = describe(cx, &view);
    let kept = folder_lines(&said);
    assert_eq!(kept.len(), 3, "the folder that was chosen is a row, over the two that were there: {said}");
    assert!(kept[0].starts_with("folder 1: Закрытая папка,") && kept[0].ends_with("[ticked]"), "{kept:?}");
    let bare = |line: &String| line.split_once(": ").map(|(_, row)| row.trim_end_matches(" [ticked]").to_string()).unwrap_or_default();
    assert_eq!(kept[1..].iter().map(bare).collect::<Vec<_>>(), rows.iter().map(bare).collect::<Vec<_>>(), "the rows that were there are as they were: {said}");
    assert_eq!(page_of(cx, &view), "folders");
    assert!(said.contains("  refused: ") && said.contains("Закрытая папка") && said.contains("cannot be read"), "{said}");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files_before, "nothing was started, fetched or written");
    // Continue does not go on with another folder in its place: it says the same of the one that was chosen, which stays ticked.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "folders", "{}", describe(cx, &view));
    assert_eq!(folder_lines(&describe(cx, &view)), kept);
    assert!(describe(cx, &view).contains("  refused: ") && heard_so_far(&heard).is_empty(), "{}", describe(cx, &view));
    // The person lets the folder be read, and presses Continue: it is the folder of the review, with no second walk through the dialog.
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review", "{}", describe(cx, &view));
    assert!(describe(cx, &view).contains("  folder: Закрытая папка ("), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == shut), "{heard:?}");
    finish(&home);
}
