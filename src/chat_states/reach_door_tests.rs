//! The copy of a failed request (`Copy request ID`) says what the card of the failure said: where the road to an agent's servers is what failed, the one plain sentence that names them
//! (`thread_states::reach`), and where it is not, or where the agent has no servers of its own, the line of the table as ever. Logic only: what a program said is a text.

use crate::chat_msgs::failure_copy;
use crate::thread_states::plain_error;

/// The agent, what its program said, and the sentence that the card and the copy both say.
const DOORS: &[(&str, &str, &str)] = &[
    ("Claude Code", "API Error: Unable to connect to API (ConnectionRefused)", "Cursio cannot reach Claude\u{2019}s servers from this network"),
    ("Codex", "403 Country, region, or territory not supported", "OpenAI\u{2019}s servers do not serve this country or network"),
    ("Codex", "error sending request for url (https://api.openai.com/v1/responses): operation timed out", "OpenAI\u{2019}s servers did not answer in time"),
    ("Gemini CLI", "getaddrinfo ENOTFOUND generativelanguage.googleapis.com", "This network could not find Google\u{2019}s servers"),
];

#[test]
fn the_copy_of_a_request_says_the_sentence_that_the_card_said_and_what_the_program_said_below_it() {
    for (who, said, sentence) in DOORS {
        let copy = failure_copy(said, who, 1_000);
        assert!(copy.lines().any(|line| line == *sentence), "{who}: the copy of the request says what the card said:\n{copy}");
        // What the program said stays below the sentence, whole, for the person who sends the id on with what goes with it.
        let kept = crate::chat_states::clean_error_words(said);
        assert!(!kept.is_empty() && copy.lines().any(|line| line == kept), "{who}: the program's own words are kept:\n{copy}");
    }
}

#[test]
fn the_copy_of_a_request_of_an_agent_with_no_servers_of_its_own_says_the_line_of_the_table() {
    for who in ["omp", "OpenCode", "dsh", "Mine", ""] {
        let said = "read ECONNRESET";
        let copy = failure_copy(said, who, 1_000);
        assert!(copy.lines().any(|line| line == plain_error(said).line), "{who:?}: the line of the table:\n{copy}");
        assert!(!copy.contains("servers"), "{who:?}: no servers are named for an agent that has none:\n{copy}");
    }
}
