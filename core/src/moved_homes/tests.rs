//! The folders that a person moved their agents to are found by a window that was opened from the Dock: the login shell is asked for the variables that the cards name, and what it exports is what
//! Cursio reads where it reads them. The shells here are programs of the test's own, named as the real ones are, and the homes are folders of the test's own: nothing here starts the shell that the
//! test was run from or reads a file of the person who runs it.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::path::PathBuf;

/// Whether this process has none of the variables itself. A process that was started with one has the person's own, which is read before anything a test says the shell gave, so the tests that
/// pin what the shell says have nothing to pin in front of it.
fn process_has_none() -> bool {
    HOMES.iter().all(|name| std::env::var_os(name).is_none())
}

/// A shell of the test's own, staged whole and run once with no word (as the tests of the asks of `agents` do it): its startup file exports `lines`, then it runs what it was asked.
#[cfg(unix)]
fn shell_that(dir: &Path, lines: &str) -> PathBuf {
    let body = format!("#!/bin/sh\n{lines}\nfor last; do :; done\nexec /bin/sh -c \"$last\"\n");
    let program = stage::executable(&dir.join("zsh"), &body);
    stage::first_run(&program);
    program
}

/// What such a shell says of every variable that the cards name.
#[cfg(unix)]
fn said_by(shell: &Path) -> HashMap<String, OsString> {
    ask(shell, HOMES, Duration::from_secs(20), Duration::from_secs(20))
}

#[test]
fn the_names_that_are_asked_are_each_a_variable_that_a_card_documents_and_a_plain_name() {
    // The list gained OpenCode's variable for its database, which its card names as `DATABASE_VARIABLE` and not among the variables of its folders: a name is still asked for only where a card names it.
    let documented: Vec<&str> = crate::vendors::all()
        .iter()
        .flat_map(|vendor| vendor.spec().config_env_vars.iter().copied())
        .chain([crate::vendors::opencode::DATABASE_VARIABLE])
        .collect();
    for name in HOMES {
        assert!(documented.contains(name), "{name} is named by no card, so it is not asked for");
        assert!(is_a_name(name), "{name}");
    }
    let mut once = HOMES.to_vec();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), HOMES.len(), "each name is asked once");
    for card in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "PI_CODING_AGENT_DIR", "OPENCODE_DB"] {
        assert!(HOMES.contains(&card), "{card} is asked for");
    }
}

#[test]
fn every_variable_that_a_card_names_for_the_folder_of_its_agent_is_asked_of_the_shell() {
    // The other way round from the test above: a card that gains a variable for its folder is not left out, or a window that was opened from the Dock would look for that agent in the default folder.
    for vendor in crate::vendors::all() {
        for name in vendor.spec().config_env_vars {
            assert!(HOMES.contains(name), "{name} moves the folder of an agent (its card names it) and is not asked of the login shell");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_shell_that_exports_a_moved_home_gives_it_for_each_of_the_variables() {
    if !process_has_none() {
        return;
    }
    for name in HOMES {
        let scratch = Scratch::new("moved-home-exported");
        let dir = scratch.create().to_path_buf();
        let moved = dir.join("moved").join(name.to_lowercase());
        let shell = shell_that(&dir, &format!("export {name}='{}'", moved.display()));
        let ways = said_by(&shell);
        assert_eq!(ways.get(*name), Some(&OsString::from(&moved)), "{name}");
        assert_eq!(ways.len(), 1, "the shell exports no other of them: {ways:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_variable_that_the_shell_only_set_and_did_not_export_is_not_one_that_its_agents_would_see() {
    if !process_has_none() {
        return;
    }
    let scratch = Scratch::new("moved-home-not-exported");
    let dir = scratch.create().to_path_buf();
    let shell = shell_that(&dir, &format!("CLAUDE_CONFIG_DIR='{}'", dir.join("kept").display()));
    assert!(said_by(&shell).is_empty());
}

#[cfg(unix)]
#[test]
fn what_a_startup_file_prints_before_the_answer_and_a_way_that_is_no_way_are_left_out() {
    if !process_has_none() {
        return;
    }
    let scratch = Scratch::new("moved-home-noise");
    let dir = scratch.create().to_path_buf();
    let good = dir.join("codex");
    let lines = format!("echo 'Welcome back'\necho 'cursio-home:CODEX_HOME=not/from/the/root'\nexport CODEX_HOME='{}'\nexport PI_CODING_AGENT_DIR='relative/dir'", good.display());
    let shell = shell_that(&dir, &lines);
    let ways = said_by(&shell);
    assert_eq!(ways.get("CODEX_HOME"), Some(&OsString::from(&good)));
    assert!(!ways.contains_key("PI_CODING_AGENT_DIR"), "a way that is not from the root is another place at each prompt: {ways:?}");
}

#[test]
fn only_the_shells_whose_words_are_known_are_asked_and_a_name_that_is_not_plain_is_never_put_in_a_line() {
    let names = ["CODEX_HOME", "BAD; rm -rf /", "lower", ""];
    let posix = script_for(Path::new("/bin/zsh"), &names).expect("a shell of the POSIX kind is asked");
    assert!(posix.contains("printenv CODEX_HOME") && !posix.contains("rm -rf"), "{posix}");
    let fish = script_for(Path::new("/opt/homebrew/bin/fish"), &names).expect("fish is asked in its own words");
    assert!(fish.contains("set -qx CODEX_HOME") && !fish.contains("rm -rf"), "{fish}");
    assert_eq!(script_for(Path::new("/opt/homebrew/bin/nu"), &names), None, "a shell whose words are not known is left alone");
    assert_eq!(script_for(Path::new("/bin/zsh"), &["bad name"]), None, "nothing to ask");
}

#[test]
fn what_the_process_has_itself_comes_before_what_the_shell_says() {
    // A name that no one has in the environment of a test, so that the process's own is not in the way of what the test pins.
    const NAME: &str = "CURSIO_TEST_MOVED_HOME_VARIABLE";
    assert!(std::env::var_os(NAME).is_none());
    assert_eq!(var_os(NAME), None, "no shell was asked in a test and the process has none");
    let _shell = pin_in_test(&[(NAME, "/moved/by/the/shell")]);
    assert_eq!(var_os(NAME), Some(OsString::from("/moved/by/the/shell")), "the window that has none reads the shell's");
    assert_eq!(from_the_shell(NAME), Some(OsString::from("/moved/by/the/shell")));
}

#[test]
fn a_thread_is_given_what_the_shell_exports_and_the_process_has_not_and_nothing_else() {
    if !process_has_none() {
        return;
    }
    assert!(moved_for(Duration::ZERO).is_empty(), "the shell said nothing");
    let _shell = pin_in_test(&[("CODEX_HOME", "/moved/codex"), ("CURSIO_TEST_NOT_A_HOME", "/elsewhere")]);
    assert_eq!(moved_for(Duration::ZERO), vec![("CODEX_HOME", OsString::from("/moved/codex"))], "a variable that no card names is never handed on");
}

#[test]
fn a_leading_tilde_is_the_home_folder_as_pi_takes_it_and_no_other_word_is_changed() {
    let home = Path::new("/home/ann");
    let taken = |value: &str| home_taken(OsString::from(value), home);
    assert_eq!(taken("~"), OsString::from("/home/ann"));
    assert_eq!(taken("~/pi-work"), OsString::from("/home/ann/pi-work"));
    assert_eq!(taken("~/a/b"), OsString::from("/home/ann/a/b"));
    // The home folder and the rest are put one after the other, as pi puts them: no place is made of two slashes.
    assert_eq!(taken("~//x"), OsString::from("/home/ann//x"));
    // `~user` is another person's home, which pi does not look up; a `~` that is not the first letter, and a word with none, are as they were said.
    for stays in ["~user", "~user/pi", "~x/y", "/work/~/pi", "work/~", "pi-work", "/abs/pi", "", " ~/x"] {
        assert_eq!(taken(stays), OsString::from(stays), "{stays}");
    }
}

#[test]
fn the_folder_of_pi_is_found_where_its_variable_says_a_tilde_and_the_variable_of_another_agent_is_read_as_it_stands() {
    if !process_has_none() {
        return;
    }
    let _home = crate::procinfo::pin_home_in_test(std::path::PathBuf::from("/home/ann"));
    let _shell = pin_in_test(&[("PI_CODING_AGENT_DIR", "~/pi-work"), ("CODEX_HOME", "~/codex")]);
    assert_eq!(var_os("PI_CODING_AGENT_DIR"), Some(OsString::from("/home/ann/pi-work")), "the word is read with the home folder in its place");
    assert_eq!(crate::plugins::Which::Pi.folder(), Path::new("/home/ann/pi-work"), "where its skills and extensions are listed");
    assert_eq!(crate::sessions::Homes::here_for(None).expect("a home folder").pi, Path::new("/home/ann/pi-work"), "and where its sessions are");
    assert_eq!(var_os("CODEX_HOME"), Some(OsString::from("~/codex")), "Codex does not take the tilde, and is not read as if it did");
}

#[test]
fn what_the_shell_says_of_the_folder_of_pi_with_a_tilde_is_kept_and_a_tilde_of_another_agent_or_a_user_is_not_a_way() {
    let said = "cursio-home:PI_CODING_AGENT_DIR=~/pi-work\ncursio-home:CODEX_HOME=~/codex\n";
    let ways = parse(said, HOMES);
    assert_eq!(ways.get("PI_CODING_AGENT_DIR"), Some(&OsString::from("~/pi-work")), "pi takes the tilde itself: the word is kept as it was said");
    assert!(!ways.contains_key("CODEX_HOME"), "a way that is not from the root is not taken for an agent that does not take the tilde: {ways:?}");
    for no_way in ["~ann/pi", "~ann", "pi-work", "x/~/y"] {
        assert!(!parse(&format!("cursio-home:PI_CODING_AGENT_DIR={no_way}\n"), HOMES).contains_key("PI_CODING_AGENT_DIR"), "{no_way}");
    }
}

#[test]
fn the_places_that_read_an_agents_folder_find_the_moved_one_where_the_window_has_no_variable_and_the_default_where_the_shell_has_none() {
    if !process_has_none() {
        return;
    }
    let home = crate::procinfo::home().unwrap_or_default();
    assert_eq!(crate::install::agent_folder("CLAUDE_CONFIG_DIR", ".claude"), home.join(".claude"), "nothing moved: the default");
    assert_eq!(crate::plugins::Which::Pi.folder(), crate::plugins::Which::Pi.default_folder_in(&home), "nothing moved: pi's default");

    let moved = |name: &str| std::env::temp_dir().join("moved-homes-readers").join(name.to_lowercase());
    let ways: Vec<(&str, String)> = HOMES.iter().map(|name| (*name, moved(name).to_string_lossy().into_owned())).collect();
    let _shell = pin_in_test(&ways.iter().map(|(name, way)| (*name, way.as_str())).collect::<Vec<_>>());
    assert_eq!(crate::install::agent_folder("CLAUDE_CONFIG_DIR", ".claude"), moved("CLAUDE_CONFIG_DIR"), "the folder of Claude Code that the person moved");
    assert_eq!(crate::plugins::Which::Pi.folder(), moved("PI_CODING_AGENT_DIR"), "pi's");
    assert_eq!(crate::vendors::omp::omp_folder_from(&home, var_os, None), moved("OMP_CODING_AGENT_DIR"), "omp's, which has a variable of its own before the one it shares with pi");
    // The folder that Codex is given in `CODEX_HOME` is the one that it has followed the links of (`codex_folder`): a folder that is not there is as it is.
    assert_eq!(crate::vendors::codex::codex_folder(), moved("CODEX_HOME"));
    // The sessions that the window lists are those of the four moved folders, as a terminal's agents would write them.
    let homes = crate::sessions::Homes::here_for(None).expect("the person has a home folder");
    assert_eq!((homes.claude, homes.codex, homes.omp, homes.pi), (moved("CLAUDE_CONFIG_DIR"), moved("CODEX_HOME"), moved("OMP_CODING_AGENT_DIR"), moved("PI_CODING_AGENT_DIR")));
}
