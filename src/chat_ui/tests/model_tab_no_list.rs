//! The first menu's tab of another agent that has no list of models, as data with no window (the owner's A986f, «дсх чет не подгружает модели»): dsh, Gemini CLI and Grok cannot be
//! asked for their models with no Thread of them (`ModelList::None`), so until a Thread of theirs had listed some their tab was a field that searched nothing over the one row
//! `Continue with dsh`, and that read as models that did not load. The tab now says why in one quiet line, keeps the row, and has no field (`agent_tabs::shows_field`); a tab that has a
//! list, one that is being read, the star, the Thread's own agent's tab and the `+` keep the field they had.

use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::chat_ui::agent_tabs::{self, Entry, Facts, Tab, Tabs, Told};

fn ready(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// Claude Code is the Thread's agent; dsh, Codex and Gemini CLI are ready too.
fn tabs() -> Tabs {
    let rows = vec![ready("Claude Code", true), ready("dsh", false), ready("Codex", false), ready("Gemini CLI", false)];
    agent_tabs::tabs(&AgentList { rows, current: "Claude Code".into(), ..AgentList::default() }).expect("four agents are ready")
}

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

/// The place of an agent's tab in the row.
fn at(tabs: &Tabs, name: &str) -> usize {
    tabs.items.iter().position(|tab| matches!(tab, Tab::Agent(who) if who.name == name)).unwrap_or_else(|| panic!("{name} has a tab"))
}

/// What tab `at` lists for `query` where the window has `kept` models seen for some agents and is reading the models of the agents in `reading`; nothing is starred.
fn lines(tabs: &Tabs, at: usize, query: &str, kept: &[(&str, &[(&str, &str)])], reading: &[&str]) -> Vec<Entry> {
    let own = chat_options::footer("Claude Code", &fixtures::learned(&fixtures::claude_code())).model.expect("Claude Code has a model to choose");
    let seen = |key: &str| -> Vec<(String, String)> {
        kept.iter()
            .find(|(agent, _)| key_of(agent) == key)
            .map(|(_, models)| models.iter().map(|(value, title)| (value.to_string(), title.to_string())).collect())
            .unwrap_or_default()
    };
    let starred = |_: &str| -> Vec<String> { Vec::new() };
    let when = |_: &str| -> Option<String> { None };
    let read = |key: &str, _name: &str| if reading.iter().any(|agent| key_of(agent) == key) { Told::Reading } else { Told::Quiet };
    agent_tabs::entries(tabs, at, query, &Facts { own: &own, seen: &seen, starred: &starred, when: &when, read: &read, cut: None })
}

#[test]
fn a_tab_of_an_agent_with_no_list_says_why_in_one_quiet_line_keeps_its_row_and_has_no_field() {
    let tabs = tabs();
    for name in ["dsh", "Gemini CLI", "Codex"] {
        let tab = at(&tabs, name);
        let said = lines(&tabs, tab, "", &[], &[]);
        let Tab::Agent(who) = &tabs.items[tab] else { panic!("{name} is an agent's tab") };
        assert_eq!(
            said,
            // MENDED (his A1013d, `pack_cards_text_walls_1119`): the line does not say the agent's name again, so it is one line for a name of ten letters as for three.
            // MENDED (the owner's A1196: the sentence changed): the pin asks the code for the sentence and no longer writes it out, a word being a pin of LOOK.
            // MENDED (b4748): where the card names the command that would list the agent's models (`menu_notes`) the line says that Cursio has not run it: the line is `no_list_words_of` the tab's agent.
            [Entry::NoList(agent_tabs::no_list_words_of(who)), Entry::Continue(who.clone())],
            "{name}: nothing kept and nothing being read, so the one line that says why and the row that goes on with it"
        );
        assert!(!said[0].is_row() && said[1].is_row(), "{name}: the line is no row, so the arrows rest on the row alone: {said:?}");
        assert!(!agent_tabs::shows_field(&said), "{name}: there is nothing to search, so no field is drawn");
        // A word changes nothing there: the row is not a model.
        assert_eq!(lines(&tabs, tab, "gpt", &[], &[]), said, "{name}: a query over nothing");
    }
    let Tab::Agent(dsh) = &tabs.items[at(&tabs, "dsh")] else { panic!("dsh is an agent's tab") };
    assert_eq!(dsh.key, Some("dsh"), "the Who of the tab is the card of dsh: nothing kept is looked for under that key");
}

#[test]
fn the_field_stays_where_there_is_something_to_search() {
    let tabs = tabs();
    let (dsh, codex) = (at(&tabs, "dsh"), at(&tabs, "Codex"));
    // A list that a Thread of the agent told: the models are the list, and no line says there is none.
    let kept: &[(&str, &[(&str, &str)])] = &[("dsh", &[("m1", "Model 1"), ("m2", "Model 2")])];
    let list = lines(&tabs, dsh, "", kept, &[]);
    assert!(list.iter().all(|line| matches!(line, Entry::Model(_))) && list.len() == 2, "{list:?}");
    assert!(agent_tabs::shows_field(&list), "a list is searched");
    // A word that no model has: the field is where the word is mended.
    let none = lines(&tabs, dsh, "zzz", kept, &[]);
    assert_eq!(none, [Entry::Nothing]);
    assert!(agent_tabs::shows_field(&none), "the field that holds the word stays");
    // While the models are read the line says so, as before, with the field over it.
    let reading = lines(&tabs, codex, "", &[], &["Codex"]);
    assert!(matches!(reading.as_slice(), [Entry::Reading, Entry::Continue(_)]), "{reading:?}");
    assert!(agent_tabs::shows_field(&reading), "the field is drawn while the models are read");
    // The star, the Thread's own agent and the `+` are not the tab of an agent that has told nothing.
    for (place, what) in [(0, "the star"), (tabs.own, "the Thread's own agent's tab"), (tabs.items.len() - 1, "the `+`")] {
        let said = lines(&tabs, place, "", &[], &[]);
        assert!(!said.is_empty() && !said.iter().any(|line| matches!(line, Entry::NoList(_))), "{what}: {said:?}");
        assert!(agent_tabs::shows_field(&said), "{what} keeps its field");
    }
    assert!(agent_tabs::shows_field(&[]), "a tab with no lines draws the field it always had");
}

/// The row that goes on with the agent says its words in the language of the window, with the agent's name where the translation puts it: it is the same row of the translation as the
/// limit line's button of that name, beside which it was written as bare English (the name was put after the English words, and a Russian window read `Continue with Codex`).
#[test]
fn the_row_that_goes_on_with_the_agent_says_it_in_the_language_of_the_window() {
    let codex = crate::vendors::by_name("Codex").expect("Codex is a card");
    let name = codex.spec().display_name;
    let button = crate::chat_states::Action::ContinueWith(codex);
    let english = button.label().to_string();
    assert_eq!(agent_tabs::continue_words(name), english, "in English the row says what the button says");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    assert_ne!(button.label(), english, "the button has Russian words, so a row that is equal to it has them too");
    assert_eq!(agent_tabs::continue_words(name), button.label(), "one row of the translation serves both the button of the limit line and this row");
}
