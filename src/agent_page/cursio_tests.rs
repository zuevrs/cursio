//! What the section `Cursio in <Agent>` says where facts decide (`agent_page::cursio`): the entries of the chip of Cursio's tools for one agent, which one is lit and what a Thread of the agent
//! is given in the folder and why, and what a helper that the agent starts may do at most. No window and no file of a person's own: a config is read from text and a folder is the test's.

use super::cursio::{LEVELS, helper_level, helper_words, level_words, tools};
use crate::testkit::atomic_file::kit;
use crate::catalogue::{self, Entry, Kind};
use crate::config::{ChatTools, Config};
use crate::vendors::power::Level;
use crate::vendors::{self, VendorId};
use std::path::{Path, PathBuf};

/// A folder of the test's own, spelled as the disk has it (the temp folder of a Mac is behind a link: `/var` is `/private/var`).
fn place(name: &str) -> PathBuf {
    crate::os_fs::canonical(kit::folder(name)).unwrap()
}

/// The word of a folder in the text of a file, between double quotes.
fn written(folder: &Path) -> String {
    crate::testkit::in_toml(folder)
}

fn entry_of(config: &Config, key: &str) -> Entry {
    let card = vendors::by_key(key).expect("a card of that key");
    catalogue::merged(config)
        .entries
        .into_iter()
        .find(|entry| !entry.own && entry.kind == Kind::Acp && vendors::by_name(&entry.name) == Some(card))
        .unwrap_or_else(|| panic!("the catalogue has a Thread of {key}"))
}

/// The chip for `card` where the config says `text` and no project is in front.
fn chip(text: &str, card: VendorId) -> super::cursio::Tools {
    let config = Config::parse(text).unwrap();
    tools(card, &config, &config.general_view())
}

#[test]
fn the_chip_has_the_entry_that_follows_the_tools_page_and_then_the_four_levels_from_none_to_the_screen() {
    let chip = chip("", VendorId::Claude);
    let shown: Vec<&str> = chip.entries.iter().map(|entry| entry.shown.as_str()).collect();
    assert_eq!(shown, ["Same as all agents", "No tools", "Look only", "Panes and browser", "Also the screen"]);
    let levels: Vec<Option<ChatTools>> = chip.entries.iter().map(|entry| entry.level).collect();
    assert_eq!(levels, [None, Some(ChatTools::None), Some(ChatTools::Read), Some(ChatTools::Panes), Some(ChatTools::All)]);
    assert_eq!(LEVELS.map(level_words), ["No tools", "Look only", "Panes and browser", "Also the screen"], "the words are those of the Tools page");
}

#[test]
fn an_agent_with_no_level_of_its_own_lights_the_first_entry_and_is_given_the_general_level() {
    let chip = chip("chat_tools = \"read\"\n", VendorId::Claude);
    assert_eq!((chip.lit, chip.given), (0, ChatTools::Read));
    assert_eq!(chip.says, ["Look only, as the Tools page has it"]);
    // Nothing said at all is the level of a config that says nothing.
    let plain = self::chip("", VendorId::Claude);
    assert_eq!((plain.lit, plain.given), (0, Config::default().chat_tools()));
}

#[test]
fn the_level_of_the_agent_is_lit_and_wins_over_the_general_one_for_that_agent_alone() {
    let text = "chat_tools = \"panes\"\n\n[agent_start.codex]\ntools = \"all\"\n";
    let codex = chip(text, VendorId::Codex);
    assert_eq!((codex.lit, codex.given), (4, ChatTools::All));
    assert_eq!(codex.says, ["Set for Codex only"]);
    // Another agent of the same file is on the general level, and has the first entry lit.
    let omp = chip(text, VendorId::Omp);
    assert_eq!((omp.lit, omp.given), (0, ChatTools::Panes));
    // The level of an agent may be lower than the general one, and none is a level.
    let lower = chip("chat_tools = \"all\"\n\n[agent_start.pi]\ntools = \"none\"\n", VendorId::Pi);
    assert_eq!((lower.lit, lower.given), (1, ChatTools::None));
}

#[test]
fn the_rule_of_a_project_lowers_the_level_of_the_agent_and_never_raises_it_and_the_words_say_so() {
    let folder = place("agent-page-cursio-cap");
    let text = format!("chat_tools = \"all\"\n\n[agent_start.claude]\ntools = \"all\"\n\n[agent_start.pi]\ntools = \"read\"\n\n[projects.\"{}\"]\nchat_tools = \"panes\"\n", written(&folder));
    let config = Config::parse(&text).unwrap();
    let view = config.for_folder(&folder);
    // A level above the rule of the project is brought down to it, and the entry still shows what the person picked.
    let claude = tools(VendorId::Claude, &config, &view);
    assert_eq!((claude.lit, claude.given), (4, ChatTools::Panes));
    assert_eq!(claude.says, ["Set for Claude Code only", "This project\u{2019}s rule lowers it to Panes and browser"]);
    // A level below it stays: the rule never raises.
    let pi = tools(VendorId::Pi, &config, &view);
    assert_eq!((pi.lit, pi.given), (2, ChatTools::Read));
    assert_eq!(pi.says, ["Set for pi only"]);
    // An agent with none of its own is given the project's level, and the words say that the rule is what gives it.
    let omp = tools(VendorId::Omp, &config, &view);
    assert_eq!((omp.lit, omp.given), (0, ChatTools::Panes));
    assert_eq!(omp.says, ["Panes and browser, by this project\u{2019}s rule"]);
}

#[test]
fn with_the_master_switch_off_every_level_is_none_and_the_words_say_why() {
    let chip = chip("remote_control = false\n\n[agent_start.claude]\ntools = \"all\"\n", VendorId::Claude);
    assert_eq!((chip.lit, chip.given), (4, ChatTools::None), "the entry is what the person picked, and what a Thread is given is none");
    assert_eq!(chip.says.last().map(String::as_str), Some("Off while remote control is off"));
    let other = self::chip("remote_control = false\n", VendorId::Codex);
    assert_eq!(other.given, ChatTools::None);
}

#[test]
fn what_a_helper_may_do_is_the_power_of_the_line_the_agent_starts_with_and_the_words_follow_it() {
    let line = |text: &str| {
        let config = Config::parse(text).unwrap();
        entry_of(&config, "claude").start_line_with_starts(&config)
    };
    assert_eq!(helper_level(&line("")), Level::Edits, "a plain start of Claude Code begins in auto, which changes files without asking");
    assert_eq!(helper_level(&line("[agent_start.claude]\nmode = \"plan\"\n")), Level::Safe);
    assert_eq!(helper_level(&line("[agent_start.claude]\nmode = \"acceptEdits\"\n")), Level::Edits);
    assert_eq!(helper_words(Level::Unknown), None);
    assert_eq!(helper_words(Level::Safe), Some(("ask first", "ask before it acts")));
    assert_eq!(helper_words(Level::Edits), Some(("edit files", "change files without asking")));
    assert_eq!(helper_words(Level::Full), Some(("do anything", "do anything without asking")));
}
