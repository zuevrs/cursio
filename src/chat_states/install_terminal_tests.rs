//! `Install in a terminal` on the card of a Thread whose agent is not installed (`fix164`, t8): one button that asks the window for a new terminal
//! tab with the first install line of the agent's CARD typed in it, and nothing run (`Way::TypeInstall`: the line whole, no Return, which stays the
//! person's). It is drawn only where the card has a line, it sits beside `Show how to install` and not in its place, and a Thread that stopped
//! after it ran has no such button. The window's own part (`ChatEvent::InstallInTerminal` opens the tab with `Workspace::open_tab_with(line, false)`,
//! as the first screen's and the Agents page's buttons do) is the script `install_in_a_terminal_gui.sh`'s.

use super::window_tests::{Room, click, room_of, spots};
use super::*;
use crate::vendors::VendorId;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// A Thread of `who` whose program was never there: the pane was started to run it, said nothing, and the shell says 127.
fn not_installed(cx: &mut TestAppContext, who: &str) -> Room {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- /nonexistent/agent-acp"));
            terminal.command_over(Some(127), cx);
        })
    });
    room
}

/// What the card of `room` asks of the window from now on.
fn asked_of(cx: &mut TestAppContext, room: &Room) -> Rc<RefCell<Vec<Way>>> {
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    asked
}

#[gpui_kit::test]
fn the_button_types_the_first_line_of_the_agents_card_and_asks_for_nothing_else(cx: &mut TestAppContext) {
    for (who, probe, vendor) in [
        ("Claude Code", "agent-install-terminal-claude-code", VendorId::Claude),
        ("Codex", "agent-install-terminal-codex", VendorId::Codex),
        ("Gemini CLI", "agent-install-terminal-gemini-cli", VendorId::Gemini),
        ("Cursor Agent", "agent-install-terminal-cursor-agent", VendorId::Cursor),
        ("OpenCode", "agent-install-terminal-opencode", VendorId::OpenCode),
        ("pi", "agent-install-terminal-pi", VendorId::Pi),
        ("omp", "agent-install-terminal-omp", VendorId::Omp),
    ] {
        let room = not_installed(cx, who);
        let seen = spots(cx, room.handle);
        // On Windows an agent whose card says it has no native way (Codex and OpenCode: `vendors::windows`, `build180` t1) has no line and so no button.
        if crate::vendors::windows::install_here(vendor.spec()).is_empty() {
            assert!(!seen.contains_key(probe) && !seen.contains_key("chat-ended-install"), "{who}: no line on this system, so no button: {seen:?}");
            continue;
        }
        assert!(seen.contains_key(probe) && seen.contains_key("chat-ended-install"), "{who}: {seen:?}");
        let asked = asked_of(cx, &room);
        click(cx, room.handle, probe);
        let line = vendor.spec().install[0].line;
        assert_eq!(*asked.borrow(), vec![Way::TypeInstall(line.to_string())], "{who}: the card's first line, whole");
        assert!(!line.ends_with('\n') && !line.contains('\r'), "{who}: no Return in it");
    }
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_line_has_no_button_and_no_line_to_show(cx: &mut TestAppContext) {
    // Grok and dsh have no line that is known to be right: nothing to type, so neither `Show how to install` nor the button is drawn. On Windows
    // neither have Codex and OpenCode, whose cards say they have no native way there (`vendors::windows`, `build180` t1).
    let mut without = vec!["Grok", "dsh"];
    if cfg!(windows) {
        without.extend(["Codex", "OpenCode"]);
    }
    for who in without {
        let room = not_installed(cx, who);
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-state-card") && seen.contains_key("chat-state-retry"), "{who}: {seen:?}");
        assert!(!seen.keys().any(|name| name.starts_with("agent-install-terminal-")) && !seen.contains_key("chat-ended-install"), "{who}: {seen:?}");
    }
}

#[test]
fn only_a_thread_that_was_never_installed_and_has_a_line_is_offered_the_button_and_it_comes_after_the_one_that_shows_the_line() {
    let offered = |kind, has_install| state_buttons_of(kind, "Claude Code", has_install, true, false, true);
    assert_eq!(
        offered(DeadEnd::NotInstalled, true),
        [DeadEndButton::TryAgain, DeadEndButton::ShowInstall, DeadEndButton::InstallInTerminal],
        "the program is missing, so there is no Open in Terminal"
    );
    assert_eq!(offered(DeadEnd::NotInstalled, false), [DeadEndButton::TryAgain], "no line: nothing to show and nothing to type");
    // A program that ran and ended, or a session that did not open, is no install: a line that is known changes nothing there.
    for kind in [DeadEnd::Stopped, DeadEnd::DidNotOpen] {
        assert!(!offered(kind, true).contains(&DeadEndButton::InstallInTerminal), "{kind:?}");
    }
    // The tab that types the line is a tab of this computer: a Thread that runs on another one is shown the line and is not offered the button.
    let far = state_buttons_of(DeadEnd::NotInstalled, "Claude Code", true, true, false, false);
    assert_eq!(far, [DeadEndButton::TryAgain, DeadEndButton::ShowInstall]);
    // Once the program is found on the disk the screen of the agent is offered again, after the install buttons.
    let found = state_buttons_of(DeadEnd::NotInstalled, "Claude Code", true, false, false, true);
    assert_eq!(found.last(), Some(&DeadEndButton::OpenInTerminal), "{found:?}");
}

#[gpui_kit::test]
fn the_button_that_shows_the_line_stays_and_shows_it_without_asking_the_window_for_anything(cx: &mut TestAppContext) {
    // Codex, where it has a line; on Windows it has none (`vendors::windows`, `build180` t1), and Claude Code stands for it.
    let (who, probe) = if cfg!(windows) { ("Claude Code", "agent-install-terminal-claude-code") } else { ("Codex", "agent-install-terminal-codex") };
    let room = not_installed(cx, who);
    let asked = asked_of(cx, &room);
    click(cx, room.handle, "chat-ended-install");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-install-line") && seen.contains_key(probe), "{seen:?}");
    assert!(asked.borrow().is_empty(), "showing the line is the card's own: {:?}", asked.borrow());
}
