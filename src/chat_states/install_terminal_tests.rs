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
        // Mended to the new fact (the real look of 2026-11-21, item 4): dsh was the card with no line and has the npm line of its package now, on every system.
        ("dsh", "agent-install-terminal-dsh", VendorId::Dsh),
    ] {
        let room = not_installed(cx, who);
        let seen = spots(cx, room.handle);
        // An agent that has no line on this system has no button that types one; every one of these eight has a line on every system, Windows too (`vendors::windows`,
        // `build228` t1b), but Cursor Agent on Windows (mended to the new fact, `build264` item 1): its card has a line for a Unix shell only and says where to look, so it has
        // the button that shows those words (`chat-ended-install`) and none that types.
        if crate::vendors::windows::install_here(vendor.spec()).is_empty() {
            let words = crate::vendors::windows::words_here(vendor.spec());
            assert!(!seen.contains_key(probe), "{who}: no line on this system, so no button that types it: {seen:?}");
            assert_eq!(seen.contains_key("chat-ended-install"), words.is_some(), "{who}: the button that shows is there for words only: {seen:?}");
            if let Some(words) = words {
                let asked = asked_of(cx, &room);
                click(cx, room.handle, "chat-ended-install");
                assert!(spots(cx, room.handle).contains_key("chat-ended-install-line"), "{who}: the words are drawn where the line would be");
                assert!(asked.borrow().is_empty(), "{who}: showing words asks the window for nothing: {:?}", asked.borrow());
                assert!(words.contains("https://"), "{who}: {words}");
            }
            continue;
        }
        assert!(seen.contains_key(probe) && seen.contains_key("chat-ended-install"), "{who}: {seen:?}");
        let asked = asked_of(cx, &room);
        click(cx, room.handle, probe);
        // The card's first line on this system: on Windows the line that the card names for it (OpenCode's first line is for a Unix shell, its npm line is the one there).
        let line = crate::vendors::windows::install_here(vendor.spec())[0].line;
        assert_eq!(*asked.borrow(), vec![Way::TypeInstall(line.to_string())], "{who}: the card's first line, whole");
        assert!(!line.ends_with('\n') && !line.contains('\r'), "{who}: no Return in it");
    }
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_line_has_no_button_and_no_line_to_show(cx: &mut TestAppContext) {
    // An agent with no line that is known to be right: nothing to type, so neither `Show how to install` nor the button is drawn. Mended to a deliberate change (2026-11-19): Grok was in
    // this list; its card names the npm package of its registry entry now, so the test above, which goes over every card that has a line, draws its button. Mended again to the new fact
    // (the real look of 2026-11-21, item 4): dsh was the last card with no line and has the npm line of its package now, so the test above takes it in, and the case here is a program that
    // no card names.
    let who = "Mine";
    let room = not_installed(cx, who);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-card") && seen.contains_key("chat-state-retry"), "{who}: {seen:?}");
    assert!(!seen.keys().any(|name| name.starts_with("agent-install-terminal-")) && !seen.contains_key("chat-ended-install"), "{who}: {seen:?}");
}

#[test]
fn only_a_thread_that_was_never_installed_and_has_a_line_is_offered_the_button_and_it_is_the_first_way() {
    let offered = |kind, has_install| state_buttons_of(kind, "Claude Code", has_install, true, false, true);
    // Mended to the new fact: a program that is not there is put there first and `Try again` cannot pass before that, so the button that types the line is the first, bright way; it was after `Show how to install`.
    assert_eq!(
        offered(DeadEnd::NotInstalled, true),
        [DeadEndButton::InstallInTerminal, DeadEndButton::TryAgain, DeadEndButton::ShowInstall],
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
    // Codex has a line on every system, Windows too (`vendors::windows`, `build228` t1b).
    let (who, probe) = ("Codex", "agent-install-terminal-codex");
    let room = not_installed(cx, who);
    let asked = asked_of(cx, &room);
    click(cx, room.handle, "chat-ended-install");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-install-line") && seen.contains_key(probe), "{seen:?}");
    assert!(asked.borrow().is_empty(), "showing the line is the card's own: {:?}", asked.borrow());
}
