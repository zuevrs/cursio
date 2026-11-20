//! The options of `cursio mcp install` and `uninstall` are the options of `cursio mcp`, and are said in the words that it takes them in: `--scope SET` (or `--tools SET`) is two words, and the set
//! is a word of its own that is no agent and not `all` the agents. `read` took every word that does not begin with a dash for the name of an agent, and so `install --scope read` was "read is not an
//! agent that can have tools", `install --scope all` was every agent and a scope that wants a word, and only `--scope=read` was taken.

use super::*;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn the_scope_of_an_install_is_taken_in_two_words_as_cursio_mcp_takes_it() {
    let every_group = ["--panes", "--browser", "--screen", "--project", "--publish", "--plugins"];
    for (said, serve) in [
        (&["--scope", "read"][..], &["--read-only"][..]),
        (&["--tools", "panes"], &["--panes"]),
        (&["--scope", "read,browser"], &["--browser", "--read-only"]),
        (&["--scope", "all"], &every_group),
        (&["--scope=read"], &["--read-only"]),
        (&["--dry-run", "--scope", "panes", "--profile", "work"], &["--panes", "--profile", "work"]),
    ] {
        let asked = read(&words(said)).unwrap_or_else(|why| panic!("{said:?} is refused: {why}"));
        assert_eq!(asked.serve, words(serve), "{said:?}");
        assert!(asked.all, "{said:?} names no agent, so it is for the agents that are there");
    }
    // An agent that is named stays named, and what comes after the scope is not taken for another.
    let asked = read(&words(&["claude", "--scope", "all"])).expect("an agent and a scope");
    assert_eq!(asked.agents, vec![Agent::Claude]);
    assert!(!asked.all);
    assert_eq!(asked.serve, words(&every_group));
    // A scope that is not said is told, and so is a word that is no scope.
    assert_eq!(read(&words(&["--scope"])).err().as_deref(), Some("--scope wants a scope"));
    assert!(read(&words(&["--scope", "nonsense"])).is_err());
}
