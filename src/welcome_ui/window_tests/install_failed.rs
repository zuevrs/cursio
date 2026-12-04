//! The card that comes back from an install that did not finish (b5344): the install of an agent was sent to a tab (`WelcomeEvent::Install`), the tab's program ended, and the look at the programs finds no
//! program of the agent. The card said what it says to a person who has tried nothing, `No agent found on this Mac`, and stood over the lines that the tab has at its top (three of four were under it).
//! Now it says that the install did not finish and names the agent, has the door to the tab, and stands at the foot of the window. Which program ended, and when, is the window's
//! (`shell::sign_in_back`); this is what the card does when it is told.

use super::*;

/// Every agent of the card, none of them here.
fn all_away() -> Vec<Row> {
    Agent::all().iter().map(|agent| away(*agent)).collect()
}

/// What the window tells the card as it brings it back from the install of `agent` that ran in `tab`: which install it was, then the look at the programs, which has found `found` of them. The card is told
/// what its look would have heard, in the order it hears it, and does not ask (`ask_again`): a card of these tests that is not given what it finds would start the login shell to look for each agent that
/// is not here, which no test does (the window's own way, with the agents given, is the tests of `shell::sign_in_back`).
fn came_back(cx: &mut TestAppContext, view: &Entity<WelcomeView>, agent: Agent, tab: Option<crate::layout::PaneId>, found: &[Found]) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.tried_install(agent, tab, cx);
            view.asking = true;
            for found in found {
                view.heard(found.clone(), cx);
            }
            view.heard(Found::Done, cx);
        })
    });
}

#[gpui_kit::test]
fn a_card_that_comes_back_from_an_install_that_left_the_agent_not_found_says_so_with_the_door_to_its_tab_before_the_one_to_the_lines(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, all_away(), None, WIDE);
    let before = describe(cx, &view);
    assert!(before.contains(&format!("  line: {} [{}]\n", plan::none_found(), firstrun::SHOW_HOW_TO_INSTALL)), "{before}");
    assert!(!is_drawn(cx, handle, "welcome-install-tab"), "no door where no install was tried: {:?}", drawn(cx, handle));
    let title_before = spots(cx, handle)["welcome-title"];

    // The install of Gemini CLI ran in tab 7; the programs are asked again and none of that agent is found.
    came_back(cx, &view, Agent::Gemini, Some(7), &[]);
    let said = describe(cx, &view);
    let sentence = plan::install_did_not_finish(Agent::Gemini);
    assert!(said.contains(&format!("  line: {sentence} [{SHOW_THE_TERMINAL}] [{}]\n", firstrun::SHOW_HOW_TO_INSTALL)), "{said}");
    assert!(!said.contains(plan::none_found()), "the line of a person who tried nothing is gone: {said}");

    // The door stands in the row of the card's own, before `Show how to install`, and the card has moved to the foot of the window, off what the tab has at its top.
    let spots = spots(cx, handle);
    let (door, lines, title) = (spots["welcome-install-tab"], spots["first-tab-install"], spots["welcome-title"]);
    assert!(door[0] + door[2] <= lines[0] + 0.5 && (door[1] - lines[1]).abs() <= 1.0, "the door is before `Show how to install`, in its row: {door:?} {lines:?}");
    assert!(title[1] > title_before[1], "the card stands lower than it did, at the foot: {title_before:?} then {title:?}");

    // A press on the door asks the window to show the tab that the install ran in.
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-install-tab");
    assert_eq!(*heard.borrow(), [Heard::ShowInstallTab(7)]);
}

#[gpui_kit::test]
fn an_install_that_worked_or_one_whose_tab_is_gone_or_the_card_still_asking_does_not_say_it_did_not_finish_with_a_door(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, all_away(), None, WIDE);
    let sentence = plan::install_did_not_finish(Agent::Gemini);

    // While the programs are asked the card says nothing of how any agent stands.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.tried_install(Agent::Gemini, Some(7), cx);
            view.asking = true;
            cx.notify();
        })
    });
    let said = describe(cx, &view);
    assert!(!said.contains(&sentence) && !is_drawn(cx, handle, "welcome-install-tab"), "{said}");

    // The tab was closed before the card came back: the line says it, and there is nothing to show.
    came_back(cx, &view, Agent::Gemini, None, &[]);
    let said = describe(cx, &view);
    assert!(said.contains(&format!("  line: {sentence} [{}]\n", firstrun::SHOW_HOW_TO_INSTALL)), "{said}");
    assert!(!said.contains(SHOW_THE_TERMINAL) && !is_drawn(cx, handle, "welcome-install-tab"), "no door to a tab that is gone: {said}");

    // It worked: the look finds the program, and the card is the card of an agent that is here.
    came_back(cx, &view, Agent::Gemini, Some(7), &[Found::ByShell(Agent::Gemini)]);
    let said = describe(cx, &view);
    assert!(!said.contains(&sentence) && !said.contains(SHOW_THE_TERMINAL), "{said}");
    assert!(!is_drawn(cx, handle, "welcome-install-tab"), "{:?}", drawn(cx, handle));
}

#[gpui_kit::test]
fn with_other_agents_here_the_install_that_did_not_finish_is_said_under_their_line_with_the_door_and_the_lines_of_the_others_stay(cx: &mut TestAppContext) {
    let rows = Agent::all().iter().map(|agent| if *agent == Agent::Claude { ready(*agent) } else { away(*agent) }).collect();
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    came_back(cx, &view, Agent::Gemini, Some(7), &[]);
    let said = describe(cx, &view);
    let sentence = plan::install_did_not_finish(Agent::Gemini);
    assert!(said.contains("  line: Claude Code is ready\n"), "{said}");
    assert!(said.contains(&format!("  line: {sentence} [{SHOW_THE_TERMINAL}]\n")), "{said}");
    assert!(is_drawn(cx, handle, "welcome-install-tab") && is_drawn(cx, handle, "welcome-install-more"), "the door, and `Install…` for the others: {:?}", drawn(cx, handle));
    assert!(!is_drawn(cx, handle, "first-tab-install"), "`Show how to install` is the card with no agent found: {:?}", drawn(cx, handle));
}
