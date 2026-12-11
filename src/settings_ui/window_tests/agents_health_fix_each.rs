//! Every `Fix` that the line of facts on the page of an agent can offer is pressed here, and what it did is read the way the owner reads it (A741: a button
//! that does nothing is the worst of faults, and `Install extension` of OpenCode was one). `OpenFolder` has its test in `agents_health.rs`
//! (`a_fix_that_opens_a_folder_shows_it_and_nothing_is_run`); the others are here: `SignIn` starts the agent, `ShowUpdateLine` types the card's line and
//! never runs it, and the hooks (or, for pi and OpenCode, the extension) of EACH agent that can have them are put into its folder by the `Set up` of its page, where the
//! line of facts leaves them to it; `InstallHooks` is the line's own fix where `Set up` has nothing left to offer (`agents_health_fix_buttons.rs`).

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
    super::agent_list::first_agent(cx, handle, &view);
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
    assert!(seen.contains(&format!("  health {id}: signed_in -- Signed out [Sign in]\n")), "{seen}");
    assert!(!boxes.has("agent-page-action-sign-in"), "the head's Sign in is not drawn");
    super::agents_calm::press_into(cx, handle, &view, &format!("agents-health-fix-{id}"));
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
    super::agent_list::first_agent(cx, handle, &view);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = vec![newer(VendorId::Claude, "2.1.2", "2.1.9")];
            view.catalogue_look_in(Where::under(&home), cx);
        })
    });
    let (tabs, _listening) = tabs_asked(cx, &view);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    // The page has its way to the Updates page, which has the update (it asks the window to update the agent by its card), so the line has nothing of its own to say about a newer version:
    // `ShowUpdateLine` cannot be drawn on this page, and the one place where it is handled is tried by hand below.
    assert!(boxes.has("agent-page-updates-open"), "the page's way to the updates: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    assert!(!boxes.has(&format!("agents-health-fix-{id}")), "the line offers no second Update");

    cx.update(|cx| view.update(cx, |view, cx| view.health_fix(&id, &Fix::ShowUpdateLine, cx)));
    let line = VendorId::Claude.spec().update_line.expect("the card of Claude Code has a line to update by");
    assert_eq!(*tabs.borrow(), [(line.to_string(), false)], "the card's line is typed into a new tab and never run: Return is the person's");
}

/// The page of `agent` in a home of the test's own, where the agent is here and signed out (so the head says that) and nothing of Cursio's is in it: the line of hooks and skill has
/// `Set up`, and the line of facts leaves the hooks to it. `Set up` is pressed as a hand does, and the files, the next look and the neighbours of the hooks are read.
fn the_hooks_of(cx: &mut TestAppContext, agent: Agent) {
    let (key, name) = (agent.spec().key, agent.title());
    let home = home_of(&format!("fix-each-hooks-{key}"));
    // Devin makes its settings file the first time it runs, and Cursio never makes it (`devin_command_at`): the home of a Devin that is here has the file, with a key of the person's own in it.
    if agent.id() == VendorId::Devin {
        let folder = agent.spec().default_home_in(&home);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("config.json"), "{\"version\": 1}\n").unwrap();
    }
    // Hermes makes `config.yaml` the first time it runs, and Cursio never makes it: the home of a Hermes that is here has the file, with keys of the person's own in it.
    if agent.id() == VendorId::Hermes {
        let folder = agent.spec().default_home_in(&home);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("config.yaml"), "model:\n  default: glm-5.3-flash\n").unwrap();
    }
    // Where Cursio does not offer the hooks of Hermes (`hermes_hooks::offered_on`: a Windows, where Hermes was never run to see how it reads them) the folder answers with the words that say why (`Trouble`), which no page turns into a `Set up`.
    let refused = if agent.id() == VendorId::Hermes { crate::vendors::hermes_hooks::refusal_on(cfg!(windows)) } else { None };
    let before = Places::under(&home).look(agent);
    assert_eq!(before.hooks, Some(refused.map_or(Hooks::Open, |why| Hooks::Trouble(why.to_string()))), "{key}: no hooks in a home with nothing in it, and none offered where the card says so");
    let (_guard, handle, view, id) = the_row(cx, &home, name, State::NeedsSignIn);
    let seen = said(cx, &view);
    if let Some(why) = refused {
        // So the line of facts says that the settings file cannot be read and shows the folder, the page has no `Set up` to press, and the verb that a hand could still type says why and writes nothing.
        assert!(seen.contains(&format!("  health {id}: hooks -- Its settings file cannot be read [Show folder]\n")), "{key}: the line of facts says what the folder answers\n{seen}");
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("agent-page-hooks-set-up") && boxes.has(&format!("agents-health-fix-{id}")), "{key}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        let folder = agent.spec().default_home_in(&home);
        let (lines, problem) = crate::vendors::hermes_hooks::command_at(&folder, "install", false);
        assert!(lines.is_empty() && problem.as_deref() == Some(why), "{key}: the verb says why it writes nothing: {lines:?} {problem:?}");
        assert_eq!(std::fs::read_to_string(folder.join("config.yaml")).unwrap(), "model:\n  default: glm-5.3-flash\n", "{key}: the keys of the person's own are as they were");
        assert_eq!(Places::under(&home).look(agent).hooks, before.hooks, "{key}: nothing was written");
        return;
    }
    let extension = agent == Agent::Pi || agent == Agent::OpenCode;
    let (label, subject) = if extension { ("Install extension", "The extension is not installed") } else { ("Install hooks", "Hooks are not installed") };
    // The facts say it in the words and with the button of its own fix, wherever that is offered.
    let wanted = format!("  health {id}: hooks -- {subject} [{label}]\n");
    assert!(seen.contains(&wanted), "{key}: the line of facts says what is missing\n{seen}");
    // The page has the way to put it in, in the line of hooks and skill, and the line of facts does not offer it a second time.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-hooks-set-up") && !boxes.has(&format!("agents-health-fix-{id}")), "{key}: {:?}", boxes.0.keys().collect::<Vec<_>>());

    super::agents_calm::press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    let after = Places::under(&home).look(agent);
    let seen = said(cx, &view);
    assert_eq!(after.hooks, Some(Hooks::Done), "{key}: the hooks are in the agent's folder");
    assert!(!seen.contains(&format!("health {id} failed")), "{key}: nothing failed\n{seen}");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-hooks-set-up"), "{key}: nothing is left to set up");
}

/// Every agent that can have hooks (or the extension) is pressed by a test of its own below, and the list here is the one the page keeps.
// Mended to the new fact (the real Droid 1.17.0, 2026-11-21, `vendors/droid_hooks_tests.rs`; a real `agy` 1.5.11, `vendors/antigravity_hooks_tests.rs`; the real look of Devin's card): Droid,
// Antigravity (Cursio's own named hook in `config/hooks.json`) and Devin have hooks now, and their pages have their press below; the list ended at dsh.
// Mended to the new fact (the real Hermes 0.23.2, 2026-11-21): Hermes Agent has hooks now (a block of `config.yaml`), and its page has its press below.
const WITH_HOOKS: &[&str] = &["claude", "codex", "gemini", "cursor", "grok", "pi", "opencode", "dsh", "droid", "hermes", "antigravity", "devin"];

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

/// Droid's hooks are in its folder's `hooks.json`, and the page of Droid in a home of the test's own puts them there (`Places::kept` knows Droid's folder there, as it knows Grok's and dsh's).
#[gpui_kit::test]
fn install_hooks_of_droid_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::from(VendorId::Droid));
}

#[gpui_kit::test]
fn install_hooks_of_devin_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::from(VendorId::Devin));
}

/// Hermes's hooks are a block of its `config.yaml` and Cursio's pairs in its allowlist, and the page of Hermes in a home of the test's own puts them there (`Places::kept_other` knows its folder there).
#[gpui_kit::test]
fn install_hooks_of_hermes_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::from(VendorId::Hermes));
}

/// Antigravity's hooks are in the `hooks.json` of its `config` folder, which sits beside the folder of its card, and the page of Antigravity in a home of the test's own puts them there (`Places::kept_other`
/// knows its folder there, as `Places::kept` knows Grok's and dsh's).
#[gpui_kit::test]
fn install_hooks_of_antigravity_puts_the_hooks_in(cx: &mut TestAppContext) {
    the_hooks_of(cx, Agent::from(VendorId::Antigravity));
}
