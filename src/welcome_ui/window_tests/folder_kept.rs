//! The folder that a person chose on the first run is the folder that stays: through what the system does to it (it keeps the folder closed, or a prompt of macOS that waits for the person has
//! not been answered), through a dialog that is cancelled, through a review that is pressed after the folder was closed again, and through the sign-in of an agent that has to sign in. The row
//! stays where the person put it, ticked, and says what is wrong; the press that follows takes that very folder once it may be read, and one Thread opens in it. A folder that is gone is another
//! matter, and goes off the page. Every file is in a home of the test's own and no program is run: the refusal is a folder whose mode is 000, or a question of the disk that does not come back
//! (`stuck_disk`), and the sign-in is the answer of a stand-in. The folders are called as a person on a Mac calls them: a Russian name, and blanks.

#![cfg(unix)]

use super::first_thread::{History, choose, fetched, first_run_card, go_on, heard_so_far, nothing_written, offered, page_of};
use super::mac_folders::{ask_the_dialog, folder_lines};
use super::sign_in_resume::{check_again, signed, who_and_where};
use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use folders_page::stand_in_folders;
use std::os::unix::fs::PermissionsExt as _;

/// The name of the folder that the person works in.
const WORK: &str = "Тёмный й проект";

/// The folder of a person who keeps their work under a Russian name with blanks, made in the home of the test.
fn work_in(home: &Path) -> PathBuf {
    let work = home.join("Мои проекты").join(WORK);
    std::fs::create_dir_all(&work).unwrap();
    work
}

/// A folder that the system keeps closed, for the length of a test: its mode is 000 (a program that was not let in sees the same), and it is opened again when the test ends however it ends, so that
/// the home that holds it can be taken away.
struct Shut(PathBuf);

impl Shut {
    /// The folder, closed. None where whoever runs the test may read everything, which is no test of a refusal.
    fn closed(folder: &Path) -> Option<Shut> {
        let shut = Shut(folder.to_path_buf());
        shut.close();
        std::fs::read_dir(folder).is_err().then_some(shut)
    }

    fn close(&self) {
        std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o000)).unwrap();
    }

    /// The person lets the folder be read.
    fn open(&self) {
        std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

impl Drop for Shut {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// What the page says is wrong with the folder that it was asked for, when it says.
fn refused_of(said: &str) -> Option<String> {
    said.lines().find_map(|line| line.trim().strip_prefix("refused: ").map(str::to_string))
}

/// What the page must say of a folder that is in trouble now: its name and the words that the check of a folder gives of it (the page says what the check says, whatever the words are).
fn said_of(folder: &Path) -> String {
    let words = crate::workspace::Workspace::folder_trouble_of(folder).expect("the folder is in trouble");
    format!("{} {words}.", crate::projects::shown(folder, crate::procinfo::home().as_deref()))
}

/// The rows of the page as they are, but for their number and their tick: what a row says of its folder.
fn rows_as_said(lines: &[String]) -> Vec<String> {
    lines.iter().map(|line| line.split_once(": ").map(|(_, row)| row.trim_end_matches(" [ticked]").to_string()).unwrap_or_default()).collect()
}

/// Asserts that the first row of the page is the folder of the test's work, ticked, and that the rows that were there before are under it as they were. The rows of the page.
fn work_is_first_and_ticked(said: &str, before: &[String]) -> Vec<String> {
    let kept = folder_lines(said);
    assert_eq!(kept.len(), before.len() + 1, "the folder that was chosen is a row, over the ones that were there: {said}");
    assert!(kept[0].starts_with(&format!("folder 1: {WORK},")) && kept[0].ends_with("[ticked]"), "{kept:?}");
    assert_eq!(rows_as_said(&kept[1..]), rows_as_said(before), "the rows that were there are as they were: {said}");
    kept
}

/// Nothing was written in the folders that the history offered: they are folders of the test, and they are empty as they were made.
fn offered_folders_are_empty(home: &Path) {
    for name in ["alpha", "beta"] {
        let folder = home.join("work").join(name);
        if folder.is_dir() {
            assert_eq!(std::fs::read_dir(&folder).map(Iterator::count).unwrap_or(0), 0, "{name} was left alone");
        }
    }
}

/// The folder that the dialog gave is closed: it is the first row and is ticked, and what is wrong is said. Continue says the same as often as it is pressed, the dialog that is cancelled
/// changes nothing, and nothing is started, fetched or written. Once the person lets the folder be read, Continue takes that very folder to the review, and the Thread opens in it.
#[gpui_kit::test]
fn a_closed_folder_that_was_chosen_stays_ticked_through_every_continue_and_is_taken_once_it_may_be_read(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-closed");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let work = work_in(&home);
    let Some(shut) = Shut::closed(&work) else {
        finish(&home);
        return;
    };
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    assert_eq!(before.len(), 2, "{}", describe(cx, &view));
    let files = files_under(&home, &places);
    // A dialog that is cancelled changes nothing.
    ask_the_dialog(cx, handle, &view, None);
    assert_eq!(folder_lines(&describe(cx, &view)), before);
    assert_eq!(refused_of(&describe(cx, &view)), None);
    // The dialog gives the folder, and the system keeps it closed: the folder is a row all the same, ticked, and what is wrong with it is said.
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let said = describe(cx, &view);
    let kept = work_is_first_and_ticked(&said, &before);
    let words = said_of(&work);
    assert!(words.contains(WORK) && refused_of(&said).as_deref() == Some(words.as_str()), "{said}");
    // The dialog is cancelled again: the row is still there, ticked, and so are the words.
    ask_the_dialog(cx, handle, &view, None);
    let cancelled = describe(cx, &view);
    assert_eq!(folder_lines(&cancelled), kept);
    assert_eq!(refused_of(&cancelled), refused_of(&said));
    // Continue says the same as often as it is pressed, and does not go on with another folder in its place.
    for press in 1..=2 {
        go_on(cx, handle, &view, "welcome-folders-start");
        let said = describe(cx, &view);
        assert_eq!(page_of(cx, &view), "folders", "press {press}: {said}");
        assert_eq!(folder_lines(&said), kept, "press {press}");
        assert_eq!(refused_of(&said).as_deref(), Some(words.as_str()), "press {press}: {said}");
    }
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "nothing was started, fetched or written");
    // The person lets the folder be read, and Continue takes the very folder that was chosen: no second walk through the dialog.
    shut.open();
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review", "{review}");
    assert_eq!(refused_of(&review), None);
    let who = who_and_where(&review);
    assert!(who[0].starts_with("agent: Claude Code (") && who[1].starts_with(&format!("folder: {WORK} (")), "{who:?}");
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == work), "{heard:?}");
    offered_folders_are_empty(&home);
    finish(&home);
}

/// The folder is closed after the review came and before its button was pressed: the press does not write, does not start and does not drop the folder; the page of folders comes with the row of
/// the folder ticked and what is wrong with it said, and once the folder may be read the review is the one it was, with the same agent and the same folder, and one Thread opens.
#[gpui_kit::test]
fn a_folder_that_is_closed_while_the_review_is_open_goes_back_to_the_page_with_its_row_and_one_thread_opens_in_it_later(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-review");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let work = work_in(&home);
    let Some(shut) = Shut::closed(&work) else {
        finish(&home);
        return;
    };
    shut.open();
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let kept = work_is_first_and_ticked(&describe(cx, &view), &before);
    assert_eq!(refused_of(&describe(cx, &view)), None, "the folder could be read when it was chosen");
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review", "{review}");
    let who = who_and_where(&review);
    let files = files_under(&home, &places);
    // The system closes the folder, and the person presses the button of the review.
    shut.close();
    go_on(cx, handle, &view, "welcome-review-open");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "folders", "{said}");
    assert_eq!(folder_lines(&said), kept, "the folder is where it was, ticked");
    assert_eq!(refused_of(&said), Some(said_of(&work)), "{said}");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "nothing was written, fetched or started");
    // The dialog is cancelled; the person lets the folder be read; Continue is the review again, the one it was.
    ask_the_dialog(cx, handle, &view, None);
    assert_eq!(folder_lines(&describe(cx, &view)), kept);
    shut.open();
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review", "{}", describe(cx, &view));
    assert_eq!(who_and_where(&describe(cx, &view)), who, "the same agent and the same folder");
    // One press writes and opens the Thread, and what the hand repeats after it is not another.
    go_on(cx, handle, &view, "welcome-review-open");
    for _ in 0..2 {
        press_where_it_is(cx, handle, "welcome-review-open", 1);
    }
    tap(cx, handle, "enter");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == work), "one Thread, in the folder that was chosen: {heard:?}");
    assert_eq!(fetched(), [Agent::Claude.spec().key], "and one fetch");
    offered_folders_are_empty(&home);
    finish(&home);
}

/// A folder that is gone is not the folder that a person can let in: its row goes off the page and the tick goes to the row that is next. That row, closed, stays.
#[gpui_kit::test]
fn a_folder_that_is_gone_goes_off_the_page_and_the_folder_the_tick_comes_to_stays_when_it_is_closed(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-gone-then-closed");
    folder_of(&home, Agent::Claude);
    let (alpha, beta) = (offered(&home, "alpha"), offered(&home, "beta"));
    let (alpha_at, beta_at) = (alpha.path.clone(), beta.path.clone());
    stand_in_folders(vec![alpha, beta]);
    let _history = History;
    let Some(shut) = Shut::closed(&beta_at) else {
        finish(&home);
        return;
    };
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(folder_lines(&describe(cx, &view))[0].ends_with("[ticked]"), "the newest is ticked first: {}", describe(cx, &view));
    // The folder that is ticked is gone: it is said and taken off, and beta, which is closed, is ticked.
    std::fs::remove_dir_all(&alpha_at).unwrap();
    let gone = said_of(&alpha_at);
    go_on(cx, handle, &view, "welcome-folders-start");
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert_eq!(page_of(cx, &view), "folders", "{said}");
    assert!(lines.len() == 1 && lines[0].starts_with("folder 1: beta,") && lines[0].ends_with("[ticked]"), "{said}");
    assert_eq!(refused_of(&said), Some(gone), "{said}");
    // Beta is closed: it is said, and it stays where it is, ticked, however often Continue is pressed.
    let closed = said_of(&beta_at);
    for press in 1..=2 {
        go_on(cx, handle, &view, "welcome-folders-start");
        let said = describe(cx, &view);
        assert_eq!(folder_lines(&said), lines, "press {press}: {said}");
        assert_eq!(refused_of(&said), Some(closed.clone()), "press {press}: {said}");
    }
    shut.open();
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(describe(cx, &view).contains("  folder: beta ("), "{}", describe(cx, &view));
    assert!(heard_so_far(&heard).is_empty(), "the review is not yet the Thread");
    finish(&home);
}

/// A prompt of macOS that waits for the person holds what is asked of the folder: it does not answer in the moment that a press waits, and says so. The folder that the dialog gave keeps its row,
/// ticked, and Continue says the same of it as often as it is pressed; once the folder answers, Continue takes it and one Thread opens in it.
#[gpui_kit::test]
fn a_folder_that_has_not_answered_yet_keeps_its_row_and_is_taken_when_it_answers_and_one_thread_opens(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-silent");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let work = work_in(&home);
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    let files = files_under(&home, &places);
    // The dialog gives the folder while the prompt is up and nobody has answered it: the question that is out for the folder does not come back.
    let release = hold_out(&work);
    let words = said_of(&work);
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let said = describe(cx, &view);
    let kept = work_is_first_and_ticked(&said, &before);
    assert!(words.contains(WORK) && refused_of(&said).as_deref() == Some(words.as_str()), "{said}");
    for press in 1..=2 {
        go_on(cx, handle, &view, "welcome-folders-start");
        let said = describe(cx, &view);
        assert_eq!(page_of(cx, &view), "folders", "press {press}: {said}");
        assert_eq!(folder_lines(&said), kept, "press {press}");
        assert_eq!(refused_of(&said).as_deref(), Some(words.as_str()), "press {press}: {said}");
    }
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "nothing was started, fetched or written");
    // The person answers the prompt: the folder answers, and the next Continue takes it.
    release.send(()).unwrap();
    until_back(&work);
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review", "{review}");
    assert!(who_and_where(&review)[1].starts_with(&format!("folder: {WORK} (")), "{review}");
    go_on(cx, handle, &view, "welcome-review-open");
    press_where_it_is(cx, handle, "welcome-review-open", 1);
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == work), "one Thread, in the folder that was chosen: {heard:?}");
    offered_folders_are_empty(&home);
    finish(&home);
}

/// What is said of the folder that was ticked is not said of the one that the person ticks next, by a click or by a key, and the folder that was closed stays on the page for later.
#[gpui_kit::test]
fn the_words_about_a_closed_folder_go_when_another_folder_is_ticked_and_the_closed_folder_stays_on_the_page(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-ticked-away");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let work = work_in(&home);
    let Some(shut) = Shut::closed(&work) else {
        finish(&home);
        return;
    };
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    work_is_first_and_ticked(&describe(cx, &view), &before);
    assert!(refused_of(&describe(cx, &view)).is_some());
    // A click on another folder ticks it, and the words are gone.
    click(cx, handle, &view, "welcome-folder-1");
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert!(lines.len() == 3 && lines[1].contains("alpha,") && lines[1].ends_with("[ticked]") && !lines[0].ends_with("[ticked]"), "{said}");
    assert_eq!(refused_of(&said), None, "{said}");
    // The key that goes back up to the closed folder ticks it, and Continue says again what is wrong; the key that goes down leaves the words behind.
    tap(cx, handle, "up");
    assert!(folder_lines(&describe(cx, &view))[0].ends_with("[ticked]"), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(refused_of(&describe(cx, &view)), Some(said_of(&work)), "{}", describe(cx, &view));
    tap(cx, handle, "down");
    let said = describe(cx, &view);
    assert!(folder_lines(&said)[1].ends_with("[ticked]"), "{said}");
    assert_eq!(refused_of(&said), None, "{said}");
    // Continue goes on with the folder that is ticked, and the closed one is still a row of the page that Back comes to.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(describe(cx, &view).contains("  folder: alpha ("), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-back");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "folders", "{said}");
    assert!(folder_lines(&said)[0].starts_with(&format!("folder 1: {WORK},")) && folder_lines(&said)[1].ends_with("[ticked]"), "{said}");
    // The folder is let in and given again: it is the same row, ticked, and not a second one.
    shut.open();
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let said = describe(cx, &view);
    let lines = folder_lines(&said);
    assert!(lines.len() == 3 && lines[0].starts_with(&format!("folder 1: {WORK},")) && lines[0].ends_with("[ticked]"), "{said}");
    assert_eq!(refused_of(&said), None, "{said}");
    assert!(heard_so_far(&heard).is_empty(), "nothing was started");
    finish(&home);
}

/// The whole way of one person, as the owner described it: a folder with a Russian name and blanks is chosen and macOS keeps it closed; the dialog is cancelled; the person lets it be read; the
/// agent that was chosen has to sign in; the system closes the folder once more before the review's button is pressed; the person signs in elsewhere; and the one Thread that opens is the one of
/// that agent in that folder. The other agent and the other folders are as they were.
#[gpui_kit::test]
fn the_chosen_folder_and_agent_come_back_through_two_refusals_a_cancelled_dialog_and_a_sign_in_and_one_thread_opens(cx: &mut TestAppContext) {
    let (home, places) = home_of("kept-whole-way");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let work = work_in(&home);
    let Some(shut) = Shut::closed(&work) else {
        finish(&home);
        return;
    };
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    // Codex has to sign in, and it is the one that was chosen.
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    let before = folder_lines(&describe(cx, &view));
    let files = files_under(&home, &places);
    // The dialog gives the folder and the system keeps it closed; Continue is refused; the dialog is cancelled; the row stays through all of it.
    ask_the_dialog(cx, handle, &view, Some(vec![work.clone()]));
    let kept = work_is_first_and_ticked(&describe(cx, &view), &before);
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "folders", "{}", describe(cx, &view));
    assert_eq!(folder_lines(&describe(cx, &view)), kept);
    ask_the_dialog(cx, handle, &view, None);
    assert_eq!(folder_lines(&describe(cx, &view)), kept);
    // The person lets the folder be read: the review is for Codex, which has to sign in, in the folder that was chosen, and nothing is written for it.
    shut.open();
    go_on(cx, handle, &view, "welcome-folders-start");
    let waiting = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review", "{waiting}");
    let who = who_and_where(&waiting);
    assert!(who[0].starts_with("agent: Codex (") && who[1].starts_with(&format!("folder: {WORK} (")), "{who:?}");
    assert!(is_drawn(cx, handle, "welcome-recheck"), "{:?}", drawn(cx, handle));
    // The system closes the folder once more: the press of the review goes back to the folders, with the row, and writes and starts nothing.
    shut.close();
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(page_of(cx, &view), "folders", "{}", describe(cx, &view));
    assert_eq!(folder_lines(&describe(cx, &view)), kept);
    assert_eq!(refused_of(&describe(cx, &view)), Some(said_of(&work)), "{}", describe(cx, &view));
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "nothing was written, fetched or started");
    // It may be read again: the review is the one it was, with Codex and the folder.
    shut.open();
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review", "{}", describe(cx, &view));
    assert_eq!(who_and_where(&describe(cx, &view)), who, "the same agent and the same folder");
    // The person signs in elsewhere, and the look finds Codex signed in: the same review says what is done for Codex and for nobody else.
    stand_in_agents(vec![ready(Agent::Claude), signed_out(Agent::Codex)]);
    check_again(cx, handle, &view, Agent::Codex, signed(true));
    let review = describe(cx, &view);
    let after = who_and_where(&review);
    assert!(after[0].starts_with("agent: Codex (") && after[0] != who[0] && after[1] == who[1], "the same folder, and Codex is ready now: {review}");
    assert!(!review.contains(".claude") && !is_drawn(cx, handle, "welcome-recheck"), "{review}");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "finding it signed in is no apply");
    // One press writes for Codex and opens its Thread in the folder that was chosen, once, whatever the hand repeats.
    go_on(cx, handle, &view, "welcome-review-open");
    for _ in 0..2 {
        press_where_it_is(cx, handle, "welcome-review-open", 1);
    }
    tap(cx, handle, "enter");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Codex), told: Some(_), note: true }] if *folder == work), "{heard:?}");
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists(), "{:?}", files_under(&home, &places));
    assert!(!home.join(".claude/skills").exists() && !home.join(".claude/settings.json").exists(), "Claude Code, which is ready too, is as the person left it");
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    offered_folders_are_empty(&home);
    assert!(!nothing_written(&home, &places), "Codex was set up");
    finish(&home);
}
