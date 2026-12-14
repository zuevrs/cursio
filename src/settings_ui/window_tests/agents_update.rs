//! The page of an agent when the daily check found a newer version of it (`build34_update_notices_agents`, u9): ONE line under the head that says so in a word and opens the Updates page, where the
//! agent's row has the two versions (`2.1.2 -> 2.1.9`) and the one `Update` that asks the window to update it (the window types the card's line in a new tab and never runs it); the page of an
//! agent has no `Update` of its own for a newer version, so that the page of the updates is the one place that lists and runs them. The line is there for an agent whose card has no line
//! (the page of the updates has no button for it) and beside a step that is still to be taken, and it is not drawn for an agent that is not here or while the switch is off; at 360 points the word
//! and the button stay inside the window; the search finds the list by `update`. What a page is told is set on it as the About tests set theirs: nothing is read from the data folder, nothing is
//! run, and a tab that is asked for is only heard.

use super::agent_list::{entries_named, found, home_of, the_list};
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

/// What the check found, as it stands on the page now: a page that is opened reads the file of the check again, and in a test that file holds nothing, so the helpers that move between pages
/// tell the page the same news once more, as the file would.
fn news_now(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<AgentNewer> {
    cx.update(|cx| view.read(cx).about.agents.clone())
}

/// The Updates page, opened by the button of the line on the page of the agent, and drawn.
pub(super) fn open_updates(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    let news = news_now(cx, view);
    click(cx, handle, "agent-page-updates-open");
    told(cx, view, news);
    drawn(cx, handle)
}

/// The page of the first agent again, from the Updates page: the way back that a person takes with the list of pages and the list of agents.
pub(super) fn back_to_the_agent(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    let news = news_now(cx, view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).expect("the window is open");
    super::agent_list::first_agent(cx, handle, view);
    told(cx, view, news);
}

/// What the check found of one agent, with the line its card updates it by.
pub(super) fn newer(vendor: VendorId, installed: &str, newest: &str) -> AgentNewer {
    AgentNewer { vendor, installed: installed.into(), newest: newest.into(), line: vendor.spec().update_line, give: crate::update_check::give::Give::Update }
}

/// The file that an agent makes for itself the first time it runs and that its hooks go into, with a key of its own in it as a person's has: Devin's `config.json` and Hermes Agent's
/// `config.yaml` (an agent whose hooks go into a file that Cursio makes has none here). Without the file the setup of the agent is refused, and its row has a step left.
fn made_when_it_first_ran(agent: VendorId) -> Option<(&'static str, &'static str)> {
    match agent {
        VendorId::Devin => Some(("config.json", "{\"version\": 1}\n")),
        VendorId::Hermes => Some((crate::vendors::hermes_hooks::CONFIG_FILE, "model:\n  default: glm-5.3-flash\n")),
        _ => None,
    }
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
            // An agent that is here has run, and the home of it has the file that it made then: Cursio puts its hooks into that file and never makes it (`devin_command_at`, `hermes_hooks::command_at`).
            if let Some((file, text)) = made_when_it_first_ran(agent.id()) {
                let folder = agent.spec().default_home_in(&home);
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join(file), text).unwrap();
            }
            assert!(agents_page::change(&places, agent, false).is_empty(), "{} is set up in the test's own home", entry.name);
        }
    }
    let list = entries_named(agents).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    super::agent_list::first_agent(cx, handle, &view);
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
fn a_newer_agent_has_one_line_in_its_page_that_says_so_in_a_word_and_opens_the_updates_page_where_the_update_asks_the_window_and_never_runs_the_line(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, view) = the_page(cx, "agents-update-newer", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let (tabs, _listening) = tabs_asked(cx, &view);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand claude-code: Ready [no button]\n"), "the agent stands Ready with no step left: {seen}");
    assert!(seen.contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Updates page]\n"), "{seen}");
    assert_eq!(AgentNewer::sentence(&newer(VendorId::Claude, "2.1.2", "2.1.9")), "2.1.9 is out, you have 2.1.2");
    assert!(!seen.contains("  newer codex:"), "an agent that the check found nothing newer of says nothing: {seen}");
    // The page has the word and the way to the page of the updates, and no `Update` of its own: that was a second place for what the page of the updates lists.
    assert!(boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The line is first in the page, under the head, with the word before the button at the right.
    let (head, word, open) = (boxes.at("agent-page-head"), boxes.at("agent-page-newer"), boxes.at("agent-page-updates-open"));
    assert!(word.y >= head.bottom() - 0.5 && word.right() <= open.x + 0.5, "the line is under the head and the button is after the word: {head:?} {word:?} {open:?}");
    let boxes = super::agent_page::pick(cx, handle, "codex");
    assert!(!boxes.has("agent-page-newer") && !boxes.has("agent-page-updates-open"), "the other agent's page has neither");
    super::agent_page::pick(cx, handle, "claude");

    // The button opens the page of the updates, and opening it runs nothing. The agent's row there has the `Update`, which asks the window to update the agent (build139; before it asked for the typed
    // line itself, `claude update`, which the window now takes from the card by that key: `agent_update_window_tests.rs` has the tab that it types, never run, and follows).
    let boxes = open_updates(cx, handle, &view);
    assert!(boxes.has("updates-state-claude") && boxes.has("updates-update-claude"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
    // The page is open at the agent's own row, lit for a moment as a row that a search found is, so that the second step is not a hunt through the list.
    assert!(said(cx, &view).contains("  lit: Claude Code on updates\n"), "{}", said(cx, &view));
    assert!(tabs.borrow().is_empty(), "the page of the updates is only opened");
    click(cx, handle, "updates-update-claude");
    assert_eq!(*tabs.borrow(), [("update claude".to_string(), false)]);
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_line_is_told_and_the_page_of_the_updates_has_no_button_for_it(cx: &mut TestAppContext) {
    // No card is left without a line (Gemini CLI's is its npm way of getting it since 2026-12-02), so a fact that carries no line, as one of a card that has none would, stands for it: the page
    // reads the line from the fact and has no button where there is none.
    assert!(VendorId::Gemini.spec().update_feed.is_told());
    let (_guard, handle, view) = the_page(cx, "agents-update-told", &["Gemini CLI"], vec![AgentNewer { line: None, ..newer(VendorId::Gemini, "0.5.0", "0.6.0") }]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  newer gemini-cli: 0.6.0 is out, you have 0.5.0 [Updates page]\n"), "{seen}");
    assert!(boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The page of the updates tells it too, and has no button for it.
    let boxes = open_updates(cx, handle, &view);
    let key = VendorId::Gemini.spec().key;
    assert!(boxes.has(&format!("updates-state-{key}")) && !boxes.has(&format!("updates-update-{key}")), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn an_agent_that_still_has_its_step_has_the_line_of_its_newer_version_all_the_same_and_keeps_both_when_the_step_is_done(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    // Claude Code is here and Cursio is not set up in it: its page has Set up in the head. The line of the newer version, with its way to the updates, is there all the same (b5343): MENDED from
    // "one step at rest, the step first", which hid the one door that a person who reads "2.1.9 is out" looks for, behind the door of another job.
    let home = home_of("agents-update-step");
    Places::under(&home).library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    super::agent_list::first_agent(cx, handle, &view);
    told(cx, &view, vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand claude-code: Needs setup [Set up]\n"), "{seen}");
    assert!(seen.contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Updates page]\n"), "{seen}");
    assert!(boxes.has("agent-page-hooks-set-up") && boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    super::agents_calm::press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("  newer claude-code: 2.1.9 is out, you have 2.1.2 [Updates page]\n"), "{}", said(cx, &view));
    assert!(!boxes.has("agent-page-hooks-set-up") && boxes.has("agent-page-updates-open"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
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
    assert!(!boxes.has("agent-page-newer") && !boxes.has("agent-page-updates-open"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("  newer "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn at_360_points_the_word_and_the_button_of_the_line_to_the_updates_stay_inside_the_window_with_the_button_at_the_right(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let (_guard, handle, _view) = the_page(cx, "agents-update-narrow", &["Claude Code", "Codex"], vec![newer(VendorId::Claude, "2.1.2", "2.1.9")]);
    let boxes = narrow(cx, handle, 360.0, 800.0);
    let (word, button) = (boxes.at("agent-page-newer"), boxes.at("agent-page-updates-open"));
    // The word is beside the button and not under it, inside the window; the button keeps the right edge of its line.
    assert!(word.right() <= button.x + 0.5 && button.right() <= 360.5, "{word:?} {button:?}");
    assert!(same(word.middle(), button.middle()) || word.h > button.h, "the button stands at the middle of the word or of its lines: {word:?} {button:?}");
    // Nothing of the line reaches over the edge of the window.
    for (named, spot) in boxes.0.iter().filter(|(named, _)| named.starts_with("agent-page-newer") || named.starts_with("agent-page-update")) {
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

#[gpui_kit::test]
fn a_newer_major_line_names_the_line_across_and_what_it_does_while_the_same_line_is_the_ordinary_update(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let jump = newer(VendorId::OpenCode, "1.19.6", "2.4.4");
    let same = newer(VendorId::OpenCode, "2.3.0", "2.4.4");
    assert!(jump.major().is_some() && same.major().is_none());
    // The words name the line that the card has across and what the agent says it does.
    let words = "2.4.4 is out, you have 1.19.6. `opencode upgrade --major` will upgrade to OpenCode 2 and remove OpenCode 1.";
    assert_eq!(AgentNewer::sentence(&jump), words);
    assert_eq!(AgentNewer::sentence(&same), "2.4.4 is out, you have 2.3.0");
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    {
        let (_guard, handle, view) = the_page(cx, "agents-update-major", &["OpenCode"], vec![jump]);
        let (tabs, _listening) = tabs_asked(cx, &view);
        let boxes = drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("  newer opencode: {words} [Updates page]\n")), "the page names the line and opens the Updates page: {seen}");
        assert!(boxes.has("agent-page-newer") && boxes.has("agent-page-updates-open") && !boxes.has("agent-page-update"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        // The button of the row there asks the window by the card's key, as it does for the other lines; the window types the line across and never runs it (`agent_update_in_place_tests.rs`).
        let boxes = open_updates(cx, handle, &view);
        assert!(boxes.has("updates-update-opencode"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
        click(cx, handle, "updates-update-opencode");
        assert_eq!(*tabs.borrow(), [("update opencode".to_string(), false)]);
    }
    {
        let (_guard, handle, view) = the_page(cx, "agents-update-same-line", &["OpenCode"], vec![same]);
        drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains("  newer opencode: 2.4.4 is out, you have 2.3.0 [Updates page]\n"), "a newer version of the same line is the ordinary update: {seen}");
    }
}
