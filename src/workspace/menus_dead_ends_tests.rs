//! Tests of the Thread and Terminal pane menus (`S2-4`, `S2-21`): a Thread's menu leaves `"Select all"` and `"Clear screen"` out
//! (keeping `"Paste"`), and the bottom groups of a head menu have no single-row gaps between them.

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{LineDo, MenuLine, PaneFacts, PaneMenuKind, pane_menu_lines};
use super::pane_view::HeaderMenuDo;
use super::popover_kit::window;
use super::send::Taker;
use super::*;
use gpui_kit::TestAppContext;

fn line(key: &str) -> MenuLine {
    MenuLine::new(key, key, "", LineDo::Pane(PaneDo::Paste))
}

fn lines(keys: &[&str]) -> Vec<MenuLine> {
    keys.iter().map(|key| line(key)).collect()
}

#[test]
fn the_menu_of_a_thread_has_no_select_all() {
    let cases = [
        // (shows_chat, selected, kind, expected_screen_keys)
        (true, false, PaneMenuKind::Screen, vec![vec!["paste"], vec!["move"]]),
        (true, true, PaneMenuKind::Screen, vec![vec!["copy", "ask"], vec!["paste"], vec!["move"]]),
        (false, false, PaneMenuKind::Screen, vec![vec!["paste", "select-all", "clear"], vec!["move"]]),
        (false, true, PaneMenuKind::Screen, vec![vec!["copy", "ask"], vec!["paste", "select-all", "clear"], vec!["move"]]),
        (
            true,
            false,
            PaneMenuKind::Head,
            vec![
                vec!["paste"],
                vec!["zoom", "move", "break-out", "form-screen", "processes"],
                vec!["copy-session-id", "fork", "manager-make"],
            ],
        ),
        (
            false,
            false,
            PaneMenuKind::Head,
            vec![
                vec!["paste", "select-all", "clear"],
                vec!["zoom", "move", "break-out", "services", "processes"],
                vec!["manager-make"],
            ],
        ),
    ];

    for (shows_chat, selected, kind, expected) in cases {
        let head = if shows_chat {
            vec![
                line("form-screen"),
                MenuLine::new("copy-session-id", "copy-session-id", "", LineDo::Head(HeaderMenuDo::CopySessionId("s1".into()))),
                line("processes"),
            ]
        } else {
            lines(&["services", "processes"])
        };
        let facts = PaneFacts {
            shows_chat,
            selected,
            taker: selected.then_some(Taker::Pane(7)),
            zoom: Some(line("zoom")),
            tabs: lines(&["move-1"]),
            break_out: Some(line("break-out")),
            head,
            carry: if shows_chat { lines(&["fork"]) } else { Vec::new() },
            managers: lines(&["manager-make"]),
        };
        let menu = pane_menu_lines(kind, facts);
        assert_eq!(menu.keys(), expected, "shows_chat={shows_chat} selected={selected} kind={kind:?}");
        let flat: Vec<&str> = menu.keys().into_iter().flatten().collect();
        if shows_chat {
            assert!(!flat.contains(&"select-all"), "Thread menu must not contain select-all: {flat:?}");
            assert!(!flat.contains(&"clear"), "Thread menu must not contain clear: {flat:?}");
            assert!(flat.contains(&"paste"), "Thread menu keeps paste: {flat:?}");
        } else {
            assert!(flat.contains(&"select-all") && flat.contains(&"clear") && flat.contains(&"paste"), "Terminal menu keeps all three: {flat:?}");
        }
    }
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_and_a_terminal_has_menu_pitch_within_each_group_and_one_separator_between_groups(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81, 82], "main", window, cx);
        tab_of(&mut ws, &[83], "api", window, cx);
        ws.panes[&81].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&82].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello {
                        who: "Claude Code".into(),
                        cwd: "/w/82".into(),
                        ready: true,
                        session: Some("sess-82".into()),
                    },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();

    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;

    // 1. Thread pane (82): head menu has Paste | Zoom, Move to, Break out | Copy session ID, Fork, Hand off, Make Manager.
    let thread_groups = cx
        .update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let groups = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(82, PaneMenuKind::Head, cx))
                    .groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|l| format!("pane-menu-{}", l.key)).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                ws.open_head_menu(82, at, window, cx);
                groups
            })
        })
        .unwrap();
    let spots = super::popover_kit::spots(cx, handle, "pane-menu-");
    assert!(spots.contains_key("pane-menu-paste"), "{spots:?}");
    assert!(!spots.contains_key("pane-menu-select-all"), "Thread head menu has no Select all: {spots:?}");
    assert!(!spots.contains_key("pane-menu-clear"), "Thread head menu has no Clear screen: {spots:?}");

    for group in &thread_groups {
        for pair in group.windows(2) {
            let pitch = spots[&pair[1]][1] - spots[&pair[0]][1];
            assert!(
                near(pitch, controls::MENU_PITCH),
                "rows {:?} within a group must sit on MENU_PITCH ({}), got {pitch}: {spots:?}",
                pair,
                controls::MENU_PITCH
            );
        }
    }
    let mut separator_gap = None;
    for pair in thread_groups.windows(2) {
        let last_of_prev = pair[0].last().unwrap();
        let first_of_next = pair[1].first().unwrap();
        let gap = spots[first_of_next][1] - spots[last_of_prev][1];
        assert!(
            gap > controls::MENU_PITCH + 2.0,
            "adjacent groups ({last_of_prev} -> {first_of_next}) must have a separator gap > MENU_PITCH, got {gap}"
        );
        if let Some(expected) = separator_gap {
            assert!(near(gap, expected), "every group separator has the same gap ({expected} vs {gap})");
        } else {
            separator_gap = Some(gap);
        }
    }

    // 2. Terminal pane (81): head menu keeps Paste, Select all, and Clear screen, and has the same pitch within groups.
    let term_groups = cx
        .update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.close_pane_menu(window, cx);
                let groups = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(81, PaneMenuKind::Head, cx))
                    .groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|l| format!("pane-menu-{}", l.key)).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                ws.open_head_menu(81, at, window, cx);
                groups
            })
        })
        .unwrap();
    let spots = super::popover_kit::spots(cx, handle, "pane-menu-");
    for name in ["pane-menu-paste", "pane-menu-select-all", "pane-menu-clear"] {
        assert!(spots.contains_key(name), "Terminal head menu keeps {name}: {spots:?}");
    }
    for group in &term_groups {
        for pair in group.windows(2) {
            let pitch = spots[&pair[1]][1] - spots[&pair[0]][1];
            assert!(near(pitch, controls::MENU_PITCH), "pair {pair:?} pitch {pitch}");
        }
    }
}

#[gpui_kit::test]
fn the_pane_menu_has_no_hand_off_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None },
            Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None },
            Agent { name: "pi".to_string(), command: "\"$CURSIO_BIN\" acp --name \"pi\" -- pi".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[91, 92], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        // Pane 91: Claude Code thread (has fork route and has hand-off door).
        let t91 = workspace.read(cx).panes[&91].terminal.clone();
        t91.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-91".into()) },
                    crate::chat::Event::Forkable { can: true },
                ],
                cx,
            );
        });
        // Pane 92: pi thread without fork capability (no fork route, but has hand-off door).
        let t92 = workspace.read(cx).panes[&92].terminal.clone();
        t92.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "pi".into(), cwd: "/w/92".into(), ready: true, session: Some("sess-92".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        assert!(ws.has_door(91, cx) && ws.has_door(92, cx), "both threads have a hand-off door");

        let head_91: Vec<String> = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(91, PaneMenuKind::Head, cx))
            .keys()
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        assert!(!head_91.contains(&"handoff".to_string()), "the pane menu has no hand-off line: {head_91:?}");
        assert!(head_91.contains(&"fork".to_string()), "the pane menu keeps Fork where the agent can fork: {head_91:?}");

        let head_92: Vec<String> = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(92, PaneMenuKind::Head, cx))
            .keys()
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        assert!(!head_92.contains(&"handoff".to_string()), "the pane menu has no hand-off line: {head_92:?}");
        assert!(!head_92.contains(&"fork".to_string()), "an agent that cannot fork has no fork line: {head_92:?}");

        // The row of a session in the Sessions panel keeps both Fork and Hand off to.
        let row_keys: Vec<String> = ws.row_carry_lines(crate::sessions::Product::Claude, "sess-91", true).into_iter().map(|(_, key, _)| key).collect();
        assert_eq!(row_keys, ["fork", "handoff"], "the Sessions row keeps both Fork and Hand off to");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_palettes_hand_off_opens_the_hand_off_window_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None },
            Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    });

    // A pane with no agent session is not offered Hand Off in the palette.
    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        assert!(!ws.has_door(91, cx));
        let offered = ws.palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::HandOff)));
        assert!(!offered, "a pane with no door is not offered Hand Off in the palette");
    })
    .unwrap();

    // Give pane 91 an agent session, first with no other agent in candidates (so has_door is false even though switch_of is Some).
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.candidates = vec![Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None }];
            ws.panes[&91].terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-91".into()) },
                    ],
                    cx,
                );
            });
        });
    });
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        assert!(ws.switch_of(91, cx).is_some(), "pane has an agent session");
        assert!(!ws.has_door(91, cx), "no other agent to hand off to");
        let offered = ws.palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::HandOff)));
        assert!(!offered, "a pane with no other agent is not offered Hand Off in the palette");
    })
    .unwrap();

    // Add a second agent so has_door becomes true, and run Command::HandOff.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.candidates.push(Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None });
            assert!(ws.has_door(91, cx));
            let offered = ws.palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::HandOff)));
            assert!(offered, "a pane with a hand-off door is offered Hand Off in the palette");
            ws.run_command(Command::HandOff, window, cx);
        });
    })
    .unwrap();

    let spots = super::popover_kit::spots(cx, handle, "handoff-door");
    assert!(spots.contains_key("handoff-door"), "handoff-door is drawn at once: {spots:?}");

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        let menu = ws.pane_menu.as_ref().expect("Command::HandOff opened the hand-off window at once");
        assert_eq!(menu.pane, 91);
        let expected_at = ws.head_door_at(91);
        assert_eq!(menu.at, (f32::from(expected_at.x), f32::from(expected_at.y)), "opened under the focused pane's head, not a two-step carry menu");
        assert!(matches!(menu.door, Some(super::handoff_door::Door::Pane(91))), "opened the hand-off door itself");
    })
    .unwrap();
}
