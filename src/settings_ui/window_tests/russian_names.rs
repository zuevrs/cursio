//! A Russian window is pressed by the same names as an English one on EVERY page: a control's name is made of the English of its title (`i18n::source` gives
//! the English back from the Russian that is drawn), so a Russian text that two different English titles share cannot be told back, and the script that presses
//! the control stops finding it in a window that speaks Russian. The language tests of the first slice draw three pages; this draws them all, and the page of each
//! agent in each of the states that an agent is in, which is what the Agents page draws and which is not the same on every computer.

use super::agent_page::{pick, the_page};
use super::*;
use crate::catalogue::State;
use crate::i18n::Lang;
use crate::welcome::Agent;

/// The names of the controls that a page draws, one for each.
fn named(cx: &mut TestAppContext, page: Page) -> Vec<String> {
    let _lock = lock_window();
    let (handle, _view) = settings_window_held(cx, page, &Config::default());
    let names = drawn(cx, handle).0.keys().cloned().collect();
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    names
}

/// The names of the controls on the page of one agent, in the state the test gave it.
fn agent_named(cx: &mut TestAppContext, agent: &Agent, state: &State, tag: &str) -> Vec<String> {
    let key = agent.spec().key;
    let (_guard, handle, _view, home) = the_page(cx, &format!("russian-names-{key}-{tag}"), &[(key, state.clone())]);
    let names = pick(cx, handle, key).0.keys().cloned().collect();
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    let _ = std::fs::remove_dir_all(&home);
    names
}

/// What differs between the names of a page in English and in Russian, as a line, or none.
fn difference(what: &str, english: &[String], russian: &[String]) -> Option<String> {
    let gone: Vec<&String> = english.iter().filter(|name| !russian.contains(name)).collect();
    let new: Vec<&String> = russian.iter().filter(|name| !english.contains(name)).collect();
    (!gone.is_empty() || !new.is_empty()).then(|| format!("{what}: only in English {gone:?}, only in Russian {new:?}"))
}

#[gpui_kit::test]
fn every_page_drawn_in_russian_has_its_controls_under_the_names_they_have_in_english(cx: &mut TestAppContext) {
    let mut lost = Vec::new();
    for page in Page::ALL {
        // The Agents page is what the agents of this computer make it, so the test below says the agents itself.
        if matches!(page, Page::Agents) {
            continue;
        }
        let english = named(cx, page);
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        lost.extend(difference(&format!("{page:?}"), &english, &named(cx, page)));
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

#[gpui_kit::test]
fn the_page_of_each_agent_in_each_state_drawn_in_russian_has_its_controls_under_the_names_they_have_in_english(cx: &mut TestAppContext) {
    // The names of the controls are not about the programs of this computer. A window asks where the programs of its agents are when it draws, and a test window keeps no table of them, so each
    // ask looks in every folder of the PATH for the name with each ending of `PATHEXT`: on a PC the 90 windows of this test then use up the 600 s that a test may draw for (`programs_first::alone`).
    let _alone = crate::testkit::programs_first::alone();
    let mut lost = Vec::new();
    for agent in Agent::all() {
        for (tag, state) in [
            ("missing", State::NotFound),
            ("found", State::Found),
            ("sign-in", State::NeedsSignIn),
            ("ready", State::Ready),
            ("failed", State::Failed("it did not answer".into())),
        ] {
            let english = agent_named(cx, agent, &state, tag);
            let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
            lost.extend(difference(&format!("{} {tag}", agent.spec().key), &english, &agent_named(cx, agent, &state, tag)));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}
