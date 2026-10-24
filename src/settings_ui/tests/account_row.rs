//! The accounts of an agent on the Agents page (`build32_add_account_row`): which agents have the row, why a name is refused, what is typed in
//! the new tab, that the new account is not the one in use, and when there is a switch. Every file is in a folder of the test's own.

use super::*;
use crate::accounts;
use crate::atomic_file::kit;
use crate::catalogue::{self, Entry};
use crate::sessions::Product;
use catalogue_page::account_row::{has_switch, made_words, product_of, refusal, rotation_words, sign_in};

fn entry(name: &str) -> Entry {
    Entry {
        id: catalogue::slug(name),
        name: name.to_string(),
        kind: catalogue::Kind::Acp,
        command: vec![name.to_lowercase()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: name.to_lowercase(),
        own: false,
    }
}

#[test]
fn the_row_is_for_the_agents_whose_folder_a_variable_names_and_for_no_other() {
    let shown: Vec<&str> = ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "omp", "Pi", "Gemini CLI", "Aider"]
        .into_iter()
        .filter(|name| product_of(&entry(name)).is_some())
        .collect();
    assert_eq!(shown, ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "omp"], "Pi has no variable for its folder, and the store lists five agents, not Gemini CLI");
    for product in accounts::PRODUCTS {
        assert!(accounts::env_var(product).is_some(), "{product:?} is one of the five");
    }
}

#[test]
fn a_name_is_refused_with_its_reason_and_the_same_name_in_another_case_is_taken() {
    let taken = vec!["Work".to_string()];
    assert_eq!(refusal("  ", &[]), Some("Give the account a name, like work".to_string()));
    assert_eq!(refusal("my work", &[]), Some("A name can have letters, digits, - _ and . only, with no space".to_string()));
    assert_eq!(refusal("../up", &[]), Some("A name can have letters, digits, - _ and . only, with no space".to_string()));
    assert_eq!(refusal("..", &[]), Some("A name can have letters, digits, - _ and . only, with no space".to_string()));
    assert_eq!(refusal("work", &taken), Some("There is already an account called work".to_string()), "one folder on a Mac, whatever the case");
    assert_eq!(refusal(" team_2.b ", &taken), None);
    for name in ["a", "x-1", "x_1", "x.1"] {
        assert_eq!(refusal(name, &[]), None, "{name} is a name add_in takes");
        assert!(accounts::valid_profile_name(name).is_ok());
    }
}

#[test]
fn the_sign_in_line_sets_the_variable_of_that_agent_for_that_one_program_and_quotes_a_folder_with_a_space() {
    let dir = std::path::Path::new("/tmp/cursio accounts/claude/work");
    let claude = sign_in(Product::Claude, dir).unwrap();
    assert_eq!(claude.line, "env CLAUDE_CONFIG_DIR='/tmp/cursio accounts/claude/work' claude auth login");
    assert!(claude.runs);
    let plain = std::path::Path::new("/tmp/a/codex/work");
    assert_eq!(sign_in(Product::Codex, plain).unwrap().line, "env CODEX_HOME=/tmp/a/codex/work codex login");
    assert_eq!(sign_in(Product::Cursor, plain).unwrap().line, "env CURSOR_CONFIG_DIR=/tmp/a/codex/work cursor-agent login");
    assert_eq!(sign_in(Product::OpenCode, plain).unwrap().line, "env OPENCODE_CONFIG_DIR=/tmp/a/codex/work opencode auth login");
    // omp has no command to sign in by: its line only starts it, is typed and not run, and the words say what to type there.
    let omp = sign_in(Product::Omp, plain).unwrap();
    assert_eq!(omp.line, "env PI_CODING_AGENT_DIR=/tmp/a/codex/work omp");
    assert!(!omp.runs);
    assert_eq!(made_words("work", &omp), "Account work is made and not switched to. In the new tab press Return, then type /login.");
    assert_eq!(made_words("work", &claude), "Account work is made and not switched to. Sign in as the other account in the new tab.");
    assert_eq!(sign_in(Product::Pi, plain), None, "no variable, no line");
}

#[test]
fn a_profile_that_the_page_makes_is_not_the_one_in_use_and_the_first_is_not_either() {
    let base = kit::folder("account-row-active");
    // Nothing is in use yet: a first account stays out of use, and the agent goes on with its own login.
    let first = accounts::add_in_a_click(&base, Product::Claude, "work", 100).unwrap();
    assert!(!first.active);
    assert!(accounts::active_profile_in(&base, Product::Claude, 100).is_none());
    assert!(first.dir.is_dir(), "the profile's folder is made");
    assert_eq!(std::fs::read_dir(&first.dir).unwrap().count(), 0, "and it is empty: nothing is copied into it");
    // One that is in use stays so when another is added.
    accounts::use_profile_in(&base, Product::Claude, "work", 101).unwrap();
    accounts::add_in_a_click(&base, Product::Claude, "play", 102).unwrap();
    assert_eq!(accounts::active_profile_in(&base, Product::Claude, 102).unwrap().profile, "work");
    // The CLI's own add keeps its word: the first profile it makes is the one in use.
    let other = kit::folder("account-row-cli");
    assert!(accounts::add_in(&other, Product::Claude, "work", 100).unwrap().active);
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn there_is_a_switch_only_from_two_accounts_on_and_the_default_is_what_the_store_answers() {
    assert!(!has_switch(0) && !has_switch(1) && has_switch(2) && has_switch(5));
    let base = kit::folder("account-row-switch");
    assert!(!accounts::auto_rotate_in(&base, Product::Claude), "the default of the store, not a word of the page");
    accounts::set_auto_rotate_in_a_click(&base, Some(Product::Claude), true).unwrap();
    assert!(accounts::auto_rotate_in(&base, Product::Claude));
    assert!(!accounts::auto_rotate_in(&base, Product::Codex), "for that agent, not for all");
    accounts::set_auto_rotate_in_a_click(&base, Some(Product::Claude), false).unwrap();
    assert!(!accounts::auto_rotate_in(&base, Product::Claude));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_rotation_that_cannot_be_saved_is_said_in_the_words_of_the_rotation() {
    let base = kit::folder("account-row-unsaved");
    accounts::add_in(&base, Product::Claude, "work", 100).unwrap();
    accounts::add_in(&base, Product::Claude, "team", 100).unwrap();
    std::fs::remove_file(base.join("accounts.json")).unwrap();
    std::fs::create_dir(base.join("accounts.json")).unwrap();
    let why = accounts::set_auto_rotate_in_a_click(&base, Some(Product::Claude), true).unwrap_err();
    let said = rotation_words(&why);
    assert!(said.starts_with("Could not save the change: "), "{said}");
    assert!(said.contains("folder") && !said.contains("os error"), "{said}");
    assert!(accounts::add_in_a_click(&base, Product::Claude, "third", 101).is_err(), "an account that cannot be recorded is not made");
    assert!(!base.join("claude").join("third").exists(), "and no folder of it is left to be listed as one");
    let _ = std::fs::remove_dir_all(&base);
}
