//! The two acts that b2578 added to the `cursio://` links (`deeplink`): `open?folder=PATH` names a folder of this computer written in full, and `agent=KEY` on a prompt makes its Thread the one
//! of that agent. A link is written by a stranger, so what is pinned is what gets through (a whole path of one line that hides nothing, the key of an agent that Cursio knows) and that neither
//! carries more than it says: the folder is only read here (the window looks at it), and the words of a prompt go on a line and are never sent.

use crate::deeplink::{Link, MOST_FOLDER, MOST_TEXT, Refusal, SCHEME, parse};
use crate::sessions::Product;

/// A folder written in full the way this system writes one.
#[cfg(windows)]
const FULL: &str = r"C:\Users\me\My Project";
#[cfg(not(windows))]
const FULL: &str = "/Users/me/My Project";

/// What an address writes for `text`: every byte but a letter, a digit and `-._~` as `%XX`.
fn escaped(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

fn folder_link(path: &str) -> String {
    format!("cursio://open?folder={}", escaped(path))
}

fn taken(url: &str) -> Link {
    match parse(url) {
        Some(Ok(link)) => link,
        other => panic!("{url:?} should be a link, and is {other:?}"),
    }
}

fn refused(url: &str) -> Refusal {
    match parse(url) {
        Some(Err(why)) => why,
        other => panic!("{url:?} should be refused, and is {other:?}"),
    }
}

#[test]
fn a_folder_written_in_full_is_taken_as_it_was_written_and_a_plus_is_a_space() {
    assert_eq!(taken(&folder_link(FULL)), Link::Folder(FULL.to_string()));
    let plus = FULL.replace(' ', "+").replace('/', "%2F").replace('\\', "%5C").replace(':', "%3A");
    assert_eq!(taken(&format!("cursio://open?folder={plus}")), Link::Folder(FULL.to_string()));
    // The act and the name of its field are read in any case, as the other acts' are; another field beside it is none of its business, and a fragment belongs to the page.
    assert_eq!(taken(&format!("CURSIO://Open?FOLDER={}&x=1#more", escaped(FULL))), Link::Folder(FULL.to_string()));
    // A folder has no words for the line of a Thread: nothing is typed anywhere.
    assert_eq!(taken(&folder_link(FULL)).line(), None);
}

#[test]
fn a_folder_that_is_not_a_whole_path_is_refused_and_so_is_a_share_of_another_computer() {
    for url in [
        "cursio://open",
        "cursio://open?folder=",
        "cursio://open?folder=%20%20",
        "cursio://open?folder=src",
        "cursio://open?folder=.",
        "cursio://open?folder=..%2F..",
        "cursio://open?folder=~",
        "cursio://open?folder=%7E%2Fprojects",
        "cursio://open?path=%2Ftmp",
        // A share: the system signs in to that computer the moment the window looks at the folder, so a link never reaches one.
        "cursio://open?folder=%5C%5Cattacker%5Cshare",
        "cursio://open?folder=%2F%2Fattacker%2Fshare",
        "cursio://open?folder=%5C%5C%3F%5CC%3A%5Cx",
        "cursio://open?folder=%5C%5C.%5Cpipe%5Cx",
    ] {
        assert_eq!(refused(url), Refusal::NotAFolder, "{url}");
    }
}

#[test]
fn a_folder_that_hides_something_or_gives_a_field_twice_or_is_too_long_is_refused_for_that() {
    for hidden in ["%00", "%1B", "%0A", "%0D", "%09", "%E2%80%AE", "%E2%80%8B", "%EF%BB%BF", "%F3%A0%80%81"] {
        let url = format!("{}{hidden}x", folder_link(FULL));
        assert_eq!(refused(&url), Refusal::Hidden, "{hidden}");
    }
    assert_eq!(refused(&format!("{}&folder={}", folder_link(FULL), escaped(FULL))), Refusal::Malformed, "two readings of one link");
    let at_most = format!("{FULL}/{}", "a".repeat(MOST_FOLDER - FULL.chars().count() - 1));
    assert_eq!(at_most.chars().count(), MOST_FOLDER);
    assert_eq!(taken(&folder_link(&at_most)), Link::Folder(at_most.clone()), "the longest that is taken");
    assert_eq!(refused(&folder_link(&format!("{at_most}a"))), Refusal::NotAFolder, "one character over");
}

#[test]
fn a_prompt_with_the_key_of_an_agent_is_for_a_thread_of_that_agent_and_one_without_it_is_the_plain_prompt() {
    let key = Product::all()[0].key();
    assert_eq!(taken(&format!("cursio://prompt?agent={key}&text=fix%20it")), Link::AgentPrompt { agent: key.to_string(), text: "fix it".to_string() });
    // The key is read in any case and is kept as the agent's own; the order of the fields does not matter.
    assert_eq!(taken(&format!("cursio://prompt?text=fix+it&agent={}", key.to_uppercase())), Link::AgentPrompt { agent: key.to_string(), text: "fix it".to_string() });
    for url in ["cursio://prompt?text=fix", "cursio://prompt?agent=&text=fix", "cursio://prompt?agent=%20&text=fix"] {
        assert_eq!(taken(url), Link::Prompt("fix".to_string()), "{url}: no agent is the prompt that was there before");
    }
    // The words go on a line, as a plain prompt's do; nothing is sent by the link.
    assert_eq!(taken(&format!("cursio://prompt?agent={key}&text=a%20b")).line(), Some("a b".to_string()));
}

#[test]
fn every_agent_that_keeps_sessions_can_be_named_and_a_name_that_is_none_is_refused_for_that_reason() {
    for &product in Product::all() {
        let url = format!("cursio://prompt?agent={}&text=hi", product.key());
        assert_eq!(taken(&url), Link::AgentPrompt { agent: product.key().to_string(), text: "hi".to_string() }, "{url}");
    }
    for name in ["nobody", "cla%E2%80%8Bude", "..%2F..%2Fbin%2Fsh", "claude%20--dangerously-skip-permissions", "claude%0Arm", "%00", "-p"] {
        assert_eq!(refused(&format!("cursio://prompt?agent={name}&text=hi")), Refusal::NotAnAgent, "{name}");
    }
}

#[test]
fn the_words_of_a_prompt_for_an_agent_are_read_as_strictly_as_those_of_any_prompt() {
    let key = Product::all()[0].key();
    assert_eq!(refused(&format!("cursio://prompt?agent={key}")), Refusal::NoText);
    assert_eq!(refused(&format!("cursio://prompt?agent={key}&text=%20")), Refusal::NoText);
    assert_eq!(refused(&format!("cursio://prompt?agent={key}&text=a%E2%80%AEb")), Refusal::Hidden);
    assert_eq!(refused(&format!("cursio://prompt?agent={key}&text={}", "a".repeat(MOST_TEXT + 1))), Refusal::TooMuchText);
    assert_eq!(refused(&format!("cursio://prompt?agent={key}&agent={key}&text=a")), Refusal::Malformed);
}

#[test]
fn the_command_line_and_the_parser_start_a_link_with_the_same_words() {
    assert_eq!(crate::open_door::LINK_START, format!("{SCHEME}://"));
    assert!(crate::control::is_link_word(&folder_link(FULL)));
}
