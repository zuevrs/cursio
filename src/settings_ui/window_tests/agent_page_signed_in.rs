//! What the page of an agent says of whether it is signed in, from what the agent itself said (`catalogue_page::catalogue_state`, `agent_page_sign_in_first`, `agent_page_sign_in_place`): an agent whose own
//! status command said so is Ready and one quiet row, the first line of the part for accounts, says `Signed in.`; one that said it is not wants the sign-in, which the head says and the door does not say twice;
//! a command that said nothing the card reads leaves the head as it was and the row says that Cursio cannot see it; an agent with no such command is `Signed in.` when a file or a variable of its card shows
//! it, and `Cursio cannot see ...` where nothing does; an agent that takes the person's own provider keys has no such row. The page is told what the commands said (`catalogue_told_status`): no agent is run
//! and nothing of this computer is read.

use super::agent_list::entries_named;
use super::agent_page::{open_agent_more, pick, pick_open, the_page};
use super::agents_health::{fine, told};
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::vendors::VendorId;
use crate::welcome::Agent;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// The page told what the status commands of these agents said.
fn told_status(cx: &mut TestAppContext, view: &Entity<SettingsView>, says: &[(Agent, Option<bool>)]) {
    let said: Vec<(String, Option<bool>)> = says.iter().map(|(agent, says)| (entries_named(&[agent.title()]).remove(0).id, *says)).collect();
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_told_status(said, cx)));
}

/// How the page has the agent standing, as the list, the head and the facts take it.
fn state_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, agent: Agent) -> State {
    let id = entries_named(&[agent.title()]).remove(0).id;
    cx.update(|cx| view.read(cx).catalogue_state(&id))
}

#[gpui_kit::test]
fn an_agent_whose_own_command_said_it_is_signed_in_is_ready_and_one_quiet_row_behind_the_fold_says_so(cx: &mut TestAppContext) {
    let cursor = Agent::from(VendorId::Cursor);
    let key = cursor.spec().key;
    let (guard, handle, view, _home) = the_page(cx, "agent-page-status-yes", &[(key, State::Found)]);
    pick(cx, handle, key);
    let boxes = open_agent_more(cx, handle, &view);
    // Until the command has answered the page says nothing of the sign-in: Cursio can ask this agent, and has not heard yet.
    assert_eq!(state_of(cx, &view, cursor), State::Found);
    for name in ["agent-page-says-signed", "agent-page-says-not-signed", "agent-page-says-unseen", "agent-page-sign-in-row"] {
        assert!(!boxes.has(name), "{name}: {:?}", names(&boxes));
    }
    told_status(cx, &view, &[(cursor, Some(true))]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert_eq!(state_of(cx, &view, cursor), State::Ready);
    assert!(boxes.has("agent-page-says-signed") && !boxes.has("agent-page-says-unseen"), "{:?}", names(&boxes));
    assert!(seen.contains("    signed: Signed in.\n") && !seen.contains("    unseen: "), "{seen}");
    // It is ONE row with its one small button, and the door at the top of the page, with the sentence of where Sign in goes, is not drawn: nothing is wanted of the person.
    assert!(boxes.has("agent-page-sign-in-row") && boxes.has("agent-page-sign-in"), "{:?}", names(&boxes));
    assert!(!boxes.has("agent-page-says-sign-in") && !seen.contains("    says: "), "{:?} {seen}", names(&boxes));
    // Mended to the new fact (one card for each agent): the row is not behind the fold, it is the first line of the part for accounts, so with the fold shut the page says it all the same, and the
    // door that is wanted where a sign-in is not still is not drawn.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.clear();
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = drawn(cx, handle);
    for name in ["agent-page-sign-in-row", "agent-page-says-signed", "agent-page-sign-in"] {
        assert!(boxes.has(name), "{name}: {:?}", names(&boxes));
    }
    assert!(!boxes.has("agent-page-says-sign-in") && !boxes.has("agent-page-sign-in-door"), "{:?}", names(&boxes));
    // An agent that Check took for one that wants a sign-in, because it lists its ways whether or not the person is signed in, is ready once it says it is.
    // The first window is let go before the second opens: two windows of the test held at once wait for each other.
    drop(guard);
    let (_guard, _handle, view, _home) = the_page(cx, "agent-page-status-yes-after-check", &[(key, State::NeedsSignIn)]);
    assert_eq!(state_of(cx, &view, cursor), State::NeedsSignIn);
    told_status(cx, &view, &[(cursor, Some(true))]);
    assert_eq!(state_of(cx, &view, cursor), State::Ready);
}

#[gpui_kit::test]
fn an_agent_whose_own_command_said_it_is_not_signed_in_wants_the_sign_in_and_the_door_does_not_say_it_twice(cx: &mut TestAppContext) {
    let cursor = Agent::from(VendorId::Cursor);
    let key = cursor.spec().key;
    for (start, name) in [(State::Ready, "agent-page-status-no-ready"), (State::Found, "agent-page-status-no-found")] {
        let (_guard, handle, view, _home) = the_page(cx, name, &[(key, start.clone())]);
        pick(cx, handle, key);
        told_status(cx, &view, &[(cursor, Some(false))]);
        let boxes = drawn(cx, handle);
        let seen = said(cx, &view);
        assert_eq!(state_of(cx, &view, cursor), State::NeedsSignIn, "{start:?}");
        // The head says it with its one button (the step that signs in); the door has no second button and no sentence that only repeats the head.
        assert!(boxes.0.keys().any(|name| name.starts_with("agent-page-action-")) && !boxes.has("agent-page-sign-in"), "{start:?}: {:?}", names(&boxes));
        assert!(!boxes.has("agent-page-says-not-signed") && !boxes.has("agent-page-says-signed") && !boxes.has("agent-page-says-unseen"), "{start:?}: {:?}", names(&boxes));
        assert!(!seen.contains("    signed: ") && !seen.contains("    not-signed: "), "{seen}");
        // The door stays the first line of the part for accounts, where a sign-in is wanted, and the quiet row of an agent with an account is not drawn as well.
        assert!(boxes.has("agent-page-says-sign-in") && boxes.has("agent-page-sign-in-door") && !boxes.has("agent-page-sign-in-row"), "{:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn a_command_that_said_nothing_the_card_reads_leaves_the_head_alone_and_cursio_says_it_cannot_see(cx: &mut TestAppContext) {
    let devin = Agent::from(VendorId::Devin);
    let key = devin.spec().key;
    let (guard, handle, view, _home) = the_page(cx, "agent-page-status-none", &[(key, State::Found)]);
    pick(cx, handle, key);
    told_status(cx, &view, &[(devin, None)]);
    let boxes = open_agent_more(cx, handle, &view);
    let seen = said(cx, &view);
    assert_eq!(state_of(cx, &view, devin), State::Found, "words that are not known change nothing");
    assert!(boxes.has("agent-page-says-unseen") && !boxes.has("agent-page-says-signed"), "{:?}", names(&boxes));
    assert!(seen.contains(&format!("    unseen: Cursio cannot see whether {} is signed in.\n", devin.title())), "{seen}");
    // The row is the one quiet row behind the fold, with a plain `Sign in` (the agent is not known to be signed in), and no door at the top.
    assert!(boxes.has("agent-page-sign-in-row") && boxes.has("agent-page-sign-in") && !boxes.has("agent-page-says-sign-in"), "{:?}", names(&boxes));
    // Not an agent that is not here: what it says is not looked at. (The first window is let go before the second opens.)
    drop(guard);
    let (_guard, _handle, view, _home) = the_page(cx, "agent-page-status-gone", &[(key, State::NotFound)]);
    told_status(cx, &view, &[(devin, Some(true))]);
    assert_eq!(state_of(cx, &view, devin), State::NotFound);
}

#[gpui_kit::test]
fn an_agent_with_no_such_command_is_signed_in_when_a_file_or_a_variable_of_its_card_shows_it_and_nothing_is_said_where_none_does(cx: &mut TestAppContext) {
    let gemini = Agent::Gemini;
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-status-files", &[]);
    // The look at the computer that the helper tells every agent found a sign-in (`fine`): a card with a file to look for says so.
    let boxes = pick_open(cx, handle, &view, gemini.spec().key);
    let seen = said(cx, &view);
    assert!(gemini.spec().first_screen.signed_in.command.is_none() && !gemini.spec().first_screen.signed_in.files.is_empty());
    assert!(boxes.has("agent-page-says-signed") && !boxes.has("agent-page-says-unseen"), "{:?}", names(&boxes));
    assert!(seen.contains(&format!("    signed: Signed in. A sign-in of {} was found on this Mac.\n", gemini.title())), "{seen}");
    assert!(boxes.has("agent-page-sign-in-row") && boxes.has("agent-page-sign-in") && !boxes.has("agent-page-says-sign-in"), "{:?}", names(&boxes));
    // A card that names nothing to look at cannot have found anything, whatever a look said.
    let antigravity = Agent::from(VendorId::Antigravity);
    let check = antigravity.spec().first_screen.signed_in;
    assert!(check.command.is_none() && check.files.is_empty() && check.vars.is_empty());
    let boxes = pick_open(cx, handle, &view, antigravity.spec().key);
    assert!(boxes.has("agent-page-says-unseen") && !boxes.has("agent-page-says-signed"), "{:?}", names(&boxes));
    // Where the look found no sign-in, a file that is not there says nothing (the secret may be in the keychain): Cursio cannot see it.
    told(cx, &view, Agent::all().iter().map(|agent| (agent.id(), Found { signed_in: None, ..fine("/stand-in") })).collect());
    let boxes = pick_open(cx, handle, &view, gemini.spec().key);
    let seen = said(cx, &view);
    assert!(boxes.has("agent-page-says-unseen") && !boxes.has("agent-page-says-signed"), "{:?}", names(&boxes));
    assert!(seen.contains(&format!("    unseen: Cursio cannot see whether {} is signed in.\n", gemini.title())) && !seen.contains("    signed: "), "{seen}");
}

#[gpui_kit::test]
fn an_agent_that_takes_the_persons_provider_keys_has_no_sign_in_row_whatever_a_file_of_its_card_shows_until_it_says_that_it_needs_one(cx: &mut TestAppContext) {
    let opencode = Agent::OpenCode;
    let key = opencode.spec().key;
    assert!(opencode.spec().first_screen.takes_provider_keys && !opencode.spec().first_screen.signed_in.files.is_empty());
    let (guard, handle, view, _home) = the_page(cx, "agent-page-keys-found", &[(key, State::Found)]);
    // The look at the computer found its file of keys (`fine`): that is no account that it is signed in to, so the page says nothing, at the top or behind the fold.
    let boxes = pick_open(cx, handle, &view, key);
    let seen = said(cx, &view);
    for name in ["agent-page-says-signed", "agent-page-says-unseen", "agent-page-says-sign-in", "agent-page-sign-in-row", "agent-page-sign-in"] {
        assert!(!boxes.has(name), "{name}: {:?}", names(&boxes));
    }
    assert!(!seen.contains("    signed: ") && !seen.contains("    unseen: ") && !seen.contains("    says: "), "{seen}");
    // Once the agent says that it needs a sign-in the door is at the top, as for every agent, with the head's button.
    drop(guard);
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-keys-needed", &[(key, State::NeedsSignIn)]);
    let boxes = pick(cx, handle, key);
    assert!(boxes.has("agent-page-says-sign-in") && boxes.0.keys().any(|name| name.starts_with("agent-page-action-")), "{:?}", names(&boxes));
}
