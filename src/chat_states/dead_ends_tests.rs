//! Tests of the dead-end states of a Thread: missing agent binaries, failed session loads, stopped agents, and narrow panes.

use super::ended::{DeadEnd, DeadEndButton, Ended, Why, state_buttons};
use super::window_tests::{click, room, room_of, said, spots};
use crate::acp::{parse_args as parse_acp_args, spawn_failure_events};
use crate::chat::Event;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_missing_program_gives_one_card_and_no_open_in_terminal(cx: &mut TestAppContext) {
    // Table check over `state_buttons` for every reason a Thread can end or fail to open.
    let cases = [
        (
            DeadEnd::NotInstalled,
            "Claude Code",
            true,
            true,
            vec![DeadEndButton::TryAgain, DeadEndButton::ShowInstall],
        ),
        (
            DeadEnd::NotInstalled,
            "Claude Code",
            true,
            false,
            vec![DeadEndButton::TryAgain, DeadEndButton::ShowInstall, DeadEndButton::OpenInTerminal],
        ),
        (
            DeadEnd::NotInstalled,
            "custom-acp",
            false,
            true,
            vec![DeadEndButton::TryAgain],
        ),
        (
            DeadEnd::DidNotOpen,
            "Claude Code",
            false,
            true,
            vec![DeadEndButton::TryAgain],
        ),
        (
            DeadEnd::DidNotOpen,
            "Claude Code",
            false,
            false,
            vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal],
        ),
        (
            DeadEnd::Stopped,
            "Claude Code",
            false,
            true,
            vec![DeadEndButton::ResumeThread],
        ),
        (
            DeadEnd::Stopped,
            "Claude Code",
            false,
            false,
            vec![DeadEndButton::ResumeThread, DeadEndButton::OpenInTerminal],
        ),
    ];
    for (kind, who, has_install, missing, expected) in cases {
        let buttons = state_buttons(kind, who, has_install, missing);
        if missing {
            assert!(
                !buttons.contains(&DeadEndButton::OpenInTerminal),
                "{kind:?} ({who}, missing={missing}) must not offer OpenInTerminal: {buttons:?}"
            );
        }
        assert_eq!(buttons, expected, "{kind:?} ({who}, has_install={has_install}, missing={missing})");
    }

    // When `cursio acp` fails to spawn the agent binary (`start_agent_mode`), it emits chat frames instead of dropping to a shell,
    // and the Thread shows one middle-of-the-room card (never both the card and the bottom bar) with the technical line folded into Details.
    let args: Vec<String> = ["--name", "OpenCode", "--resume", "ses_missing", "--cwd", "/tmp", "--", "/nonexistent/opencode", "acp"]
        .into_iter()
        .map(str::to_string)
        .collect();
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp args");
    let err = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory (os error 2)");
    let (code, technical, events) = spawn_failure_events(&options, "/nonexistent/opencode", &err);
    assert_eq!(code, 127);
    assert!(technical.contains("cursio: acp: cannot run /nonexistent/opencode"), "{technical}");

    let missing_room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        missing_room.terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"OpenCode\" -- /nonexistent/opencode acp");
            terminal.hears(&events, cx);
        });
    });
    cx.update(|cx| {
        let terminal = missing_room.terminal.read(cx);
        assert_eq!(terminal.ended(), Some(Ended { code: Some(127), why: Why::NotInstalled }));
        assert!(missing_room.states.read(cx).hides_the_list(cx));
    });
    let seen = spots(cx, missing_room.handle);
    for present in ["chat-state-card", "chat-state-reason", "chat-state-retry", "chat-ended-install", "chat-state-details"] {
        assert!(seen.contains_key(present), "{present} should be on the one card: {seen:?}");
    }
    for absent in ["chat-ended", "chat-ended-line", "chat-state-terminal", "chat-ended-terminal"] {
        assert!(!seen.contains_key(absent), "{absent} must not be drawn when the binary is missing: {seen:?}");
    }

    // Clicking Details reveals the technical spawn error line inside the card.
    click(cx, missing_room.handle, "chat-state-details");
    let seen = spots(cx, missing_room.handle);
    assert!(seen.contains_key("chat-state-detail-lines"), "technical line is under Details: {seen:?}");

    // As soon as the binary is found on the computer, Open in Terminal is offered again.
    cx.update(|cx| {
        missing_room.terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"OpenCode\" -- /bin/sh");
            cx.notify();
        });
    });
    let seen = spots(cx, missing_room.handle);
    assert!(seen.contains_key("chat-state-terminal"), "Open in Terminal returns when the binary is present: {seen:?}");
}

#[gpui_kit::test]
fn no_button_of_a_dead_end_state_is_drawn_outside_its_card_at_360_pt(cx: &mut TestAppContext) {
    // 1. NotInstalled card at 360 pt (has Try again + Show how to install + Open in Terminal when binary exists).
    let not_installed = room_of(cx, true, Vec::new());
    not_installed.resize(cx, 360.0, 620.0);
    cx.update(|cx| {
        not_installed.terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /nonexistent/claude-agent-acp");
            terminal.command_over(Some(127), cx);
        });
    });
    let seen = spots(cx, not_installed.handle);
    let card = seen["chat-state-card"];
    for button in ["chat-state-retry", "chat-ended-install"] {
        let rect = seen[button];
        assert!(
            rect[0] >= card[0] - 0.5 && rect[0] + rect[2] <= card[0] + card[2] + 0.5 && rect[0] + rect[2] <= 360.5,
            "NotInstalled {button} ({rect:?}) outside card ({card:?}) at 360 pt"
        );
    }
    drop(not_installed);

    // 2. DidNotOpen card at 360 pt.
    let did_not_open = room_of(
        cx,
        true,
        vec![
            Event::Reset,
            Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: false, session: Some("s1".into()) },
            Event::Note { text: "the agent ended (exit code 1)".into(), bad: true },
            Event::Over,
        ],
    );
    did_not_open.resize(cx, 360.0, 620.0);
    let seen = spots(cx, did_not_open.handle);
    let card = seen["chat-state-card"];
    for button in ["chat-state-retry", "chat-state-terminal"] {
        let rect = seen[button];
        assert!(
            rect[0] >= card[0] - 0.5 && rect[0] + rect[2] <= card[0] + card[2] + 0.5 && rect[0] + rect[2] <= 360.5,
            "DidNotOpen {button} ({rect:?}) outside card ({card:?}) at 360 pt"
        );
    }
    drop(did_not_open);

    // 3. Stopped bottom bar at 360 pt.
    let stopped = room(
        cx,
        true,
        "/tmp/proj",
        vec![said("hello"), Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over],
    );
    stopped.resize(cx, 360.0, 620.0);
    let seen = spots(cx, stopped.handle);
    let band = seen["chat-ended"];
    for button in ["chat-ended-resume", "chat-ended-terminal"] {
        let rect = seen[button];
        assert!(
            rect[0] >= band[0] - 0.5 && rect[0] + rect[2] <= band[0] + band[2] + 0.5 && rect[0] + rect[2] <= 360.5,
            "Stopped {button} ({rect:?}) outside band ({band:?}) at 360 pt"
        );
    }
}
