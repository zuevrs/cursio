//! The counts of the repositories of a Thread and the list that puts them together (`repo_changes.rs`): which repository is read next and when, that what was read of a folder that the agent no longer has is let go of,
//! what a word of the row says, and that the list together holds for the pane it was chosen for and ends with a name. What is told of a change names its folder only while the panel shows another repository
//! than the Thread's own. A file that is pressed in the list together is looked at only where the panel stands on its folder, and the press is let go of when the person has said or done another thing since, or the
//! agent no longer has the folder. The windows are GPUI's test platform whose session is closed.

use super::project_repos_tests::{opens, told};
use super::repo_changes::{Got, LOOK_WITHIN, Look, Pressed, Standing, keep_only, look_step, next_to_read, segment_words, total_changed};
use super::thread_export_tests::{a_terminal_and_a_thread, hears, show};
use super::*;
use crate::disk::{Change, Mark};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::HashMap;
use std::time::Duration;

fn places(words: &[&str]) -> Vec<PathBuf> {
    words.iter().map(PathBuf::from).collect()
}

fn changed(count: usize) -> Vec<Change> {
    (0..count).map(|ix| Change { path: format!("src/file{ix}.rs"), mark: Mark::Modified, from: None }).collect()
}

fn read(at: Instant, count: Option<usize>) -> Got {
    Got { at, said: count.map(changed) }
}

#[test]
fn a_repository_never_read_is_read_first_and_then_the_one_read_longest_ago() {
    let now = Instant::now();
    let ago = |secs: u64| now.checked_sub(Duration::from_secs(secs)).expect("the clock has run that long");
    let holds = Duration::from_secs(10);
    let all = places(&["/w/app", "/w/web", "/w/api"]);
    let mut got = HashMap::new();
    assert_eq!(next_to_read(&all, &got, now, holds), Some(&all[0]), "nothing was read: the first of the row");
    got.insert(all[0].clone(), read(ago(1), Some(1)));
    assert_eq!(next_to_read(&all, &got, now, holds), Some(&all[1]), "one that was never read comes before one that was");
    got.insert(all[1].clone(), read(ago(30), Some(2)));
    got.insert(all[2].clone(), read(ago(20), None));
    assert_eq!(next_to_read(&all, &got, now, holds), Some(&all[1]), "of those that are due the oldest reading; a folder that did not answer is read again like the others");
}

#[test]
fn what_was_read_holds_for_the_time_and_is_read_again_when_it_has_outlived_it() {
    let now = Instant::now();
    let ago = |secs: u64| now.checked_sub(Duration::from_secs(secs)).expect("the clock has run that long");
    let holds = Duration::from_secs(10);
    let only = places(&["/w/web"]);
    let mut got = HashMap::new();
    got.insert(only[0].clone(), read(ago(9), Some(3)));
    assert_eq!(next_to_read(&only, &got, now, holds), None, "nine seconds old: it holds");
    got.insert(only[0].clone(), read(ago(10), Some(3)));
    assert_eq!(next_to_read(&only, &got, now, holds), Some(&only[0]), "ten seconds old: it is due");
    assert_eq!(next_to_read(&[], &got, now, holds), None, "a row of no repository has nothing to read");
}

#[test]
fn a_repository_that_the_agent_no_longer_has_leaves_no_count_and_no_files_behind() {
    let now = Instant::now();
    let mut got = HashMap::new();
    for place in places(&["/w/app", "/w/web", "/w/api"]) {
        got.insert(place, read(now, Some(3)));
    }
    keep_only(&mut got, &places(&["/w/app", "/w/api"]));
    assert!(!got.contains_key(Path::new("/w/web")), "the revoked folder keeps nothing");
    assert!(got.contains_key(Path::new("/w/app")) && got.contains_key(Path::new("/w/api")) && got[Path::new("/w/api")].said == Some(changed(3)), "the others are as they were");
    keep_only(&mut got, &[]);
    assert!(got.is_empty());
}

#[test]
fn a_word_of_the_row_says_the_branch_where_it_is_lit_and_the_files_that_changed_when_there_are_some() {
    assert_eq!(segment_words("web", None, None), "web", "the word of a repository that is not counted is as it was");
    assert_eq!(segment_words("web", Some("main"), None), "web \u{b7} main");
    assert_eq!(segment_words("web", None, Some((0, false))), "web", "no change is no number");
    assert_eq!(segment_words("web", None, Some((3, false))), "web \u{b7} 3");
    assert_eq!(segment_words("web", Some("main"), Some((3, false))), "web \u{b7} main \u{b7} 3");
    assert_eq!(segment_words("web", None, Some((3000, true))), "web \u{b7} 3,000+", "a list that was cut says at least");
}

#[test]
fn the_total_of_the_repositories_is_none_while_the_count_of_one_of_them_is_not_known() {
    assert_eq!(total_changed(&[Some((2, false)), Some((3, false))]), Some((5, false)));
    assert_eq!(total_changed(&[Some((2, false)), Some((3000, true))]), Some((3002, true)), "one list that was cut makes the sum a lower bound");
    assert_eq!(total_changed(&[Some((2, false)), None]), None, "a sum of what is known would say less than is so");
}

/// A press on the file of the repository in `root` that was made for the pane 1 while the panel was turned to `turned` (none: the Thread's own folder), at `since`.
fn pressed_in(root: &str, turned: Option<&str>, since: Instant) -> Pressed {
    Pressed { pane: 1, root: PathBuf::from(root), turned: turned.map(PathBuf::from), change: Change { path: "src/lib.rs".to_string(), mark: Mark::Modified, from: None }, at: since }
}

/// What stands at a look: the pane 1 in front with the Changes shown, the repositories not together, the panel turned to `turned` with its tree on `tree`, and `allowed` the folders of the Thread.
fn standing<'a>(allowed: &'a [PathBuf], turned: Option<&'a str>, tree: Option<&'a str>, now: Instant) -> Standing<'a> {
    Standing { front: Some(1), allowed, shown: true, together: false, turned: turned.map(Path::new), tree: tree.map(Path::new), now }
}

#[test]
fn a_pressed_file_is_looked_at_only_where_the_panel_stands_on_its_folder() {
    let (now, all) = (Instant::now(), places(&["/w/app", "/w/web", "/w/api"]));
    let press = pressed_in("/w/web", Some("/w/web"), now);
    assert_eq!(look_step(&press, &standing(&all, Some("/w/web"), None, now)), Look::Wait, "the panel has no tree yet");
    assert_eq!(look_step(&press, &standing(&all, Some("/w/web"), Some("/w/app"), now)), Look::Wait, "the panel is still on another repository: its file of the same name is not the one that was pressed");
    assert_eq!(look_step(&press, &standing(&all, Some("/w/web"), Some("/w/api"), now)), Look::Wait);
    assert_eq!(look_step(&press, &standing(&all, Some("/w/web"), Some("/w/web"), now)), Look::Open, "the panel is on the folder: the change is looked at");
    let there = pressed_in("/w/api", Some("/w/api"), now);
    assert_eq!(look_step(&there, &standing(&all, Some("/w/api"), Some("/w/web"), now)), Look::Wait, "and the same holds the other way: a file of that name in the web is not the api's");
    assert_eq!(look_step(&there, &standing(&all, Some("/w/api"), Some("/w/api"), now)), Look::Open);
}

#[test]
fn a_press_is_let_go_of_when_what_it_was_made_for_no_longer_stands() {
    let (now, all) = (Instant::now(), places(&["/w/app", "/w/web", "/w/api"]));
    let press = pressed_in("/w/web", Some("/w/web"), now);
    let base = || standing(&all, Some("/w/web"), Some("/w/web"), now);
    assert_eq!(look_step(&press, &base()), Look::Open, "with the panel on the folder nothing is in the way");
    assert_eq!(look_step(&press, &Standing { front: Some(2), ..base() }), Look::Drop, "another pane is in front: the press was for the Thread that is not");
    assert_eq!(look_step(&press, &Standing { front: None, ..base() }), Look::Drop);
    assert_eq!(look_step(&press, &Standing { shown: false, ..base() }), Look::Drop, "the Changes are not in front, or the panel is shut");
    assert_eq!(look_step(&press, &Standing { together: true, ..base() }), Look::Drop, "the last word of the row was chosen after the press");
    let api = Standing { turned: Some(Path::new("/w/api")), tree: Some(Path::new("/w/api")), ..base() };
    assert_eq!(look_step(&press, &api), Look::Drop, "the panel was turned to another repository: that is the person's last word");
    assert_eq!(look_step(&press, &Standing { turned: None, ..base() }), Look::Drop, "or back to the Thread's own folder");
    let revoked = places(&["/w/app", "/w/api"]);
    assert_eq!(look_step(&press, &Standing { allowed: &revoked, ..base() }), Look::Drop, "the agent no longer has the folder: nothing of it is looked at, even where the panel still stands on it");
    assert_eq!(look_step(&press, &Standing { allowed: &[], ..base() }), Look::Drop, "a Thread that has one folder has none to look at");
}

#[test]
fn the_threads_own_folder_is_looked_at_where_the_panel_follows_it_and_not_once_it_was_turned_away() {
    let (now, all) = (Instant::now(), places(&["/w/app", "/w/web"]));
    let press = pressed_in("/w/app", None, now);
    assert_eq!(look_step(&press, &standing(&all, None, Some("/w/app"), now)), Look::Open);
    assert_eq!(look_step(&press, &standing(&all, None, Some("/w/web"), now)), Look::Wait, "the panel has not come back to the folder yet");
    assert_eq!(look_step(&press, &standing(&all, Some("/w/web"), Some("/w/app"), now)), Look::Drop, "turned to another repository since: the person's last word");
}

#[test]
fn a_press_waits_for_the_panel_for_a_while_and_is_let_go_of_after_it_even_where_the_panel_has_come() {
    let (start, all) = (Instant::now(), places(&["/w/web"]));
    let press = pressed_in("/w/web", Some("/w/web"), start);
    let after = |wait: Duration, tree: &'static str| look_step(&press, &standing(&all, Some("/w/web"), Some(tree), start + wait));
    assert_eq!(after(Duration::ZERO, "/w/web"), Look::Open);
    assert_eq!(after(LOOK_WITHIN, "/w/app"), Look::Wait, "it holds for the whole of the time");
    let late = LOOK_WITHIN + Duration::from_millis(1);
    assert_eq!(after(late, "/w/app"), Look::Drop, "a folder that the panel does not come to in time is let go of");
    assert_eq!(after(late, "/w/web"), Look::Drop, "and a late look finds the press gone: nothing is opened long after the press");
}

// ---- the windows

/// A new folder, which git does not know yet: its change says so and reads nothing from the disk (`card_peek`), so that the windows below look at a change without a repository behind it.
fn a_new_folder() -> Change {
    Change { path: "notes/".to_string(), mark: Mark::Untracked, from: None }
}

/// A press on that folder in the list that puts the repositories together, under the repository in `folder`.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &str) {
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.repo_look(Some(PathBuf::from(folder)), PathBuf::from(folder), a_new_folder(), window, cx)))
        .expect("the window is open");
}

fn at(path: &str) -> Change {
    Change { path: path.to_string(), mark: Mark::Modified, from: None }
}

#[gpui_kit::test]
fn the_last_word_lists_the_repositories_together_and_a_name_a_revoked_folder_or_another_pane_ends_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let mut events = opens();
    events.push(told(&["/w/web", "/w/api"], &[]));
    hears(cx, &workspace, thread, events);
    workspace.update(cx, |ws, _| {
        ws.files.card.view = card::View::Changes;
        ws.files.repos.got.insert(PathBuf::from("/w/web"), Got { at: Instant::now(), said: Some(vec![at("src/lib.rs"), at("README.md")]) });
        ws.files.repos.got.insert(PathBuf::from("/w/api"), Got { at: Instant::now(), said: None });
    });
    let counts = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let ws = workspace.read(cx);
            ws.thread_repos(cx).iter().map(|repo| (repo.label.clone(), ws.repo_changed(repo, ws.repo_is_live(repo)))).collect::<Vec<_>>()
        })
    };
    let said = counts(cx);
    assert_eq!(said.len(), 3, "its own and the two that the agent has");
    assert_eq!(said[1], ("web".to_string(), Some((2, false))), "what was read of a repository is its count");
    assert_eq!(said[2], ("api".to_string(), None), "a repository that did not answer has no count, not a count of none");
    assert!(!workspace.update(cx, |ws, _| ws.repos_together()));

    workspace.update(cx, |ws, cx| ws.show_all_repos(cx));
    assert!(workspace.update(cx, |ws, _| ws.repos_together() && !ws.panel_is_turned()), "the repositories are listed together, and none is turned to");
    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/web")), cx));
    assert!(workspace.update(cx, |ws, _| !ws.repos_together() && ws.panel_is_turned()), "a name ends the list together");
    workspace.update(cx, |ws, cx| ws.show_all_repos(cx));
    assert!(workspace.update(cx, |ws, _| ws.repos_together() && !ws.panel_is_turned()), "and the list together lets the turn go");
    workspace.update(cx, |ws, cx| ws.turn_panel_to(None, cx));
    assert!(workspace.update(cx, |ws, _| !ws.repos_together() && !ws.panel_is_turned()), "the Thread's own folder is a name too");

    workspace.update(cx, |ws, cx| ws.show_all_repos(cx));
    hears(cx, &workspace, thread, vec![told(&["/w/api"], &[])]);
    workspace.update(cx, |ws, cx| {
        ws.panel_directory(cx);
        ws.repos_follow(cx);
    });
    assert!(workspace.update(cx, |ws, _| !ws.files.repos.got.contains_key(Path::new("/w/web"))), "the agent no longer has the folder: its count and its files are let go");
    assert!(workspace.update(cx, |ws, _| ws.files.repos.got.contains_key(Path::new("/w/api"))), "and the folder that it still has is kept");
    assert!(workspace.update(cx, |ws, _| ws.repos_together()), "one folder less is still more than one: the list together goes on");

    workspace.update(cx, |ws, _| ws.files.repos.together = Some(terminal));
    workspace.update(cx, |ws, cx| {
        ws.panel_directory(cx);
    });
    assert!(workspace.update(cx, |ws, _| ws.files.repos.together.is_none()), "the choice is of the pane it was made for");

    workspace.update(cx, |ws, cx| ws.show_all_repos(cx));
    hears(cx, &workspace, thread, vec![told(&[], &[])]);
    workspace.update(cx, |ws, cx| {
        ws.panel_directory(cx);
    });
    assert!(workspace.update(cx, |ws, _| !ws.repos_together()), "a Thread with one folder has no row and no list together");
}

#[gpui_kit::test]
fn what_is_told_of_a_change_names_its_folder_only_while_the_panel_shows_another_repository(cx: &mut TestAppContext) {
    const QUOTE: &str = "This part of the change in `src/lib.rs`:\n```diff\n-old\n+new\n```\n";
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let mut events = opens();
    events.push(told(&["/w/web"], &[]));
    hears(cx, &workspace, thread, events);
    let words = |cx: &mut TestAppContext, folder: &str| workspace.update(cx, |ws, _| ws.told_where_it_is(QUOTE.to_string(), Path::new(folder)));
    assert_eq!(words(cx, "/w/app"), QUOTE, "the Thread's own folder: the words are as they were");

    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/web")), cx));
    let said = words(cx, "/w/web");
    assert!(said.starts_with(QUOTE.trim_end()) && said.contains("`/w/web`") && said.contains("git -C"), "a repository of its own is named after the words: {said}");

    hears(cx, &workspace, thread, vec![told(&[], &[])]);
    workspace.update(cx, |ws, cx| {
        ws.panel_directory(cx);
    });
    assert_eq!(words(cx, "/w/app"), QUOTE, "the agent no longer has the folder: the panel is back on the Thread's own and its words are as they were");
}

#[gpui_kit::test]
fn a_pressed_file_waits_for_the_panel_and_the_next_word_of_the_person_lets_go_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let mut events = opens();
    events.push(told(&["/w/web", "/w/api"], &[]));
    hears(cx, &workspace, thread, events);
    workspace.update(cx, |ws, cx| {
        ws.files.open = true;
        ws.files.card.view = card::View::Changes;
        ws.show_all_repos(cx);
    });
    let waiting = |cx: &mut TestAppContext| workspace.update(cx, |ws, _| ws.files.repos.waiting_for().map(Path::to_path_buf));
    let nothing_open = |cx: &mut TestAppContext| workspace.update(cx, |ws, _| ws.files.card.pile.is_none());

    press(cx, handle, &workspace, "/w/web");
    assert_eq!(waiting(cx), Some(PathBuf::from("/w/web")), "the panel is not on the folder yet: the press waits for it");
    assert!(workspace.update(cx, |ws, _| ws.panel_is_turned() && !ws.repos_together()), "the panel is turned to the repository, out of the list together");
    assert!(nothing_open(cx), "and nothing is looked at before the panel stands on the folder");

    press(cx, handle, &workspace, "/w/api");
    assert_eq!(waiting(cx), Some(PathBuf::from("/w/api")), "a file of the same name in another repository is the person's next word: it alone waits");

    workspace.update(cx, |ws, cx| ws.turn_panel_to(Some(PathBuf::from("/w/web")), cx));
    assert_eq!(waiting(cx), None, "a repository chosen by its name lets go of the press");

    press(cx, handle, &workspace, "/w/api");
    workspace.update(cx, |ws, cx| ws.show_all_repos(cx));
    assert_eq!(waiting(cx), None, "so does the list together");
    assert!(nothing_open(cx), "and none of the files was looked at");
}

#[gpui_kit::test]
fn a_pressed_file_is_looked_at_where_the_panel_stands_on_its_folder_and_never_once_the_agent_has_lost_the_folder(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    let mut events = opens();
    events.push(told(&["/w/web", "/w/api"], &[]));
    hears(cx, &workspace, thread, events);
    workspace.update(cx, |ws, _| {
        ws.files.open = true;
        ws.files.card.view = card::View::Changes;
    });
    let looked_at = |cx: &mut TestAppContext| {
        workspace.update(cx, |ws, _| ws.files.card.pile.as_ref().map(|pile| (pile.root.clone(), pile.entries.iter().map(|entry| entry.key().path).collect::<Vec<_>>())))
    };
    let stand_on = |cx: &mut TestAppContext, folder: &str| workspace.update(cx, |ws, _| ws.files.tree = Some(files::Tree::new_with(PathBuf::from(folder), false)));
    // Press and observe before yielding to the window. A frame between the two may already have turned the real panel to the second repository.
    let turn = |cx: &mut TestAppContext, revoke: bool| {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| {
            let api = PathBuf::from("/w/api");
            ws.repo_look(Some(api.clone()), api.clone(), a_new_folder(), window, cx);
            assert_eq!(ws.repo_look_step(window, cx), Look::Wait, "the panel is still on the web");
            if revoke {
                let terminal = ws.panes[&thread].terminal.clone();
                terminal.update(cx, |terminal, cx| terminal.hears(&[told(&["/w/web"], &[])], cx));
            }
            ws.files.tree = Some(files::Tree::new_with(api, false));
            ws.repo_look_step(window, cx)
        })).expect("the window is open")
    };

    // The panel stands on the folder when the file is pressed: its change is looked at at once, as the one card of that folder.
    stand_on(cx, "/w/web");
    press(cx, handle, &workspace, "/w/web");
    assert_eq!(looked_at(cx), Some((PathBuf::from("/w/web"), vec!["notes/".to_string()])), "the change is looked at in the folder that the file was pressed in");
    assert!(workspace.update(cx, |ws, _| ws.files.repos.waiting_for().is_none()), "and nothing waits any more");

    // The same file name in another repository: once the panel stands on it, the change that is looked at is that repository's and the other's is put away.
    assert_eq!(turn(cx, false), Look::Open, "the panel has come to the api");
    assert_eq!(looked_at(cx), Some((PathBuf::from("/w/api"), vec!["notes/".to_string()])), "it is the api's file, not the web's of the same name");

    // A folder that the agent has lost while the press waited is not looked at, even where the panel stands on it.
    workspace.update(cx, |ws, _| ws.files.card.put_pile_away());
    stand_on(cx, "/w/web");
    assert_eq!(turn(cx, true), Look::Drop, "the agent no longer has the api");
    assert_eq!(looked_at(cx), None, "nothing of it is looked at");
    assert!(workspace.update(cx, |ws, _| ws.files.repos.waiting_for().is_none()), "and the press is let go of");
}
