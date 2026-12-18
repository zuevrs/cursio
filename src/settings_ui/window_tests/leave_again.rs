//! For a Unix only (the command's link, the folders that are shut, the links that stand where an app was are as a Unix makes them). The sheets that take Cursio out (`leave.rs`) before they begin and after they end: what each step after the agents would do is said before the press, a size that could not be read is said as
//! such, a step that could not be done is tried again alone (and what was done is not run twice), a second removal finds nothing of Cursio's left, and the one move that comes some time after the
//! sheet read what it moves, the app to the Trash, asks again at the press what stands there. The machine under the sheet is a stand-in (`leave::stand_in_tests`) in a home of the test's own: no
//! test ends a real server, switches a real login item off, moves a real app or edits a real agent's file, and the person's projects, settings and history are files of the test that every run
//! is shown to leave as they were.

use super::agents_calm::press_into;
use super::leave_sheets::{
    Room, count_quit_and_end, hit_key, open_sheet, press_button, said_of, standing, the_environment_says_where_scripts_are, the_key, the_room, THREE, THREE_IDS,
};
use super::*;
use crate::vendors::VendorId;
use leave::stand_in_tests::{Stand, tree};
use std::path::{Path, PathBuf};

/// A link of the command in `~/.local/bin` that leads to the program of the app in the `Applications` of the test: the one that the step of the link takes away.
fn with_a_link(stand: &Stand) -> PathBuf {
    let program = stand.home.join("Applications").join("Cursio.app").join("Contents").join("MacOS").join("cursio");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&program, "#!/bin/sh\nexit 0\n");
    let bin = stand.home.join(".local").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let link = bin.join("cursio");
    crate::os_fs::symlink(&program, &link).unwrap();
    link
}

/// What is the person's and no step may touch: a project with its history of changes, the settings of Cursio and a history of threads in its data folder.
fn what_is_theirs(home: &Path) -> Vec<(PathBuf, String)> {
    let files = [
        ("projects/app/src/main.rs", "fn main() {}\n"),
        ("projects/app/.git/HEAD", "ref: refs/heads/main\n"),
        (".config/cursio/config.toml", "theme = \"dark\"\n"),
        ("data/history/threads.jsonl", "{\"thread\":1}\n"),
    ];
    files
        .iter()
        .map(|(name, text)| {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            (path, text.to_string())
        })
        .collect()
}

fn unchanged(theirs: &[(PathBuf, String)]) {
    for (path, text) in theirs {
        assert_eq!(std::fs::read_to_string(path).ok().as_deref(), Some(text.as_str()), "{} is the person's and was left as it was", path.display());
    }
}

/// The sheet of this Mac opened again once the page's `More` is open: the door of the row is pressed, and what the sheet reads is read.
fn reopen(cx: &mut TestAppContext, room: &Room) {
    press_into(cx, room.handle, &room.view, "leave-mac-open");
    cx.run_until_parked();
    drawn(cx, room.handle);
}

// ---- before the press ----------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sheet_of_this_mac_says_before_the_press_what_the_link_the_login_item_and_the_server_would_do_and_changes_nothing_to_say_it(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let mut link = None;
    let room = the_room(cx, Page::About, "leave-ahead", &["Claude Code"], |stand| link = Some(with_a_link(stand)));
    let link = link.unwrap();
    let before = tree(&room.home);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    let seen = said_of(cx, &room);
    // The steps are numbered as the sheet lists them: the link of the command is the sixth, the login item the seventh and the session server the eighth.
    assert!(seen.contains("ahead 6: ~/.local/bin/cursio\n"), "{seen}");
    assert!(seen.contains("ahead 7: On now\n") && seen.contains("ahead 8: 3 panes\n"), "{seen}");
    assert_eq!(tree(&room.home), before, "saying it changes nothing");
    assert!(room.record.lines().is_empty(), "and asks nothing that changes: {:?}", room.record.lines());
    assert!(std::fs::symlink_metadata(&link).is_ok());
    // Once the steps ran, the sheet says how they ended and no longer what they would do.
    press_button(cx, &room, "leave-go");
    assert!(!said_of(cx, &room).contains("ahead "), "{}", said_of(cx, &room));
    assert!(std::fs::symlink_metadata(&link).is_err(), "the link that the sheet said it would take away is gone");
}

#[gpui_kit::test]
fn a_link_of_the_command_that_leads_to_another_program_is_not_said_to_go_and_stays(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let mut made = None;
    let room = the_room(cx, Page::About, "leave-foreign-link", &["Claude Code"], |stand| {
        let ours = with_a_link(stand);
        // Another program's, put where Cursio's was: the link now leads somewhere else.
        let other = stand.home.join("tools").join("other");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        crate::testkit::stage::executable(&other, "#!/bin/sh\nexit 0\n");
        std::fs::remove_file(&ours).unwrap();
        crate::os_fs::symlink(&other, &ours).unwrap();
        made = Some((ours, other));
    });
    let (link, other) = made.unwrap();
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    assert!(!said_of(cx, &room).contains("ahead 6:"), "{}", said_of(cx, &room));
    press_button(cx, &room, "leave-go");
    assert_eq!(std::fs::read_link(&link).unwrap(), other, "a link that is not Cursio's is not taken away");
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_read_is_said_to_be_unknown_and_one_with_a_part_that_cannot_be_read_is_said_to_be_at_least(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-unknown", &["Claude Code"], |stand| {
        // The folder of the settings is there and has something in it; the data folder holds a file and a folder with a file in it.
        let settings = stand.home.join(".config").join("cursio");
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(settings.join("config.toml"), "theme = \"dark\"\n").unwrap();
        std::fs::write(stand.home.join("data").join("seen.txt"), vec![b'x'; 100]).unwrap();
        let shut = stand.home.join("data").join("shut");
        std::fs::create_dir_all(&shut).unwrap();
        std::fs::write(shut.join("held"), vec![b'x'; 4096]).unwrap();
    });
    let settings = room.home.join(".config").join("cursio");
    let shut = room.home.join("data").join("shut");
    // The page behind the sheet is opened first, and the two folders are shut only for the moment that the sheet reads them.
    super::agent_list::scrolled_to(cx, room.handle, &room.view, "settings-advanced-about-more");
    click(cx, room.handle, "settings-advanced-about-more");
    drawn(cx, room.handle);
    let shut_both = [&settings, &shut].map(|folder| std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o000)).is_ok());
    // An account that is let into every folder (root) reads these too, and there is nothing to say of them here.
    let letting_in = std::fs::read_dir(&settings).is_ok() || std::fs::read_dir(&shut).is_ok();
    reopen(cx, &room);
    for folder in [&settings, &shut] {
        let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755));
    }
    if letting_in || shut_both.contains(&false) {
        return;
    }
    let seen = said_of(cx, &room);
    let stays = |needle: &str| seen.lines().map(str::trim).find(|line| line.starts_with("stays ") && line.contains(needle)).map(str::to_string).unwrap_or_default();
    let settings_line = stays(": ~/.config/cursio (");
    assert!(settings_line.ends_with("(unknown)"), "a folder that cannot be read is not a size of nothing: {settings_line:?}\n{seen}");
    let data_line = stays(": ~/data (");
    assert!(data_line.ends_with("(at least 100 B)"), "a folder with a part that cannot be read is at least what was seen: {data_line:?}\n{seen}");
}

// ---- after the press -------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_step_that_could_not_be_done_is_tried_again_alone_and_an_agent_that_is_out_is_not_asked_again(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let room = the_room(cx, Page::Agents, "leave-retry-agents", &THREE, |_| {});
    {
        let mut tools = room.tools.lock().unwrap();
        tools.listed.extend([VendorId::Claude, VendorId::Codex]);
        tools.refuse.insert(VendorId::Codex);
    }
    let theirs = what_is_theirs(&room.home);
    open_sheet(cx, &room, Page::Agents, "leave-agents-open");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("retry: 1 failed"), "{seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-retry") && boxes.has("leave-close"), "the person may try again or leave it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let mut first = room.record.lines();
    first.sort();
    assert_eq!(first, [format!("tools off {}", the_key(VendorId::Claude)), format!("tools off {}", the_key(VendorId::Codex))], "each list was asked once");
    let asked = room.record.lines().len();
    // The person mends what was wrong, and presses the button of the sheet.
    room.tools.lock().unwrap().refuse.clear();
    press_button(cx, &room, "leave-retry");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: agents, done") && !seen.contains("retry:"), "{seen}");
    assert!(seen.contains(&format!("{}: out", the_key(VendorId::Codex))), "{seen}");
    assert_eq!(room.record.lines()[asked..], [format!("tools off {}", the_key(VendorId::Codex))], "only the step that failed, and only for the agent that still had it");
    assert!(!drawn(cx, room.handle).has("leave-retry"), "nothing is left to try again");
    for agent in THREE_IDS {
        assert_eq!(standing(&room, agent), (false, false), "{agent:?}");
    }
    unchanged(&theirs);
}

#[gpui_kit::test]
fn the_sheet_of_this_mac_tries_again_only_what_failed_and_runs_no_step_twice(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-retry-mac", &["Claude Code", "Codex"], |_| {});
    {
        let mut tools = room.tools.lock().unwrap();
        tools.listed.insert(VendorId::Codex);
        tools.refuse.insert(VendorId::Codex);
    }
    let theirs = what_is_theirs(&room.home);
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    assert!(seen.contains("step 3: failed") && seen.contains("retry: 1 failed"), "{seen}");
    let boxes = drawn(cx, room.handle);
    assert!(boxes.has("leave-retry") && boxes.has("leave-finish"), "both are offered: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let first = room.record.lines();
    assert_eq!(first, [format!("tools off {}", the_key(VendorId::Codex)), "zsh asked".to_string(), "login item off".to_string(), "end server".to_string()]);
    room.tools.lock().unwrap().refuse.clear();
    press_button(cx, &room, "leave-retry");
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: mac, done") && seen.contains("step 3: done") && !seen.contains("retry:"), "{seen}");
    // Only the tools of Codex were asked again: not zsh, not the login item, not the server.
    assert_eq!(room.record.lines()[first.len()..], [format!("tools off {}", the_key(VendorId::Codex))], "{:?}", room.record.lines());
    assert_eq!(*quits.borrow(), 0, "the window is still the person's to leave");
    // The one button of the end is what it was, and the app goes to the Trash once.
    let app = room.home.join("Applications").join("Cursio.app");
    assert!(seen.contains(&format!("last: move {} to the Trash", app.display())), "{seen}");
    press_button(cx, &room, "leave-finish");
    assert_eq!(room.record.of("trash"), [app.display().to_string()]);
    assert_eq!(*quits.borrow(), 1);
    unchanged(&theirs);
}

#[gpui_kit::test]
fn a_second_removal_finds_nothing_to_do_asks_nothing_of_the_machine_and_leaves_what_is_theirs(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let mut link = None;
    let room = the_room(cx, Page::About, "leave-twice", &["Claude Code"], |stand| link = Some(with_a_link(stand)));
    let link = link.unwrap();
    let theirs = what_is_theirs(&room.home);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    assert!(said_of(cx, &room).contains("leave sheet: mac, done"), "{}", said_of(cx, &room));
    let first = room.record.lines();
    assert!(first.iter().any(|line| line == "login item off") && first.iter().any(|line| line == "end server"), "{first:?}");
    assert!(std::fs::symlink_metadata(&link).is_err());
    // The sheet is put away and opened again: nothing has anything of Cursio's now, and the sheet no longer says that a step would do something.
    hit_key(cx, &room, "escape");
    assert!(!said_of(cx, &room).contains("leave sheet"), "{}", said_of(cx, &room));
    let after_the_first = tree(&room.home);
    reopen(cx, &room);
    let seen = said_of(cx, &room);
    assert!(seen.contains("leave sheet: mac, asking") && !seen.contains("  has ") && !seen.contains("ahead "), "{seen}");
    press_button(cx, &room, "leave-go");
    let seen = said_of(cx, &room);
    let steps: Vec<&str> = seen.lines().map(str::trim_start).filter(|line| line.starts_with("step ")).collect();
    assert_eq!(steps.len(), crate::uninstall::titles().len(), "{seen}");
    assert!(steps.iter().all(|line| line.ends_with("nothing")), "every step finds nothing of Cursio's left: {steps:?}");
    assert_eq!(room.record.lines()[first.len()..], ["zsh asked".to_string()], "nothing was ended, switched off or taken out a second time");
    assert_eq!(tree(&room.home), after_the_first, "the second run changed nothing on the disk");
    unchanged(&theirs);
}

// ---- the last button -------------------------------------------------------------------------------------------------------------

fn the_app(room: &Room) -> PathBuf {
    room.home.join("Applications").join("Cursio.app")
}

#[gpui_kit::test]
fn an_app_that_was_swapped_for_another_before_the_last_button_is_left_where_it_is_and_shown(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    let room = the_room(cx, Page::About, "leave-swapped", &["Claude Code"], |_| {});
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    let app = the_app(&room);
    // While the card is read, the app that the sheet saw is put aside and another stands in its place, as a new copy dragged into Applications would.
    let aside = room.home.join("Applications").join("Cursio.old");
    std::fs::rename(&app, &aside).unwrap();
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents").join("keep.txt"), "a newer copy\n").unwrap();
    press_button(cx, &room, "leave-finish");
    assert!(room.record.of("trash").is_empty(), "the app that stands there now is not the one that was looked at: {:?}", room.record.lines());
    let seen = said_of(cx, &room);
    assert!(seen.contains("trash failed: another app stands in its place now, so it was left where it is"), "{seen}");
    assert!(seen.contains(&format!("last: show {} in Finder", app.display())), "{seen}");
    assert_eq!(*quits.borrow(), 0);
    assert!(app.join("Contents").join("keep.txt").is_file() && aside.is_dir(), "both apps are as they were");
}

#[gpui_kit::test]
fn a_link_put_where_the_app_was_is_not_moved_and_an_app_that_has_gone_is_not_asked_for_again(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() || the_environment_says_where_scripts_are() {
        return;
    }
    // A link in the place of the app: the link is not followed, and nothing is moved.
    let room = the_room(cx, Page::About, "leave-linked", &["Claude Code"], |_| {});
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    let app = the_app(&room);
    let aside = room.home.join("Applications").join("Cursio.old");
    std::fs::rename(&app, &aside).unwrap();
    crate::os_fs::symlink(&aside, &app).unwrap();
    press_button(cx, &room, "leave-finish");
    assert!(room.record.of("trash").is_empty() && said_of(cx, &room).contains("so it was left where it is"), "{}", said_of(cx, &room));
    assert_eq!(*quits.borrow(), 0);
    // The first window's lock is let go before a second window is made: a window test holds the lock of the windows.
    drop(room);
    // An app that went while the card was read: what the button was for is done, and the window quits as it does after a move, with nothing moved.
    let room = the_room(cx, Page::About, "leave-gone", &["Claude Code"], |_| {});
    let quits = count_quit_and_end(cx, &room.view);
    open_sheet(cx, &room, Page::About, "leave-mac-open");
    press_button(cx, &room, "leave-go");
    std::fs::remove_dir_all(the_app(&room)).unwrap();
    press_button(cx, &room, "leave-finish");
    assert!(room.record.of("trash").is_empty(), "nothing is there to move");
    assert_eq!(*quits.borrow(), 1);
}
