//! Tests of the dead-end states of a Thread: missing agent binaries, failed session loads, stopped agents, and narrow panes.

use super::ended::{DeadEnd, DeadEndButton, Ended, Why, ended_details_in, is_ended_item, state_buttons};
use super::window_tests::{click, room, room_of, said, spots};
use crate::testkit::acp::{parse_args as parse_acp_args, spawn_failure_events};
use crate::chat::Event;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_missing_program_gives_one_card_and_no_open_in_terminal(cx: &mut TestAppContext) {
    // Table check over `state_buttons` for every reason a Thread can end or fail to open.
    // Mended to the new fact (fix164, t8): a card that has an install line has `Install in a terminal` too, right after `Show how to install`
    // (it types that line into a new Terminal tab and never runs it); the two cases of a not-installed agent say so.
    // Mended again to the new fact (a program that is not there is put there first, `Try again` cannot pass before): `Install in a terminal` is the FIRST way, the bright button, before `Try again`.
    let cases = [
        (
            DeadEnd::NotInstalled,
            "Claude Code",
            true,
            true,
            vec![DeadEndButton::InstallInTerminal, DeadEndButton::TryAgain, DeadEndButton::ShowInstall],
        ),
        (
            DeadEnd::NotInstalled,
            "Claude Code",
            true,
            false,
            vec![
                DeadEndButton::InstallInTerminal,
                DeadEndButton::TryAgain,
                DeadEndButton::ShowInstall,
                DeadEndButton::OpenInTerminal,
            ],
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
        let buttons = state_buttons(kind, who, has_install, missing, true);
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
    // The card has a line that installs the agent: OpenCode has one on every system, Windows too (`vendors::windows`, `build228` t1b).
    let (who, program) = ("OpenCode", "/nonexistent/opencode");
    let args: Vec<String> = ["--name", who, "--resume", "ses_missing", "--cwd", "/tmp", "--", program, "acp"].into_iter().map(str::to_string).collect();
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp args");
    let err = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory (os error 2)");
    let (code, technical, events) = spawn_failure_events(&options, program, &err);
    assert_eq!(code, 127);
    assert!(technical.contains(&format!("cursio: acp: cannot run {program}")), "{technical}");

    let missing_room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        missing_room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- {program} acp"));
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
            terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- {}", crate::testkit::program_that_is_there()));
            cx.notify();
        });
    });
    let seen = spots(cx, missing_room.handle);
    assert!(seen.contains_key("chat-state-terminal"), "Open in Terminal returns when the binary is present: {seen:?}");
}

#[gpui_kit::test]
fn no_button_of_a_dead_end_state_is_drawn_outside_its_card_at_360_pt(cx: &mut TestAppContext) {
    // 1. NotInstalled card at 360 pt (has Try again + Show how to install + Install in a terminal (fix164, t8) + Open in Terminal when
    //    binary exists).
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
    for button in ["chat-state-retry", "chat-ended-install", "agent-install-terminal-claude-code"] {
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

#[gpui_kit::test]
fn a_thread_of_an_agent_with_no_screen_has_no_start_a_new_thread(cx: &mut TestAppContext) {
    // Table check over all nine vendors plus an unknown agent ("Helper"). dsh has a screen where its `tui` profile is made: the home that
    // this reads is one made for the test, with it (`dsh_dead_end_tests` has the same table with none, and on another computer).
    let home = crate::testkit::vendors::dsh::TestHome::new("dead-end-table");
    home.make_the_screen();
    for &vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let has_screen = crate::sessions::Product::named(spec.display_name).is_some();
        let buttons = state_buttons(DeadEnd::DidNotOpen, spec.display_name, false, false, true);
        if has_screen {
            assert_eq!(buttons, vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal], "{}", spec.display_name);
        } else {
            assert_eq!(buttons, vec![DeadEndButton::TryAgain], "{}", spec.display_name);
        }
    }
    assert_eq!(state_buttons(DeadEnd::DidNotOpen, "Helper", false, false, true), vec![DeadEndButton::TryAgain]);

    // Window check: `chat-state-new` is not drawn for an agent without its own screen ("Helper" and "Goose": not one of the eight, and
    // Gemini CLI and dsh have a screen since `fix16_agent_dsh_gemini`, so they are in the table above with the others).
    for who in ["Helper", "Goose"] {
        let failed = room_of(
            cx,
            true,
            vec![
                Event::Reset,
                Event::Hello { who: who.into(), cwd: "/tmp".into(), ready: false, session: Some("sess-9".into()) },
                Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true },
                Event::Over,
            ],
        );
        let seen = spots(cx, failed.handle);
        assert!(seen.contains_key("chat-state-card") && seen.contains_key("chat-state-retry"), "{who}: {seen:?}");
        assert!(!seen.contains_key("chat-state-new"), "{who} must not draw chat-state-new: {seen:?}");
        assert!(!seen.contains_key("chat-state-terminal"), "{who} has no screen of its own: {seen:?}");
    }
}

#[gpui_kit::test]
fn details_lines_of_a_failed_thread_wrap_at_360_pt_instead_of_truncating(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1103): a line with a path in it is not listed behind `Details`, so the long line that this wraps is one of words, with the folder said by its name.
    let long_line = "no session: Internal error (Error: session sess-999999999999 could not be opened because the database file is locked by another process in the folder of the project)";
    let single = room_of(
        cx,
        true,
        vec![
            Event::Reset,
            Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: false, session: Some("s1".into()) },
            Event::Note { text: "no session: Internal error (Error: the session file is locked)".into(), bad: true },
            Event::Over,
        ],
    );
    single.resize(cx, 360.0, 620.0);
    click(cx, single.handle, "chat-state-details");
    let one_line_height = spots(cx, single.handle)["chat-state-detail-lines"][3];
    drop(single);

    let wrapped = room_of(
        cx,
        true,
        vec![
            Event::Reset,
            Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: false, session: Some("s1".into()) },
            Event::Note { text: long_line.into(), bad: true },
            Event::Over,
        ],
    );
    wrapped.resize(cx, 360.0, 620.0);
    click(cx, wrapped.handle, "chat-state-details");
    let seen = spots(cx, wrapped.handle);
    let box_rect = seen["chat-state-detail-lines"];
    let card_rect = seen["chat-state-card"];
    assert!(
        box_rect[3] > one_line_height + 10.0,
        "long detail line should wrap to multiple lines at 360 pt (height {} vs single-line {})",
        box_rect[3],
        one_line_height
    );
    assert!(
        box_rect[0] >= card_rect[0] - 0.5 && box_rect[0] + box_rect[2] <= card_rect[0] + card_rect[2] + 0.5,
        "detail lines ({box_rect:?}) stay inside card ({card_rect:?}) at 360 pt"
    );
}

#[gpui_kit::test]
fn an_ended_agent_is_said_once(cx: &mut TestAppContext) {
    let room = room(
        cx,
        true,
        "/w",
        vec![
            said("hello"),
            Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
            Event::Note { text: "boom: out of memory".into(), bad: false },
            Event::Over,
        ],
    );
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended") && seen.contains_key("chat-ended-line"), "{seen:?}");
    assert!(seen.contains_key("chat-ended-details"), "Details toggle is on the band: {seen:?}");
    assert!(!seen.contains_key("chat-ended-detail-lines"), "collapsed before click: {seen:?}");
    cx.update(|cx| {
        let log = room.terminal.read(cx).chat().expect("chat log stays");
        assert_eq!(ended_details_in(log), vec!["boom: out of memory".to_string()]);
        assert!(!is_ended_item(&log.items, 0));
        assert!(is_ended_item(&log.items, 1));
        assert!(is_ended_item(&log.items, 2));
    });
    click(cx, room.handle, "chat-ended-details");
    let open = spots(cx, room.handle);
    assert!(open.contains_key("chat-ended-detail-lines"), "Details on the band reveals the program's last words: {open:?}");
}

/// What the program said behind Details on the band is one text that a drag selects, as on the card of a Thread that did not open: it
/// is what a person copies to look the stop up, and it was a column of lines that nothing could take.
#[gpui_kit::test]
fn what_the_stopped_program_said_behind_details_is_one_text_that_a_drag_selects(cx: &mut TestAppContext) {
    use gpui_kit::AppContext as _;
    use gpui_kit::test::TestWindowExt as _;
    let room = room(
        cx,
        true,
        "/w",
        vec![
            said("hello"),
            Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
            Event::Note { text: "boom: out of memory".into(), bad: false },
            Event::Over,
        ],
    );
    click(cx, room.handle, "chat-ended-details");
    let [x, y, w, h] = spots(cx, room.handle)["chat-ended-detail-lines"];
    cx.update_window(room.handle, |_, window, cx| {
        // From inside the one line to inside its end: the box has 8 points of room round its words.
        window.drag(gpui_kit::point(gpui_kit::px(x + 9.0), gpui_kit::px(y + 9.0)), gpui_kit::point(gpui_kit::px(x + w - 9.0), gpui_kit::px(y + h - 9.0)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "a drag along the line selects it");
        let taken = gpui_kit::base::TextSelection::selected_text(window, cx);
        assert!(taken.contains("boom: out of memory"), "the words are taken as the program said them: {taken:?}");
    })
    .expect("the window is open");
}
