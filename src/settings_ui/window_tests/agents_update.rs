//! The Agents page when the daily check found a newer version of an agent (`build34_update_notices_agents`, u9): one quiet line after the
//! name (`2.1.9 is out, you have 2.1.2`) and, where the row has no step left and the agent's card has a line to update by, the one
//! `Update` that TYPES that line in a new tab and never runs it; no button for an agent whose card has no line, none beside a step that
//! is still to be taken, nothing for an agent that is not here or while the switch is off; at 360 points the name keeps its whole width
//! (the line goes to a second line, the button stays at the right); the search finds the list by `update`. What a row is told is set on
//! the page as the About tests set theirs: nothing is read from the data folder, nothing is run, and a tab that is asked for is only heard.

use super::agent_list::{entries_named, found, home_of, the_list};
use super::agents_heard_row::row_is_one_line_or_holds_the_heard_word_under;
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::vendors::VendorId;
use about_page::AgentNewer;
use agents_page::Places;

/// The lines of the tabs that the page asks the window for, each with whether it is run.
pub(super) type Tabs = Rc<RefCell<Vec<(String, bool)>>>;

pub(super) fn tabs_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Tabs, gpui_kit::Subscription) {
    let lines = Tabs::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            // Update asks the window for the agent by its card's key (build139): the window types the card's line and follows the tab.
            SettingsEvent::UpdateAgent(key) => heard.borrow_mut().push((format!("update {key}"), false)),
            _ => {}
        })
    });
    (lines, listening)
}

/// What the check found of one agent, with the line its card updates it by.
pub(super) fn newer(vendor: VendorId, installed: &str, newest: &str) -> AgentNewer {
    AgentNewer { vendor, installed: installed.into(), newest: newest.into(), line: vendor.spec().update_line }
}

/// The Agents page with these agents Ready (Cursio is set up in each, in a home of the test's own, so that no row has a step left) and the
/// check telling of `news`.
pub(super) fn the_page(cx: &mut TestAppContext, name: &str, agents: &[&str], news: Vec<AgentNewer>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of(name);
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    for entry in entries_named(agents) {
        if let Some(agent) = agents_page::follows(&entry) {
            assert!(agents_page::change(&places, agent, false).is_empty(), "{} is set up in the test's own home", entry.name);
        }
    }
    let list = entries_named(agents).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    told(cx, &view, news);
    (guard, handle, view)
}

/// The page told of these agents, as the check's file would tell it when the page was opened.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, news: Vec<AgentNewer>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.agents = news;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn a_newer_agent_has_one_quiet_line_after_its_name_and_an_update_that_types_its_line_in_a_new_tab_and_never_runs_it(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, view) = the_page(cx, "agents-update-newer", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let (tabs, _listening) = tabs_asked(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand claude-code: Ready [no button]\n"), "the row stands Ready with no step left: {seen}");
    assert!(seen.contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Update]\n"), "{seen}");
    // What is drawn says the same words, with the last three held together so that a narrow row breaks after `out,`.
    let one = newer(VendorId::Claude, "2.1.2", "2.1.9");
    let (plain, drawn) = (AgentNewer::sentence(&one), AgentNewer::drawn(&one));
    assert_eq!(drawn.replace('\u{a0}', " "), plain);
    assert_eq!(drawn, "2.1.9 is out, you\u{a0}have\u{a0}2.1.2");
    assert!(!seen.contains("  newer codex:"), "an agent that the check found nothing newer of says nothing: {seen}");
    assert!(boxes.has("catalogue-newer-claude-code") && boxes.has("catalogue-update-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("catalogue-newer-codex") && !boxes.has("catalogue-update-codex"), "the other row has neither");

    // MENDED to the new fact (the closed row of the open card in four groups): the heard word has the right of the row, beside the button, so in this test's
    // window and font the line has no room on the name's line: it stands under the name, at its left edge, after the name and how the agent stands have the
    // first line, and the button is at the right of the row, before the chevron. (A real window of 872 points and more keeps the line beside the name.)
    let (name, word, line) = (boxes.at("catalogue-name-claude-code"), boxes.at("catalogue-state-claude-code"), boxes.at("catalogue-newer-claude-code"));
    let (button, chevron) = (boxes.at("catalogue-update-claude-code"), boxes.at("agent-more-claude-code"));
    assert!(name.right() <= word.x + 0.5, "name, then how it stands: {name:?} {word:?}");
    assert!(line.y >= name.bottom() - 0.5 && same(line.x, name.x), "the line is under the name, at its left edge: {name:?} {line:?}");
    assert!(line.right() <= button.x && button.right() <= chevron.x, "the line, then the button, then the chevron: {line:?} {button:?} {chevron:?}");

    // The button asks the window to update the agent (build139; before it asked for the typed line itself, `claude update`, which the window now
    // takes from the card by that key: `agent_update_window_tests.rs` has the tab that it types, never run, and follows).
    click(cx, handle, "catalogue-update-claude-code");
    assert_eq!(*tabs.borrow(), [("update claude".to_string(), false)]);
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_line_is_told_and_has_no_button(cx: &mut TestAppContext) {
    // Gemini CLI has a place that says its newest version and no line that is verified to update it by.
    assert!(VendorId::Gemini.spec().update_line.is_none() && VendorId::Gemini.spec().update_feed.is_told());
    let (_guard, handle, view) = the_page(cx, "agents-update-told", &["Gemini CLI"], vec![newer(VendorId::Gemini, "0.5.0", "0.6.0")]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  newer gemini-cli: 0.6.0 is out, you have 0.5.0 [no button]\n"), "{seen}");
    assert!(boxes.has("catalogue-newer-gemini-cli") && !boxes.has("catalogue-update-gemini-cli"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_row_that_still_has_its_step_keeps_that_one_button_and_gets_the_update_when_the_step_is_done(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    // Claude Code is here and Cursio is not set up in it: the row has Set up. A row has one button at rest, and it stays that one.
    let home = home_of("agents-update-step");
    Places::under(&home).library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    told(cx, &view, vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand claude-code: Needs one step [Set up]\n"), "{seen}");
    assert!(seen.contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [no button]\n"), "{seen}");
    assert!(boxes.has("setup-claude-code") && boxes.has("catalogue-newer-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("catalogue-update-claude-code"), "one button at rest: the step first");

    click(cx, handle, "setup-claude-code");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Update]\n"), "{}", said(cx, &view));
    assert!(!boxes.has("setup-claude-code") && boxes.has("catalogue-update-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn nothing_is_said_of_an_agent_that_is_not_here_or_of_one_of_the_persons_own_or_while_the_check_is_off(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, view) = the_page(cx, "agents-update-silent", &["Claude Code"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let entry = entries_named(&["Claude Code"]).remove(0);
    let heard = |cx: &mut TestAppContext, entry: &crate::catalogue::Entry, stand| cx.update(|cx| view.read(cx).agent_newer(entry, stand).cloned());
    let ready = crate::welcome::stand::Stand::Ready;
    assert_eq!(heard(cx, &entry, ready).map(|one| one.sentence()), Some("2.1.9 is out, you have 2.1.2".to_string()));
    // A record that the last look made may still name an agent that was taken off since: its row (shown when the person asks for the
    // agents that are not here) says nothing.
    assert!(heard(cx, &entry, crate::welcome::stand::Stand::NotInstalled).is_none());
    // A program of the person's own that goes by the name of an agent is not that agent.
    let own = crate::catalogue::Entry { own: true, ..entry.clone() };
    assert!(heard(cx, &own, ready).is_none());
    // The check is turned off in the window: what it found is not told.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config.check_updates = Some(false);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(heard(cx, &entry, ready).is_none());
    assert!(!boxes.has("catalogue-newer-claude-code") && !boxes.has("catalogue-update-claude-code"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("  newer "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn at_360_points_the_name_keeps_its_whole_width_the_line_goes_to_a_second_line_and_the_button_stays_at_the_right(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, _view) = the_page(cx, "agents-update-narrow", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let wide = drawn(cx, handle);
    let name_at_rest = wide.at("catalogue-name-claude-code");
    let codex_at_rest = wide.at("catalogue-row-codex");
    // MENDED to the new fact (the closed row of the open card in four groups): in this test's window and font the line is under the name at rest too, for the
    // heard word has the right of the row; the row is as high as the name's line and the line, and a narrow row is no lower.
    assert!(wide.at("catalogue-newer-claude-code").y >= name_at_rest.bottom() - 0.5, "with room it is under the name too");
    let one_line = wide.at("catalogue-row-claude-code").h;

    let boxes = narrow(cx, handle, 360.0, 800.0);
    let (row, name, word) = (boxes.at("catalogue-row-claude-code"), boxes.at("catalogue-name-claude-code"), boxes.at("catalogue-state-claude-code"));
    let (line, button, chevron) = (boxes.at("catalogue-newer-claude-code"), boxes.at("catalogue-update-claude-code"), boxes.at("agent-more-claude-code"));
    // The name is as wide as it was: nothing took its room (it is not cut to an ellipsis).
    assert!(same(name.w, name_at_rest.w), "the name keeps its width: {name:?} against {name_at_rest:?}");
    // The sentence is under it, at its left edge, and not beside the button.
    assert!(line.y >= name.bottom() - 0.5 && line.y >= word.bottom() - 0.5, "the line is on a second line: {name:?} {word:?} {line:?}");
    assert!(same(line.x, name.x), "at the left edge of the name: {name:?} {line:?}");
    assert!(line.right() <= row.right() + 0.5 && line.right() <= button.x, "inside the room that the name has: {row:?} {line:?} {button:?}");
    // The button and the chevron keep the right edge, one beside the other, the button's middle on the row's middle, and both inside the window.
    assert!(button.right() <= chevron.x && chevron.right() <= 360.0, "{button:?} {chevron:?}");
    assert!(same(button.middle(), row.middle()) && same(chevron.middle(), row.middle()), "{button:?} {chevron:?} {row:?}");
    // The row has room for the second line (it is not clipped to the height it had) and the other row did not change.
    assert!(row.h >= one_line - 0.5 && line.bottom() <= row.bottom() + 0.5, "the row has room for it: {row:?} {line:?} against {one_line}");
    // MENDED to the new fact (build195, h4): a row that has nothing newer keeps its height, unless the heard word that ends its line has no room beside
    // the name at 360 points: then it is under the name and the row holds that line too.
    row_is_one_line_or_holds_the_heard_word_under("at 360 points", &boxes, "codex", codex_at_rest.h, 2.0);
    // Nothing of this row reaches over the edge of the window.
    for (named, spot) in boxes.0.iter().filter(|(named, _)| named.contains("claude-code")) {
        assert!(spot.right() <= 360.5, "{named} reaches over the right edge: {spot:?}");
    }
}

#[gpui_kit::test]
fn a_search_for_update_finds_the_list_of_agents_where_the_rows_say_it(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, view) = the_page(cx, "agents-update-search", &["Claude Code"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    for typed in ["update", "newer", "newer version"] {
        let hits = found(cx, handle, &view, typed);
        assert!(hits.iter().any(|row| row.contains(catalogue_page::AGENT_LIST)), "{typed:?} finds the list of agents: {hits:?}");
    }
}
