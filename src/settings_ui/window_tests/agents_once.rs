//! A setting is shown ONCE on the Agents page of Settings, on the tab where it applies: what holds for every agent is on the tabs Connections, Thread and Workers & access, once, and on no agent's card; what holds for
//! one agent is on the card of that agent (the tab Agent settings), which has at most six rows of its own and keeps what is rarely changed behind one closed fold, More. A search still finds each row, and takes the person
//! to the tab that has it, with the agent that was selected still selected. Each window has the files of the agents in a home of the test's own and a list that the test says (`catalogue_stand_in`): nothing of this
//! computer's agents is read, written or run.

use super::agent_list::{back_to_the_list, scrolled_to};
use super::agent_page::{pick, the_page, the_page_with};
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::settings_ui::agent_card::Tab;
use crate::welcome::Agent;

/// What holds for every agent and stands on the tab Connections, by title: the agent that a new Thread starts with, in view.
const ON_CONNECTIONS: [&str; 1] = ["Default agent"];

/// What holds for every agent and is rarely changed, behind the one fold of the tab Connections, by title.
const ON_CONNECTIONS_IN_MORE: [&str; 2] = ["Profiles", "Find an agent"];

/// What holds for every agent and stands on the tab Workers & access, in view (the tab has no fold), by title: what agents may do in Cursio, the workers they may start, and what they are told.
const ON_WORKERS: [&str; 8] = ["Start note", "Agent tab names", "Agents control Cursio", "Workers", "Custom instructions", "Bring tab forward", "Workers open", "Close finished workers"];

/// What the items of the Agents page that stands are: the titles of the rows and blocks on the page itself, the labels of its cards, and for each fold its name and the titles inside it.
struct Laid {
    on_page: Vec<String>,
    cards: Vec<String>,
    folds: Vec<(&'static str, Vec<String>)>,
}

fn laid(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Laid {
    let titled = |item: &Item| match item {
        Item::Row(row) => Some(row.title.to_string()),
        Item::Block { label, .. } if !label.is_empty() => Some(label.to_string()),
        _ => None,
    };
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let mut out = Laid { on_page: Vec::new(), cards: Vec::new(), folds: Vec::new() };
            for item in &items {
                match item {
                    Item::Card { label, .. } => out.cards.push(label.to_string()),
                    Item::Advanced(group) => out.folds.push((group.id, group.items.iter().filter_map(titled).collect())),
                    other => out.on_page.extend(titled(other)),
                }
            }
            out
        })
    })
    .expect("the window is open")
}

/// How many times a title stands on the page and in its folds.
fn times(seen: &Laid, title: &str) -> usize {
    seen.on_page.iter().filter(|one| one.as_str() == title).count() + seen.folds.iter().flat_map(|(_, inside)| inside).filter(|one| one.as_str() == title).count()
}

/// The tab Connections, drawn: the line back to the list, pressed from the card of an agent (the window opens on it, and then nothing is done).
fn everyone(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    back_to_the_list(cx, handle)
}

/// The tab that a person presses on the row of tabs, drawn: the agent that was selected stays selected.
fn on_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, tab: Tab) -> Drawn {
    click(cx, handle, &format!("agents-tab-{}", tab.word()));
    drawn(cx, handle)
}

#[gpui_kit::test]
fn what_holds_for_every_agent_stands_once_on_its_tab_and_on_no_agents_card(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-every", &[]);
    everyone(cx, handle);
    assert!(cx.update(|cx| view.read(cx).agent_page_for_all()), "the first tab is the list of the agents");
    let seen = laid(cx, handle, &view);
    for title in ON_CONNECTIONS {
        assert_eq!(times(&seen, title), 1, "{title} is on the tab Connections, once: {:?} {:?}", seen.on_page, seen.folds);
        assert!(seen.on_page.iter().any(|one| one == title), "{title} is on the tab itself and not behind its fold: {:?}", seen.folds);
    }
    for title in ON_CONNECTIONS_IN_MORE {
        assert_eq!(times(&seen, title), 1, "{title} is on the tab Connections, once: {:?} {:?}", seen.on_page, seen.folds);
        assert!(seen.folds.iter().any(|(id, inside)| *id == ADVANCED_AGENTS && inside.iter().any(|one| one == title)), "{title} is behind the fold: {:?}", seen.folds);
    }
    for title in ON_WORKERS {
        assert_eq!(times(&seen, title), 0, "{title} is not on the tab Connections: {:?} {:?}", seen.on_page, seen.folds);
    }
    assert!(seen.folds.iter().any(|(id, _)| *id == ADVANCED_AGENTS), "the fold of what no agent owns is on the tab Connections: {:?}", seen.folds);
    // The tab Workers & access has what agents may do and are told, in view, once, and no fold.
    on_tab(cx, handle, Tab::Workers);
    let seen = laid(cx, handle, &view);
    for title in ON_WORKERS {
        assert_eq!(times(&seen, title), 1, "{title} is on the tab Workers & access, once: {:?} {:?}", seen.on_page, seen.folds);
        assert!(seen.on_page.iter().any(|one| one == title), "{title} is in view on the tab, not behind a fold: {:?}", seen.folds);
    }
    for title in ON_CONNECTIONS.into_iter().chain(ON_CONNECTIONS_IN_MORE) {
        assert_eq!(times(&seen, title), 0, "{title} is not on the tab Workers & access: {:?} {:?}", seen.on_page, seen.folds);
    }
    assert!(seen.folds.is_empty(), "no fold holds a row of this tab: {:?}", seen.folds);
    // The tab Thread holds none of these either.
    on_tab(cx, handle, Tab::Thread);
    let seen = laid(cx, handle, &view);
    for title in ON_CONNECTIONS.into_iter().chain(ON_CONNECTIONS_IN_MORE).chain(ON_WORKERS) {
        assert_eq!(times(&seen, title), 0, "{title} is not on the tab Thread: {:?} {:?}", seen.on_page, seen.folds);
    }
    // The card of each agent has none of them, and none of the cards of the tabs.
    for agent in Agent::all() {
        pick(cx, handle, agent.spec().key);
        let seen = laid(cx, handle, &view);
        for title in ON_CONNECTIONS.into_iter().chain(ON_CONNECTIONS_IN_MORE).chain(ON_WORKERS) {
            assert_eq!(times(&seen, title), 0, "{title} is not on the card of {}: {:?} {:?}", agent.title(), seen.on_page, seen.folds);
        }
        assert!(!seen.cards.iter().any(|label| label == "Per agent"), "the card of what each agent does is on the tab Workers & access, not on the card of {}: {:?}", agent.title(), seen.cards);
        assert!(!cx.update(|cx| view.read(cx).agent_page_for_all()), "{} has a card of its own", agent.title());
    }
}

#[gpui_kit::test]
fn the_page_of_one_agent_has_six_rows_of_its_own_at_the_most_and_the_rest_behind_one_shut_fold(cx: &mut TestAppContext) {
    for (name, states) in [("agents-once-six-ready", Vec::<(&str, State)>::new()), ("agents-once-six-mixed", vec![("codex", State::NeedsSignIn), ("devin", State::NotFound)])] {
        let (_guard, handle, view, _home) = the_page(cx, name, &states);
        for agent in Agent::all() {
            pick(cx, handle, agent.spec().key);
            let rows = cx.update(|cx| view.read(cx).agent_page_rows_own());
            assert!(rows <= 6, "{name}: the page of {} has {rows} rows of its own, six at the most", agent.title());
            let seen = laid(cx, handle, &view);
            let fold = seen.folds.iter().find(|(id, _)| *id == ADVANCED_AGENT);
            // An agent that is not here has a page of its head, the line that gets it and its foot: nothing of its own to keep behind a fold.
            if states.iter().any(|(key, state)| *key == agent.spec().key && matches!(state, State::NotFound)) {
                assert!(fold.is_none(), "{name}: the page of {}, which is not here, has no fold: {:?}", agent.title(), seen.folds);
                continue;
            }
            let (_, inside) = fold.unwrap_or_else(|| panic!("{name}: the page of {} has its own fold More: {:?}", agent.title(), seen.folds));
            assert!(!inside.is_empty(), "{name}: the fold of {} holds what is rarely changed", agent.title());
            assert!(!seen.folds.iter().any(|(id, _)| *id == ADVANCED_AGENTS), "{name}: the fold of what no agent owns is not on the page of {}", agent.title());
            assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT)), "{name}: the fold of {} is shut when the page opens", agent.title());
        }
    }
}

#[gpui_kit::test]
fn the_fold_of_an_agent_shuts_again_when_another_agent_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-fold-shuts", &[]);
    pick(cx, handle, "claude");
    scrolled_to(cx, handle, &view, "settings-advanced-agent");
    click(cx, handle, "settings-advanced-agent");
    drawn(cx, handle);
    assert!(cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT)), "a press opens it");
    pick(cx, handle, "codex");
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT)), "the fold of the next agent is shut");
}

#[gpui_kit::test]
fn a_search_finds_a_row_that_is_for_every_agent_on_its_tab_from_the_card_of_one_and_the_agent_stays_selected(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-search-all", &[]);
    pick(cx, handle, "codex");
    assert!(!cx.update(|cx| view.read(cx).agent_page_for_all()));
    // The doors that name a row of the page (the search, the palette's commands that change one setting) take the person to the tab that has it: the selection is not lost on the way.
    for (title, tab) in [("Workers open", Tab::Workers), ("Custom instructions", Tab::Workers), ("Default agent", Tab::Connections), ("Send with", Tab::Thread)] {
        pick(cx, handle, "codex");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_for_row(title, window, cx))).unwrap();
        assert_eq!(cx.update(|cx| view.read(cx).agent_page_selected()), (Some(Agent::Codex.id()), tab), "{title}: its tab stands, and Codex stays selected");
    }
}

#[gpui_kit::test]
fn a_search_for_a_setting_of_one_agent_goes_to_the_agent_that_was_shown_last_with_its_fold_open(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-search-one", &[]);
    // The five groups of More are frames of one agent's page, behind its fold: a search that goes to one of them takes the page of the agent that was shown last and opens the fold.
    for label in ["How Cursio uses it", "What it has", "Allowed", "Files", "Program and models"] {
        pick(cx, handle, "codex");
        everyone(cx, handle);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_for_row(label, window, cx))).unwrap();
        let (picked, _) = cx.update(|cx| view.read(cx).agent_page_picked());
        assert_eq!(picked, Some(Agent::Codex.id()), "{label}: the agent that was shown last");
        assert!(cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT)), "{label}: its fold is open where the frame is behind it");
    }
    // A frame that is not behind the fold is on the page and the fold stays as it is.
    pick(cx, handle, "claude");
    everyone(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_for_row("How it starts", window, cx))).unwrap();
    let (picked, _) = cx.update(|cx| view.read(cx).agent_page_picked());
    assert_eq!(picked, Some(Agent::Claude.id()));
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT)), "How it starts is above the fold");
}

#[gpui_kit::test]
fn the_default_agent_is_one_choice_for_every_agent_and_no_button_on_an_agents_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-default", &[]);
    let (picks, _listening) = listen(cx, &view);
    let boxes = everyone(cx, handle);
    assert!(boxes.has("select-agents-default"), "{:?}", boxes.0.keys().filter(|name| name.contains("default")).collect::<Vec<_>>());
    for agent in Agent::all() {
        let boxes = pick(cx, handle, agent.spec().key);
        assert!(!boxes.has("agent-page-default") && !boxes.has("agent-page-default-line") && !boxes.has("select-agents-default"), "{} has no default button", agent.title());
    }
    assert!(picks.borrow().is_empty(), "nothing was picked by looking");
}

#[gpui_kit::test]
fn the_page_for_every_agent_is_the_list_of_the_agents_with_the_card_of_what_holds_for_all_of_them_in_a_wide_window_and_in_a_narrow_one(cx: &mut TestAppContext) {
    // Mended to the new fact (the calm list): the row of marks that began with the page for every agent is the list, which IS the page for every agent: its lines come first and the card of what
    // holds for all of them is under it; an agent's page is behind a press on its line. DELETED (rule 8, a pin of look): that the first mark of the row stood before the second along one line.
    let (_guard, handle, view, _home) = the_page(cx, "agents-once-list", &[]);
    let boxes = everyone(cx, handle);
    assert!(boxes.has("agent-page-list") && boxes.has("agent-page-row-claude") && !boxes.has("agent-page-back"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page")).collect::<Vec<_>>());
    assert!(boxes.at("agent-page-list").y < boxes.at("select-agents-default").y, "the list comes first, the card of what holds for all of them under it");
    let boxes = narrow(cx, handle, 560.0, 900.0);
    assert!(boxes.has("agent-page-list") && boxes.has("agent-page-row-claude"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page")).collect::<Vec<_>>());
    assert!(boxes.at("agent-page-row-claude").y >= boxes.at("agent-page-list").y, "the line of an agent is in the list");
    let _ = view;
}

#[gpui_kit::test]
fn the_fold_of_an_agent_opens_by_itself_where_a_row_in_it_is_set_and_stays_shut_for_the_agents_that_have_nothing_set(cx: &mut TestAppContext) {
    // What a person set is never behind a line they have to find: a program of its own for Codex, a model for the small jobs of Claude and a model that Grok leaves out of its list each open the fold of
    // THAT agent's page, and the agents that have none of these have it shut, as every page begins.
    let config = Config::parse("[agent_program]\ncodex = \"codex --profile mine\"\n[small_job_model]\nclaude = \"some-model\"\n[model_hidden]\ngrok = [\"old-model\"]\n").expect("a file");
    let (_guard, handle, view, _home) = the_page_with(cx, "agents-once-fold-set", &[], config);
    let open = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENT));
    for (key, opens) in [("claude", true), ("codex", true), ("cursor", false), ("grok", true), ("opencode", false), ("gemini", false)] {
        pick(cx, handle, key);
        assert_eq!(open(cx), opens, "{key}: the fold of its page is open where a row in it is set, and shut where none is");
    }
}
