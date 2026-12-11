//! The backticks of a command are the command's, and only the ones that an adapter put round it are not. `Copy Command` and `Open in Terminal Pane` took every backtick off both ends of the
//! words of a call, so a command that ends in a substitution (`ls `pwd``) went to the clipboard and into the shell as `ls `pwd`, with a backtick left open. Pure: the call is told to a log and
//! the lines of its menu are read, no window and no agent.

use crate::chat::{ChatLog, Event, Item};
use crate::chat_ui::row_menu::{Entry, entries};

/// The lines of the menu of an `execute` call that was told with this title (and the words it was given beside it).
fn menu_of(title: &str, args: Option<&str>) -> Vec<Entry> {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::ToolBegan { id: "1".into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: args.map(str::to_string) });
    let tool = log.items.iter().find_map(|item| if let Item::Tool(tool) = item { Some(tool.clone()) } else { None }).expect("the call");
    entries(&tool, false)
}

/// The two lines of a command's menu for `command`: the shell takes it typed, and the clipboard takes it copied.
fn lines_for(command: &str) -> Vec<Entry> {
    vec![Entry::OpenInTerminal(command.to_string()), Entry::CopyCommand(command.to_string())]
}

#[test]
fn a_command_that_ends_in_a_substitution_is_copied_and_typed_with_the_backtick_that_closes_it() {
    // As the agent said it, and with the pair that an adapter puts round a command, and with the verb that may stand before it.
    for title in ["ls `pwd`", "`ls `pwd``", "Run ls `pwd`", "Run `ls `pwd``"] {
        assert_eq!(menu_of(title, None), lines_for("ls `pwd`"), "{title}");
    }
}

#[test]
fn a_command_that_begins_with_a_substitution_keeps_the_backtick_that_opens_it() {
    for title in ["`pwd`/bin/ls", "``pwd`/bin/ls`", "Run `pwd`/bin/ls"] {
        assert_eq!(menu_of(title, None), lines_for("`pwd`/bin/ls"), "{title}");
    }
}

#[test]
fn a_command_given_beside_the_words_of_its_title_keeps_its_substitution_too() {
    // omp words a call by what it is for and says the command apart, with a pair round it or without.
    for given in ["ls `pwd`", "`ls `pwd``"] {
        assert_eq!(menu_of("Running the listing", Some(given)), lines_for("ls `pwd`"), "{given}");
    }
}

#[test]
fn a_command_in_a_pair_or_a_fence_of_backticks_is_the_command_alone() {
    assert_eq!(menu_of("`cargo test --lib`", None), lines_for("cargo test --lib"));
    assert_eq!(menu_of("Run `cargo test --lib`", None), lines_for("cargo test --lib"));
    // A fence of three round a command on a line of its own: the lines of the fence are not part of it.
    assert_eq!(menu_of("```\ncargo test --lib\n```", None), lines_for("cargo test --lib"));
    assert_eq!(menu_of("```cargo test --lib```", None), lines_for("cargo test --lib"));
}
