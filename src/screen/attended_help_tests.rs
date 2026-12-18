//! What `cursio screen attended --help` says: the tool as an agent is offered it, read from the command itself by the agent that its Thread told of the command (`briefing::Fact::Window`). The command that
//! answers it looks for no door, asks nothing of any window and lends nothing, so these tests need no host, no socket and no window.

use super::*;

fn said(words: &[&str]) -> Done {
    attended_command(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn help_prints_the_tool_as_it_is_offered_and_asks_nothing() {
    let tool = attended_agent::mcp::tool();
    for word in ["--help", "-h", "help"] {
        let (status, text) = said(&[word]).expect("the contract is told");
        assert_eq!(status, 0, "{word}");
        // The tool's own words, as it gives them, and the name that it is listed by.
        for key in ["title", "description", "name"] {
            let own = tool[key].as_str().expect("the tool has it");
            assert!(text.contains(own), "{word}: {key}");
        }
        // What it takes is the tool's input as the tool lists it, and nothing else: printed back it is the very schema, with every operation in it.
        let marker = "The input of the call:\n";
        let at = text.find(marker).unwrap_or_else(|| panic!("{word}: no input is printed: {text}")) + marker.len();
        let printed: serde_json::Value = serde_json::from_str(text[at..].trim()).expect("the input is printed as JSON");
        assert_eq!(printed, tool["inputSchema"], "{word}");
        let operations = printed["properties"]["op"]["enum"].as_array().expect("the operations are listed");
        assert!(operations.iter().any(|operation| operation == "preview") && operations.iter().any(|operation| operation == "stop"), "{operations:?}");
        // The same words every time it is asked.
        assert_eq!(said(&[word]).expect("told again").1, text, "{word}");
    }
}

#[test]
fn help_says_what_is_refused_and_what_each_status_means_and_names_nobody() {
    let (_, text) = said(&["--help"]).expect("the contract is told");
    // The contract that the host keeps, as a caller must know it: what is lent and when, who is never believed, and the three statuses.
    for part in ["says Go in your Thread", "after a Stop", "another Thread", "not believed", "Exit 0", "1 when", "2 when"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // It tells no one's name, folder or number of this machine: it is the same text for every Thread.
    assert!(!text.contains("/Users") && !text.contains("thread-"), "{text}");
}

#[test]
fn any_other_word_is_still_refused_before_anything_is_read_or_spoken_to() {
    for words in [&["now"][..], &["--help", "now"], &["now", "--help"], &["--version"]] {
        let refused = said(words).expect_err("a word that the command does not take");
        assert!(refused.contains("takes no words") && refused.contains("--help"), "{words:?}: {refused}");
    }
}
