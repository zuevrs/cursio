//! The window-level tests of the door that puts what is on a terminal's screen on an agent's line (`send.rs`), and of the short menu of a
//! pane that has it as a row (`menus.rs`). A window of GPUI's test platform holds a workspace whose panes are stand-ins (a closed session,
//! nothing is spawned): a shell beside a thread, a selection made in the shell, and what the thread's field says after each way in.

use super::popover_kit::window;
use super::send::Taker;
use super::*;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

/// The words of the selection that the tests make, and what the door is to put on the line for them.
const SELECTED: &str = "alpha line\nbeta line";

pub(super) fn pane_info(id: PaneId) -> PaneInfo {
    PaneInfo { pid: id + 100, cwd: Some("/tmp/project".to_string()), ..pane_info_for_test(id) }
}

/// A workspace that has no tab, no scanner and no server that is not closed: the stand-in the tests of the window use.
pub(super) fn quiet_workspace(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let session = Session::connect(false).expect("test session");
    session.close();
    let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
    let scheme = crate::theme::schemes::default_for(Appearance::Dark);
    let mut ws = Workspace::new(scheme, Config::default(), session, crate::config::State::default(), None, machines, window, cx);
    ws._scan = None;
    ws._quiet = None;
    ws._news = None;
    ws.files.watch = None;
    ws.projects.watch = None;
    ws.browser = super::browser_view::Browser::new(cx);
    ws.runs = super::schedules::Runs::default();
    let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
    for id in ids {
        ws.session.unregister(id);
    }
    ws.tabs.clear();
    ws.panes.clear();
    ws
}

/// A tab of the panes `ids` in a row, named `name`: each is a stand-in pane that the server does not know.
pub(super) fn tab_of(ws: &mut Workspace, ids: &[PaneId], name: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    fn row(ids: &[PaneId]) -> Node {
        match ids {
            [only] => Node::Leaf(*only),
            [first, rest @ ..] => Node::Split { axis: Axis::Columns, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(*first)), second: Box::new(row(rest)) },
            [] => unreachable!("a tab has a pane"),
        }
    }
    for id in ids {
        let attached = ws.attach_pane(&pane_info(*id), window, cx);
        ws.session.unregister(attached);
        // The shell of the pane is a made-up number: nothing runs under it, and the window is not to look in the real process table for
        // what does (that number may be a program of the machine's, or of the test's own). A test that has programs for its pane pins them.
        super::panes::set_pane_procs_for_test(*id, pane_info(*id).pid, Vec::new());
    }
    let id = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id, root: row(ids), focused: ids[0], name: Some(name.to_string()), kept_with: None, pinned: false, zoomed: None });
}

/// The shell of a stand-in pane is a made-up number (`pane_info`: the pane's number and 100), and the window looks for what runs under a
/// pane's shell in the real process table unless a list is pinned for it. Where that number is a real process (here this test's own, with a
/// program of its own under it) a pane that `tab_of` made would have real programs, and its card would show whatever the machine runs at
/// that number: `tab_of` pins an empty list for each pane it makes.
#[cfg(unix)]
#[gpui_kit::test]
fn a_stand_in_pane_has_no_programs_where_its_made_up_shell_is_a_real_process(cx: &mut TestAppContext) {
    struct Ends(std::process::Child);
    impl Drop for Ends {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let pane: PaneId = std::process::id() - 100;
    let mut command = std::process::Command::new("sleep");
    command.arg("120").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let program = crate::catalogue::spawn_until(&mut command, std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("a program of the test's own");
    let _ends = Ends(program);
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane], "one", window, cx);
        ws
    });
    let rows = cx.update(|cx| view.read(cx).pane_rows(pane, false, cx));
    assert!(rows.is_empty(), "the stand-in pane {pane}, whose made-up shell is the process {}, shows what runs under that process here: {rows:?}", pane + 100);
}

/// What a program that began a conversation would have told: the pane shows a thread. What a thread has written is kept under its
/// session, its pane and its folder (and by the whole test process), so each has its own: the tests do not read each other's words.
fn a_conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("door-test-{pane}")) },
    ]
}

/// Makes the screen of the pane say two lines and selects them.
fn select_two_lines(terminal: &Entity<Terminal>, cx: &mut gpui_kit::App) {
    terminal.update(cx, |terminal, _| {
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, b"alpha line\r\nbeta line\r\n");
        let mut selection = Selection::new(SelectionType::Simple, Point::new(Line(0), Column(0)), Side::Left);
        selection.update(Point::new(Line(1), Column(9)), Side::Right);
        term.selection = Some(selection);
    });
}

/// What is written on the line of the thread in `pane`.
fn line_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_else(|| "(no thread)".to_string())
}

/// What the foot line of a pane says.
fn note_of(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].note.as_ref().map(|note| note.text.clone())
}

/// The panes of `three_tabs`: a shell and the thread beside it, for each of the three tabs.
struct Three {
    shells: [PaneId; 3],
    threads: [PaneId; 3],
}

/// Three tabs, each a shell beside a thread, with the two lines selected in each shell. `base` keeps the panes of one test from another's.
fn three_tabs(cx: &mut TestAppContext, base: PaneId) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>, Three) {
    let ids = Three { shells: [base + 1, base + 3, base + 5], threads: [base + 2, base + 4, base + 6] };
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (ix, name) in ["one", "two", "three"].into_iter().enumerate() {
            tab_of(&mut ws, &[ids.shells[ix], ids.threads[ix]], name, window, cx);
        }
        ws
    });
    // The threads: the program in each pane tells a conversation, and the window shows it (it makes the field the words go to).
    cx.update(|cx| {
        for pane in ids.threads {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(pane), cx));
        }
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let shells: Vec<Entity<Terminal>> = ids.shells.iter().map(|shell| workspace.read(cx).panes[shell].terminal.clone()).collect();
        for terminal in &shells {
            select_two_lines(terminal, cx);
        }
    });
    (guard, handle, workspace, ids)
}

#[gpui_kit::test]
fn the_bar_and_the_row_of_the_menu_put_the_same_text_on_the_line_of_the_thread_beside_the_shell(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, ids) = three_tabs(cx, 10);
    let want = ask::for_agent(SELECTED).expect("something to ask about");
    assert_eq!(want, "```\nalpha line\nbeta line\n```\n");
    // The bar over the selection, pressed in the first tab.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| assert!(ws.ask_agent_in(ids.shells[0], window, cx)));
    })
    .unwrap();
    // The row of the menu, chosen in the second.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.pane_menu_do(PaneDo::Ask, ids.shells[1], window, cx));
    })
    .unwrap();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let (bar, row) = (line_of(ws, ids.threads[0], cx), line_of(ws, ids.threads[1], cx));
        assert_eq!(bar, want, "the bar");
        assert_eq!(row, want, "the row of the menu");
        // Nothing was put before the text: it is not a request to fix anything, the person says what is wanted.
        assert!(!bar.contains("Fix this terminal error"));
        // Both said the one sentence, in the pane of the thread.
        assert_eq!(note_of(ws, ids.threads[0]).as_deref(), Some(Send::Ask(String::new()).said()));
        assert_eq!(note_of(ws, ids.threads[1]), note_of(ws, ids.threads[0]));
    });
}

#[gpui_kit::test]
fn asking_an_agent_leaves_the_clipboard_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, ids) = three_tabs(cx, 20);
    let failed = ask::text_for(ask::Matter::Failed { command: "cargo test", exit_code: 101, folder: Some("/tmp/project"), output: Some("error: boom\n") })
        .expect("the words of a failed command");
    // Something the person copied a moment ago.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    let kept = |cx: &mut TestAppContext| cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    // The three doors: the bar over the selection, the row of the menu, and the chip of a failed command.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            assert!(ws.ask_agent_in(ids.shells[0], window, cx));
            ws.pane_menu_do(PaneDo::Ask, ids.shells[1], window, cx);
            assert!(ws.ask_agent_with(ids.shells[2], failed.clone(), window, cx));
        });
    })
    .unwrap();
    assert_eq!(kept(cx).as_deref(), Some("what I copied"), "asking puts nothing on the clipboard");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(line_of(ws, ids.threads[0], cx).contains("alpha line"));
        let chip = line_of(ws, ids.threads[2], cx);
        assert!(chip.starts_with("Fix this failed terminal command:"), "{chip}");
        assert!(chip.contains("- Exit code: 101"));
    });
    // Nobody to take the words: the foot line of the pane that asked says so, and the clipboard is still what it was.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| assert!(!ws.hand_to(Taker::Nobody, ids.shells[0], failed.clone(), window, cx)));
    })
    .unwrap();
    cx.update(|cx| assert_eq!(note_of(workspace.read(cx), ids.shells[0]).as_deref(), Some(ask::NO_AGENT)));
    assert_eq!(kept(cx).as_deref(), Some("what I copied"));
}

/// The labels of the list that "Move to…" opens for `pane`.
fn move_list(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> Vec<String> {
    ws.move_lines(pane, cx).tabs.into_iter().map(|line| line.label).collect()
}

#[gpui_kit::test]
fn tabs_with_one_name_are_told_apart_in_the_move_to_list_as_the_strip_tells_them(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The pane that is moved is in "main", with a pane beside it; "api" is the name of three other tabs.
        tab_of(&mut ws, &[31, 32], "main", window, cx);
        for (ix, name) in ["api", "web", "api", "api"].into_iter().enumerate() {
            tab_of(&mut ws, &[40 + ix as PaneId], name, window, cx);
        }
        // And a pane that is all its tab has.
        tab_of(&mut ws, &[50], "solo", window, cx);
        ws
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        // MENDED to the new fact: a tab is called in this list as the strip and the Board call it (`api · 2`), and not by a count of the other tabs only (`api 2`).
        assert_eq!(move_list(ws, 31, cx), ["api", "web", "api \u{b7} 2", "api \u{b7} 3", "solo"]);
        // The rows keep the names the scripts know them by: the place of the tab in the row.
        let keys: Vec<String> = ws.move_lines(31, cx).tabs.into_iter().map(|line| line.key).collect();
        assert_eq!(keys, ["move-1", "move-2", "move-3", "move-4", "move-5"]);
        // The only pane of a tab takes the tab with it, and each line says so at its end, in plain faint words, and not in its name.
        assert_eq!(move_list(ws, 50, cx), ["main", "api", "web", "api \u{b7} 2", "api \u{b7} 3"]);
        assert!(ws.move_lines(50, cx).tabs.iter().all(|line| line.note == "closes tab"), "every line of the only pane of a tab says it closes the tab");
        assert!(ws.move_lines(31, cx).tabs.iter().all(|line| line.note.is_empty()), "a pane that has a neighbour takes no tab with it");
        // The numbers are the strip's, whichever tab the pane is in: a pane is not offered its own tab, so for one that is in the first "api" the others are the strip's "api · 2"
        // and "api · 3" (they were "api" and "api 2", the second tab of that name under the first one's number).
        assert_eq!(move_list(ws, 41, cx), ["main", "api", "api \u{b7} 2", "api \u{b7} 3", "solo"]);
        assert_eq!(move_list(ws, 40, cx), ["main", "web", "api \u{b7} 2", "api \u{b7} 3", "solo"]);
        // One name for a tab: each line of the list says what the strip says for that tab.
        let said = ws.tab_titles(&ws.agents(cx), cx);
        for pane in [31, 40, 41, 50] {
            let own = ws.tab_of_pane(pane).expect("the pane is in a tab");
            let others: Vec<String> = said.iter().enumerate().filter(|(ix, _)| *ix != own).map(|(_, title)| title.clone()).collect();
            assert_eq!(move_list(ws, pane, cx), others, "the list of pane {pane} names the tabs as the strip does");
        }
    });
}

#[gpui_kit::test]
fn the_rows_of_the_pane_menu_and_of_its_list_of_tabs_are_one_pitch_apart_and_the_caption_is_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[61, 62], "main", window, cx);
        tab_of(&mut ws, &[63], "api", window, cx);
        tab_of(&mut ws, &[64], "web", window, cx);
        ws
    });
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_pane_menu(61, at, window, cx))).unwrap();
    let spots = super::popover_kit::spots(cx, handle, "pane-menu-");
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    // Mended in build81 (f5) to the new fact: Paste and Select all are one group, and Find, Open scrollback in editor and Clear screen are
    // another (the menu is the picture's list). In a group each row is 30 tall and its top is 32 under the top of the one before (the
    // library puts 2 points between its rows and has no setting for it).
    for name in ["pane-menu-paste", "pane-menu-select-all", "pane-menu-find", "pane-menu-open-scrollback", "pane-menu-clear"] {
        assert!(near(spots[name][3], controls::MENU_ROW), "{name} is a row high: {:?}", spots[name]);
    }
    let pitch = |from: &str, to: &str| spots[to][1] - spots[from][1];
    assert!(near(pitch("pane-menu-paste", "pane-menu-select-all"), controls::MENU_PITCH), "{spots:?}");
    assert!(near(pitch("pane-menu-find", "pane-menu-open-scrollback"), controls::MENU_PITCH), "{spots:?}");
    // DELETED (rule 8, a gap is look): the pitch from Open scrollback in editor to Clear screen. The screen's lines are two groups now (`at_most_four`) and a line is drawn between groups, so the
    // distance there is the group's own and no longer one pitch.
    // The list of tabs has the same pitch under its caption, and the caption is a few words and not a row: its words are lower than a
    // row and stand close over the first line they name.
    super::popover_kit::click(cx, handle, "pane-menu-", "pane-menu-move");
    let spots = super::popover_kit::spots(cx, handle, "pane-menu-");
    let pitch = |from: &str, to: &str| spots[to][1] - spots[from][1];
    assert!(near(pitch("pane-menu-move-1", "pane-menu-move-2"), controls::MENU_PITCH), "{spots:?}");
    let title = spots["pane-menu-move-title"];
    assert!(title[3] < controls::MENU_ROW, "the caption is a line of small words and not a row: {title:?}");
    let first = spots["pane-menu-move-1"];
    assert!(title[1] + title[3] <= first[1] && first[1] - (title[1] + title[3]) < controls::MENU_PITCH / 2.0, "it stands over its first line: {title:?} {first:?}");
    assert!(near(title[0], first[0]), "and starts where its lines start: {title:?} {first:?}");
}

#[gpui_kit::test]
fn the_switch_of_a_head_is_one_button_of_its_size_that_is_named_for_the_place_it_goes_to(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71, 72], "agents", window, cx);
        // 71 is Claude on its own screen, 72 is a thread of Claude (nothing of either is started: the panes are stand-ins).
        ws.panes[&71].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&72].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(72), cx));
    });
    cx.run_until_parked();
    let spots = super::popover_kit::spots(cx, handle, "pane-");
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    // The screen goes to the thread, the thread goes to the screen; the name of the one that is not there is not drawn at all, so a script
    // that looks for it finds nothing instead of a button that does the other thing.
    assert!(spots.contains_key("pane-chat-71") && !spots.contains_key("pane-term-71"), "{:?}", spots.keys().collect::<Vec<_>>());
    assert!(spots.contains_key("pane-term-72") && !spots.contains_key("pane-chat-72"), "{:?}", spots.keys().collect::<Vec<_>>());
    for (switch, menu) in [("pane-chat-71", "pane-move-71"), ("pane-term-72", "pane-move-72")] {
        let [x, y, w, h] = spots[switch];
        // One button of the size of the head's others, on their line and before them: not a pair of words.
        assert!(near(w, controls::ICON_BUTTON) && near(h, controls::ICON_BUTTON), "{switch}: {:?}", spots[switch]);
        assert_eq!((w, h), (spots[menu][2], spots[menu][3]), "{switch} is as big as the `...`");
        assert!(near(y, spots[menu][1]), "{switch} is on the line of the `...`");
        assert!(x + w <= spots[menu][0], "{switch} is before the `...`: {:?} {:?}", spots[switch], spots[menu]);
    }
}

#[gpui_kit::test]
fn the_right_button_on_the_screen_opens_the_short_menu_and_move_to_opens_a_list_of_tabs(cx: &mut TestAppContext) {
    // The machine is told to have Zed, so the line that reads the scrollback is not greyed whatever this machine has installed (naming an editor
    // is not enough any more: one that is not installed is Auto's, and a machine with none has no door).
    let _machine = crate::editor::pretend_has(&[crate::editor::Editor::Zed]);
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.editor = Some("zed".to_string());
        tab_of(&mut ws, &[61, 62], "main", window, cx);
        tab_of(&mut ws, &[63], "api", window, cx);
        tab_of(&mut ws, &[64], "api", window, cx);
        ws
    });
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_pane_menu(61, at, window, cx))).unwrap();
    let drawn = super::popover_kit::drawn(cx, handle, "pane-menu-");
    // Mended in build81 (f5) to the new fact: the right button's menu is the picture's list (the text, the pane, the screen, Close), not the
    // five lines it had; `drawn` is in the order of the names. f6 adds Restart shell after Clear screen. Mended to the new fact (b1618): a pane with company has `Close other panes` after
    // `Close pane` (the pane 61 shares its tab with 62). Mended to the new fact (b4003): a pane that is a Terminal also has `Rename pane` (`pane_names.rs`) and `Reset terminal` (`pane_reset.rs`), which
    // sort between Paste and Restart shell.
    assert_eq!(
        drawn,
        [
            "pane-menu-clear",
            "pane-menu-close",
            "pane-menu-close-others",
            "pane-menu-find",
            "pane-menu-float",
            "pane-menu-float-new",
            "pane-menu-move",
            "pane-menu-open-scrollback",
            "pane-menu-paste",
            "pane-menu-rename",
            "pane-menu-reset",
            "pane-menu-restart",
            "pane-menu-select-all",
            "pane-menu-split-down",
            "pane-menu-split-right",
            "pane-menu-zoom"
        ]
    );
    cx.update(|cx| {
        let says = workspace.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone());
        assert!(says.is_some_and(|says| !says.is_empty()), "the menu says its lines");
    });
    // The one line opens the list in the menu's place, under a caption that says what it is for.
    super::popover_kit::click(cx, handle, "pane-menu-", "pane-menu-move");
    let drawn = super::popover_kit::drawn(cx, handle, "pane-menu-");
    // MENDED to the new fact: the pane has company in its tab, so the list has the new places after the tabs (`New tab`, a tab of its own).
    assert_eq!(drawn, ["pane-menu-break-out", "pane-menu-move-1", "pane-menu-move-2", "pane-menu-move-title"]);
    cx.update(|cx| {
        let menu = workspace.read(cx).pane_menu.as_ref().expect("the list is open");
        assert_eq!(menu.says, "Move to: api, api \u{b7} 2, New tab");
        assert_eq!(menu.at, (300.0, 200.0), "in the place of the menu");
    });
    // A line of the list moves the pane (it stands beside the one that has the keyboard in that tab) and the menu is put away.
    super::popover_kit::click(cx, handle, "pane-menu-", "pane-menu-move-2");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.pane_menu.is_none());
        assert_eq!(ws.tab_of_pane(61).map(|ix| ws.tab_label(ix, cx).0), Some("api".to_string()));
        assert_eq!(ws.tabs.len(), 3, "the pane of the first tab had a neighbour: the tab stays");
    });
    // The head's menu has the whole of it, from the button of the head.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(63, at, window, cx))).unwrap();
    let drawn = super::popover_kit::drawn(cx, handle, "pane-menu-");
    for name in ["pane-menu-paste", "pane-menu-select-all", "pane-menu-split-right", "pane-menu-find", "pane-menu-clear", "pane-menu-move", "pane-menu-close"] {
        assert!(drawn.contains(&name.to_string()), "{name} is not in the head's menu: {drawn:?}");
    }
}

/// The smallest picture there is: a 1 x 1 PNG, for a door that attaches a picture file.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// One tab, a shell beside a thread: the thread is the only agent there is, so a door that sends "to the agent" has no list to pick from
/// (with three tabs of threads it would open the list of agents, and nothing would be delivered yet).
fn one_tab(cx: &mut TestAppContext, base: PaneId) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>, PaneId) {
    let (shell, thread) = (base + 1, base + 2);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell, thread], "one", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    (guard, handle, workspace, thread)
}

/// Four doors carry a word that says "Send" (a piece of a change, the comments of a review, the name of a file, the pointer's picture) and
/// all four end in `send_to_agent` and `deliver`, which only put things on the line of the thread: words in its field, a card for the
/// picture. The agent is told nothing until the person's own Send (design7_context_chips: the owner asked why files "attach themselves").
#[gpui_kit::test]
fn the_send_doors_put_a_piece_a_review_a_name_and_a_picture_on_the_line_and_tell_the_agent_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread) = one_tab(cx, 30);
    let dir = std::env::temp_dir().join(format!("cursio-send-doors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let picture = dir.join("point-1.png");
    std::fs::write(&picture, TINY_PNG).unwrap();
    crate::chat_ui::ChatView::forget_told();
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            // The tab in front has one agent, so each goes to it with no list to pick from.
            assert!(ws.send_to_agent(Send::Hunk("This change in `README.md`:\n```diff\n+one more line\n```".to_string()), window, cx));
            assert!(ws.send_to_agent(Send::Review("1. README.md:3 rename it".to_string()), window, cx));
            assert!(ws.send_to_agent(Send::Mention(dir.join("notes.md")), window, cx));
            assert!(ws.send_to_agent(Send::Picture("Picture of the screen".to_string(), picture.clone(), None), window, cx));
        });
    })
    .unwrap();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let line = line_of(ws, thread, cx);
        for words in ["+one more line", "README.md:3 rename it", "notes.md"] {
            assert!(line.contains(words), "{words} is on the line: {line}");
        }
        // The picture is a card that goes along with the next message, and no path is typed for it.
        let chat = ws.panes[&thread].chat.as_ref().expect("the thread").read(cx);
        assert_eq!(chat.attached(), vec![picture.to_string_lossy().into_owned()], "the picture is a card");
        assert!(!line.contains("point-1.png"), "no path of the picture in the words: {line}");
        assert_eq!(note_of(ws, thread).as_deref(), Some("Picture attached to the message: say what about it"));
        // Nothing was told to the agent.
        assert!(crate::chat_ui::ChatView::said_so().is_empty(), "nothing was told to the agent: {:?}", crate::chat_ui::ChatView::said_so());
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// The browser pane's "send to the agent" (a picked element, an area, the console errors) puts its words on the line of the thread in front and
/// tells the agent nothing. Dictation is the same: it does not press Return unless the person switched `voice.send` on, and it is off.
#[gpui_kit::test]
fn the_browsers_send_to_the_agent_puts_words_on_the_line_and_dictation_does_not_press_return(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread) = one_tab(cx, 40);
    crate::chat_ui::ChatView::forget_told();
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.browser_deliver_to_agent("Browser console errors (1):\nTypeError: x is undefined".to_string(), "Sent 1 console error to the agent", Some(window), cx);
        });
    })
    .unwrap();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let line = line_of(ws, thread, cx);
        assert!(line.contains("TypeError: x is undefined"), "the words are on the line: {line}");
        assert!(crate::chat_ui::ChatView::said_so().is_empty(), "the words are on the line and not said: {:?}", crate::chat_ui::ChatView::said_so());
    });
    assert!(!crate::config::VoiceConfig::default().send, "dictation does not press Return unless the person says so");
}
