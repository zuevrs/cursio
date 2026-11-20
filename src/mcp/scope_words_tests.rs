//! The words that make `Options::parse` give the options back (`Options::words`), which `cursio mcp install` writes into an agent's list of servers and `cursio mcp config` prints. The tools that
//! were asked for are the tools that the agent then starts the server with: a set that says none of them (`--scope none`) said nothing at all, which is the words of the default tools.

use super::*;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn the_words_of_options_that_give_no_tools_give_no_tools_back() {
    for said in [&["--scope", "none"][..], &["--tools", "none"], &["--browser", "--scope", "none"], &["--scope", "none", "--profile", "work"]] {
        let asked = Options::parse(&words(said)).expect("a scope of none is taken");
        assert!(asked.groups.is_empty(), "{said:?} gives no tools");
        let again = Options::parse(&asked.words()).unwrap_or_else(|why| panic!("{:?} is not taken back: {why}", asked.words()));
        assert_eq!(again, asked, "{said:?} said as {:?}", asked.words());
    }
}

#[test]
fn the_words_of_every_other_set_of_tools_give_it_back_all_the_same() {
    for said in [&[][..], &["--read-only"], &["--panes"], &["--all"], &["--scope", "read,browser,git"], &["--screen-only", "Safari", "--profile", "work"], &["--publish", "--read-only"]] {
        let asked = Options::parse(&words(said)).expect("options are taken");
        assert_eq!(Options::parse(&asked.words()).expect("its words are taken"), asked, "{said:?}");
    }
}
