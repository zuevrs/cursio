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

/// What the rule of the menus asks of the groups of any menu: one to four lines in a group, and the lines that close the pane stand last, in a group of their own.
pub(super) fn assert_the_rule(groups: &[Vec<&str>]) {
    assert!(groups.iter().all(|group| (1..=controls::MOST_IN_A_GROUP).contains(&group.len())), "one to four lines in a group: {groups:?}");
    let (last, before) = groups.split_last().expect("a menu has lines");
    assert!(last.iter().all(|key| key.starts_with("close")), "the lines that close stand last, alone: {groups:?}");
    assert!(before.iter().flatten().all(|key| !key.starts_with("close")), "nothing that closes stands before the last group: {groups:?}");
}

#[test]
fn the_menu_of_a_thread_has_no_select_all() {
    // Mended to the new fact (the lines between groups): the exact arrangement of the groups was a pin of how the menu looks and is deleted with the old arrangement; what is held
    // here is what a person can do (a Thread keeps Paste and has no Select all or Clear screen, a Terminal has all three) and the rule that every menu's groups follow.
    let cases = [
        // (shows_chat, selected, kind)
        (true, false, PaneMenuKind::Screen),
        (true, true, PaneMenuKind::Screen),
        (false, false, PaneMenuKind::Screen),
        (false, true, PaneMenuKind::Screen),
        (true, false, PaneMenuKind::Head),
        (false, false, PaneMenuKind::Head),
    ];

    for (shows_chat, selected, kind) in cases {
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
            float: Some(line("float")),
            new_float: None,
            tabs: lines(&["move-1"]),
            break_out: Some(line("break-out")),
            window: None,
            head,
            carry: if shows_chat { lines(&["fork"]) } else { Vec::new() },
            managers: lines(&["manager-make"]),
            scrollback: Some(line("open-scrollback")),
            close: Some(line("close")),
            restart: (!shows_chat).then(|| line("restart")),
            read: None,
            link: Vec::new(),
            close_others: None,
            rename: None,
            reset: None,
        };
        let menu = pane_menu_lines(kind, facts);
        assert_the_rule(&menu.keys());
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

    // 1. Thread pane (82): head menu has Mark as read or unread, Paste | Split, Float pane, Zoom, Move to | Break out | Copy session ID, Fork, Make Manager | Close.
    // The lines are asked for once the menu is open: opening it looks at the pane, and the mark line says what the pane is after the look.
    let thread_groups = cx
        .update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_head_menu(82, at, window, cx);
                pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(82, PaneMenuKind::Head, cx))
                    .groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|l| format!("pane-menu-{}", l.key)).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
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
                ws.open_head_menu(81, at, window, cx);
                pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(81, PaneMenuKind::Head, cx))
                    .groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|l| format!("pane-menu-{}", l.key)).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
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
        // Mended to the new fact: an agent that cannot fork has a Fork line too, once something was said in its Thread (a fork begins from a brief of it: `fork_by_brief_window_tests`); this
        // Thread has nothing said in it, so it has nothing to fork from.
        assert!(!head_92.contains(&"fork".to_string()), "a Thread that nothing was said in has no fork line: {head_92:?}");

        // The row of a session in the Sessions panel keeps both Fork and Hand off to.
        let row_keys: Vec<String> = ws.row_carry_lines(crate::sessions::Product::Claude, "sess-91", true).into_iter().map(|(_, key, _)| key).collect();
        assert_eq!(row_keys, ["fork", "handoff"], "the Sessions row keeps both Fork and Hand off to");
    })
    .unwrap();
}

// His A931b (fix445): the page of a new tab is a Thread with a warm agent under it that nobody chose, and the menu took it for a Thread that has a session: it offered Paste, Copy pane number,
// Notices, Copy session ID, the agent's settings and Fork this session, each of them a door to nothing while nothing is chosen. The page has the menu of what is done to the pane itself, as a
// Browser pane has (`open_menu_of_pane`); a Thread that has had a message keeps every line it had.
#[gpui_kit::test]
fn the_menu_of_a_new_tabs_page_has_only_what_is_done_to_the_pane_and_a_thread_that_has_had_a_message_keeps_its_lines(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None },
            Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None },
        ];
        // Pane 91 is the page and pane 92 a Thread that has had a message, side by side in one tab.
        tab_of(&mut ws, &[91, 92], "main", window, cx);
        ws
    });
    cx.update(|cx| {
        for (id, had_a_message) in [(91, false), (92, true)] {
            let terminal = workspace.read(cx).panes[&id].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                let mut told = vec![
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: format!("/w/{id}"), ready: true, session: Some(format!("sess-{id}")) },
                    crate::chat::Event::Forkable { can: true },
                ];
                if had_a_message {
                    told.push(crate::chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() });
                    told.push(crate::chat::Event::Said { text: "Done.".into(), fresh: true });
                    told.push(crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
                }
                terminal.hears(&told, cx);
            });
        }
        // What makes pane 91 the page is this flag (`Workspace::show_page` sets it on the pane whose Thread the page lies over): its agent is up and has a session, as any agent's is.
        workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("pane 91").page = true);
    });
    cx.run_until_parked();

    // The words of the menu that the head's `...` opens on pane `id`, as `describe` says them.
    let words_of = |cx: &mut TestAppContext, id: PaneId| -> Vec<String> {
        let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.close_pane_menu(window, cx);
                ws.open_head_menu(id, at, window, cx);
                ws.pane_menu.as_ref().expect("the head's menu is open").says.split(", ").map(str::to_string).collect()
            })
        })
        .unwrap()
    };
    // A line is there when a word is it whole, or it with a note after it (`Notices (2)`, `Close pane (closes tab)`).
    let has = |words: &[String], line: &str| words.iter().any(|word| word == line || word.starts_with(&format!("{line} (")));

    // The Thread that has had a message has all of them, so that what the page lacks is the page's doing and not the stand-in's.
    let thread = words_of(cx, 92);
    for line in ["Paste", "Copy pane number", "Notices", "Copy session ID", "Fork this session", "Claude Code settings", "Split right", "Close pane"] {
        assert!(has(&thread, line), "a Thread that has had a message keeps {line}: {thread:?}");
    }

    let page = words_of(cx, 91);
    for line in ["Paste", "Copy pane number", "Notices", "Copy session ID", "Fork this session", "Claude Code settings"] {
        assert!(!has(&page, line), "the menu of a new tab's page has no {line}, a door that leads nowhere while nothing is chosen: {page:?}");
    }
    for line in ["Split right", "Split down", "Close pane"] {
        assert!(has(&page, line), "the menu of a new tab's page keeps {line}: {page:?}");
    }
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

#[gpui_kit::test]
fn the_agents_name_in_the_head_draws_its_chevron_at_rest_and_still_drags(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::InputEvent as _;

    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Claude Code".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude".to_string(), listed: true, twin: None },
            Agent { name: "Codex".to_string(), command: "codex".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[91, 92], "main", window, cx);
        ws
    });

    // Pane 91 is an agent with a door (long name to test truncation & chevron fitting), Pane 92 is a plain shell pane (no door).
    cx.update(|cx| {
        let t91 = workspace.read(cx).panes[&91].terminal.clone();
        t91.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-91".into()) },
                ],
                cx,
            );
        });
    });
    cx.run_until_parked();

    for width in [360.0_f32, 860.0_f32] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(600.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .unwrap();

        let spots = super::popover_kit::spots(cx, handle, "pane-");
        let name_91 = spots.get("pane-head-name-91").copied().expect("pane 91 name is drawn");
        let door_91 = spots.get("pane-head-door-91").copied().expect("pane 91 chevron is drawn at rest without hover");
        let close_91 = spots.get("pane-close-91").copied().expect("pane 91 close button is drawn");

        // The chevron is inside the name control and does not overflow past it or push buttons out. The probe prints whole points: since
        // `build81` (the head of a pane with company has one button more, and the name's room moved with it) the name of pane 91 at 860 is
        // 76.5 wide, so the box's edge reads 145 (90.5 from 55) and the chevron's 146 (134 and 12). The one point is the rounding, and the
        // pin is held to a point and a half there, where at 360 it stays at half a point.
        let slack = if width > 500.0 { 1.5 } else { 0.5 };
        assert!(door_91[0] >= name_91[0] - 0.5, "width {width}: chevron left ({}) >= name left ({})", door_91[0], name_91[0]);
        assert!(
            door_91[0] + door_91[2] <= name_91[0] + name_91[2] + slack,
            "width {width}: chevron right ({}) <= name right ({})",
            door_91[0] + door_91[2],
            name_91[0] + name_91[2]
        );
        assert!(name_91[0] + name_91[2] <= close_91[0], "width {width}: name + chevron stays left of head buttons");
        assert!(!spots.contains_key("pane-head-door-92"), "width {width}: a pane with no door has no chevron");
    }

    // Clicking the name with no move opens the door. Pane 91 is a Thread, and since `build77_thread_first` the name of a Thread is the door of the list of
    // agents it can go on with (the hand-off door is for an agent's own screen, and for the palette's Hand Off This Session): the test pinned the
    // hand-off door here, and says the new fact.
    super::popover_kit::click(cx, handle, "pane-head-", "pane-head-name-91");
    let door_spots = super::popover_kit::spots(cx, handle, "agent-list");
    assert!(door_spots.contains_key("agent-list"), "a click on the name of a Thread opens the list of agents");
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.close_pane_menu(window, cx));
    })
    .unwrap();
    cx.run_until_parked();

    // Dragging the name sets `carrying = Some(91)` and does NOT open the hand-off door.
    let spots = super::popover_kit::spots(cx, handle, "pane-head-");
    let name_91 = spots["pane-head-name-91"];
    let start = gpui_kit::point(gpui_kit::px(name_91[0] + name_91[2] * 0.5), gpui_kit::px(name_91[1] + name_91[3] * 0.5));
    let moved = gpui_kit::point(gpui_kit::px(name_91[0] + name_91[2] * 0.5 + 40.0), gpui_kit::px(name_91[1] + name_91[3] * 0.5 + 20.0));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: start,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseMoveEvent {
                position: moved,
                pressed_button: Some(gpui_kit::MouseButton::Left),
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.carrying, Some(91), "dragging the name starts carrying the pane");
        assert!(ws.pane_menu.is_none(), "dragging the name does not open the hand-off door");
    })
    .unwrap();

    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: moved,
                modifiers: Default::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
}

// Mended by build11_agent_settings_sheet: this table said that omp had the only door and the other eight none. Seven of those eight now
// have a sheet that reads their own files (`VendorSpec::settings_sheet` on each card, the door named for the agent), and Grok, which has no
// settings file that Cursio knows of, is the one that has none. Mended to the new fact: Hermes Agent is the eleventh card and has none either (no
// file of its settings is known), so the table has eleven rows and three of them say none. Mended by the Antigravity card, item 5: it is the twelfth, and has a sheet that reads the
// keys of its `settings.json` that its pages name, so eight agents have a door besides omp's, and Grok, Droid and Hermes Agent are the three of the twelve rows that say none.
// Mended to the new fact (the card of Devin CLI): thirteen cards, and Devin has no sheet either, for no settings file of its was read, so four of the thirteen rows say none (Grok, Droid, Hermes Agent and Devin).
// Mended to the new fact (the settings sheets of Droid, Devin, Grok and Hermes Agent): each has a door now, so no row of the thirteen says none; the test is named for what it holds and not for who has none.
#[test]
fn settings_door_table_names_omp_and_each_agent_that_has_a_sheet() {
    use crate::vendors::{VendorId, settings_door};
    // Mended to the new fact (the card of Droid): ten cards, and Droid has no settings file that Cursio knows of, so it has no door, as Grok has none.
    assert_eq!(VendorId::ALL.len(), 13);
    for vendor in VendorId::ALL {
        let expected = match vendor {
            VendorId::Omp => Some("omp settings"),
            VendorId::Claude => Some("Claude Code settings"),
            VendorId::Codex => Some("Codex settings"),
            VendorId::Pi => Some("pi settings"),
            VendorId::Cursor => Some("Cursor Agent settings"),
            VendorId::OpenCode => Some("OpenCode settings"),
            VendorId::Gemini => Some("Gemini CLI settings"),
            VendorId::Dsh => Some("dsh settings"),
            VendorId::Antigravity => Some("Antigravity settings"),
            // Mended to the new fact (the settings sheet of Droid): it reads `~/.factory/settings.json` now, so it has a door.
            VendorId::Droid => Some("Droid settings"),
            VendorId::Grok => Some("Grok settings"),
            // Mended to the new fact (the settings sheet of Hermes Agent): it has a sheet with no file, and the sheet has a door, so every card has one.
            VendorId::Hermes => Some("Hermes Agent settings"),
            // Mended to the new fact (the settings sheet of Devin): it reads its own `config.json` now, so it has a door too.
            VendorId::Devin => Some("Devin settings"),
            VendorId::Tenth => unreachable!("the card of a test build is not one of ALL"),
        };
        assert_eq!(settings_door(vendor), expected, "vendor {vendor:?}");
    }
}

// Mended by build11_agent_settings_sheet: the line `omp-settings` is still omp's alone, but a Claude Code Thread has a line of its own now
// (`agent-settings`, the sheet that reads Claude Code's files), so "no other pane has one" is said of omp's line and of a Terminal pane.
#[gpui_kit::test]
fn an_omp_thread_has_omp_settings_in_its_head_menu_and_another_agent_has_its_own_line_and_a_terminal_pane_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91, 92, 93], "main", window, cx);
        ws
    });

    // Pane 91: omp Thread. Pane 92: Claude Code Thread. Pane 93: Terminal pane (not a Thread).
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            let t91 = ws.panes[&91].terminal.clone();
            t91.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "omp".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-omp".into()) },
                    ],
                    cx,
                );
            });

            let t92 = ws.panes[&92].terminal.clone();
            t92.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/92".into(), ready: true, session: Some("sess-claude".into()) },
                    ],
                    cx,
                );
            });

            // Pane 93 stays a Terminal pane (not a Thread): chat_shown is false.
            ws.panes.get_mut(&93).unwrap().chat_shown = false;
        });
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        let keys_of = |id: PaneId| -> Vec<String> {
            pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx))
                .keys()
                .into_iter()
                .flatten()
                .map(str::to_string)
                .collect()
        };
        assert!(keys_of(91).contains(&"omp-settings".to_string()), "omp Thread head menu has omp-settings: {:?}", keys_of(91));
        assert!(!keys_of(92).contains(&"omp-settings".to_string()), "Claude Thread head menu has no omp-settings: {:?}", keys_of(92));
        assert!(!keys_of(93).contains(&"omp-settings".to_string()), "Terminal pane head menu has no omp-settings: {:?}", keys_of(93));
        // The line of the other agents' sheet is the Claude Code Thread's, and not omp's (omp has its own), and a pane of no agent has neither.
        assert!(keys_of(92).contains(&"agent-settings".to_string()), "Claude Thread head menu has agent-settings: {:?}", keys_of(92));
        assert!(!keys_of(91).contains(&"agent-settings".to_string()), "omp Thread head menu has only omp's line: {:?}", keys_of(91));
        assert!(!keys_of(93).contains(&"agent-settings".to_string()), "Terminal pane head menu has no agent-settings: {:?}", keys_of(93));
    })
    .unwrap();

    // Open the head menu of pane 91 and click `pane-menu-omp-settings`: it opens the omp settings sheet on pane 91's ChatView.
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_head_menu(91, at, window, cx));
    })
    .unwrap();
    super::popover_kit::click(cx, handle, "pane-menu-", "pane-menu-omp-settings");

    cx.update_window(handle, |_, _, cx| {
        let ws = workspace.read(cx);
        let chat = ws.panes[&91].chat.as_ref().unwrap();
        assert!(chat.read(cx).omp_settings_report(cx).is_some(), "clicking omp settings in the head menu opens the omp settings sheet");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_omp_thread_has_the_door_to_its_settings_in_the_menu_of_its_model_and_no_gear_in_its_bar_and_no_other_agent_does(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;

    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    });

    // 1. Before Event::Hello (when the Thread has no agent/session yet), the gear is not drawn.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(600.0)));
        window.render_frame(cx);
    })
    .unwrap();
    let spots = super::popover_kit::spots(cx, handle, "chat-");
    assert!(!spots.contains_key("chat-omp-settings"), "before Hello, the gear is not drawn: {spots:?}");

    // 2. For a Claude Code Thread, the gear is not drawn.
    cx.update_window(handle, |_, _, cx| {
        let t91 = workspace.read(cx).panes[&91].terminal.clone();
        t91.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-claude".into()) },
                ],
                cx,
            );
        });
    })
    .unwrap();
    cx.run_until_parked();
    let spots = super::popover_kit::spots(cx, handle, "chat-");
    assert!(!spots.contains_key("chat-omp-settings"), "Claude Code Thread has no omp settings gear: {spots:?}");

    // 3. For an omp Thread at wide width (860) the gear used to be drawn in the footer bar: see the mend of `build16_form_calm` below.
    cx.update_window(handle, |_, _, cx| {
        let t91 = workspace.read(cx).panes[&91].terminal.clone();
        t91.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "omp".into(), cwd: "/w/91".into(), ready: true, session: Some("sess-omp".into()) },
                    // Mended with the new room (build10_new_thread): the Thread has had a message, so its field is at the foot, out from
                    // under the card of the sheet. A Thread with nothing in it has the field in the middle, and the gear under the card:
                    // a press there is a press on the card, and the sheet is put away by its scrim, its Close and Escape, as it always was.
                    crate::chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() },
                    crate::chat::Event::Said { text: "Done.".into(), fresh: true },
                    crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
                    crate::chat::Event::Settings {
                        items: vec![
                            crate::chat::Setting {
                                id: "model".into(),
                                name: "Model".into(),
                                category: "model".into(),
                                current: "sonnet".into(),
                                choices: vec![crate::chat::Choose { value: "sonnet".into(), name: "Claude Sonnet 4.5".into(), note: String::new(), group: String::new() }],
                                note: String::new(),
                            },
                            crate::chat::Setting {
                                id: "mode".into(),
                                name: "Mode".into(),
                                category: "mode".into(),
                                current: "default".into(),
                                choices: vec![crate::chat::Choose { value: "default".into(), name: "Default".into(), note: String::new(), group: String::new() }],
                                note: String::new(),
                            },
                        ],
                    },
                ],
                cx,
            );
        });
    })
    .unwrap();
    cx.run_until_parked();
    // Mended in `build15_thread_type_b`: the first message sends the field from the middle to the foot in 200 ms (`fix32_new_thread_glide`),
    // and the gear was read while the field was still on its way, so the second click could land on the sheet's card and not on its scrim.
    // The test was red before this step on the classic numbers too (10 of 10 runs alone on e6dc59ec); with the clock gone past the glide
    // first, so that the gear is read where it stands at rest in the footer, it is green 10 of 10 on both the classic and the glass numbers.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();

    // Mended for `build16_form_calm`: the gear is out of the bar (the bar at rest holds what a person DOES: the `+`, the model, the voice and the
    // send, and what the agent is set to only when it is not the usual). The door to omp's own sheet is a row of the model's first menu, under its
    // second hairline, `chat-model-row-omp-settings`, which is also known by the old name of the gear, and the head menu of the pane still has
    // `pane-menu-omp-settings`. It was a gear of 28 x 28 in the bar at 860 and a line behind `chat-more` at 360; it is the same row at both.
    let spots = super::popover_kit::spots(cx, handle, "chat-");
    assert!(!spots.contains_key("chat-omp-settings"), "omp Thread at 860 has no gear in the footer bar any more: {spots:?}");
    assert!(!spots.contains_key("chat-more"), "and nothing is behind an overflow: {spots:?}");
    // Mended to the new fact (the owner's A959, P2): with nothing written the round button in Send's place is the microphone, so the bar at rest has no `chat-send`.
    for name in ["chat-attach", "chat-setting-model", "chat-voice"] {
        assert!(spots.contains_key(name), "the bar at rest has {name}: {spots:?}");
    }
    assert!(!spots.contains_key("chat-send"), "and no arrow while nothing is written: {spots:?}");

    // The row opens the omp settings sheet.
    super::popover_kit::click(cx, handle, "chat-", "chat-setting-model");
    let rows = super::popover_kit::spots(cx, handle, "chat-");
    let door = rows.get("chat-model-row-omp-settings").copied().unwrap_or_else(|| panic!("the first menu has the door to omp's settings: {rows:?}"));
    assert_eq!(rows.get("chat-omp-settings").copied(), Some(door), "the row is known by the name that the gear had: {rows:?}");
    super::popover_kit::click(cx, handle, "chat-", "chat-model-row-omp-settings");
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&91].chat.as_ref().unwrap().clone();
        assert!(chat.read(cx).omp_settings_report(cx).is_some(), "pressing the row of omp settings opens the omp settings sheet");
        // A press outside the card of the sheet puts it away (`sheet_click_away`); here the sheet is put away by what the row presses itself,
        // so that the narrow pane below begins with none open.
        chat.update(cx, |chat, cx| chat.toggle_settings(window, cx));
        assert!(chat.read(cx).omp_settings_report(cx).is_none(), "and the same call puts it away again");
    })
    .unwrap();

    // 4. At narrow width (360) it is the same row. The pane has no more room for the model's chip and three round buttons than it had (the field
    // is 278 wide here), so the plus and the voice are behind the overflow as the gear was before; the door is not one of them.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(360.0), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    let spots = super::popover_kit::spots(cx, handle, "chat-");
    assert!(!spots.contains_key("chat-omp-settings"), "at 360 there is no gear either: {spots:?}");
    for name in ["chat-setting-model", "chat-voice"] {
        assert!(spots.contains_key(name), "at 360 the bar still has {name}: {spots:?}");
    }

    super::popover_kit::click(cx, handle, "chat-", "chat-setting-model");
    let rows = super::popover_kit::spots(cx, handle, "chat-");
    assert!(rows.contains_key("chat-model-row-omp-settings"), "the first menu has the door to omp's settings at 360: {rows:?}");
    super::popover_kit::click(cx, handle, "chat-", "chat-model-row-omp-settings");

    cx.update_window(handle, |_, _, cx| {
        let chat = workspace.read(cx).panes[&91].chat.as_ref().unwrap().clone();
        assert!(chat.read(cx).omp_settings_report(cx).is_some(), "pressing the row of omp settings at 360 opens the omp settings sheet");
    })
    .unwrap();
}
