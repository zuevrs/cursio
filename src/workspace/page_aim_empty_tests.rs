//! The page of the window with no tab aims at a Computer as the page of a tab does (`page_pickers`: a press on a Computer in the list under the chip of the place only AIMS the page, and a
//! cell that is chosen on it is started on that Computer), and the window of a Computer judges an agent that it is told to start by what that Computer has, not by what this Mac has.
//! No agent runs: the panes are stand-ins whose session is closed, the catalogue is the config's own (`own_catalogue`: Alpha and Beta, whose program is here, and Delta, whose program
//! is nowhere), and the Computer is a far end in the same process (`Far::over` joined to `far::serve_in` by two pipes) that says it has the programs the test gives it.

use super::agent_door_tests::window_of;
use super::agent_switch_tests::own_catalogue;
use super::door_tests::{quiet_workspace, tab_of};
use super::page_pickers::{FolderLine, PlaceLine};
use super::popover_kit::{arrived, click, window};
use super::sidebar::computers_tests::{add, told};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::far::{Far, Line};
use crate::machines::Status;
use crate::rail::Look;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// A window with one tab, the catalogue of `own_catalogue` and the key map of the app, whose last tab is then closed as the window closes it: the window with no tab.
fn emptied(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        own_catalogue(&mut ws);
        ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
        ws.projects.agents = Default::default();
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

/// What the window told while a test ran: `open NAME` for a place that was gone to, `start NAME CELL FOLDER` for a cell that was started on a Computer, `tell WORDS` for its own line.
fn watch(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(ws, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::OpenMachine(name) => kept.borrow_mut().push(format!("open {name}")),
            WorkspaceEvent::StartOnComputer { computer, id, folder, words } => {
                kept.borrow_mut().push(format!("start {computer} {id} {}{}", folder.as_deref().map(|dir| dir.display().to_string()).unwrap_or_default(), if words.is_empty() { String::new() } else { format!(" said {words}") }))
            }
            WorkspaceEvent::Tell(words) => kept.borrow_mut().push(format!("tell {words}")),
            _ => {}
        })
    });
    (seen, listening)
}

/// What the page of the window with no tab says of where its first tab will run, as it draws its two chips.
fn chips(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> crate::chat_ui::start_page::Chips {
    cx.update(|cx| ws.read(cx).empty_chips())
}

fn machine_of(line: &PlaceLine) -> Option<String> {
    match line {
        PlaceLine::Machine { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn folders_of(lines: &[FolderLine]) -> Vec<(PathBuf, bool)> {
    lines
        .iter()
        .filter_map(|line| match line {
            FolderLine::Folder { dir, ticked, .. } => Some((dir.clone(), *ticked)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn a_computer_pressed_on_the_page_of_a_window_with_no_tab_only_aims_the_page_and_a_cell_chosen_on_it_starts_on_that_computer(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("aim-empty");
    let (_guard, handle, ws) = emptied(cx);
    // A Computer that is open, as the list of tabs has it from its window: two tabs, in two folders of its own.
    add(
        cx,
        &ws,
        "build-box",
        Status::Ready,
        vec![told("build-box", 1, "api", Look::Idle, Some("/srv/api")), told("build-box", 2, "web", Look::Idle, Some("/srv/web"))],
    );
    frames(cx, handle);
    let (seen, _listening) = watch(cx, &ws);
    assert_eq!(tabs(cx, &ws), 0, "the window has no tab");
    assert_eq!(chips(cx, &ws).computer, None, "while the page is for this Mac the chip says this Mac");

    // A press on the Computer in the list of places AIMS the page: the window does not go to the Computer, and no tab is made.
    click(cx, handle, "chat-new-", "chat-new-where");
    arrived(cx, handle, "chat-new-where");
    let lines = cx.update(|cx| ws.read(cx).place_plan(None, cx));
    let target = lines.iter().filter_map(machine_of).position(|name| name == "build-box").expect("the Computer is listed");
    click(cx, handle, "chat-new-where", &format!("chat-new-where-row-{target}"));
    cx.run_until_parked();
    frames(cx, handle);
    assert!(seen.borrow().is_empty(), "the window stays where it is: {:?}", seen.borrow());
    assert_eq!(tabs(cx, &ws), 0, "and still has no tab");

    // The chip says that Computer and its folder (`~`: where its shell begins, until one is chosen), the list of places ticks it, and the folders are its own.
    let chip = chips(cx, &ws);
    assert_eq!((chip.computer.as_deref(), chip.folder.as_str(), chip.branch), (Some("build-box"), "~", None));
    let lines = cx.update(|cx| ws.read(cx).place_plan(None, cx));
    let ticked: Vec<String> = lines.iter().filter(|line| matches!(line, PlaceLine::Machine { ticked: true, .. })).filter_map(machine_of).collect();
    assert_eq!(ticked, ["build-box"], "where the work will run is the one that is ticked: {lines:?}");
    let lines = cx.update(|cx| ws.read(cx).folder_plan(None, cx));
    assert_eq!(folders_of(&lines), [(PathBuf::from("/srv/api"), false), (PathBuf::from("/srv/web"), false)], "{lines:?}");
    assert!(!lines.contains(&FolderLine::Choose), "no chooser of this Mac's: {lines:?}");
    click(cx, handle, "chat-new-", "chat-new-folder");
    arrived(cx, handle, "chat-new-folder");
    click(cx, handle, "chat-new-folder", "chat-new-folder-row-1");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(chips(cx, &ws).folder, "web", "the folder chip says the folder that was chosen there");
    assert_eq!(tabs(cx, &ws), 0, "a folder of the Computer makes no tab here");
    assert!(seen.borrow().is_empty(), "and goes nowhere: {:?}", seen.borrow());

    // The Terminal, started from the page, goes to that Computer, in that folder; this window is still the one with no tab.
    click(cx, handle, "chat-start-", "chat-start-tile-terminal");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(*seen.borrow(), ["start build-box terminal /srv/web"]);
    assert_eq!(tabs(cx, &ws), 0, "no tab is made here for it");

    // A press on This Mac aims the page at this Mac again.
    click(cx, handle, "chat-new-", "chat-new-where");
    arrived(cx, handle, "chat-new-where");
    click(cx, handle, "chat-new-where", "chat-new-where-row-0");
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(chips(cx, &ws).computer, None, "the chip says this Mac again");
    assert_eq!(seen.borrow().len(), 1, "and nothing else was told: {:?}", seen.borrow());
}

/// A far end in this process for the Computer `name`, which says that these are the programs that are on it.
fn computer_that_has(name: &str, programs: &[String]) -> Arc<Far> {
    let found: std::collections::HashSet<String> = programs.iter().cloned().collect();
    let place: Arc<dyn Fn() -> crate::asked::Place + std::marker::Send + Sync> = Arc::new(move || crate::asked::Place { candidates: Vec::new(), found: found.clone(), exe: PathBuf::new() });
    Far::over(
        name.to_string(),
        Duration::from_millis(50),
        Arc::new(move || {
            let (far_reads, window_writes) = std::io::pipe()?;
            let (window_reads, far_writes) = std::io::pipe()?;
            let place = place.clone();
            std::thread::spawn(move || {
                let _ = crate::far::serve_in(far_reads, far_writes, place);
            });
            Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
        }),
    )
}

/// What the line of the front pane of the window says (its own line: where a start says why it was not made).
fn said_in_front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let front = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&front)?.note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

const REFUSED: &str = "That agent cannot be started now";

#[gpui_kit::test]
fn a_start_that_the_window_of_a_computer_is_asked_for_is_judged_by_the_programs_that_computer_says_it_has_and_not_by_those_of_this_mac(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("start-there");
    let home = TestHome::new("start-there");
    // The window of the Computer `build-box`, with a tab of its own.
    let (_guard, handle, ws) = window_of(cx, &home, &[(61, "zsh")], true);
    let (alpha, delta) = cx.update(|cx| {
        ws.update(cx, |ws, _| {
            own_catalogue(ws);
            ws.config.new_tab = Some(crate::config::NewTabOpens::Thread);
            let merged = crate::catalogue::merged(&ws.config);
            let needs = |id: &str| merged.entries.iter().find(|entry| entry.id == id).map(|entry| entry.needs.clone()).unwrap_or_else(|| panic!("{id} is in the catalogue"));
            (needs("alpha"), needs("delta"))
        })
    });
    assert_ne!(alpha, delta, "the two agents are two programs");
    // What this Mac has is Alpha's program; what the Computer has is Delta's, and not Alpha's.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some("build-box".to_string());
            ws.far = Some(computer_that_has("build-box", std::slice::from_ref(&delta)));
        })
    });
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(crate::catalogue::standing(&crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.id == "alpha").cloned().unwrap(), &crate::agents::search_dirs(), &ws.found).can_start(), "Alpha is on this Mac");
        assert!(!crate::catalogue::standing(&crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.id == "delta").cloned().unwrap(), &crate::agents::search_dirs(), &ws.found).can_start(), "Delta is not on this Mac");
    });
    let (seen, _listening) = watch(cx, &ws);

    // The cell `id` is chosen for the window to start, as the shell brings a choice that was made on this Mac's page (`Shell::start_on`). What came of it: the tabs the window has, and
    // what its line says. The answer of the Computer comes on a thread of its own, so it is waited for in real time, until a tab is made or a line is said (or two seconds).
    let start = |cx: &mut TestAppContext, id: &'static str| -> (usize, Option<(String, bool)>) {
        let before = tabs(cx, &ws);
        handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.start_choice(id, None, "", window, cx))).expect("the window is open");
        cx.run_until_parked();
        for _ in 0..200 * crate::testkit::slack() {
            if tabs(cx, &ws) != before || said_in_front(cx, &ws).is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            cx.run_until_parked();
        }
        (tabs(cx, &ws), said_in_front(cx, &ws))
    };

    // Delta is on the Computer, so it is started there whatever this Mac says of it.
    let before = tabs(cx, &ws);
    assert_eq!(start(cx, "delta"), (before + 1, None), "the Thread of Delta is a tab of the window of the Computer that has it, and nothing is said against it: {:?}", seen.borrow());

    // Alpha is on this Mac and not on the Computer, so it is not started, and the window says so in its own line.
    assert_eq!(start(cx, "alpha"), (before + 1, Some((REFUSED.to_string(), true))), "no tab is made for an agent that the Computer has not");
}
