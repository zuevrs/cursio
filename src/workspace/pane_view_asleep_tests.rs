//! The chip of a Thread whose agent was let go of (`g_asleep`): where it stands in the head, the order in which the head gives it up, and the
//! line of the pane's menu that stands in for it where the head has no room. What the engine does when it sleeps and wakes is
//! `acp::tests::asleep`; when a Thread may sleep is `workspace::asleep`. The window is GPUI's test platform.
use crate::chat::Event;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::popover_kit::{spots, window};
use super::{ChipFit, GIVEN_UP, HeaderChips, HeaderFit, Piece, header_fit_with};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The heads that a Thread has, each with the chip: a name and nothing else, a Thread in a repository, one that waits for a person, and a
/// head with every chip a head has.
fn heads() -> [(&'static str, HeaderChips); 4] {
    [
        ("a name and nothing else", HeaderChips { heading_chars: 3, asleep: true, ..Default::default() }),
        (
            "a thread in a repository",
            HeaderChips { heading_chars: 11, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, asleep: true, ..Default::default() },
        ),
        (
            "a thread that waits for a person",
            HeaderChips { heading_chars: 11, form: true, state_chars: Some(9), zoomable: true, find: true, asleep: true, ..Default::default() },
        ),
        (
            "every chip a head has",
            HeaderChips {
                heading_chars: 10,
                zoomed: true,
                form: true,
                state_chars: Some(9),
                running: true,
                silence: Some(true),
                suggestion: true,
                zoomable: true,
                folder_chars: 16,
                branch_chars: 4,
                sentence_chars: 40,
                manager: true,
                door: false,
                find: true,
                asleep: true,
                parent_chars: 0,
                to_tab: false,
                // The chip that a plugin puts next to the title (b2701) is the first piece to give way and has its own table (`plugin_places_tests`): none here.
                place_chars: None,
                roster_chars: None,
                sound: false,
                hidden: Default::default(),
                rename: false,
                reset: false,
            },
        ),
    ]
}

#[test]
fn the_chip_gives_way_after_the_folder_and_before_the_programs_that_run_and_the_words_of_the_state() {
    let place = |piece: Piece| GIVEN_UP.iter().position(|given| *given == piece).expect("every piece is in the order");
    assert_eq!(GIVEN_UP.iter().filter(|piece| **piece == Piece::Asleep).count(), 1);
    assert_eq!(place(Piece::Asleep), place(Piece::Folder) + 1, "right after where the pane is");
    assert_eq!(place(Piece::Running), place(Piece::Asleep) + 1, "and before what runs in it");
    assert!(place(Piece::State) > place(Piece::Asleep), "a state that is said in words outlasts it: the tile's tooltip says the rest");
}

#[test]
fn a_head_that_has_no_chip_draws_none_and_one_that_has_it_draws_it_whole_where_there_is_room() {
    for (name, head) in heads() {
        let bare = HeaderChips { asleep: false, ..head };
        for width in 100..1700 {
            assert_eq!(header_fit_with(width as f32, bare, 0).asleep, ChipFit::Hidden, "{name} at {width}");
        }
        assert_eq!(header_fit_with(1700.0, head, 0).asleep, ChipFit::Full, "{name}");
        assert_eq!(header_fit_with(1700.0, head, 3).asleep, ChipFit::Full, "{name}, with three buttons of plugins");
    }
}

#[test]
fn the_chip_never_comes_back_as_the_pane_narrows_and_what_gives_way_after_it_is_whole_while_it_is_drawn() {
    for (name, head) in heads() {
        let bare = HeaderChips { asleep: false, ..head };
        for count in [0usize, 3] {
            let mut folded_at = None;
            for width in (100..1700).rev() {
                let with = header_fit_with(width as f32, head, count);
                if with.asleep == ChipFit::Hidden {
                    folded_at.get_or_insert(width);
                    continue;
                }
                // The buttons of plugins give way before the chip does: the head to compare with has as many of them as this one kept.
                let kept = if with.plugins == ChipFit::Hidden { 0 } else { count };
                let without = header_fit_with(width as f32, bare, kept);
                assert!(folded_at.is_none(), "{name}: the chip came back at {width}");
                // While it is drawn the head has not reached what gives way after it: those pieces are as the head without the chip has them.
                assert_eq!(
                    (with.running, with.manager, with.state, with.form),
                    (without.running, without.manager, without.state, without.form),
                    "{name}, {count} plugin buttons, at {width}"
                );
                // The name keeps the least that a head gives it, and where nothing before the chip had to go for it, the chip takes the name's room.
                assert!(with.heading_max >= 36.0, "{name} at {width}: {} of room for the name", with.heading_max);
                let before = |fit: &HeaderFit| (fit.find, fit.plugins, fit.sentence, fit.branch, fit.silence, fit.suggestion, fit.zoomed, fit.buttons, fit.folder);
                if before(&with) == before(&without) {
                    assert!(with.heading_max <= without.heading_max, "{name} at {width}: {} of room for the name, {} without the chip", with.heading_max, without.heading_max);
                }
            }
            assert!(folded_at.is_some(), "{name}: the chip has to fold in a narrow head");
        }
    }
}

/// A window of `width` points with one tab of the panes `ids` side by side (stand-ins: nothing runs in them), the keyboard in the first.
fn asleep_window(cx: &mut TestAppContext, width: f32, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids = ids.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "asleep", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// What the agent says of a session that is ready, with a turn behind it.
fn a_thread(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("asleep-{pane}")) },
        Event::Wakeable { can: true },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The pane `pane` hears `events`, and the window is drawn again.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The lines of the head menu of this pane that wake the Thread: label, shortcut and whether it can be pressed.
fn wake_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(String, &'static str, bool)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx))
            .groups
            .into_iter()
            .flatten()
            .filter(|line| line.key == "wake-thread")
            .map(|line| (line.label, line.shortcut, line.enabled))
            .collect()
    })
}

#[gpui_kit::test]
fn the_head_of_a_thread_that_sleeps_has_the_quiet_chip_before_the_switch_and_it_is_gone_when_the_agent_is_back(cx: &mut TestAppContext) {
    // The first pane is a Thread, the second another Thread that stays awake: each is 750 points wide, so that a head has room for the chip.
    let (_guard, handle, workspace) = asleep_window(cx, 1500.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    hear(cx, handle, &workspace, 92, &a_thread(92));
    assert!(spots(cx, handle, "pane-asleep-").is_empty(), "a Thread whose agent is up has no chip");
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: true }]);
    let chips = spots(cx, handle, "pane-asleep-");
    let chip = *chips.get("pane-asleep-91").unwrap_or_else(|| panic!("the head of the Thread that sleeps has no chip; what is drawn: {chips:?}"));
    assert!(!chips.contains_key("pane-asleep-92"), "the other Thread is awake: {chips:?}");
    let heads = spots(cx, handle, "pane-");
    let (head, switch) = (heads["pane-head-91"], heads["pane-term-91"]);
    // Inside the head of the pane that has the Thread, before the switch to the Terminal, as high as the head's other chips (20 points).
    assert!(chip[0] >= head[0] && chip[0] + chip[2] <= head[0] + head[2], "inside the head: {chip:?} {head:?}");
    assert!(chip[1] >= head[1] && chip[1] + chip[3] <= head[1] + head[3], "inside the head: {chip:?} {head:?}");
    assert!(chip[0] + chip[2] <= switch[0], "the chip is before the switch: {chip:?} {switch:?}");
    assert_eq!(chip[3], 20.0, "{chip:?}");
    assert!(chip[0] < 750.0, "in the first pane, the Thread that sleeps: {chip:?}");
    assert!(wake_lines(cx, &workspace, 91).is_empty(), "the head had room, so its menu has no line for what the chip does");
    // The agent is brought back: the Thread loads, and then it is up. The chip is not there for either.
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: false }]);
    assert!(spots(cx, handle, "pane-asleep-").is_empty(), "the chip is gone when the wake begins");
    hear(cx, handle, &workspace, 91, &[Event::Hello { who: "Claude".into(), cwd: "/w/91".into(), ready: true, session: Some("asleep-91".into()) }]);
    assert!(spots(cx, handle, "pane-asleep-").is_empty());
}

#[gpui_kit::test]
fn a_thread_whose_agent_is_not_asleep_or_whose_pane_ended_never_shows_the_chip_and_a_shell_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = asleep_window(cx, 1500.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    // A pane that ended while its agent slept (the program that stays after a failed wake) is not a Thread that sleeps.
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: true }, Event::Over]);
    assert!(spots(cx, handle, "pane-asleep-").is_empty(), "a Thread that is over is not asleep");
    // A plain shell has no log at all.
    cx.update(|cx| assert!(!workspace.read(cx).is_asleep(92, cx)));
}

#[gpui_kit::test]
fn a_head_with_no_room_for_the_chip_has_the_line_that_wakes_the_thread_in_its_menu_and_only_while_it_sleeps(cx: &mut TestAppContext) {
    // The Thread is the first of two panes in a window of 380 points: 190 wide, which is under what any head has room for the chip in.
    let (_guard, handle, workspace) = asleep_window(cx, 380.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    assert!(wake_lines(cx, &workspace, 91).is_empty(), "a Thread whose agent is up has no such line");
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: true }]);
    assert!(spots(cx, handle, "pane-asleep-").is_empty(), "the head has no room for the chip");
    assert_eq!(wake_lines(cx, &workspace, 91), [("Wake this Thread".to_string(), "", true)]);
    assert!(wake_lines(cx, &workspace, 92).is_empty(), "the other pane is no Thread");
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: false }]);
    assert!(wake_lines(cx, &workspace, 91).is_empty(), "no line once the agent is being brought back");
}

/// The lines of the head menu of this pane that let the Thread sleep: label, shortcut and whether it can be pressed.
fn sleep_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(String, &'static str, bool)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx))
            .groups
            .into_iter()
            .flatten()
            .filter(|line| line.key == "sleep-thread")
            .map(|line| (line.label, line.shortcut, line.enabled))
            .collect()
    })
}

#[gpui_kit::test]
fn the_menu_of_a_thread_whose_agent_is_up_has_the_line_that_lets_it_sleep_and_no_other_pane_or_state_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = asleep_window(cx, 1500.0, &[91, 92]);
    assert!(sleep_lines(cx, &workspace, 91).is_empty(), "a plain shell has no agent to let go of");
    hear(cx, handle, &workspace, 91, &a_thread(91));
    assert_eq!(sleep_lines(cx, &workspace, 91), [("Sleep".to_string(), "", true)], "a Thread whose agent is up has the line, with no picture and no key of its own");
    assert!(sleep_lines(cx, &workspace, 92).is_empty(), "the other pane is no Thread");
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: true }]);
    assert!(sleep_lines(cx, &workspace, 91).is_empty(), "a Thread that sleeps has nothing to let go of: its chip wakes it");
    hear(cx, handle, &workspace, 91, &[Event::Asleep { on: false }]);
    assert_eq!(sleep_lines(cx, &workspace, 91).len(), 1, "awake again");
    hear(cx, handle, &workspace, 91, &[Event::Over]);
    assert!(sleep_lines(cx, &workspace, 91).is_empty(), "a Thread whose agent ended has none to let go of");
}
