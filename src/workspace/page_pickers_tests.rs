//! The chips of a new tab's room open their lists (`page_pickers`, `build321_new_tab_pickers_work`, the owner's A931d: «эти кнопки директории и машины они вообще хоть где то
//! работают? у меня нигде не кликаются»). A press on the folder chip of the page lists the folders that were worked in lately under it, the chip's own first and ticked, the chooser of this Mac
//! last; the list of the chip of the place (in the row over the field of an empty Thread and at the foot of a Thread) has This Mac, the Computers and the way to add one. A choice goes on in
//! THIS tab: no second empty tab is left, and what is in the field goes along. The keys do what the pointer does (Tab comes to the chip, Return and Space open its list, the arrows walk
//! it, Return picks, Escape puts it away and gives the ring back to the chip), a list stays inside its pane at 410, 500 and 700 points, and the window with no tab has the folder's list.
//! The page has no chip for the place: a Computer is gone to (`New tab on <Computer>`). No agent runs: the panes are stand-ins whose session is closed, and the catalogue is the config's
//! own (`own_catalogue`: Alpha and Beta, whose program is `sh`, and Delta, whose program is nowhere).

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::door_tests::{quiet_workspace, tab_of};
use super::page_pickers::{FolderLine, PlaceLine, Picker};
use super::popover_kit::{arrived, click, drawn, spots, window};
use super::sidebar::computers_tests::{add, told};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::machines::{Known, Status};
use crate::palette::Command;
use crate::rail::Look;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const BASE: PaneId = 74;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A folder of the test for each name, under its home, made.
fn folders_in(home: &TestHome, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let dir = home.path(name);
            std::fs::create_dir_all(&dir).expect("a folder of the test");
            dir
        })
        .collect()
}

/// A window with one Thread of the agent `Alpha` that has said nothing (the tab that is open already), the catalogue of `own_catalogue`, no memory of an agent used and `recent` as
/// the folders that were worked in lately (the latest first).
fn opened(cx: &mut TestAppContext, home: &TestHome, recent: &[PathBuf]) -> Scene {
    let recent = recent.to_vec();
    let (guard, handle, ws) = window_of(cx, home, &[(BASE, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            // A new tab of a unit test is a Terminal unless the file says Thread (`Config::new_tab`); these tests are about the page that a Thread's new tab is.
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            ws.projects.agents = Default::default();
            ws.projects.recents = crate::projects::Recents::new(&recent);
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", home, cx);
    (guard, handle, ws)
}

/// What the plus and the New Tab key do, by the command: and the pane that has the keyboard after it.
fn new_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> PaneId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    front(cx, ws)
}

/// The pane that has the keyboard in the tab in front.
fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"))
}

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

fn panes(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).panes.len())
}

/// What the page of the Thread in `pane` says of itself, as a script reads it; none where the pane is no page.
fn page_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| ws.read(cx).panes.get(&pane)?.chat.as_ref().and_then(|chat| chat.read(cx).page_describe(cx)))
}

/// Whether the window counts the pane as the new tab's page.
fn is_page(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| ws.read(cx).panes.get(&pane).is_some_and(|held| held.page))
}

/// What is in the field of the Thread in `pane`.
fn field_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// The line that starts the pane's program.
fn line_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&pane].terminal.read(cx).initial_command().map(str::to_string).unwrap_or_default())
}

/// The folder that the chip of the pane's Thread says it is in.
fn folder_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Option<PathBuf> {
    cx.update(|cx| ws.read(cx).folder_of_pane(pane, cx))
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The window at this size, drawn.
fn sized(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    handle
        .update(cx, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
    frames(cx, handle);
}

/// A key as a hand presses it: down and up, through the window's own dispatch. Enter and Space on the control that has the keyboard are a click when the key comes up.
fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
    })
    .expect("the window is open");
    frames(cx, handle);
}

/// The stop of the Tab key that has the keyboard, by its name (nothing where it is on none).
fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap().unwrap_or_default()
}

/// What the window told while a test ran: `open NAME` for a place that was gone to, `start NAME CELL FOLDER` for a start on a Computer, `add` for the way to
/// add a Computer, `tell WORDS` for its own line.
fn watch(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(ws, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::OpenMachine(name) => kept.borrow_mut().push(format!("open {name}")),
            WorkspaceEvent::StartOnComputer { computer, id, folder, words } => {
                kept.borrow_mut().push(format!("start {computer} {id} {}{}", folder.as_deref().map(|dir| dir.display().to_string()).unwrap_or_default(), if words.is_empty() { String::new() } else { format!(" said {words}") }))
            }
            WorkspaceEvent::AddComputer => kept.borrow_mut().push("add".to_string()),
            WorkspaceEvent::Tell(words) => kept.borrow_mut().push(format!("tell {words}")),
            _ => {}
        })
    });
    (seen, listening)
}

/// What the plan of the list of folders says of each folder: where it is and whether it is the chip's own.
fn folders_of(lines: &[FolderLine]) -> Vec<(PathBuf, bool)> {
    lines
        .iter()
        .filter_map(|line| match line {
            FolderLine::Folder { dir, ticked, .. } => Some((dir.clone(), *ticked)),
            _ => None,
        })
        .collect()
}

/// The folder `dir` is the Nth folder of the plan, which is the Nth row of the list.
fn row_of(lines: &[FolderLine], dir: &Path) -> usize {
    folders_of(lines).iter().position(|(one, _)| one == dir).unwrap_or_else(|| panic!("{} is in the list: {lines:?}", dir.display()))
}

/// The Thread said something and is at rest: a message of the person's, the agent's answer, and the end of the turn.
fn says_something(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, home: &TestHome) {
    use crate::chat::{Event as Said, How};
    begins_a_thread(ws, pane, "Alpha", home, cx);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Said::User { text: "Refactor the parser".to_string(), queued: false, files: Vec::new() },
                    Said::Said { text: "Done.".to_string(), fresh: true },
                    Said::Done { how: How::Fine, words: "Done".to_string(), secs: 3 },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();
}

/// A choice of a folder as the list makes it, for the pane (none for the window with no tab).
fn aim(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: Option<PaneId>, dir: &Path) {
    let dir = dir.to_path_buf();
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.aim_at_folder(pane, dir, window, cx))).expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle);
}

// ---- the list of folders ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_folder_chip_of_a_new_tab_lists_the_folders_worked_in_lately_with_its_own_first_and_ticked_and_the_chooser_last(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-list");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    assert!(is_page(cx, &ws, page), "the new tab is the page");
    let before = page_of(cx, &ws, page);
    assert_eq!(drawn(cx, handle, "chat-new-folder"), ["chat-new-folder"], "at rest the chip stands alone: no list is drawn");
    click(cx, handle, "chat-new-", "chat-new-folder");
    arrived(cx, handle, "chat-new-folder");
    let names = drawn(cx, handle, "chat-new-folder");
    assert_eq!(
        names,
        ["chat-new-folder", "chat-new-folder-choose", "chat-new-folder-menu", "chat-new-folder-row-0", "chat-new-folder-row-1", "chat-new-folder-row-2"],
        "a press opens the list: the chip's own folder and the two that were worked in, and the chooser, named for a script"
    );
    // The list as data: the chip's own folder first and ticked, then the others in the order they were worked in, each once; a hairline and the chooser last.
    let lines = cx.update(|cx| ws.read(cx).folder_plan(Some(page), cx));
    let own = folder_of(cx, &ws, page).expect("the Thread under the page is in a folder");
    assert_eq!(own, home.project(), "a new tab begins in the folder of the tab it was made from");
    assert_eq!(folders_of(&lines), [(own, true), (recent[0].clone(), false), (recent[1].clone(), false)]);
    assert_eq!(&lines[3..], [FolderLine::Rule, FolderLine::Choose]);
    // It stands under the chip, at the chip's left edge.
    let boxes = spots(cx, handle, "chat-new-folder");
    let (chip, menu) = (boxes["chat-new-folder"], boxes["chat-new-folder-menu"]);
    assert!(menu[1] >= chip[1] + chip[3] - 0.5, "the list is under the chip: {menu:?} under {chip:?}");
    assert!((menu[0] - chip[0]).abs() <= 1.5, "and at its left edge: {menu:?} {chip:?}");
    assert_eq!(page_of(cx, &ws, page), before, "a press on a chip chooses no tile");
}

#[gpui_kit::test]
fn a_folder_of_the_list_goes_on_in_the_same_tab_with_the_page_over_it_again_and_no_second_tab_is_made(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-choose");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (2, 2));
    click(cx, handle, "chat-new-", "chat-new-folder");
    click(cx, handle, "chat-new-folder", "chat-new-folder-row-1");
    cx.run_until_parked();
    frames(cx, handle);
    let now = front(cx, &ws);
    assert_ne!(now, page, "the Thread is started again in that folder: a pane in the place of the one that was");
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (2, 2), "no second tab and no second pane");
    assert!(is_page(cx, &ws, now) && page_of(cx, &ws, now).is_some(), "nothing was chosen but where it runs: the page is shown over it again");
    assert_eq!(folder_of(cx, &ws, now), Some(recent[0].clone()), "the Thread is in the folder that was chosen");
    assert!(line_of(cx, &ws, now).contains("--name \"Alpha\""), "and it is the agent that a new Thread takes there: {}", line_of(cx, &ws, now));
    assert_eq!(drawn(cx, handle, "chat-new-folder"), ["chat-new-folder"], "the list is put away");
    assert_eq!(cx.update(|cx| ws.read(cx).projects.recents.list().first().cloned()), Some(recent[0].clone()), "and the folder is remembered as a project is");
    // The list again: the chip's own folder is the one that was chosen.
    let lines = cx.update(|cx| ws.read(cx).folder_plan(Some(now), cx));
    assert_eq!(folders_of(&lines).first(), Some(&(recent[0].clone(), true)));
    // The folder it is in already is nothing to change: the pane stays.
    aim(cx, handle, &ws, Some(now), &recent[0]);
    assert_eq!(front(cx, &ws), now, "a folder that is the chip's own changes nothing");
}

#[gpui_kit::test]
fn a_thread_that_has_said_nothing_goes_on_in_the_folder_with_the_words_of_its_field_and_one_that_has_said_something_stays(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("pickers-draft");
    let home = TestHome::new("pickers-thread");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    new_tab(cx, handle, &ws);
    frames(cx, handle);
    // A letter on the page starts the lit agent's Thread with the letter in its field: a Thread that has said nothing, with something written.
    cx.simulate_keystrokes(handle, "h");
    cx.run_until_parked();
    let thread = front(cx, &ws);
    assert!(!is_page(cx, &ws, thread), "the page is gone");
    assert_eq!(field_of(cx, &ws, thread), "h");
    aim(cx, handle, &ws, Some(thread), &recent[1]);
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (2, 2), "no second tab");
    assert!(!is_page(cx, &ws, now), "a Thread that is no page stays a Thread");
    assert_eq!(field_of(cx, &ws, now), "h", "what was written in its field went along");
    assert_eq!(folder_of(cx, &ws, now), Some(recent[1].clone()));
    assert!(line_of(cx, &ws, now).contains("--name \"Alpha\""), "with its own agent: {}", line_of(cx, &ws, now));
    // One that has said something is not started again: its chips are not drawn then, and a list that was out of date does nothing to it.
    says_something(cx, &ws, now, &home);
    let there = folder_of(cx, &ws, now);
    aim(cx, handle, &ws, Some(now), &recent[0]);
    assert_eq!(front(cx, &ws), now, "the conversation stays where it is");
    assert_eq!(folder_of(cx, &ws, now), there, "and in the folder it is in");
    assert_ne!(there, Some(recent[0].clone()), "which is not the one that the list asked for");
}

// The page stays over a sign-in card that the Thread under it meets, so the folder chip of the page works as it did before the card came (a card is not something said).
#[gpui_kit::test]
fn the_folder_chip_of_a_page_that_stands_over_a_sign_in_card_goes_on_in_the_folder_it_is_given(cx: &mut TestAppContext) {
    use crate::chat::{AskKind, Event as Said, Shape};
    let home = TestHome::new("pickers-over-sign-in");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    begins_a_thread(&ws, page, "Alpha", &home, cx);
    let card = Said::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Alpha is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Sign in in a terminal".into()],
        shape: Shape { sign_in: true, ..Shape::default() },
    };
    cx.update(|cx| ws.read(cx).panes[&page].terminal.clone().update(cx, |terminal, cx| terminal.hears(&[card], cx)));
    cx.run_until_parked();
    frames(cx, handle);
    assert!(is_page(cx, &ws, page), "the page stays over the card");
    aim(cx, handle, &ws, Some(page), &recent[1]);
    let now = front(cx, &ws);
    assert_eq!(tabs(cx, &ws), 2, "no second tab");
    assert!(is_page(cx, &ws, now), "the page is over the Thread that was started in the folder");
    assert_eq!(folder_of(cx, &ws, now), Some(recent[1].clone()), "the folder that the list gave");
}

#[gpui_kit::test]
fn a_folder_that_is_gone_is_said_in_one_line_and_nothing_is_changed(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-gone");
    let recent = folders_in(&home, &["docs"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    let (seen, _listening) = watch(cx, &ws);
    let gone = home.path("not-there");
    aim(cx, handle, &ws, Some(page), &gone);
    assert_eq!(front(cx, &ws), page, "the pane is the one it was");
    assert_eq!(seen.borrow().len(), 1, "one line: {:?}", seen.borrow());
    assert!(seen.borrow()[0].starts_with("tell ") && seen.borrow()[0].contains("not-there"), "it names the folder: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn the_window_of_a_computer_lists_its_own_folders_and_has_no_chooser(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-far");
    let (_guard, handle, ws) = window_of(cx, &home, &[(BASE, "claude")], true);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.projects.far_home = Some(PathBuf::from("/home/me"));
            ws.projects.recents = crate::projects::Recents::new(&[PathBuf::from("/home/me/work"), PathBuf::from("/srv/api")]);
        })
    });
    begins_a_thread(&ws, BASE, "Alpha", &home, cx);
    let lines = cx.update(|cx| ws.read(cx).folder_plan(Some(BASE), cx));
    assert!(lines.iter().all(|line| matches!(line, FolderLine::Folder { .. })), "a Computer's list is folders alone, no chooser of this Mac and no hairline: {lines:?}");
    assert_eq!(folders_of(&lines).len(), 3, "the chip's own folder and the two that Computer told: {lines:?}");
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_picker(Some(BASE), Picker::Folder, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx)))
        .expect("the window is open");
    let names = drawn(cx, handle, "chat-new-folder");
    assert!(names.contains(&"chat-new-folder-menu".to_string()) && names.contains(&"chat-new-folder-row-2".to_string()), "the list is open: {names:?}");
    assert!(!names.contains(&"chat-new-folder-choose".to_string()), "and has no line for the chooser of this Mac: {names:?}");
}

// ---- the list of places -------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_list_of_places_has_this_mac_the_computers_and_the_way_to_add_one_and_each_choice_does_its_own_thing(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-where");
    let (_guard, handle, ws) = opened(cx, &home, &[]);
    cx.update(|cx| {
        let machines = ws.read(cx).machines.clone();
        machines.update(cx, |machines, cx| {
            machines.set_known(
                vec![Known { name: "studio".into(), host: "studio.local".into() }, Known { name: "build-box".into(), host: "build-box.local".into() }],
                cx,
            )
        });
    });
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    let (seen, _listening) = watch(cx, &ws);
    open_places(cx, handle, &ws, page);
    assert_eq!(
        drawn(cx, handle, "chat-new-where"),
        ["chat-new-where-add", "chat-new-where-menu", "chat-new-where-row-0", "chat-new-where-row-1", "chat-new-where-row-2"],
        "This Mac, the two Computers and the way to add one; the page has no chip of the place, so the list stands alone"
    );
    // As data: This Mac first and ticked (the work runs here), then each Computer the person has, a hairline and the way to add one.
    let lines = cx.update(|cx| ws.read(cx).place_plan(cx));
    let places: Vec<(String, bool, bool)> = lines
        .iter()
        .filter_map(|line| match line {
            PlaceLine::Machine { name, ticked, mac, .. } => Some((name.clone(), *ticked, *mac)),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 3, "{lines:?}");
    assert_eq!((places[0].1, places[0].2), (true, true), "This Mac is first and ticked: {lines:?}");
    assert!(!places[1].1 && !places[2].1 && !places[1].2 && !places[2].2, "the Computers are not ticked: {lines:?}");
    let mut computers = vec![places[1].0.clone(), places[2].0.clone()];
    computers.sort();
    assert_eq!(computers, ["build-box", "studio"]);
    assert_eq!(&lines[3..], [PlaceLine::Rule, PlaceLine::Add]);
    // A press on a Computer goes to it: the window is asked to open it (the palette's `Switch to` does the same), and the tab that was made for nothing yet goes, another staying.
    let target = places.iter().position(|(name, ..)| name == "build-box").expect("the Computer is in the list");
    click(cx, handle, "chat-new-where", &format!("chat-new-where-row-{target}"));
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(*seen.borrow(), ["open build-box"], "the Computer is a place that is gone to");
    assert_eq!(tabs(cx, &ws), 1, "the page that was made for nothing yet goes: no empty tab is left behind");
    // MENDED to the new fact: the tab that stays is a Thread that has not begun, and it draws its own chip of the place (`chat-new-where`); what is put away is the list, whose rows and
    // whose way to add one are named after it.
    let names = drawn(cx, handle, "chat-new-where");
    assert!(names.iter().all(|name| !name.starts_with("chat-new-where-")), "and the list is put away: {names:?}");
    // Where the work runs is This Mac again with a press on This Mac (nothing is gone to); the way to add a Computer is the page of Settings, and the tab stays.
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    open_places(cx, handle, &ws, page);
    click(cx, handle, "chat-new-where", "chat-new-where-row-0");
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["open build-box"], "This Mac is where it runs: nothing more is gone to");
    assert!(is_page(cx, &ws, page) && tabs(cx, &ws) == 2, "and the tab stays as it was");
    open_places(cx, handle, &ws, page);
    click(cx, handle, "chat-new-where", "chat-new-where-add");
    cx.run_until_parked();
    assert_eq!(*seen.borrow(), ["open build-box", "add"], "the way to add one asks for the Computers page of Settings");
    assert!(is_page(cx, &ws, page) && tabs(cx, &ws) == 2, "and no tab is closed for it");
}

/// The list of places opens in `pane` as the chip of the place opens it in the row of a Thread (`ChatEvent::PlaceMenu`); the page of a new tab has no such chip.
fn open_places(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) {
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_picker(Some(pane), Picker::Place, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx)))
        .expect("the window is open");
    arrived(cx, handle, "chat-new-where");
}

#[gpui_kit::test]
fn a_computer_that_is_open_changes_nothing_on_the_page_of_this_mac_which_starts_here_and_has_the_folders_of_this_mac(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-open-computer");
    let (_guard, handle, ws) = opened(cx, &home, &[]);
    // A Computer that is open, as the list of tabs has it from its window: two tabs, in two folders of its own.
    add(
        cx,
        &ws,
        "build-box",
        Status::Ready,
        vec![told("build-box", 1, "api", Look::Idle, Some("/srv/api")), told("build-box", 2, "web", Look::Idle, Some("/srv/web"))],
    );
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    let (seen, _listening) = watch(cx, &ws);
    let before = tabs(cx, &ws);
    assert!(drawn(cx, handle, "chat-start-tile-").contains(&"chat-start-tile-alpha".to_string()), "a ready agent has its cell: the page is for this Mac");
    // The folders are this Mac's own, with the chooser of this Mac: a Computer is a place that a person goes to, and asks nothing of a new tab.
    let lines = cx.update(|cx| ws.read(cx).folder_plan(Some(page), cx));
    assert!(!folders_of(&lines).iter().any(|(dir, _)| dir.starts_with("/srv")), "no folder of the Computer: {lines:?}");
    assert!(lines.contains(&FolderLine::Choose), "the chooser of this Mac is there: {lines:?}");
    // The Terminal, started from the page, starts here and goes nowhere: the page's tab is the shell's.
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    frames(cx, handle);
    assert!(seen.borrow().is_empty(), "no Computer is asked for anything: {:?}", seen.borrow());
    assert_eq!(tabs(cx, &ws), before, "the tab stays");
    assert!(cx.update(|cx| ws.read(cx).panes.values().all(|held| !held.page)), "and no page is left behind");
}

// ---- the keys -----------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_chip_is_a_stop_of_the_tab_key_return_opens_its_list_the_arrows_walk_it_return_picks_and_escape_gives_the_ring_back_to_the_chip(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-keys");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    frames(cx, handle);
    // Tab comes to the chip, and then to the tiles.
    tap(cx, handle, "tab");
    assert_eq!(stop(cx, handle), "chat-new-folder");
    tap(cx, handle, "tab");
    assert!(stop(cx, handle).starts_with("chat-start-tile-"), "the tiles come after the chip: {}", stop(cx, handle));
    tap(cx, handle, "shift-tab");
    assert_eq!(stop(cx, handle), "chat-new-folder");
    // Return on the chip opens its list and chooses no tile; the keyboard is in the list.
    let before = page_of(cx, &ws, page);
    tap(cx, handle, "enter");
    assert!(drawn(cx, handle, "chat-new-folder").contains(&"chat-new-folder-menu".to_string()), "Return opens the list");
    assert_eq!(page_of(cx, &ws, page), before, "and picks no tile");
    assert_ne!(stop(cx, handle), "chat-new-folder", "the keyboard went to the list");
    // Escape puts it away, and the ring is on the chip again: Space opens it a second time.
    tap(cx, handle, "escape");
    assert_eq!(drawn(cx, handle, "chat-new-folder"), ["chat-new-folder"], "Escape puts the list away");
    assert_eq!(stop(cx, handle), "chat-new-folder", "and gives the ring back to the chip");
    assert_eq!((tabs(cx, &ws), front(cx, &ws)), (2, page), "nothing was changed");
    tap(cx, handle, "space");
    assert!(drawn(cx, handle, "chat-new-folder").contains(&"chat-new-folder-menu".to_string()), "Space opens the list as Return does");
    // Nothing is lit when a list opens (the library lights the first row on the first Down): Down once is the chip's own folder, Down again the second, Return picks it.
    tap(cx, handle, "down");
    tap(cx, handle, "down");
    tap(cx, handle, "enter");
    cx.run_until_parked();
    frames(cx, handle);
    let now = front(cx, &ws);
    assert_eq!((tabs(cx, &ws), panes(cx, &ws)), (2, 2), "no second tab");
    assert_eq!(folder_of(cx, &ws, now), Some(recent[0].clone()), "the folder under the second row is the one the tab goes on in");
    assert_eq!(drawn(cx, handle, "chat-new-folder"), ["chat-new-folder"], "and the list is put away");
}

// ---- narrow panes -------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_list_stays_inside_its_pane_at_410_500_and_700_points_and_the_chip_shrinks_to_fit(cx: &mut TestAppContext) {
    let home = TestHome::new("pickers-narrow");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = opened(cx, &home, &recent);
    let page = new_tab(cx, handle, &ws);
    for width in [700.0f32, 500.0, 410.0] {
        sized(cx, handle, width, 700.0);
        let (chip, list) = ("chat-new-folder", "chat-new-folder-menu");
        click(cx, handle, "chat-new-", chip);
        arrived(cx, handle, "chat-");
        let boxes = spots(cx, handle, "chat-");
        let (card, chip_box, menu) = (boxes["chat-start-page"], boxes[chip], boxes[list]);
        // The list stands in the pane, `EDGE` (8 points) from its edges at the nearest; the page's own column is narrower than the pane, which a list may reach over.
        let (left, right) = cx
            .update(|cx| ws.read(cx).layout.panes.iter().find(|(id, _)| *id == page).map(|(_, rect)| (rect.x, rect.x + rect.w)))
            .expect("the pane of the page is tiled");
        assert!(menu[0] >= left + 8.0 - 0.5 && menu[0] + menu[2] <= right - 8.0 + 0.5, "{width}: the list {list} is inside the pane {left}..{right}: {menu:?}");
        assert!(menu[1] >= chip_box[1] + chip_box[3] - 0.5, "{width}: and under its chip: {menu:?} {chip_box:?}");
        assert!(chip_box[0] >= card[0] - 0.5 && chip_box[0] + chip_box[2] <= card[0] + card[2] + 0.5, "{width}: the chip {chip} is inside the page: {chip_box:?} {card:?}");
        tap(cx, handle, "escape");
    }
    assert!(is_page(cx, &ws, page), "nothing was chosen");
}

// ---- the window with no tab ---------------------------------------------------------------------------------------------------------------

/// A window with one tab, the catalogue of `own_catalogue`, `recent` as the folders worked in lately and the key map of the app, whose last tab is then closed as the window closes it.
fn emptied(cx: &mut TestAppContext, recent: &[PathBuf]) -> Scene {
    let recent = recent.to_vec();
    let (guard, handle, ws) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.projects.agents = Default::default();
        ws.projects.recents = crate::projects::Recents::new(&recent);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    frames(cx, handle);
    (guard, handle, ws)
}

#[gpui_kit::test]
fn the_page_of_the_window_with_no_tab_has_the_folders_list_and_no_chip_for_the_place_and_a_folder_makes_its_first_tab_there(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("pickers-empty");
    let home = TestHome::new("pickers-empty");
    let recent = folders_in(&home, &["docs", "site"]);
    let (_guard, handle, ws) = emptied(cx, &recent);
    assert_eq!(tabs(cx, &ws), 0, "the window has no tab");
    assert!(drawn(cx, handle, "chat-new-where").is_empty(), "a new tab asks nothing about the place: the page has no chip for it");
    // The folder: the folders worked in lately and the chooser; one of them makes the first tab, there.
    click(cx, handle, "chat-new-", "chat-new-folder");
    let names = drawn(cx, handle, "chat-new-folder");
    assert!(names.contains(&"chat-new-folder-menu".to_string()) && names.contains(&"chat-new-folder-choose".to_string()), "{names:?}");
    let lines = cx.update(|cx| ws.read(cx).folder_plan(None, cx));
    let at = row_of(&lines, &recent[1]);
    click(cx, handle, "chat-new-folder", &format!("chat-new-folder-row-{at}"));
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(tabs(cx, &ws), 1, "the first tab is made");
    let first = front(cx, &ws);
    assert!(is_page(cx, &ws, first), "as the page that a new tab is");
    assert_eq!(folder_of(cx, &ws, first), Some(recent[1].clone()), "in the folder that was chosen");
}
