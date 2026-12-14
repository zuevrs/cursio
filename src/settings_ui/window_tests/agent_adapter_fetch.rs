//! The adapter of an agent that a person puts on is fetched at once, in the background (`agents_page::switch_on`, `adapters::ahead`), so that its first Thread does not wait for npm: a press that puts an
//! agent on asks for the fetch, and a press that takes one off, or puts on an agent that has no adapter, asks for none. The row of the agent says `Setting up…` while the fetch goes, and says why
//! where it could not be done, in the words that a Thread has for the same cause. Nothing is fetched here: a test's ask is only heard (`ahead::asked`), and what a fetch is doing is stood in the registry
//! (`stand_in_going`, `stand_in_failed`) in the home of the test.

use super::agent_list::{entries_named, home_of, open_again, put_in, scrolled_to, the_list};
use super::agent_page::{pick_open, set_config, the_page};
use super::agents_calm::{open_panel, press_into};
use super::agents_health::{fine, told};
use super::agents_health_fix_buttons::the_row;
use super::*;
use crate::adapters::{Failed, OnDisk, Reason};
use crate::agents_health::{AdapterFound, Found, adapter_of};
use crate::catalogue::State;
use crate::testkit::adapters::ahead::{asked, stand_in_failed, stand_in_going};
use crate::vendors::VendorId;

fn nothing() -> Vec<&'static str> {
    Vec::new()
}

#[gpui_kit::test]
fn the_choice_of_a_thread_for_an_agent_asks_for_its_adapter_and_the_choice_of_the_terminal_asks_for_none(cx: &mut TestAppContext) {
    let home = home_of("fetch-opens");
    let agents = || entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    // The file opens Claude Code in its own screen: the Terminal is what the choice shows, and a press on it does nothing.
    let in_the_terminal = Config::parse("own_screen_agents = [\"Claude Code\"]\n").unwrap();
    let (_guard, handle, view) = the_list(cx, &in_the_terminal, agents(), &home);
    open_panel(cx, handle, &view, "claude-code");
    asked();
    press_into(cx, handle, &view, "opens-claude-code-terminal");
    assert_eq!(asked(), nothing());
    // The choice of the Thread puts the agent on: the window asks for its adapter, once.
    press_into(cx, handle, &view, "opens-claude-code-thread");
    assert_eq!(asked(), ["claude"]);
    // The agent opens as a Thread now (the file says so); the choice of the Terminal takes it off, and an adapter is no use to it.
    open_again(cx, handle, &view, &Config::default());
    put_in(cx, handle, &view, agents(), &home);
    open_panel(cx, handle, &view, "claude-code");
    asked();
    press_into(cx, handle, &view, "opens-claude-code-terminal");
    assert_eq!(asked(), nothing());
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn showing_an_agent_again_in_the_plus_menu_asks_for_its_adapter_and_hiding_it_asks_for_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-fetch-menu", &[]);
    pick_open(cx, handle, &view, "claude");
    scrolled_to(cx, handle, &view, "agent-page-menu-line");
    asked();
    // It is in the menu: the press hides it.
    click(cx, handle, "agent-page-menu-shown");
    assert_eq!(asked(), nothing());
    // The file hides it: the press shows it again, and the agent that is on is the one whose adapter the window gets ready.
    set_config(cx, handle, &view, Config::parse("[agent_menu]\nhidden = [\"claude-code\"]\n").unwrap());
    scrolled_to(cx, handle, &view, "agent-page-menu-line");
    click(cx, handle, "agent-page-menu-shown");
    assert_eq!(asked(), ["claude"]);
}

#[gpui_kit::test]
fn set_up_of_an_agent_that_goes_through_an_adapter_asks_for_it_and_that_of_one_that_does_not_asks_for_none(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let home = home_of("fetch-set-up");
    let places = agents_page::Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(home.join(".omp/agent")).unwrap();
    let agents = || entries_named(&["Claude Code", "omp"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    open_panel(cx, handle, &view, "claude-code");
    asked();
    press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    assert_eq!(asked(), ["claude"], "the agent is set up, and its adapter is got ready with it");
    open_panel(cx, handle, &view, "omp");
    press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    assert_eq!(asked(), nothing(), "omp has no adapter to fetch");
    let _ = std::fs::remove_dir_all(&home);
}

/// What the look found of Codex's adapter when it is the one that this Cursio uses.
fn the_pinned() -> Option<AdapterFound> {
    let pin = adapter_of(VendorId::Codex.spec()).and_then(|adapter| adapter.pin).expect("the card of Codex pins its adapter");
    Some(AdapterFound { disk: OnDisk::Installed { version: Some(pin), trial: false }, cached: None })
}

#[gpui_kit::test]
fn the_row_says_setting_up_while_its_adapter_is_fetched_and_says_why_where_it_could_not_be(cx: &mut TestAppContext) {
    let home = home_of("fetch-row");
    // MENDED to the new fact: the row of an agent whose hooks are not in its home says `Needs setup` and not `Ready` (the first step of an agent is its hooks), so the home is set up as a person's is
    // after `Set up` (`agents_update::the_page` does the same), and the row has no step before it says `Setting up…`.
    let places = agents_page::Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    for entry in entries_named(&["Codex"]) {
        let agent = agents_page::follows(&entry).expect("Codex is an agent that Cursio sets up");
        assert!(agents_page::change(&places, agent, false).is_empty(), "Codex is set up in the test's own home");
    }
    let (_guard, _handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
    told(cx, &view, vec![(VendorId::Codex, Found { adapter: the_pinned(), ..fine("/codex") })]);
    let place = cx.update(|cx| view.read(cx).adapter_home());
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand {id}: Ready [no button]\n")) && seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");

    // The fetch is on: the word of the row says so and the row has no button to press twice, and the line under it has nothing to say.
    let going = stand_in_going(&place, "codex");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand {id}: Setting up\u{2026} [no button]\n")), "{seen}");
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    drop(going);
    assert!(said(cx, &view).contains(&format!("  stand {id}: Ready [no button]\n")), "{}", said(cx, &view));

    // It failed for a cause that a person can mend: the line under the row says it in the words of the Thread, and has no button for it (the first Thread tries by itself).
    let failed = |reason: Option<Reason>| Failed { reason, ..Failed::said("npm said no") };
    let _offline = stand_in_failed(&place, "codex", failed(Some(Reason::Offline)));
    let words = crate::thread_states::adapter_words::line("Codex", Reason::Offline);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  health {id}: adapter -- {words} [no button]\n")), "{seen}");
    assert!(seen.contains(&format!("  stand {id}: Ready [no button]\n")), "the row itself is as it was: {seen}");

    // A cause that no person can do anything about is not told by the row.
    let _slow = stand_in_failed(&place, "codex", failed(Some(Reason::TooSlow)));
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    let _ = std::fs::remove_dir_all(&home);
}
