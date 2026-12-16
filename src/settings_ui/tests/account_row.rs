//! The accounts of an agent on the Agents page (`build32_add_account_row`): which agents have the row, why a name is refused, what is typed in
//! the new tab, that the new account is not the one in use, and when there is a switch. Every file is in a folder of the test's own.

use super::*;
use crate::accounts;
use crate::testkit::atomic_file::kit;
use crate::catalogue::{self, Entry};
use crate::sessions::Product;
use crate::os_shell::{Cmd, Posix, PowerShell};
use catalogue_page::account_row::{has_switch, made_words, product_of, refusal, review_words, rotation_words, sign_in_for};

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
    let shown: Vec<&str> = ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "omp", "Pi", "Gemini CLI", "Aider", "Droid", "Devin", "Grok", "Antigravity"]
        .into_iter()
        .filter(|name| product_of(&entry(name)).is_some())
        .collect();
    assert_eq!(
        shown,
        ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "omp", "Pi"],
        "the store lists six agents (`accounts::PRODUCTS`): Pi has a variable for its folder, as omp, its fork, has, and so it has the row; Gemini CLI has a variable too and is not listed; Droid, Devin, Grok and Antigravity have no accounts behind the chip"
    );
    for product in accounts::PRODUCTS {
        assert!(accounts::env_var(product).is_some(), "{product:?} is one of the six");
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

/// The line of a tab whose shell is a POSIX one, which is the only one that a Mac or a Linux has: the line is as it always was.
#[test]
fn the_sign_in_line_sets_the_variable_of_that_agent_for_that_one_program_and_quotes_a_folder_with_a_space() {
    let dir = std::path::Path::new("/tmp/cursio accounts/claude/work");
    let claude = sign_in_for(&Posix, Product::Claude, dir).unwrap();
    assert_eq!(claude.line, "env CLAUDE_CONFIG_DIR='/tmp/cursio accounts/claude/work' claude auth login");
    assert!(claude.runs);
    let plain = std::path::Path::new("/tmp/a/codex/work");
    assert_eq!(sign_in_for(&Posix, Product::Codex, plain).unwrap().line, "env CODEX_HOME=/tmp/a/codex/work codex login");
    assert_eq!(sign_in_for(&Posix, Product::Cursor, plain).unwrap().line, "env CURSOR_CONFIG_DIR=/tmp/a/codex/work cursor-agent login");
    assert_eq!(sign_in_for(&Posix, Product::OpenCode, plain).unwrap().line, "env OPENCODE_CONFIG_DIR=/tmp/a/codex/work opencode auth login");
    // omp has no command to sign in by: its line only starts it, is typed and not run, and the words say what to type there.
    let omp = sign_in_for(&Posix, Product::Omp, plain).unwrap();
    assert_eq!(omp.line, "env PI_CODING_AGENT_DIR=/tmp/a/codex/work omp");
    assert!(!omp.runs);
    assert_eq!(made_words("work", &omp), "Account work is made and not switched to. In the new tab press Return, then type /login.");
    assert_eq!(made_words("work", &claude), "Account work is made and not switched to. Sign in as the other account in the new tab.");
    // Mended to the new fact (S09): pi's card names the variable of its folder now, so its line is made like omp's, the program alone, typed and not run, and the store lists pi, so the Agents page has
    // its row (`product_of` above).
    let pi = sign_in_for(&Posix, Product::Pi, plain).unwrap();
    assert_eq!(pi.line, "env PI_CODING_AGENT_DIR=/tmp/a/codex/work pi");
    assert!(!pi.runs);
    assert_eq!(made_words("work", &pi), "Account work is made and not switched to. In the new tab press Return, then type /login.");
}

/// The line of a Windows tab: PowerShell and `cmd` have no `env`, so each sets the variable first, in its own words, and the whole path is one word.
#[test]
fn the_sign_in_line_of_a_windows_tab_sets_the_variable_first_in_the_words_of_powershell_or_cmd() {
    let work = std::path::Path::new(r"C:\Users\me\AppData\Local\Cursio\accounts\claude\work");
    let claude = sign_in_for(&PowerShell, Product::Claude, work).unwrap();
    assert_eq!(claude.line, r"$env:CLAUDE_CONFIG_DIR='C:\Users\me\AppData\Local\Cursio\accounts\claude\work'; claude auth login");
    assert!(claude.runs);
    assert_eq!(
        sign_in_for(&Cmd, Product::Claude, work).unwrap().line,
        r#"set "CLAUDE_CONFIG_DIR=C:\Users\me\AppData\Local\Cursio\accounts\claude\work" && claude auth login"#
    );
    // A folder with a space and a quote in it, and omp, whose line is only typed.
    let odd = std::path::Path::new(r"C:\Users\Ann O'Neil\Cursio accounts\omp\second");
    let omp = sign_in_for(&PowerShell, Product::Omp, odd).unwrap();
    assert_eq!(omp.line, r"$env:PI_CODING_AGENT_DIR='C:\Users\Ann O''Neil\Cursio accounts\omp\second'; omp");
    assert!(!omp.runs);
    assert_eq!(sign_in_for(&Cmd, Product::Omp, odd).unwrap().line, r#"set "PI_CODING_AGENT_DIR=C:\Users\Ann O'Neil\Cursio accounts\omp\second" && omp"#);
    // Mended to the new fact (S09): pi's card names the variable of its folder now, and its line is made as omp's is.
    assert_eq!(sign_in_for(&PowerShell, Product::Pi, odd).unwrap().line, r"$env:PI_CODING_AGENT_DIR='C:\Users\Ann O''Neil\Cursio accounts\omp\second'; pi");
    assert_eq!(sign_in_for(&Cmd, Product::Codex, std::path::Path::new("C:\\a\"b")), None, "cmd has no way to write a quote in the value, so nothing is typed");
}

#[test]
fn a_profile_that_the_page_makes_is_not_the_one_in_use_and_the_first_is_not_either() {
    let base = kit::folder("account-row-active");
    // Nothing is in use yet: a first account stays out of use, and the agent goes on with its own login.
    let first = accounts::add_in_a_click(&base, Product::Claude, "work", 100).unwrap();
    assert!(!first.active);
    assert!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 100).is_none());
    assert!(first.dir.is_dir(), "the profile's folder is made");
    assert_eq!(std::fs::read_dir(&first.dir).unwrap().count(), 0, "and it is empty: nothing is copied into it");
    // One that is in use stays so when another is added.
    accounts::use_profile_in(&base, Product::Claude, "work", 101).unwrap();
    accounts::add_in_a_click(&base, Product::Claude, "play", 102).unwrap();
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 102).unwrap().profile, "work");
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

#[test]
fn the_question_before_an_account_becomes_the_default_names_it_and_says_only_what_holds() {
    let (title, plain) = review_words("Claude Code", "home", false, 0);
    assert!(title.contains("home") && title.contains("Claude Code"), "the account and the agent are named: {title}");
    // The Threads that are open keep theirs, and nothing is signed out or moved: said whatever else holds.
    assert_eq!(plain.len(), 2, "{plain:?}");
    // A project that has an account of its own is told apart, with its count; the rotation is mentioned only where it is on.
    let (_, with_projects) = review_words("Claude Code", "home", false, 3);
    assert_eq!(with_projects.len(), 3, "{with_projects:?}");
    assert!(with_projects.iter().any(|note| note.contains('3')), "the count of the projects is in its line: {with_projects:?}");
    let (_, with_rotation) = review_words("Claude Code", "home", true, 0);
    assert_eq!(with_rotation.len(), 3, "{with_rotation:?}");
    let (_, all) = review_words("Claude Code", "home", true, 1);
    assert_eq!(all.len(), 4, "{all:?}");
    assert_ne!(with_projects, with_rotation, "the lines are not the same fact said twice");
}
