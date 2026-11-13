//! Every `Fix` that the line under a row of the Agents page can offer is pressed here, and what it did is read the way the owner reads it (A741: a button
//! that does nothing is the worst of faults, and `Install extension` of OpenCode was one). `OpenFolder` has its test in `agents_health.rs`
//! (`a_fix_that_opens_a_folder_shows_it_and_nothing_is_run`); the others are here: `SignIn` starts the agent, `ShowUpdateLine` types the card's line and
//! never runs it, and `InstallHooks` puts the hooks (or, for pi and OpenCode, the extension) into the folder of EACH agent that can have them, and does
//! nothing else.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_health_fix_buttons::the_row;
use super::agents_update::{newer, tabs_asked};
use super::*;
use crate::agents_health::{Fix, Where};
use crate::catalogue::State;
use crate::vendors::VendorId;
use crate::welcome::Agent;
use crate::welcome::Standing as Hooks;
use agents_page::{Places, can_of};

#[gpui_kit::test]
fn the_sign_in_of_the_line_starts_the_agent_as_the_sign_in_of_the_head_does(cx: &mut TestAppContext) {
    let home = home_of("fix-each-sign-in");
    let entry = entries_named(&["Claude Code"]).remove(0);
    let (id, start) = (entry.id.clone(), entry.sign_in_line(&[]));
    let (_guard, handle, view) = the_list(cx, &Config::default(), vec![(entry, State::NeedsSignIn)], &home);
    // A version that the card says does not work has the head: its own words and no button (this card has no line to mend it by), so the sign-in that
    // the agent also needs is the line's alone, and the two buttons never stand together.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(vec![(id.clone(), "this version is known not to work")]);
            view.catalogue_look_in(Where::under(&home), cx);
        })
    });
    let (tabs, _listening) = tabs_asked(cx, &view);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains(&format!("  stand {id}: Needs an update [no button]\n")), "the head has no step: {seen}");
    assert!(seen.contains(&format!("  health {id}: signed_in -- Signed out [Sign in] (details shut)\n")), "{seen}");
    assert!(!boxes.has(&format!("catalogue-signin-{id}")), "the head's Sign in is not drawn");
    click(cx, handle, &format!("agents-health-fix-{id}"));
    assert_eq!(*tabs.borrow(), [(start, true)], "the agent is started in a new tab, where it asks the person to sign in");
}

#[gpui_kit::test]
fn the_line_leaves_the_update_to_the_head_and_its_own_arm_types_the_cards_line_and_never_runs_it(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("fix-each-update");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    let entry = entries_named(&["Claude Code"]).remove(0);
    let id = entry.id.clone();
    let agent = agents_page::follows(&entry).expect("Claude Code is an agent of the first screen");
    assert!(agents_page::change(&places, agent, false).is_empty(), "Cursio is set up in it, in the test's own home");
    let (_guard, handle, view) = the_list(cx, &Config::default(), vec![(entry, State::Ready)], &home);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = vec![newer(VendorId::Claude, "2.1.2", "2.1.9")];
            view.catalogue_look_in(Where::under(&home), cx);
        })
    });
    let (tabs, _listening) = tabs_asked(cx, &view);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    // The head has the update (it asks the window to update the agent by its card), so the line has nothing of its own to say about a newer version:
    // `ShowUpdateLine` cannot be drawn on this page, and the one place where it is handled is tried by hand below.
    assert!(boxes.has(&format!("catalogue-update-{id}")), "the head's Update: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    assert!(!boxes.has(&format!("agents-health-fix-{id}")), "the line offers no second Update");

    cx.update(|cx| view.update(cx, |view, cx| view.health_fix(&id, &Fix::ShowUpdateLine, cx)));
    let line = VendorId::Claude.spec().update_line.expect("the card of Claude Code has a line to update by");
    assert_eq!(*tabs.borrow(), [(line.to_string(), false)], "the card's line is typed into a new tab and never run: Return is the person's");
}

/// The line that offers the hooks of `agent` is pressed in a home of the test's own, where the agent is here and signed out (so the head says that and
/// the line is the one place for the hooks), and the files, the next look and the neighbours of the hooks are read.
fn the_hooks_of(cx: &mut TestAppContext, agent: Agent) {
    let (key, name) = (agent.spec().key, agent.title());
    let home = home_of(&format!("fix-each-hooks-{key}"));
    let before = Places::under(&home).look(agent);
    assert_eq!(before.hooks, Some(Hooks::Open), "{key}: no hooks in a home with nothing in it");
    let (_guard, handle, view, id) = the_row(cx, &home, name, State::NeedsSignIn);
    let seen = said(cx, &view);
    let extension = agent == Agent::Pi || agent == Agent::OpenCode;
    let (label, subject) = if extension { ("Install extension", "The extension is not installed") } else { ("Install hooks", "Hooks are not installed") };
    let wanted = format!("  health {id}: hooks -- {subject} [{label}] (details shut)\n");
    assert!(seen.contains(&wanted), "{key}: the line offers what it says\n{seen}");
    assert!(drawn(cx, handle).has(&format!("agents-health-fix-{id}")), "{key}: the button is drawn");

    click(cx, handle, &format!("agents-health-fix-{id}"));
    cx.run_until_parked();
    let after = Places::under(&home).look(agent);
    assert_eq!(after.hooks, Some(Hooks::Done), "{key}: the hooks are in the agent's folder");
    assert_eq!(after.skill, before.skill, "{key}: the button puts the hooks in and does nothing else");
    let seen = said(cx, &view);
    // MENDED to the new fact (the owner's A741, a press keeps its answer): nothing is left to fix, and the line says what the press came to, with no button.
    let done = if extension { "The extension is installed" } else { "Hooks are installed" };
    assert!(seen.contains(&format!("  health {id}: hooks -- {done} [no button] (details shut)\n")), "{key}: the press says what it came to\n{seen}");
    assert!(!seen.contains(&format!("health {id} failed")), "{key}: nothing failed\n{seen}");
    assert!(!drawn(cx, handle).has(&format!("agents-health-fix-{id}")), "{key}: the button is gone");
}

/// Every agent that can have hooks (or the extension) is pressed by a test of its own below, and the list here is the one the page keeps.
const WITH_HOOKS: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "dsh"];

#[test]
fn every_agent_that_can_have_hooks_has_its_install_hooks_pressed_here() {
    let can: Vec<&str> = Agent::all().iter().copied().filter(|agent| can_of(*agent).hooks).map(|agent| agent.spec().key).collect();
    assert_eq!(can, WITH_HOOKS, "a card that gains hooks gets a test below, and omp, which tells Cursio by itself, has none");
}

/// The test's own home gets its files through a seam that names the agent's folder; a press in the real window goes by the word of the agent's program
/// (`welcome::set_up`, `install::change_for`). A word that did not reach its own card, or a card with nothing to put in, would be a button that says
/// `has nothing to install`: so each agent's word is followed to its card here, and the card has hooks (or the extension) to put in.
#[test]
fn the_press_of_each_agent_reaches_its_own_card_and_that_card_has_hooks_to_put_in() {
    for agent in Agent::all().iter().copied().filter(|agent| can_of(*agent).hooks) {
        let key = crate::install::key_of_word(agent.word());
        assert_eq!(key, agent.spec().key, "{}: the word of its program names its card", agent.title());
        assert!(crate::vendors::by_key(key).and_then(|card| card.spec().hooks).is_some(), "{}: its card has hooks, or the extension, to put in", agent.title());
    }
}

#[gpui_kit::test]
fn install_hooks_of_claude_code_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Claude);
}

#[gpui_kit::test]
fn install_hooks_of_codex_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Codex);
}

#[gpui_kit::test]
fn install_hooks_of_gemini_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Gemini);
}

#[gpui_kit::test]
fn install_hooks_of_cursor_agent_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Cursor);
}

#[gpui_kit::test]
fn install_hooks_of_grok_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Grok);
}

#[gpui_kit::test]
fn install_extension_of_pi_puts_the_extension_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Pi);
}

#[gpui_kit::test]
fn install_extension_of_opencode_puts_the_extension_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::OpenCode);
}

#[gpui_kit::test]
fn install_hooks_of_dsh_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::Dsh);
}
