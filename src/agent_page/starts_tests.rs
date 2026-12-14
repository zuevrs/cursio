//! The rows Model, Effort and Mode of the page of one agent as plain facts (`agent_page::starts`), made from the files of a home that a test made: what each menu offers, which
//! entry stands, where the value comes from, what a pick of it writes, and the words under the rows. No agent is run and no file of the person who runs the test is read.

use super::starts::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::agent_sheet::{Facts, Places};
use crate::config::{AgentStart, StartWord};
use crate::vendors::VendorId;
use crate::vendors::power::{Level, mode_row};

/// What the rows say for `vendor` in the home of a test, with what the person's table says and the models that a Thread of the agent listed (value and name).
fn rows_in(home: &TestHome, vendor: VendorId, table: Option<&AgentStart>, models: &[(&str, &str)]) -> Vec<Row> {
    let facts = Facts::read_in(vendor, &Places::under(vendor, home.home()), &home.project());
    let models: Vec<(String, String)> = models.iter().map(|(value, name)| (value.to_string(), name.to_string())).collect();
    let settings = facts.as_ref().map_or(&[][..], |facts| facts.settings.as_slice());
    let label = facts.as_ref().and_then(|facts| facts.file.as_ref()).map(|file| file.label.clone());
    let can_write = facts.as_ref().is_some_and(Facts::can_change);
    let unreadable = facts.as_ref().and_then(|facts| facts.file.as_ref()).and_then(|file| match &file.state {
        crate::agent_sheet::FileState::Unreadable(why) => Some(why.as_str()),
        _ => None,
    });
    rows(&Inputs { card: vendor, file: settings, label: label.as_deref(), can_write, unreadable, table, models: &models })
}

/// The reason that the file of the test says for itself when it cannot be read: the one the rows must carry, so that a chip that says `Unknown` says why.
fn why_unreadable(home: &TestHome, vendor: VendorId) -> String {
    let facts = Facts::read_in(vendor, &Places::under(vendor, home.home()), &home.project()).expect("the agent has a file");
    match facts.file.expect("the file is there").state {
        crate::agent_sheet::FileState::Unreadable(why) => why,
        other => panic!("the file should not be readable: {other:?}"),
    }
}

fn row(rows: &[Row], part: Part) -> &Row {
    rows.iter().find(|row| row.part == part).unwrap_or_else(|| panic!("a row for {part:?} in {:?}", rows.iter().map(|row| row.part).collect::<Vec<_>>()))
}

fn parts(rows: &[Row]) -> Vec<Part> {
    rows.iter().map(|row| row.part).collect()
}

fn values(control: &Control) -> Vec<Option<&str>> {
    control.choices.iter().map(|choice| choice.value.as_deref()).collect()
}

fn said(model: Option<&str>, effort: Option<&str>, mode: Option<&str>) -> AgentStart {
    AgentStart { model: model.map(str::to_string), effort: effort.map(str::to_string), mode: mode.map(str::to_string), tools: None, route: None, open_in: None, resume: None }
}

#[test]
fn an_agent_with_nothing_said_is_on_its_own_default_in_every_row() {
    for &vendor in crate::testkit::vendors::all() {
        if vendor == VendorId::Omp {
            continue;
        }
        let home = TestHome::new("starts-empty");
        let rows = rows_in(&home, vendor, None, &[]);
        assert_eq!(rows.first().map(|row| row.part), Some(Part::Model), "{vendor:?} has a Model row first");
        for control in rows.iter().flat_map(|row| &row.controls) {
            assert_eq!(control.choices[0], Choice { value: None, shown: "Default".to_string() }, "{vendor:?} {:?}: the first entry is the agent's own default", control.part);
            assert_eq!((control.lit, &control.source), (Some(0), &Source::OwnDefault), "{vendor:?} {:?}", control.part);
            assert_eq!(control.chip(), "Default");
        }
    }
}

#[test]
fn omp_has_no_row_because_its_settings_are_its_own_sheet() {
    let home = TestHome::new("starts-omp");
    assert!(rows_in(&home, VendorId::Omp, None, &[("x", "X")]).is_empty());
    assert!(rows_in(&home, VendorId::Omp, Some(&said(Some("x"), Some("high"), Some("plan"))), &[]).is_empty(), "a word in the table does not make a row for it");
    assert_eq!(note(VendorId::Omp, &[]), None);
}

#[test]
fn codexs_effort_and_mode_are_the_keys_of_its_file_that_the_page_writes() {
    let home = TestHome::new("starts-codex");
    home.write(".codex/config.toml", "model = \"gpt-5\"\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\nmodel_reasoning_effort = \"high\"\n");
    let rows = rows_in(&home, VendorId::Codex, None, &[]);
    assert_eq!(parts(&rows), [Part::Model, Part::Effort, Part::Mode]);
    let file = Source::SavedInFile("~/.codex/config.toml".to_string());

    let effort = &row(&rows, Part::Effort).controls[0];
    assert_eq!(effort.writes, Writes::File("effort"));
    assert_eq!(values(effort), [None, Some("minimal"), Some("low"), Some("medium"), Some("high"), Some("xhigh")], "only the words that Codex's card has seen are offered");
    assert_eq!((effort.chip(), &effort.source, effort.editable), ("High", &file, true));

    let mode = row(&rows, Part::Mode);
    let two: Vec<(Part, Writes, &str)> = mode.controls.iter().map(|control| (control.part, control.writes, control.chip())).collect();
    assert_eq!(two, [(Part::Approval, Writes::File("approval"), "On request"), (Part::Sandbox, Writes::File("sandbox"), "Project")], "the Mode of Codex is two menus");
    assert!(mode.controls.iter().all(|control| control.source == file && control.editable));

    // The model is not Codex's to save in its file: it is the table's, and where the table says none the file's word is what stands.
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!(model.writes, Writes::Table(StartWord::Model));
    assert_eq!((model.chip(), &model.source), ("gpt-5", &Source::FromFile("~/.codex/config.toml".to_string())));
}

#[test]
fn a_key_that_the_file_does_not_set_is_codexs_own_default_and_a_word_that_the_card_only_names_is_never_offered() {
    let home = TestHome::new("starts-codex-named");
    home.write(".codex/config.toml", "approval_policy = \"untrusted\"\nsandbox_mode = \"made-up\"\n");
    let rows = rows_in(&home, VendorId::Codex, None, &[]);
    let [approval, sandbox] = &row(&rows, Part::Mode).controls[..] else { panic!("two menus") };
    assert_eq!((approval.chip(), approval.lit), ("Untrusted", None), "the card names it, so it is shown and nothing is lit");
    assert!(!values(approval).contains(&Some("untrusted")), "and it is not offered: {:?}", values(approval));
    assert_eq!((sandbox.chip(), sandbox.lit), ("made-up", None), "a word that the card does not know is shown as the file spells it");
    let effort = &row(&rows, Part::Effort).controls[0];
    assert_eq!((effort.lit, &effort.source), (Some(0), &Source::OwnDefault), "no key, so Codex chooses");
}

#[test]
fn a_file_that_cannot_be_read_offers_no_key_of_it_and_does_not_say_the_agent_is_on_its_default() {
    let home = TestHome::new("starts-codex-broken");
    home.write(".codex/config.toml", "approval_policy = \n[[[\n");
    let rows = rows_in(&home, VendorId::Codex, None, &[]);
    // The reason is the file's own, the one its line above the rows says: an `Unknown` chip never stands without it.
    let why = why_unreadable(&home, VendorId::Codex);
    assert!(!why.is_empty());
    let unreadable = Source::Unreadable("~/.codex/config.toml".to_string(), why.clone());
    for control in row(&rows, Part::Effort).controls.iter().chain(&row(&rows, Part::Mode).controls) {
        assert!(!control.editable, "{:?} is only said", control.part);
        assert_eq!(control.source, unreadable, "{:?}", control.part);
        assert_eq!(control.chip(), "Unknown");
    }
    let model = &row(&rows, Part::Model).controls[0];
    assert!(model.editable, "the word that is given to a start is the table's, and the table is Cursio's own");
    assert_eq!(model.source, unreadable);
    assert_eq!(model.writes, Writes::Table(StartWord::Model));
}

#[test]
fn the_words_of_an_unreadable_file_carry_its_reason_after_a_colon_in_plain_letters() {
    let words = |why: &str| Source::Unreadable("~/.codex/config.toml".to_string(), why.to_string()).words("Codex");
    // The reason of the file line is a sentence ("Not valid TOML at line 2."); after the colon it is lower case with no full stop, and a name stays as it is spelled.
    let said = words("Not valid TOML at line 2.");
    assert!(said.contains("~/.codex/config.toml") && said.ends_with(": not valid TOML at line 2"), "{said}");
    assert!(words("Permission denied").ends_with(": permission denied"));
    assert!(words("JSON5 is not read").ends_with(": JSON5 is not read"));
    // A reason that is empty is not a colon with nothing after it.
    assert!(!words("").contains(':'));
}

#[test]
fn where_the_agents_folder_is_not_there_yet_a_key_of_its_file_is_said_and_not_offered() {
    let home = TestHome::new("starts-codex-none");
    let rows = rows_in(&home, VendorId::Codex, None, &[]);
    let effort = &row(&rows, Part::Effort).controls[0];
    assert_eq!((effort.editable, &effort.source, effort.lit), (false, &Source::OwnDefault, Some(0)), "nothing is made in a folder that is not there");
    assert!(row(&rows, Part::Model).controls[0].editable);
}

#[test]
fn a_word_of_the_table_is_what_stands_and_the_files_word_is_not_the_source() {
    let home = TestHome::new("starts-table");
    home.write(".codex/config.toml", "model = \"gpt-5\"\n");
    let table = said(Some("gpt-5-mini"), None, None);
    let rows = rows_in(&home, VendorId::Codex, Some(&table), &[("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini")]);
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!(values(model), [None, Some("gpt-5"), Some("gpt-5-mini")]);
    assert_eq!((model.lit, model.chip(), &model.source), (Some(2), "GPT-5 mini", &Source::SavedInTable));
    assert_eq!(model.hint, None, "the agent listed its models");
}

#[test]
fn the_word_of_the_file_for_a_listed_model_stands_by_the_name_the_agent_gave_it() {
    let home = TestHome::new("starts-listed");
    home.write(".codex/config.toml", "model = \"gpt-5\"\n");
    let rows = rows_in(&home, VendorId::Codex, None, &[("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini")]);
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!((model.lit, model.chip(), &model.source), (Some(1), "GPT-5", &Source::FromFile("~/.codex/config.toml".to_string())));
}

#[test]
fn a_model_that_is_set_and_not_listed_stays_in_the_menu_lit_so_that_it_can_be_taken_out() {
    let home = TestHome::new("starts-gone");
    let table = said(Some("retired-model"), None, None);
    let rows = rows_in(&home, VendorId::Claude, Some(&table), &[("opus", "Opus"), ("sonnet", "Sonnet")]);
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!(values(model), [None, Some("opus"), Some("sonnet"), Some("retired-model")]);
    assert_eq!((model.lit, model.chip()), (Some(3), "retired-model"));
}

#[test]
fn an_agent_that_listed_no_model_says_how_to_get_the_list_and_offers_what_is_set() {
    let home = TestHome::new("starts-unlisted");
    let rows = rows_in(&home, VendorId::Claude, None, &[]);
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!(values(model), [None]);
    assert_eq!(model.hint.as_deref(), Some("Start a Thread of it to list its models"));
}

#[test]
fn a_long_name_is_cut_whole_at_the_length_of_a_chip() {
    let home = TestHome::new("starts-long");
    let long = "a-model-with-a-very-long-name-indeed-that-does-not-fit";
    let rows = rows_in(&home, VendorId::Claude, None, &[(long, long), ("short", "Short")]);
    let model = &row(&rows, Part::Model).controls[0];
    let shown: Vec<&str> = model.choices.iter().map(|choice| choice.shown.as_str()).collect();
    assert_eq!(shown[2], "Short");
    // Mended to the new fact: the name was cut at its end; it is cut in its middle now, so that models whose ids share their start are told apart by their end.
    assert_eq!(shown[1].chars().count(), super::starts::MOST_NAME);
    let (start, end) = shown[1].split_once('\u{2026}').expect("a cut in the middle");
    assert!(!start.is_empty() && !end.is_empty() && long.starts_with(start) && long.ends_with(end), "{:?}", shown[1]);
    assert_eq!(model.choices[1].value.as_deref(), Some(long), "the value that is written is never cut");
}

#[test]
fn claude_code_offers_the_levels_and_the_modes_that_its_card_names_and_none_that_gives_it_everything() {
    let home = TestHome::new("starts-claude");
    let rows = rows_in(&home, VendorId::Claude, None, &[]);
    assert_eq!(parts(&rows), [Part::Model, Part::Effort, Part::Mode]);
    let spec = VendorId::Claude.spec();
    let levels = spec.terminal_picks.effort.as_ref().expect("Claude Code's card names the levels of its effort").levels;
    let effort = &row(&rows, Part::Effort).controls[0];
    assert_eq!(effort.writes, Writes::Table(StartWord::Effort));
    let wanted: Vec<Option<&str>> = std::iter::once(None).chain(levels.iter().copied().map(Some)).collect();
    assert_eq!(values(effort), wanted);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!(mode.writes, Writes::Table(StartWord::Mode));
    assert_eq!(values(mode), [None, Some("default"), Some("acceptEdits"), Some("plan")], "the three that the card's own page of settings names: Ask, Accept edits and Plan");
    let shown: Vec<&str> = mode.choices.iter().map(|choice| choice.shown.as_str()).collect();
    assert_eq!(shown, ["Default", "Ask", "Accept edits", "Plan"]);
    assert!(spec.power.mode_power.iter().any(|row| row.level == Level::Full), "the card has a mode that gives the agent everything, and it is left out");
    assert!(spec.power.mode_power.iter().any(|row| row.id == "dontAsk"), "and a row for a mode that only an older adapter has, which is not offered either");
}

#[test]
fn a_mode_that_gives_everything_is_not_offered_but_stays_lit_where_a_file_made_by_hand_says_it() {
    let home = TestHome::new("starts-full");
    let full = VendorId::Claude.spec().power.mode_power.iter().find(|row| row.level == Level::Full).expect("a mode of Claude Code that gives everything").id;
    let table = said(None, None, Some(full));
    let rows = rows_in(&home, VendorId::Claude, Some(&table), &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert!(values(mode).contains(&Some(full)), "it is there to be seen and taken out: {:?}", values(mode));
    assert_eq!((mode.lit.and_then(|at| mode.choices.get(at)).and_then(|choice| choice.value.as_deref()), &mode.source), (Some(full), &Source::SavedInTable));
    let none = rows_in(&home, VendorId::Claude, None, &[]);
    assert!(!values(&row(&none, Part::Mode).controls[0]).contains(&Some(full)), "and without the word in the table it is not offered");
}

#[test]
fn a_word_written_in_another_case_is_the_entry_it_names() {
    let home = TestHome::new("starts-case");
    let table = said(None, Some("HIGH"), Some("Plan"));
    let rows = rows_in(&home, VendorId::Claude, Some(&table), &[]);
    let effort = &row(&rows, Part::Effort).controls[0];
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!(effort.choices.get(effort.lit.unwrap()).and_then(|choice| choice.value.as_deref()), Some("high"));
    assert_eq!(mode.choices.get(mode.lit.unwrap()).and_then(|choice| choice.value.as_deref()), Some("plan"));
    assert_eq!(effort.choices.len(), VendorId::Claude.spec().terminal_picks.effort.as_ref().unwrap().levels.len() + 1, "no second entry for the same level");
}

#[test]
fn dsh_has_no_mode_row_for_its_adapter_says_none_unless_the_table_says_one() {
    let home = TestHome::new("starts-dsh");
    assert!(!parts(&rows_in(&home, VendorId::Dsh, None, &[])).contains(&Part::Mode));
    let table = said(None, None, Some("plan"));
    let rows = rows_in(&home, VendorId::Dsh, Some(&table), &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!((mode.chip(), &mode.source), ("plan", &Source::SavedInTable), "a word that is there is seen and can be taken out");
}

#[test]
fn an_agent_whose_card_names_no_level_of_effort_has_no_effort_row_until_the_table_says_one() {
    let home = TestHome::new("starts-no-effort");
    for &vendor in crate::testkit::vendors::all() {
        if vendor == VendorId::Omp || vendor.spec().terminal_picks.effort.is_some() || vendor == VendorId::Codex {
            continue;
        }
        assert!(!parts(&rows_in(&home, vendor, None, &[])).contains(&Part::Effort), "{vendor:?}");
        let table = said(None, Some("high"), None);
        let rows = rows_in(&home, vendor, Some(&table), &[]);
        assert_eq!(row(&rows, Part::Effort).controls[0].chip(), "high", "{vendor:?}: what is there is seen");
    }
}

#[test]
fn the_words_under_the_rows_say_what_a_pick_does() {
    let home = TestHome::new("starts-note");
    let codex = rows_in(&home, VendorId::Codex, None, &[]);
    assert_eq!(
        note(VendorId::Codex, &codex).as_deref(),
        Some("A model you pick is given to Codex when a Thread starts, not saved in its file. A Thread that runs keeps what it began with.")
    );
    let claude = rows_in(&home, VendorId::Claude, None, &[]);
    assert_eq!(note(VendorId::Claude, &claude), None, "no row writes a file of Claude Code, and a sentence about what is not touched says nothing");
}

#[test]
fn the_source_of_a_value_is_said_in_the_words_of_the_page() {
    assert_eq!(Source::FromFile("~/.claude/settings.json".to_string()).words("Claude Code"), "from ~/.claude/settings.json");
    assert_eq!(Source::SavedInFile("~/.codex/config.toml".to_string()).words("Codex"), "saved in ~/.codex/config.toml");
    assert_eq!(Source::SavedInTable.words("Codex"), "saved in Cursio\u{2019}s settings");
    assert_eq!(Source::OwnDefault.words("Codex"), "Codex\u{2019}s own default");
}

#[test]
fn each_menu_is_known_to_a_script_by_its_own_name() {
    let names: Vec<&str> = [Part::Model, Part::Effort, Part::Mode, Part::Approval, Part::Sandbox].iter().map(|part| part.slug()).collect();
    assert_eq!(names, ["model", "effort", "mode", "approval", "sandbox"]);
    assert_eq!(Part::Approval.caption(), "Approval");
}

#[test]
fn the_word_default_names_the_mode_of_that_name_and_never_the_entry_for_the_agents_own_default() {
    // Claude Code words its mode `default` as `Ask`: a word of the table that says `default` lights that entry, and so does the word in the agent's own file. The entry that says
    // `Default` is no word at all (a first reading lit it, because its words are the same as the word).
    let home = TestHome::new("starts-default-mode");
    let rows = rows_in(&home, VendorId::Claude, Some(&said(None, None, Some("default"))), &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!(mode.chip(), "Ask", "{mode:?}");
    assert_eq!(mode.lit.and_then(|at| mode.choices[at].value.as_deref()), Some("default"), "{mode:?}");
    assert_eq!(mode.source, Source::SavedInTable);
    home.write(".claude/settings.json", "{\"permissions\": {\"defaultMode\": \"default\"}}\n");
    let rows = rows_in(&home, VendorId::Claude, None, &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!((mode.chip(), &mode.source), ("Ask", &Source::FromFile("~/.claude/settings.json".to_string())), "{mode:?}");
    // The same for a model that an agent lists under the word `default`.
    let models = [("default", "Default (recommended)"), ("opus", "Opus")];
    let rows = rows_in(&home, VendorId::Claude, Some(&said(Some("default"), None, None)), &models);
    let model = &row(&rows, Part::Model).controls[0];
    assert_eq!((model.chip(), model.lit), ("Default (recommended)", Some(1)), "{model:?}");
}

#[test]
fn a_mode_that_the_agent_words_as_default_is_the_entry_for_its_own_default_and_a_word_that_names_it_still_shows() {
    let home = TestHome::new("starts-gemini-default");
    let rows = rows_in(&home, VendorId::Gemini, None, &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!(values(mode), [None, Some("autoEdit"), Some("plan")], "one entry says Default, and the mode of that name is it: {mode:?}");
    let rows = rows_in(&home, VendorId::Gemini, Some(&said(None, None, Some("default"))), &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!((mode.chip(), mode.lit, &mode.source), ("default", Some(3), &Source::SavedInTable), "a word of the table that the menu has no entry for is added, lit, as it was written: {mode:?}");
}

#[test]
fn a_mode_that_only_the_agents_own_screen_takes_stays_in_its_menu_under_its_word_and_says_so() {
    let home = TestHome::new("starts-terminal-only");
    let card = VendorId::Antigravity.spec();
    let rows = rows_in(&home, VendorId::Antigravity, None, &[]);
    let mode = &row(&rows, Part::Mode).controls[0];
    assert_eq!(values(mode), [None, Some("accept-edits"), Some("auto"), Some("plan")], "no mode is left out of the menu: {mode:?}");
    // Each entry says the name of its mode, and the entry of a mode that is for the terminal only says more than that name: the name stays, so that the person knows which mode it is.
    for choice in mode.choices.iter().filter(|choice| choice.value.is_some()) {
        let id = choice.value.as_deref().unwrap();
        let name = mode_row(card, id).expect("an entry of the menu is a row of the card").name;
        assert!(choice.shown.to_lowercase().contains(name), "{choice:?} says which mode it is");
        assert_eq!(choice.shown.eq_ignore_ascii_case(name), !card.power.is_terminal_only(id), "{choice:?}: only the entry of a mode that is for the terminal differs from its plain name");
    }
    // A word of the table that names it lights that entry, and no second entry is made for the word.
    let rows = rows_in(&home, VendorId::Antigravity, Some(&said(None, None, Some("auto"))), &[]);
    let lit = &row(&rows, Part::Mode).controls[0];
    assert_eq!((lit.lit.and_then(|at| lit.choices[at].value.as_deref()), &lit.source), (Some("auto"), &Source::SavedInTable), "{lit:?}");
    assert_eq!(lit.choices, mode.choices);
    // The form of a profile has the same entries, and a profile that holds `auto` lights the same one.
    let menus = profile_menus(Some(VendorId::Antigravity), &[], [None, None, Some("auto")]);
    let menu = menus.iter().find(|menu| menu.part == Part::Mode).expect("the form has a Mode menu");
    assert_eq!(menu.choices, mode.choices);
    assert_eq!(menu.choices[menu.lit].value.as_deref(), Some("auto"));
}

#[test]
fn no_menu_has_two_entries_under_one_word() {
    for &vendor in crate::testkit::vendors::all() {
        let home = TestHome::new("starts-one-word");
        for control in rows_in(&home, vendor, None, &[("a", "A"), ("b", "B")]).iter().flat_map(|row| &row.controls) {
            let mut seen: Vec<String> = Vec::new();
            for choice in &control.choices {
                let words = choice.shown.to_lowercase();
                assert!(!seen.contains(&words), "{vendor:?} {:?}: `{}` stands twice in {:?}", control.part, choice.shown, control.choices);
                seen.push(words);
            }
        }
    }
}
