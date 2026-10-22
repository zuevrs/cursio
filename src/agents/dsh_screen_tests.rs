//! The forms of dsh that this computer can start (`available`): its own screen is `dsh --profile tui`, a profile that the person makes, so
//! the Terminal form is offered as that, and only where the profile is made; where it is not, dsh is its Thread only. The bare `dsh` that
//! the table has for it stops at once (`--profile <name> is required`) and is never what is offered. The home of dsh is a folder made for the
//! test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::*;
use crate::config::AgentConfig;
use crate::vendors::dsh::{TestHome, screen_command};

fn found(programs: &[&str]) -> HashSet<String> {
    programs.iter().map(|program| program.to_string()).collect()
}

/// dsh as it is offered when it is asked for by `config` and these programs are on the computer, in a window on this Mac
/// (`dsh_remote_tests` has the window on another Computer).
fn dsh_offered(config: &Config, programs: &[&str]) -> Option<Agent> {
    available(&candidates(config), &found(programs), true).into_iter().find(|agent| agent.name == "dsh")
}

fn asked_for_the_screen() -> Config {
    Config::parse("own_screen_agents = [\"dsh\"]").unwrap()
}

#[test]
fn the_table_says_nothing_of_the_disk_and_keeps_the_bare_program_for_what_follows_the_agent_in_a_pane() {
    let none = TestHome::new("table-none");
    let without = candidates(&Config::default());
    drop(none);
    let home = TestHome::new("table-tui");
    home.make_the_screen();
    assert_eq!(candidates(&Config::default()), without, "the profile is not read when the table is made, so nothing is out of date after it is made");
    let dsh = without.iter().find(|agent| agent.name == "dsh").unwrap();
    // The Thread is what it is started as, and its other form is the table's own token, which `cursio worktree` turns into the Thread of a
    // plain agent; the offer is what says what the screen is typed as (`available`).
    assert_eq!((acp_command_of(&dsh.command), dsh.twin.as_deref()), (Some("dsh --profile acp"), Some("dsh")));
    // Whichever way it runs, `dsh` is the program in front in a pane, and the one to be installed.
    assert_eq!((dsh.binaries(), dsh.programs(), dsh.needs()), (vec!["dsh"], vec!["dsh", "dsh"], Some("dsh")));
}

#[test]
fn where_dsh_has_no_screen_it_is_offered_as_its_thread_only() {
    let _home = TestHome::new("offer-none");
    let dsh = dsh_offered(&Config::default(), &["dsh"]).expect("dsh is installed");
    assert_eq!((acp_command_of(&dsh.command), dsh.twin.as_deref()), (Some("dsh --profile acp"), None), "no `⌥↵` to a screen that is not there");
    assert_eq!(dsh.other_form(), None);
    assert_eq!(dsh.shown(), "Thread  \u{b7}  dsh --profile acp");
}

#[test]
fn where_the_tui_profile_is_made_the_other_form_is_the_screen_command_and_never_the_bare_program() {
    let home = TestHome::new("offer-tui");
    home.make_the_screen();
    let dsh = dsh_offered(&Config::default(), &["dsh"]).expect("dsh is installed");
    let screen = screen_command();
    assert_eq!((acp_command_of(&dsh.command), dsh.twin.as_deref()), (Some("dsh --profile acp"), Some(screen.as_str())));
    assert_ne!(dsh.twin.as_deref(), Some("dsh"), "bare `dsh` stops with `--profile <name> is required`");
    let other = dsh.other_form().expect("a second form");
    assert_eq!((other.command.as_str(), other.shown()), (screen.as_str(), format!("Terminal  \u{b7}  {screen}")));
    // The program in front of a pane is dsh in either form, as it was.
    assert_eq!((dsh.binaries(), other.binaries()), (vec!["dsh"], vec!["dsh"]));
}

#[test]
fn a_dsh_that_is_not_installed_is_offered_in_neither_form() {
    let home = TestHome::new("offer-missing");
    assert!(dsh_offered(&Config::default(), &["npx"]).is_none());
    home.make_the_screen();
    assert!(dsh_offered(&Config::default(), &["npx"]).is_none());
}

#[test]
fn asked_for_in_its_own_screen_dsh_is_that_screen_where_it_is_made_and_the_thread_where_it_is_not() {
    let none = TestHome::new("own-none");
    let dsh = dsh_offered(&asked_for_the_screen(), &["dsh"]).expect("dsh is installed");
    assert_eq!((acp_command_of(&dsh.command), dsh.twin.as_deref()), (Some("dsh --profile acp"), None), "there is no screen to start it in");
    drop(none);
    let home = TestHome::new("own-tui");
    home.make_the_screen();
    let dsh = dsh_offered(&asked_for_the_screen(), &["dsh"]).expect("dsh is installed");
    let screen = screen_command();
    assert_eq!((dsh.command.as_str(), dsh.shown()), (screen.as_str(), format!("Terminal  \u{b7}  {screen}")), "not the bare program");
    assert_eq!(dsh.twin.as_deref().and_then(acp_command_of), Some("dsh --profile acp"), "and the Thread is the other form");
}

#[test]
fn a_dsh_that_the_config_lists_is_as_it_was_given() {
    let _home = TestHome::new("listed");
    let own = AgentConfig { name: "dsh".to_string(), command: "my-dsh --flag".to_string() };
    let dsh = dsh_offered(&Config { agents: vec![own], ..Config::default() }, &[]).expect("a listed agent is shown whether or not it is found");
    assert_eq!((dsh.command.as_str(), dsh.twin.as_deref(), dsh.listed), ("my-dsh --flag", None, true));
}

#[test]
fn every_other_agent_is_offered_as_it_was_whatever_dsh_has() {
    let programs: Vec<String> = candidates(&Config::default()).iter().flat_map(|agent| agent.programs()).map(str::to_string).collect();
    let everything: HashSet<String> = programs.into_iter().collect();
    for config in [Config::default(), asked_for_the_screen(), Config::parse("acp_agents = [\"claude code\"]").unwrap()] {
        let others = |home_has_it: bool| {
            let home = TestHome::new("others");
            if home_has_it {
                home.make_the_screen();
            }
            available(&candidates(&config), &everything, true).into_iter().filter(|agent| agent.name != "dsh").collect::<Vec<Agent>>()
        };
        let (without, with) = (others(false), others(true));
        assert!(without.len() > 10 && without.iter().any(|agent| agent.name == "Claude Code" && agent.twin.is_some()), "{}", without.len());
        assert_eq!(without, with);
    }
}
