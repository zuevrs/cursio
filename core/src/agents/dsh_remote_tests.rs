//! dsh in a window on another Computer (`fix25_dsh_palette_remote`): its screen is the `tui` profile, a folder in the home of the dsh that
//! runs, and `available` looks for it on THIS Mac's disk. A window on another Computer cannot see that computer's disk from here, so there
//! dsh is offered as its Thread only, whatever this Mac has (the doors of a pane and of a session say the same: `Product::has_screen`). Every
//! other agent is offered alike in both windows. The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of
//! the person who runs it.

use super::*;
use crate::config::AgentConfig;
use crate::vendors::dsh::{TestHome, screen_command};

fn found(programs: &[&str]) -> HashSet<String> {
    programs.iter().map(|program| program.to_string()).collect()
}

/// dsh as `config` asks for it and these programs are on this Mac, in a window that is on this Mac (`local`) or on another Computer.
fn dsh_offered(config: &Config, programs: &[&str], local: bool) -> Option<Agent> {
    available(&candidates(config), &found(programs), local).into_iter().find(|agent| agent.name == "dsh")
}

fn asked_for_the_screen() -> Config {
    Config::parse("own_screen_agents = [\"dsh\"]").unwrap()
}

#[test]
fn where_this_mac_has_the_profile_a_window_on_this_mac_offers_the_screen_and_one_on_another_computer_does_not() {
    let home = TestHome::new("far-tui");
    home.make_the_screen();
    let screen = screen_command();
    let here = dsh_offered(&Config::default(), &["dsh"], true).expect("dsh is installed");
    assert_eq!((acp_command_of(&here.command), here.twin.as_deref()), (Some("dsh --profile acp"), Some(screen.as_str())));
    let there = dsh_offered(&Config::default(), &["dsh"], false).expect("dsh is installed");
    assert_eq!((acp_command_of(&there.command), there.twin.as_deref()), (Some("dsh --profile acp"), None), "no `\u{2325}\u{21b5}` to a screen that cannot be seen");
    assert_eq!(there.other_form(), None);
    assert_eq!(there.shown(), "Thread  \u{b7}  dsh --profile acp");
}

#[test]
fn where_this_mac_has_no_profile_dsh_is_its_thread_only_in_both_windows() {
    let _home = TestHome::new("far-none");
    for local in [true, false] {
        let dsh = dsh_offered(&Config::default(), &["dsh"], local).expect("dsh is installed");
        assert_eq!((acp_command_of(&dsh.command), dsh.twin.as_deref()), (Some("dsh --profile acp"), None), "local {local}");
    }
}

#[test]
fn asked_for_in_its_own_screen_dsh_is_its_thread_in_a_window_on_another_computer_whatever_this_mac_has() {
    let home = TestHome::new("far-own");
    home.make_the_screen();
    let screen = screen_command();
    let here = dsh_offered(&asked_for_the_screen(), &["dsh"], true).expect("dsh is installed");
    assert_eq!((here.command.as_str(), here.twin.as_deref().and_then(acp_command_of)), (screen.as_str(), Some("dsh --profile acp")));
    let there = dsh_offered(&asked_for_the_screen(), &["dsh"], false).expect("dsh is installed");
    assert_eq!((acp_command_of(&there.command), there.twin.as_deref()), (Some("dsh --profile acp"), None), "the screen that was asked for is not there to start");
    drop(home);
    // And where this Mac has none either, it is the same.
    let _none = TestHome::new("far-own-none");
    let there = dsh_offered(&asked_for_the_screen(), &["dsh"], false).expect("dsh is installed");
    assert_eq!((acp_command_of(&there.command), there.twin.as_deref()), (Some("dsh --profile acp"), None));
}

#[test]
fn a_dsh_that_the_config_lists_is_as_it_was_given_in_every_window() {
    let home = TestHome::new("far-listed");
    home.make_the_screen();
    let own = AgentConfig { name: "dsh".to_string(), command: "my-dsh --flag".to_string() };
    let config = Config { agents: vec![own], ..Config::default() };
    for local in [true, false] {
        let dsh = dsh_offered(&config, &[], local).expect("a listed agent is shown whether or not it is found");
        assert_eq!((dsh.command.as_str(), dsh.twin.as_deref(), dsh.listed), ("my-dsh --flag", None, true), "local {local}");
    }
}

#[test]
fn a_dsh_that_is_not_installed_is_offered_in_neither_window_whatever_this_mac_has() {
    let home = TestHome::new("far-missing");
    for made in [false, true] {
        if made {
            home.make_the_screen();
        }
        for config in [Config::default(), asked_for_the_screen()] {
            for local in [true, false] {
                assert!(dsh_offered(&config, &["npx"], local).is_none(), "profile made {made}, local {local}");
            }
        }
    }
}

#[test]
fn every_other_agent_is_offered_alike_in_a_window_on_another_computer_and_only_dsh_differs() {
    let home = TestHome::new("far-others");
    home.make_the_screen();
    for config in [Config::default(), asked_for_the_screen(), Config::parse("acp_agents = [\"claude code\"]").unwrap()] {
        let everything: HashSet<String> = candidates(&config).iter().flat_map(|agent| agent.programs()).map(str::to_string).collect();
        let list = |local: bool| available(&candidates(&config), &everything, local);
        let (here, there) = (list(true), list(false));
        assert!(here.len() > 10 && here.iter().any(|agent| agent.name == "Claude Code" && agent.twin.is_some()), "{}", here.len());
        // The same agents in the same order, and the one that is not the same is dsh.
        assert_eq!(here.iter().map(|agent| &agent.name).collect::<Vec<_>>(), there.iter().map(|agent| &agent.name).collect::<Vec<_>>());
        let differ: Vec<&str> = here.iter().zip(&there).filter(|(a, b)| a != b).map(|(a, _)| a.name.as_str()).collect();
        assert_eq!(differ, ["dsh"], "{config:?}");
    }
}
