//! The doors of a side (`build48_side_thread`): the palette's `Ask on the side`, the line in the menu of a pane's head and the key `⌘;`. All three
//! ask one question of the Thread (`Workspace::side_thread_in`), so a table over the nine agents' cards says where each shows, and a second one says
//! that no door shows over a Thread that is closed, failed, loading, silent, cannot fork, or is a Terminal. A window of the test platform holds a
//! workspace whose panes are stand-ins (a closed session, nothing is spawned): no agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{LineDo, PaneMenuKind, pane_menu_lines};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::palette::{Choice, Command};
use crate::vendors::{VendorId, VendorSpec};
use gpui_kit::TestAppContext;
use std::cell::Cell;
use std::rc::Rc;

/// The command that a Thread of this card would have been started with.
fn command_of(card: &VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// A folder that is there, the test's own: a Thread whose folder is not there has no side (`Why::NoFolder`, b713), and the doors are tried over Threads that have one.
fn work_folder() -> String {
    crate::testkit::scratch::dir("side-doors").to_string_lossy().into_owned()
}

/// What a Thread that is up, has been asked something and has answered says; `can_fork` is what its agent says of forking.
fn thread_events(who: &str, can_fork: bool) -> Vec<Event> {
    thread_events_in(who, can_fork, &work_folder())
}

/// `thread_events` for a Thread that says it works in `folder`, as an agent says it (a path, or `~` and what is under it).
fn thread_events_in(who: &str, can_fork: bool, folder: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: folder.into(), ready: true, session: Some("s1".into()) },
        Event::Forkable { can: can_fork },
        Event::User { text: "what does main do?".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "It starts the app.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]
}

/// What each door says of the pane `id`: whether the Thread may have a side, whether the head menu has the line (with its key, and as the line
/// of a side), whether the short menu has it (never) and whether the palette lists the command when this pane has the keyboard.
#[derive(Debug, PartialEq)]
struct Doors {
    thread: bool,
    head: bool,
    head_is_right: bool,
    screen: bool,
    palette: bool,
}

fn doors(ws: &mut Workspace, id: PaneId, cx: &mut Context<Workspace>) -> Doors {
    let head = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx));
    let line = head.groups.iter().flatten().find(|line| line.key == "side");
    let screen = pane_menu_lines(PaneMenuKind::Screen, ws.pane_facts(id, PaneMenuKind::Screen, cx));
    ws.tabs[0].focused = id;
    Doors {
        thread: ws.side_thread_in(id, cx).is_some(),
        head: line.is_some(),
        head_is_right: line.is_none_or(|line| matches!(line.what, LineDo::Side) && line.label == "Ask on the side" && line.shortcut == "\u{2318};" && line.enabled),
        screen: screen.groups.iter().flatten().any(|line| line.key == "side"),
        palette: ws.palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::AskOnTheSide))),
    }
}

fn shown() -> Doors {
    Doors { thread: true, head: true, head_is_right: true, screen: false, palette: true }
}

fn hidden() -> Doors {
    Doors { thread: false, head: false, head_is_right: true, screen: false, palette: false }
}

#[gpui_kit::test]
fn every_door_shows_for_the_agents_that_have_a_way_to_read_only_and_for_no_other(cx: &mut TestAppContext) {
    let ids: Vec<PaneId> = (0..VendorId::ALL.len() as u32).map(|n| 71 + n).collect();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "main", window, cx);
        ws
    });
    cx.update(|cx| {
        for (vendor, id) in VendorId::ALL.iter().zip(&ids) {
            let card = vendor.spec();
            let terminal = workspace.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.started_as(&command_of(card));
                terminal.hears(&thread_events(card.display_name, true), cx);
            });
        }
    });
    cx.run_until_parked();
    let mut seen = Vec::new();
    cx.update_window(handle, |_, _, cx| {
        for (vendor, id) in VendorId::ALL.iter().zip(&ids) {
            let got = workspace.update(cx, |ws, cx| doors(ws, *id, cx));
            seen.push((vendor.spec().key, got));
        }
    })
    .unwrap();
    for (vendor, (key, got)) in VendorId::ALL.iter().zip(seen) {
        let card = vendor.spec();
        let want = if card.side.is_some() { shown() } else { hidden() };
        assert_eq!(got, want, "{key}: {}", if card.side.is_some() { "it has a way to only read, so every door shows" } else { "it has none, so no door does" });
    }
    assert!(VendorId::ALL.iter().filter(|vendor| vendor.spec().side.is_some()).count() >= 5, "the table has agents that show and agents that do not");
    assert!(VendorId::ALL.iter().any(|vendor| vendor.spec().side.is_none()), "and agents that have no side");
}

#[gpui_kit::test]
fn no_door_shows_over_a_thread_that_is_closed_failed_loading_silent_or_cannot_fork_nor_over_a_terminal(cx: &mut TestAppContext) {
    let claude = VendorId::Claude.spec();
    let command = command_of(claude);
    let who = claude.display_name;
    let mut closed = thread_events(who, true);
    closed.push(Event::Over);
    let mut failed_to_open = vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/work".into(), ready: false, session: Some("s1".into()) }];
    failed_to_open.push(Event::Note { text: "it did not start".into(), bad: true });
    failed_to_open.push(Event::Over);
    let mut loading = thread_events(who, true);
    loading.push(Event::Loading { total: 40 });
    let silent = vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) },
        Event::Forkable { can: true },
    ];
    let cases: Vec<(&str, Option<Vec<Event>>)> = vec![
        ("a Thread that may have a side", Some(thread_events(who, true))),
        ("a Thread that is closed", Some(closed)),
        ("a Thread that did not open", Some(failed_to_open)),
        ("a Thread that loads its session", Some(loading)),
        ("a Thread in which nothing was said", Some(silent)),
        ("an agent that cannot fork", Some(thread_events(who, false))),
        ("a Terminal pane", None),
    ];
    let ids: Vec<PaneId> = (0..cases.len() as u32).map(|n| 51 + n).collect();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "main", window, cx);
        ws
    });
    cx.update(|cx| {
        for ((_, events), id) in cases.iter().zip(&ids) {
            let Some(events) = events else { continue };
            let terminal = workspace.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.started_as(&command);
                terminal.hears(events, cx);
            });
        }
    });
    cx.run_until_parked();
    let mut seen = Vec::new();
    cx.update_window(handle, |_, _, cx| {
        for id in &ids {
            seen.push(workspace.update(cx, |ws, cx| doors(ws, *id, cx)));
        }
    })
    .unwrap();
    for (((name, _), got), ix) in cases.iter().zip(seen).zip(0..) {
        assert_eq!(got, if ix == 0 { shown() } else { hidden() }, "{name}");
    }
}

#[gpui_kit::test]
fn the_command_and_the_key_open_the_card_over_the_thread_in_front_and_a_second_press_brings_the_keyboard_to_it(cx: &mut TestAppContext) {
    let claude = VendorId::Claude.spec();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[41], "main", window, cx);
        ws
    });
    let started = Rc::new(Cell::new(0usize));
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&41].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command_of(claude));
            terminal.hears(&thread_events(claude.display_name, true), cx);
        });
    });
    // The window makes the pane's Thread when it has heard of one.
    cx.run_until_parked();
    cx.update(|cx| {
        let session = workspace.read(cx).session.clone();
        // The window's own way to start the pane would ask the closed session for a real one: the Thread is given a stand-in that makes a pane
        // the test can see, as the window's tests of the card do.
        let chat = workspace.read(cx).panes[&41].chat.clone().expect("the pane has a Thread");
        let (theme, count) = (workspace.read(cx).theme, started.clone());
        let maker: crate::chat_ui::side::Maker = Rc::new(move |cx, _start| {
            count.set(count.get() + 1);
            let info = crate::testkit::wire::pane_info_for_test(200);
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            Some(crate::chat_ui::side::Made { terminal, mark: Rc::new(|| {}) })
        });
        chat.update(cx, |chat, _| chat.set_side_source(maker));
    });
    cx.run_until_parked();
    let open = |cx: &mut TestAppContext| -> bool {
        cx.update(|cx| workspace.read(cx).panes[&41].chat.clone().expect("a Thread").read(cx).side_is_open())
    };
    assert!(!open(cx));
    // The command: the card is open, and the pane was started once.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::AskOnTheSide, window, cx))).unwrap();
    assert!(open(cx), "the command opened the card");
    assert_eq!(started.get(), 1);
    // The same again: one side for each Thread.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::AskOnTheSide, window, cx))).unwrap();
    assert_eq!(started.get(), 1, "no second pane");
    // The key reaches the same door: the card is put away, and Command and the semicolon open it again.
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&41].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.end_side(cx));
        crate::app::bind_keys(cx);
    });
    assert!(!open(cx));
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.dispatch_keystroke(gpui_kit::Keystroke::parse("cmd-;").expect("a keystroke"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(open(cx), "the key opened it");
    assert_eq!(started.get(), 2);
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_that_may_have_a_side_draws_the_line_under_the_forks(cx: &mut TestAppContext) {
    let claude = VendorId::Claude.spec();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[31], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&31].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command_of(claude));
            terminal.hears(&thread_events(claude.display_name, true), cx);
        });
    });
    cx.run_until_parked();
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(31, at, window, cx))).unwrap();
    let spots = super::popover_kit::spots(cx, handle, "pane-menu-");
    assert!(spots.contains_key("pane-menu-side"), "the line is drawn: {:?}", spots.keys().collect::<Vec<_>>());
    if let Some(fork) = spots.get("pane-menu-fork") {
        assert!(spots["pane-menu-side"][1] > fork[1], "under the fork line, in the same group: {spots:?}");
    }
}

#[gpui_kit::test]
fn the_key_where_no_door_shows_says_why_in_the_windows_own_line_and_not_in_the_thread(cx: &mut TestAppContext) {
    let claude = VendorId::Claude.spec();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[21, 22], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&21].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command_of(claude));
            terminal.hears(&thread_events(claude.display_name, false), cx);
        });
    });
    cx.run_until_parked();
    let told = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(text) = event {
                told.borrow_mut().push(text.clone());
            }
        })
        .detach();
    });
    let thread_before = cx.update(|cx| workspace.read(cx).panes[&21].terminal.read(cx).chat().expect("a Thread").describe());
    for id in [21, 22] {
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.tabs[0].focused = id;
                ws.run_command(Command::AskOnTheSide, window, cx);
            })
        })
        .unwrap();
    }
    assert_eq!(
        *told.borrow(),
        // With the full stop that the sentence of `/btw` has (b2590): the line of the key and the line of the typed command are one text, and have one row of the table.
        ["Ask on the side: Claude Code did not say it can fork a session.", "Ask on the side: there is no Thread here."],
        "the Thread that cannot fork, and the Terminal"
    );
    let thread_after = cx.update(|cx| workspace.read(cx).panes[&21].terminal.read(cx).chat().expect("a Thread").describe());
    assert_eq!(thread_after, thread_before, "the Thread was told nothing");
}

/// b713 (`fix181` t1): a Thread whose folder is not there (it was moved or taken away while the Thread went on, or the agent said one that no folder is) is
/// not asked on the side: the side would have been started where the server is, `/`, and omp answered `cancelled` there. No door shows, and the key says why.
#[gpui_kit::test]
fn a_thread_whose_folder_is_not_there_has_no_side_and_the_key_says_so(cx: &mut TestAppContext) {
    let claude = VendorId::Claude.spec();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[61], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&61].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.started_as(&command_of(claude));
            // The window's home is the test's own and empty: `~/gone` is under it and is not there.
            terminal.hears(&thread_events_in(claude.display_name, true, "~/gone"), cx);
        });
    });
    cx.run_until_parked();
    let told = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(text) = event {
                told.borrow_mut().push(text.clone());
            }
        })
        .detach();
    });
    let got = cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| doors(ws, 61, cx))).unwrap();
    assert_eq!(got, hidden(), "no door shows over a Thread that has no folder to start a side in");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::AskOnTheSide, window, cx))).unwrap();
    // The words of build262 (a no with a next step): the fact is what it was, and the way on follows it.
    assert_eq!(*told.borrow(), ["Ask on the side: the folder this Thread works in is not there. Start a new Thread in the project to go on."]);
    // The same Thread over a folder that is there has its side again: the folder is what made the difference.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&61].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&thread_events(claude.display_name, true), cx));
    });
    cx.run_until_parked();
    let got = cx.update_window(handle, |_, _, cx| workspace.update(cx, |ws, cx| doors(ws, 61, cx))).unwrap();
    assert_eq!(got, shown(), "a folder that is there");
}

#[gpui_kit::test]
fn the_window_types_the_line_of_a_side_into_its_pane_and_enters_it(cx: &mut TestAppContext) {
    // A pane is started by typing the line into its shell, so the line ends with the Return that enters it: the first real run of the script
    // `side_thread_gui.sh` found a side that stayed at "Opening the side" for ever because the Return was not there.
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let maker = cx.update(|cx| workspace.read(cx).side_maker());
    let line = "\"$CURSIO_BIN\" acp --fork s1 --side mode=plan -- agent";
    let made = cx.update(|cx| maker(cx, crate::chat_ui::side::Start { line: line.to_string(), cwd: None })).expect("the window makes the pane");
    let typed = cx.update(|cx| made.terminal.read(cx).initial_command().map(str::to_string));
    assert_eq!(typed.as_deref(), Some(format!("{line}\r").as_str()));
}
