//! The plan of the first menu's tab row as data, with no window: which tabs there are for a list of agents, what each lists for a query, which rows the menu keeps
//! under the tab row, and which models go along with a switch. Every agent of `chat_options::fixtures` is the Thread's own agent in turn, with two other ready agents,
//! with one, and with none that told its models.

use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::collections::{BTreeMap, BTreeSet};

mod light_tests;
mod provider_tests;

fn agent(id: &str, name: &str, word: &str, in_use: bool) -> AgentRow {
    AgentRow { id: id.into(), name: name.into(), word: word.into(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

fn list(rows: Vec<AgentRow>, current: &str) -> AgentList {
    AgentList { rows, current: current.into(), ..AgentList::default() }
}

/// The names of the tabs, from the left: `*` for the star, the agents' names, the one in use marked by `!`, and `+` for what the tabs have no place for.
fn told(tabs: &Tabs) -> Vec<String> {
    tabs.items
        .iter()
        .map(|tab| match tab {
            Tab::Star => "*".to_string(),
            Tab::Agent(who) if who.own => format!("!{}", who.name),
            Tab::Agent(who) => who.name.clone(),
            Tab::More => "+".to_string(),
        })
        .collect()
}

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

/// What the window saw, and what is starred, for the plan of a list.
#[derive(Default)]
struct World {
    seen: BTreeMap<&'static str, Vec<(String, String)>>,
    stars: BTreeMap<&'static str, Vec<String>>,
    /// The agents whose list is from an earlier run, with how long ago it was seen.
    ago: BTreeMap<&'static str, String>,
    /// The agents whose models are being read now.
    reading: BTreeSet<&'static str>,
    /// The agents whose read gave no list, with the words that say why.
    failed: BTreeMap<&'static str, String>,
    /// How many models the own agent listed and how many the window was told, where the list was cut (`ChatLog::models_cut`).
    cut: Option<(usize, usize)>,
}

impl World {
    fn lists(mut self, agent: &str, models: &[(&str, &str)]) -> World {
        self.seen.insert(key_of(agent), models.iter().map(|(value, title)| (value.to_string(), title.to_string())).collect());
        self
    }

    fn stars(mut self, agent: &str, values: &[&str]) -> World {
        self.stars.insert(key_of(agent), values.iter().map(|value| value.to_string()).collect());
        self
    }

    /// The list of `agent` is from an earlier run, seen `ago`.
    fn seen_before(mut self, agent: &str, ago: &str) -> World {
        self.ago.insert(key_of(agent), ago.to_string());
        self
    }

    /// The models of `agent` are being read.
    fn reads(mut self, agent: &str) -> World {
        self.reading.insert(key_of(agent));
        self
    }

    /// The read of the models of `agent` gave no list, for the reason that `why` says.
    fn fails(mut self, agent: &str, why: &str) -> World {
        self.failed.insert(key_of(agent), why.to_string());
        self
    }

    /// The list of the own agent was cut to what a window takes: the agent listed `offered` models and the window has `held` of them.
    fn cut(mut self, offered: usize, held: usize) -> World {
        self.cut = Some((offered, held));
        self
    }

    fn entries(&self, tabs: &Tabs, at: usize, query: &str, own: &ModelControl) -> Vec<Entry> {
        let seen = |key: &str| self.seen.get(key).cloned().unwrap_or_default();
        let starred = |key: &str| self.stars.get(key).cloned().unwrap_or_default();
        let when = |key: &str| self.ago.get(key).cloned();
        let read = |key: &str, _name: &str| match (self.reading.contains(key), self.failed.get(key)) {
            (true, _) => Told::Reading,
            (false, Some(why)) => Told::Failed(why.clone()),
            (false, None) => Told::Quiet,
        };
        entries(tabs, at, query, &Facts { own, seen: &seen, starred: &starred, when: &when, read: &read, cut: self.cut })
    }
}

/// A line of a tab as one word: the model's title, `[group]`, `continue:Name`, `nolist`, `<none>` or `"quiet"`; a model of another agent than the tab's is
/// told as `Agent/title`.
fn words(lines: &[Entry], with_agent: bool) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Entry::Group(name) => format!("[{name}]"),
            Entry::Model(pick) if with_agent => format!("{}/{}", pick.who.name, pick.title),
            Entry::Model(pick) => pick.title.clone(),
            Entry::Continue(who) => format!("continue:{}", who.name),
            Entry::Reading => "reading".to_string(),
            Entry::NoList(_) => "nolist".to_string(),
            Entry::Failed { words, .. } => format!("failed:{words}"),
            Entry::Door(door) => format!("door:{}", door.id()),
            Entry::Said { words, probe } => format!("{probe}:{words}"),
            Entry::Nothing => "<none>".to_string(),
            Entry::Quiet(words) => format!("\"{words}\""),
        })
        .collect()
}

fn model_of(who: &str, said: &serde_json::Value) -> ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.unwrap_or_else(|| panic!("{who} has a model to choose"))
}

/// The agents of the fixtures: the name its card has, and what it says of itself.
fn fixtures_agents() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        ("omp", fixtures::omp_non_reasoning()),
        ("omp", fixtures::omp_reasoning()),
        ("Claude Code", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("Cursor Agent", fixtures::cursor_select()),
        ("Cursor Agent", fixtures::cursor_boolean()),
        ("OpenCode", fixtures::opencode()),
        ("Pi", fixtures::pi()),
        ("dsh", fixtures::dsh()),
        ("Codex", fixtures::codex_new()),
        ("Gemini CLI", fixtures::gemini()),
    ]
}

/// The window's list of agents when `who` is in use and `others` are ready, with a card for each.
fn with_others(who: &str, others: &[&str]) -> AgentList {
    let mut rows = vec![agent(&crate::catalogue::slug(who), who, "", true)];
    rows.extend(others.iter().map(|name| agent(&crate::catalogue::slug(name), name, "", false)));
    list(rows, who)
}

#[test]
fn the_tabs_are_the_star_then_the_agent_in_use_then_the_other_ready_agents_in_the_order_of_the_list() {
    let agents = list(
        vec![
            agent("codex", "Codex", "", false),
            agent("claude-code", "Claude Code", "", true),
            agent("gemini-cli", "Gemini CLI", "Sign in", false),
            agent("cursor-agent", "Cursor Agent", "", false),
            agent("opencode", "OpenCode", "Failed", false),
        ],
        "Claude Code",
    );
    let tabs = tabs(&agents).expect("three agents are ready");
    assert_eq!(told(&tabs), ["*", "!Claude Code", "Codex", "Cursor Agent", "+"], "an agent that waits for a sign-in or failed has no tab: it is a row of the `+`");
    assert_eq!(tabs.own, 1, "the lit tab at first is the agent's own, after the star");
    let own = &tabs.items[tabs.own];
    assert!(matches!(own, Tab::Agent(who) if who.own && who.id == "claude-code" && who.key == Some(key_of("Claude Code"))));
}

#[test]
fn a_menu_with_nobody_to_switch_to_has_no_tab_row() {
    assert_eq!(tabs(&list(vec![agent("codex", "Codex", "", true)], "Codex")), None, "one agent is no row of tabs");
    let signed_out = list(vec![agent("codex", "Codex", "", true), agent("claude-code", "Claude Code", "Sign in", false)], "Codex");
    assert_eq!(tabs(&signed_out), None, "the only other agent waits for a sign-in");
    assert_eq!(tabs(&AgentList::default()), None, "no agent at all");
    let none_in_use = list(vec![agent("codex", "Codex", "", false), agent("claude-code", "Claude Code", "", false)], "");
    assert_eq!(tabs(&none_in_use), None, "the Thread is with nobody the list knows: nothing is lit");
}

#[test]
fn the_agent_of_the_thread_is_a_tab_wherever_the_list_has_it_and_whatever_its_word() {
    // An agent that was uninstalled under an open Thread is in use still: its row says `Not installed`, and its tab is the first of the agents.
    let gone = list(vec![agent("codex", "Codex", "", false), agent("claude-code", "Claude Code", "Not installed", true)], "Claude Code");
    assert_eq!(told(&tabs(&gone).unwrap()), ["*", "!Claude Code", "Codex", "+"]);
    // An agent that no row of the list is (a program of a person's own config): it is still the one the Thread is with, and has no card, so no list and no star.
    let own = list(vec![agent("codex", "Codex", "", false)], "My own agent");
    let tabs = tabs(&own).unwrap();
    assert_eq!(told(&tabs), ["*", "!My own agent", "Codex", "+"]);
    assert!(matches!(&tabs.items[1], Tab::Agent(who) if who.id.is_empty() && who.key.is_none()));
    assert_eq!(tabs.placeholder(3), "Search agents\u{2026}", "the `+` searches the agents it lists");
}

#[test]
fn the_placeholder_names_the_agent_whose_models_the_field_searches() {
    let tabs = tabs(&with_others("Codex", &["Claude Code"])).unwrap();
    assert_eq!(tabs.placeholder(0), "Search starred models\u{2026}");
    assert_eq!(tabs.placeholder(1), "Search Codex models\u{2026}");
    assert_eq!(tabs.placeholder(2), "Search Claude Code models\u{2026}");
}

#[test]
fn every_agent_of_the_fixtures_lists_in_its_own_tab_what_its_menu_of_models_always_listed() {
    for (who, said) in fixtures_agents() {
        let control = model_of(who, &said);
        let tabs = tabs(&with_others(who, &["Codex", "Gemini CLI"].map(|name| if name == who { "Pi" } else { name }))).expect(who);
        let lines = World::default().entries(&tabs, tabs.own, "", &control);
        let titles: Vec<String> = lines.iter().filter_map(|line| if let Entry::Model(pick) = line { Some(pick.title.clone()) } else { None }).collect();
        let rows: Vec<String> = control.rows.iter().map(|row| row.title.clone()).collect();
        assert_eq!(titles, rows, "{who}: every model, in the agent's order");
        // MENDED to the new fact: the tab listed Fast mode where the agent has one; it is a button of the fixed row under the list now, and no line of the tab.
        assert!(lines.iter().all(|line| matches!(line, Entry::Group(_) | Entry::Model(_) | Entry::Said { .. } | Entry::Quiet(_))), "{who}: the models and what is said of them, and nothing else: {lines:?}");
        assert!(lines.iter().filter_map(|line| if let Entry::Model(pick) = line { Some(pick) } else { None }).all(|pick| pick.who.own), "{who}: they are the Thread's own agent's");
        let current: Vec<&str> = lines.iter().filter_map(|line| if let Entry::Model(pick) = line { Some(pick) } else { None }).filter(|pick| pick.current).map(|pick| pick.value.as_str()).collect();
        let on: Vec<&str> = control.rows.iter().filter(|row| row.current).map(|row| row.value.as_str()).collect();
        assert_eq!(current, on, "{who}: the model that is on is the one that is ticked");
    }
}

#[test]
fn a_star_on_a_model_of_the_own_agent_puts_it_first_in_its_group_and_a_query_narrows_the_list() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    assert!(control.rows.len() >= 2, "the fixture has models to star");
    let last = control.rows.last().unwrap().clone();
    let tabs = tabs(&with_others("Claude Code", &["Codex"])).unwrap();
    let starred = World::default().stars("Claude Code", &[last.value.as_str()]).entries(&tabs, tabs.own, "", &control);
    let first_model = starred.iter().find_map(|line| if let Entry::Model(pick) = line { Some(pick) } else { None }).unwrap();
    assert_eq!(first_model.value, last.value, "the starred model stands first");
    let narrowed = World::default().entries(&tabs, tabs.own, &last.title.to_lowercase(), &control);
    assert!(words(&narrowed, false).contains(&last.title), "a query of the model's own name keeps it");
    assert_eq!(words(&World::default().entries(&tabs, tabs.own, "zzzz-no-model", &control), false), ["<none>"], "a query no model has says so");
}

#[test]
fn a_list_that_was_cut_to_what_a_window_takes_says_so_once_as_its_last_line_and_a_whole_list_says_nothing_of_it() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex"])).unwrap();
    let (whole, cut) = (World::default(), World::default().cut(1_234, 321));
    let said = |lines: &[Entry]| -> Vec<String> { words(lines, false).into_iter().filter(|line| line.starts_with("chat-model-cut:")).collect() };
    assert!(said(&whole.entries(&tabs, tabs.own, "", &control)).is_empty(), "a list that is whole says nothing of being cut");
    // A cut list says how many the agent offered and how many the menu has, once, and the line is the last of the list.
    let lines = cut.entries(&tabs, tabs.own, "", &control);
    let once = said(&lines);
    assert_eq!(once.len(), 1, "the cut is said once: {lines:?}");
    assert!(once[0].contains("1,234") && once[0].contains("321"), "it says how many were offered and how many there are in the menu: {once:?}");
    assert!(matches!(lines.last(), Some(Entry::Said { probe: "chat-model-cut", .. })), "and it is the last line of the list: {lines:?}");
    // A search that finds no model in a cut list says that the list is cut, and not only that no model matches; in a whole list it says only that.
    let nothing = cut.entries(&tabs, tabs.own, "zzzz-no-model", &control);
    assert!(nothing.contains(&Entry::Nothing) && said(&nothing).len() == 1, "a query that finds nothing in a cut list says the list is cut: {nothing:?}");
    assert!(said(&whole.entries(&tabs, tabs.own, "zzzz-no-model", &control)).is_empty(), "and in a whole list it does not");
    // A search that finds models keeps the line as the last of them: what it did not find may be in what was cut.
    let found = cut.entries(&tabs, tabs.own, &control.rows[0].title.to_lowercase(), &control);
    assert_eq!(said(&found).len(), 1, "a search that finds a model still says it, once: {found:?}");
}

/// A catalogue of `count` models with no groups, the one at `current` the model in use.
fn catalogue(count: usize, current: Option<usize>) -> Vec<chat_options::ModelRow> {
    (0..count)
        .map(|at| chat_options::ModelRow { value: format!("p/m{at:03}"), title: format!("Model {at:03}"), tip: None, thinks: false, group: String::new(), current: current == Some(at) })
        .collect()
}

fn models_of(lines: &[Entry]) -> Vec<&Pick> {
    lines.iter().filter_map(|line| if let Entry::Model(pick) = line { Some(pick) } else { None }).collect()
}

fn more_of(lines: &[Entry]) -> Vec<String> {
    words(lines, false).into_iter().filter(|line| line.starts_with("chat-model-more:")).collect()
}

#[test]
fn a_catalogue_of_hundreds_lists_the_first_rows_the_model_in_use_and_the_starred_and_says_how_many_it_left_out() {
    let most = model_search::MOST_DRAWN;
    let mut control = model_of("OpenCode", &fixtures::opencode());
    control.rows = catalogue(400, Some(333));
    let tabs = tabs(&with_others("OpenCode", &["Codex"])).unwrap();
    let lines = World::default().stars("OpenCode", &["p/m399"]).entries(&tabs, tabs.own, "", &control);
    let models = models_of(&lines);
    assert_eq!(models.len(), most + 1, "the first rows (the starred one among them, as it stands first) and the model in use");
    assert_eq!(models[0].value, "p/m399", "a star puts a model first, and the cap keeps what stands first");
    assert!(models.last().is_some_and(|pick| pick.value == "p/m333" && pick.current), "the model in use is in the list wherever it stood");
    let said = more_of(&lines);
    assert_eq!(said.len(), 1, "the cap is said once: {lines:?}");
    assert!(said[0].contains(&(400 - most - 1).to_string()), "it says how many were left out: {said:?}");
    assert!(matches!(lines.last(), Some(Entry::Said { probe: "chat-model-more", .. })), "and it is the last line of the list");
    // What is typed is looked for in all of them, not in the rows that are drawn.
    let found = World::default().entries(&tabs, tabs.own, "m350", &control);
    assert_eq!(models_of(&found).iter().map(|pick| pick.value.as_str()).collect::<Vec<_>>(), ["p/m350"], "a model past the rows that are drawn is found: {found:?}");
    assert!(more_of(&found).is_empty(), "a search that leaves few rows says nothing of the cap");
    // A catalogue that is no more than the most is drawn whole, and says nothing.
    control.rows = catalogue(most, Some(7));
    let whole = World::default().entries(&tabs, tabs.own, "", &control);
    assert_eq!((models_of(&whole).len(), more_of(&whole).len()), (most, 0));
}

#[test]
fn the_tab_of_another_agent_that_listed_hundreds_has_the_cap_too_and_its_starred_models_stand_first_in_it() {
    let most = model_search::MOST_DRAWN;
    let listed: Vec<(String, String)> = (0..300).map(|at| (format!("p/m{at:03}"), format!("Model {at:03}"))).collect();
    let pairs: Vec<(&str, &str)> = listed.iter().map(|(value, title)| (value.as_str(), title.as_str())).collect();
    let mut control = model_of("OpenCode", &fixtures::opencode());
    control.rows = catalogue(5, Some(0));
    let tabs = tabs(&with_others("OpenCode", &["Codex"])).unwrap();
    let at = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == "Codex")).expect("a tab for Codex");
    let lines = World::default().lists("Codex", &pairs).stars("Codex", &["p/m250"]).entries(&tabs, at, "", &control);
    let models = models_of(&lines);
    assert_eq!(models.len(), most);
    assert_eq!(models[0].value, "p/m250", "the starred one stands first, so it is among the rows that are drawn");
    let said = more_of(&lines);
    assert!(said.len() == 1 && said[0].contains(&(300 - most).to_string()), "{said:?}");
}

#[test]
fn a_tab_of_an_agent_that_told_no_models_has_one_row_that_goes_on_with_it_for_every_fixture() {
    for (who, said) in fixtures_agents() {
        let control = model_of(who, &said);
        let others: Vec<&str> = ["Codex", "Gemini CLI", "Pi"].into_iter().filter(|name| *name != who).take(2).collect();
        let tabs = tabs(&with_others(who, &others)).expect(who);
        for at in 0..tabs.items.len() {
            if let Tab::Agent(other) = &tabs.items[at]
                && !other.own
            {
                let lines = World::default().entries(&tabs, at, "", &control);
                // MENDED to the new fact (his A986f, «дсх чет не подгружает модели»): the pin said that the tab of an agent that told nothing is the one row alone. A field over one row read as models
                // that had not loaded, so the row now stands under a quiet line that says why, and the tab has no field (`model_tab_no_list` pins the rest). Still no list is made up.
                // MENDED again (his A1013d, `pack_cards_text_walls_1119`): the line no longer begins with the agent's name, which the tab and the row under it say already, so it is the same for every agent.
                // MENDED (the owner's A1196: the sentence is «Models appear when a Thread opens.»): the pin asks the code for the sentence and no longer writes it out, a word being a pin of LOOK.
                // MENDED (b4748): where the card names the command that would list the agent's models (`menu_notes`) the line says that Cursio has not run it (`no_list_words_of`).
                let said = Entry::NoList(no_list_words_of(other));
                assert_eq!(lines, [said, Entry::Continue(other.clone())], "{who}: {} has told nothing, so no list is made up for it", other.name);
                assert!(!shows_field(&lines), "{who}: {} has nothing to search", other.name);
                // The query changes nothing there: the row is not a model.
                assert_eq!(World::default().entries(&tabs, at, "gpt", &control), lines);
            }
        }
    }
}

#[test]
fn a_tab_of_an_agent_that_listed_models_in_this_run_has_them_with_the_starred_first_and_a_search() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let world = World::default().lists("Codex", &[("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini"), ("o3", "o3")]).stars("Codex", &["o3"]);
    let at = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == "Codex")).unwrap();
    assert_eq!(words(&world.entries(&tabs, at, "", &control), false), ["o3", "GPT-5", "GPT-5 mini"], "the starred model first, the others as the agent gave them");
    assert_eq!(words(&world.entries(&tabs, at, "mini", &control), false), ["GPT-5 mini"]);
    assert_eq!(words(&world.entries(&tabs, at, "zzz", &control), false), ["<none>"]);
    let pick = match &world.entries(&tabs, at, "mini", &control)[0] {
        Entry::Model(pick) => pick.clone(),
        other => panic!("{other:?}"),
    };
    assert!(!pick.current && !pick.who.own && pick.who.id == "codex", "a model of another agent is never the one that is on");
    let gemini = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == "Gemini CLI")).unwrap();
    // MENDED to the new fact (his A986f): the agent that told nothing next to it still has no list, and its row now stands under the line that says why.
    assert!(matches!(world.entries(&tabs, gemini, "", &control).as_slice(), [Entry::NoList(_), Entry::Continue(_)]), "the agent that told nothing next to it still has none");
}

#[test]
fn the_star_tab_lists_the_starred_models_of_every_agent_whose_list_is_known_and_no_stale_one() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let own_value = control.rows[0].value.clone();
    let own_title = control.rows[0].title.clone();
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let nothing = World::default();
    assert_eq!(words(&nothing.entries(&tabs, 0, "", &control), true), [format!("\"{NO_STARS}\"")], "nothing starred: one quiet line says what to do");
    assert_eq!(words(&nothing.entries(&tabs, 0, "x", &control), true), ["<none>"], "and a query over nothing says no model matches");
    let world = World::default()
        .lists("Codex", &[("gpt-5", "GPT-5"), ("o3", "o3")])
        .stars("Codex", &["o3", "gone-from-the-list", "gpt-5"])
        .stars("Claude Code", &[own_value.as_str()])
        // Gemini told no models in this run: its star is in the config and shows when it lists.
        .stars("Gemini CLI", &["auto"]);
    let lines = world.entries(&tabs, 0, "", &control);
    assert_eq!(
        words(&lines, true),
        [format!("Claude Code/{own_title}"), "Codex/o3".to_string(), "Codex/GPT-5".to_string()],
        "the Thread's own agent first, then the others in the order of the tabs, each agent's stars in the order they were starred; a stale star and an unknown list are left out"
    );
    assert!(matches!(&lines[0], Entry::Model(pick) if pick.who.own), "the own agent's starred model carries the own agent");
    assert_eq!(words(&world.entries(&tabs, 0, "codex", &control), true), ["Codex/o3", "Codex/GPT-5"], "the agent's name is searched, so a word of it finds its stars");
    assert_eq!(words(&world.entries(&tabs, 0, "o3", &control), true), ["Codex/o3"]);
}

#[test]
fn the_rows_under_the_tab_row_are_the_rows_of_the_menu_without_the_model_for_every_fixture() {
    for (who, said) in fixtures_agents() {
        let control = model_of(who, &said);
        let all = model_menu::rows(&control);
        assert_eq!(rows_for(&control, false), all, "{who}: with no tab row the rows are the rows");
        // MENDED to the new fact (his A937d, why does omp have two places to choose the model): the pin here said that omp's row stays as the door to its window of models, beside the tab's list.
        // It does not: no agent's menu with the tab row has the row `Model`, omp's included, and omp's window is reached by `omp settings`.
        let without = rows_for(&control, true);
        assert!(without.iter().all(|row| row.part != Part::Model), "{who}: the models are the tab's list, for omp too");
        let kept: Vec<_> = all.into_iter().filter(|row| row.part != Part::Model).collect();
        assert_eq!(without, kept, "{who}: nothing else moves or goes");
    }
}

#[test]
fn an_agent_with_one_ready_agent_or_none_listed_is_the_menu_it_was() {
    for (who, said) in fixtures_agents() {
        let control = model_of(who, &said);
        // Nobody else is ready: no tab row, whatever the lists say.
        let alone = list(vec![agent(&crate::catalogue::slug(who), who, "", true)], who);
        assert_eq!(tabs(&alone), None, "{who}");
        assert_eq!(rows_for(&control, tabs(&alone).is_some()), model_menu::rows(&control), "{who}");
    }
}

#[test]
fn a_model_goes_along_only_where_the_card_starts_with_one_and_the_list_gave_it() {
    assert!(carries(true, Some(true)));
    assert!(!carries(true, Some(false)), "a model the agent no longer lists is not put on the line: it would end the new Thread");
    assert!(!carries(true, None), "no list was seen: no claim is made");
    assert!(!carries(false, Some(true)), "a card with no flag for a model starts at the agent's own default");
    // The cards: the model's flag and the pick are both named for the agents whose `--help` has them, and a card that names none is never carried to.
    let takes = |name: &str| {
        let spec = crate::vendors::by_name(name).unwrap().spec();
        spec.terminal_picks.model && spec.terminal_model_flag.is_some()
    };
    assert!(!takes("dsh"), "dsh has no flag for a model");
}

#[test]
fn the_list_is_as_tall_as_the_own_agent_lists_between_the_least_and_the_most_and_the_head_counts_it() {
    let mut seen = std::collections::BTreeSet::new();
    for (who, said) in fixtures_agents() {
        let own = model_of(who, &said);
        let lines = own_lines(&own);
        let rows = list_rows(&own);
        assert!((LEAST_ROWS..=LIST_ROWS).contains(&rows), "{who}: {rows} rows of {lines} lines");
        assert_eq!(rows, lines.clamp(LEAST_ROWS, LIST_ROWS), "{who}");
        // The head is the row of tabs, a hairline, the field's well and the rows with their gaps: a row more is one pitch taller.
        assert_eq!(head_height(rows + 1) - head_height(rows), ROW_PITCH, "{who}: a row more is a pitch taller");
        seen.insert(rows);
    }
    assert!(seen.len() >= 2, "the fixtures have lists of more than one length: {seen:?}");
    assert_eq!(head_height(LEAST_ROWS), TAB_BOX + 1.0 + WELL + LEAST_ROWS as f32 * ROW_PITCH - 2.0);
}

/// His A1283a («why is the block cut off, when there are more models there»: the tab of another agent that lists more than the Thread's own agent showed three rows with blank room under them and a
/// scroll bar for the rest): the list of a tab is as tall as the models it lists, up to `GROW_ROWS`, whatever the Thread's own agent lists, and every model is a row that Down walks to, in order.
#[test]
fn a_tab_that_lists_more_than_the_own_agent_is_as_tall_as_its_models_and_every_model_is_a_row_that_down_reaches() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let own_rows = list_rows(&control);
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let at = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == "Codex")).unwrap();
    for count in [2, own_rows, own_rows + 1, 9, 14, 40] {
        let models: Vec<(String, String)> = (1..=count).map(|n| (format!("m-{n:02}"), format!("Model {n:02}"))).collect();
        let listed: Vec<(&str, &str)> = models.iter().map(|(value, title)| (value.as_str(), title.as_str())).collect();
        let plan = World::default().lists("Codex", &listed).entries(&tabs, at, "", &control);
        let rows: Vec<usize> = plan.iter().enumerate().filter(|(_, entry)| entry.is_row()).map(|(ix, _)| ix).collect();
        assert_eq!(rows.len(), count, "{count} models: every one is a row of the list");
        let shown = rows_shown(plan.len(), shows_field(&plan), GROW_ROWS);
        assert_eq!(shown, count.clamp(LEAST_ROWS, GROW_ROWS), "{count} models: as tall as they are, between the least and the most");
        if count > own_rows {
            assert!(shown > own_rows || shown == GROW_ROWS.min(count), "{count} models: a tab that lists more than the own agent is taller than the own tab ({shown} against {own_rows})");
        }
        // The rows that are not in sight are reached by scrolling, and Down goes through every one of the rows, one at a time, and then out of the list.
        let mut walked = Vec::new();
        let mut lit = None;
        while let Next::Row(Some(ix)) = next_lit(&rows, lit, true) {
            walked.push(ix);
            lit = Some(ix);
        }
        assert_eq!(walked, rows, "{count} models: Down walks to each of them in order");
        assert_eq!(next_lit(&rows, lit, true), Next::Out(1), "{count} models: past the last row the walk is the menu's");
        // Up goes back through all of them, and from the first it is the field.
        let mut back = Vec::new();
        while let Next::Row(Some(ix)) = next_lit(&rows, lit, false) {
            back.push(ix);
            lit = Some(ix);
        }
        assert_eq!(back.len() + 1, count, "{count} models: Up goes back through the others");
        assert_eq!(next_lit(&rows, lit, false), Next::Row(None), "{count} models: up from the first row is the field");
    }
    // The tab of the own agent is held to the least and the most that it always was; the others are as tall as their models, up to the most that a menu grows to.
    assert_eq!(rows_shown(40, true, own_rows), own_rows, "a menu that was not planned for more keeps the rows of the own tab");
    assert_eq!(rows_shown(0, false, GROW_ROWS), 1, "a tab with no field is one row at the least");
    // The tab of another agent may grow past the rows that the own tab is held to.
    const { assert!(GROW_ROWS > LIST_ROWS) };
}

#[test]
fn a_menu_with_the_row_of_tabs_is_planned_taller_than_the_old_menu_by_about_the_head_and_never_shorter() {
    use crate::chat_ui::newroom::menus;
    for (who, said) in fixtures_agents() {
        let own = model_of(who, &said);
        let old = menus::first(&own, 0, true);
        let tabbed = menus::first_tabbed(&own, 0, list_rows(&own));
        // MENDED to the new fact (his A937d): the head stands in the place of the row `Model` for every agent, omp's too (the plan used to count that row for omp as its door to a window), with its hairline under it.
        let head = head_height(list_rows(&own));
        assert!(tabbed > old - 2.0 * crate::controls::MENU_ROW, "{who}: the head's plan is not left out: {tabbed} against {old}");
        assert!(tabbed >= head, "{who}: the plan has the whole head in it: {tabbed} against {head}");
    }
}

#[test]
fn a_wish_opens_the_menu_at_the_first_draw_and_holds_it_until_it_is_shut() {
    let at = Instant::now();
    assert_eq!(Wish::Idle.at_draw(at, false), (Wish::Idle, false), "no wish, no menu");
    assert_eq!(Wish::Asked(at).at_draw(at, false), (Wish::Open, true), "the first draw of the chip lets the menu open");
    assert_eq!(Wish::Open.at_draw(at, false), (Wish::Open, false), "a menu that was let open is held, and is not let open again");
    assert!(Wish::Open.held() && !Wish::Idle.held() && !Wish::Asked(at).held(), "only an open one is held");
}

#[test]
fn a_wish_never_takes_the_keyboard_from_a_person_who_writes_and_runs_out() {
    let at = Instant::now();
    assert_eq!(Wish::Asked(at).at_draw(at, true), (Wish::Idle, false), "words in the field: the menu would take what is typed, so it does not open and the wish is gone");
    let late = at + WISH_FOR + Duration::from_secs(1);
    assert_eq!(Wish::Asked(at).at_draw(late, false), (Wish::Idle, false), "an old wish is not met much later by a menu that opens by itself");
    let in_time = at + WISH_FOR;
    assert_eq!(Wish::Asked(at).at_draw(in_time, false), (Wish::Open, true), "up to the end of the time it is still served");
}

// ---- the `+` tab and the lists that are kept (the owner's A871, A870)

/// The window's list of agents with Codex ready, Gemini CLI waiting for a sign-in and OpenCode failed, in a Thread that has said `said` or nothing.
fn with_waiting(said: bool) -> AgentList {
    let mut list = list(
        vec![agent("claude-code", "Claude Code", "", true), agent("codex", "Codex", "", false), agent("gemini-cli", "Gemini CLI", "Sign in", false), agent("opencode", "OpenCode", "Failed", false)],
        "Claude Code",
    );
    list.terminal = !said;
    list.carries = said;
    list
}

#[test]
fn the_plus_tab_lists_the_terminal_the_agents_that_are_not_ready_and_the_way_to_add_one_and_nothing_else() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let fresh = tabs(&with_waiting(false)).unwrap();
    let plus = fresh.items.len() - 1;
    assert!(matches!(fresh.items[plus], Tab::More), "the `+` is the last tab");
    assert_eq!(
        words(&World::default().entries(&fresh, plus, "", &control), false),
        ["door:terminal", "door:gemini-cli", "door:opencode", "door:add-an-agent"],
        "the Terminal where nothing was said, the agents that wait or failed in the order of the list, and the way to add one"
    );
    // Where something was said there is no Terminal (the head's `>_` is its way) and the quiet line says what a choice carries.
    let said = tabs(&with_waiting(true)).unwrap();
    let lines = words(&World::default().entries(&said, said.items.len() - 1, "", &control), false);
    assert_eq!(&lines[..3], ["door:gemini-cli", "door:opencode", "door:add-an-agent"]);
    assert!(lines[3].starts_with("agent-list-foot:"), "what a choice carries, once, at the foot: {lines:?}");
    // A word narrows the rows by their names, and then there is no foot.
    assert_eq!(words(&World::default().entries(&said, said.items.len() - 1, "gem", &control), false), ["door:gemini-cli"]);
    assert_eq!(words(&World::default().entries(&said, said.items.len() - 1, "zzz", &control), false), ["<none>"]);
    // Every one of them is a row that a press does something with, and the facts that are not rows are not.
    assert!(World::default().entries(&said, said.items.len() - 1, "", &control).iter().all(|line| line.is_row() == matches!(line, Entry::Door(_))));
}

#[test]
fn a_tab_of_another_agent_says_when_a_list_of_an_earlier_run_was_seen_and_says_nothing_of_a_list_of_this_run() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex"])).unwrap();
    let at = tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == "Codex")).unwrap();
    let kept = World::default().lists("Codex", &[("gpt-5", "GPT-5"), ("o3", "o3")]).seen_before("Codex", "3d ago");
    assert_eq!(words(&kept.entries(&tabs, at, "", &control), false), ["chat-model-dated:As Codex listed them 3d ago", "GPT-5", "o3"], "the models the agent listed, and when");
    assert_eq!(words(&kept.entries(&tabs, at, "o3", &control), false), ["chat-model-dated:As Codex listed them 3d ago", "o3"], "a word narrows the models, and the date stays");
    let fresh = World::default().lists("Codex", &[("gpt-5", "GPT-5")]);
    assert_eq!(words(&fresh.entries(&tabs, at, "", &control), false), ["GPT-5"], "a list of this run is as new as the run and carries no date");
    // MENDED to the new fact (his A986f): an agent that never listed has the row that goes on with it under the line that says why it has no list.
    assert_eq!(
        words(&World::default().entries(&tabs, at, "", &control), false),
        ["nolist", "continue:Codex"],
        "an agent that never listed has the one row that goes on with it"
    );
}

#[test]
fn an_agent_that_is_not_ready_has_no_tab_and_so_no_read_is_ever_asked_of_it() {
    let agents = list(vec![agent("claude-code", "Claude Code", "", true), agent("codex", "Codex", "Sign in", false), agent("gemini-cli", "Gemini CLI", "", false)], "Claude Code");
    let tabs = tabs(&agents).unwrap();
    assert_eq!(told(&tabs), ["*", "!Claude Code", "Gemini CLI", "+"], "an agent that waits for a sign-in is a row of the plus tab, and a tab is the only place that lights a read");
    assert_eq!(tabs.more.waiting.len(), 1);
}

fn position_of(tabs: &Tabs, name: &str) -> usize {
    tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == name)).unwrap_or_else(|| panic!("{name} has a tab"))
}

#[test]
fn a_tab_whose_models_are_being_read_says_so_and_keeps_the_row_that_goes_on_with_the_agent() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let (codex, gemini) = (position_of(&tabs, "Codex"), position_of(&tabs, "Gemini CLI"));
    let reading = World::default().reads("Codex");
    assert_eq!(words(&reading.entries(&tabs, codex, "", &control), false), ["reading", "continue:Codex"]);
    // The field waits: a word changes nothing while there is nothing to search.
    assert_eq!(reading.entries(&tabs, codex, "gpt", &control), reading.entries(&tabs, codex, "", &control));
    // The line is no row, so the one thing that a press does there is the row that goes on, and the arrows never rest on the line.
    let lines = reading.entries(&tabs, codex, "", &control);
    assert!(!lines[0].is_row() && lines[1].is_row(), "{lines:?}");
    // Another agent's tab has no part in it, and an agent whose read is not going on (never asked, failed, or ended with nothing) has only the row.
    // MENDED to the new fact (his A986f): the row of such an agent stands under the line that says it has no list, as `model_tab_no_list` pins; the line is no row, so the row is still the one place a press does something.
    assert_eq!(words(&reading.entries(&tabs, gemini, "", &control), false), ["nolist", "continue:Gemini CLI"]);
    assert_eq!(words(&World::default().entries(&tabs, codex, "", &control), false), ["nolist", "continue:Codex"]);
}

#[test]
fn a_tab_whose_read_failed_says_why_over_the_row_that_goes_on_and_has_no_field() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let (codex, gemini) = (position_of(&tabs, "Codex"), position_of(&tabs, "Gemini CLI"));
    let failed = World::default().fails("Codex", "Codex did not answer in 30 s");
    let lines = failed.entries(&tabs, codex, "", &control);
    assert_eq!(words(&lines, false), ["failed:Codex did not answer in 30 s", "continue:Codex"]);
    assert!(!lines[0].is_row() && lines[1].is_row(), "the line is no row; the one row goes on with the agent: {lines:?}");
    assert!(!shows_field(&lines), "a field over one row searches nothing");
    // The reason is of that agent's tab and no other's, and a list that is kept beats a failure that came after it (a Thread's list is never taken away by a read that went wrong).
    assert_eq!(words(&failed.entries(&tabs, gemini, "", &control), false), ["nolist", "continue:Gemini CLI"]);
    let kept = World::default().lists("Codex", &[("gpt-5", "GPT-5")]).fails("Codex", "Codex did not answer in 30 s");
    assert_eq!(words(&kept.entries(&tabs, codex, "", &control), false), ["GPT-5"]);
    // A read that is going on says so before it says anything of an earlier try.
    let again = World::default().fails("Codex", "Codex did not answer in 30 s").reads("Codex");
    assert_eq!(words(&again.entries(&tabs, codex, "", &control), false), ["reading", "continue:Codex"]);
}

#[test]
fn a_list_that_is_known_is_shown_at_once_while_it_is_asked_again_and_the_other_tabs_never_say_reading() {
    let control = model_of("Claude Code", &fixtures::claude_code());
    let tabs = tabs(&with_others("Claude Code", &["Codex", "Gemini CLI"])).unwrap();
    let codex = position_of(&tabs, "Codex");
    // A list that is a week old is on the screen and is asked again behind it: no line says so, the rows and the date are what a list of an earlier run has.
    let stale = World::default().lists("Codex", &[("gpt-5", "GPT-5")]).seen_before("Codex", "9d ago").reads("Codex");
    assert_eq!(words(&stale.entries(&tabs, codex, "", &control), false), ["chat-model-dated:As Codex listed them 9d ago", "GPT-5"]);
    // The Thread's own agent, the star and the plus tab are never the ones that wait for a read, whatever is asked.
    let all = World::default().reads("Claude Code").reads("Codex").reads("Gemini CLI");
    for at in [0, tabs.own, tabs.items.len() - 1] {
        assert!(!words(&all.entries(&tabs, at, "", &control), false).contains(&"reading".to_string()), "tab {at}");
    }
}

#[test]
fn a_tab_knows_the_line_that_starts_its_agent_and_the_thread_s_own_agent_that_is_no_row_has_none() {
    let mut codex = agent("codex", "Codex", "", false);
    codex.command = "codex-acp --flag".to_string();
    let with = list(vec![agent("claude-code", "Claude Code", "", true), codex], "Claude Code");
    let listed = tabs(&with).unwrap();
    let Tab::Agent(who) = &listed.items[position_of(&listed, "Codex")] else { panic!("an agent") };
    assert_eq!(who.command, "codex-acp --flag", "what the row says starts it");
    // The agent that a program of a person's own config names is no row of the list: it is the Thread's, and no read is asked of it.
    let own_not_listed = list(vec![agent("codex", "Codex", "", false), agent("gemini-cli", "Gemini CLI", "", false)], "Claude Code");
    let unlisted = tabs(&own_not_listed).unwrap();
    let Tab::Agent(own) = &unlisted.items[unlisted.own] else { panic!("an agent") };
    assert!(own.own && own.command.is_empty(), "{own:?}");
}

#[test]
fn the_ends_and_the_pages_of_a_tabs_list_stay_in_its_rows_and_stop_at_them() {
    // The plan has lines between the rows (a heading, a rule), so the places of the rows are not 0, 1, 2 and so on.
    let rows: Vec<usize> = (0..25).map(|n| n * 2 + 1).collect();
    assert_eq!(edge_lit(&rows, Some(rows[7]), "home"), Some(rows[0]));
    assert_eq!(edge_lit(&rows, Some(rows[7]), "end"), Some(rows[24]));
    assert_eq!(edge_lit(&rows, Some(rows[7]), "pagedown"), Some(rows[17]));
    assert_eq!(edge_lit(&rows, Some(rows[20]), "pagedown"), Some(rows[24]), "a page stops at the last row");
    assert_eq!(edge_lit(&rows, Some(rows[7]), "pageup"), Some(rows[0]), "and a page back at the first");
    assert_eq!(edge_lit(&rows, None, "end"), Some(rows[24]), "with nothing lit the end is still the last row");
    assert_eq!(edge_lit(&rows, None, "pagedown"), Some(rows[10]), "and a page counts from the first row");
    assert_eq!(edge_lit(&rows, Some(rows[7]), "up"), Some(rows[7]), "a key that is not an end or a page leaves the light where it is");
    assert_eq!(edge_lit(&[], None, "end"), None, "a list with no row has nowhere to go");
}
