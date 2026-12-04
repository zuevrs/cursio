//! What a Thread that had Cursio's tools says when it goes to its agent's own screen, for an agent whose screen tells its model that they went (`vendors::screen_tools`).
//!
//! The tools of a Thread are the session's: `session/new` and `session/load` carry the server, and a Thread that comes back to the session is given them again. The agent's own screen is a
//! program of its own that starts only the tools on the agent's own list, so for the person it is a screen without Cursio. Droid says so to its model at the first turn there (`MCP server "cursio"
//! disconnected or was disabled`) and its model tells the person that the integration broke. So the pane says first, once the screen is up, in the quiet line that a switch already has
//! (`then_says`), and names the way to have the tools on that screen too: the Tools page puts Cursio on the agent's own list. That is a change for every start of the agent, Threads with
//! no tools too, so the window never makes it on its own.
//!
//! And the Thread that comes back from that screen has the tools again, which a line of the model's on the screen (that Cursio had disconnected) does not say: where a line was sent there the
//! pane says, once the Thread is up, that the tools are back (`given_back`).

use crate::mcp_setup::{Agent, Listed};
use crate::sessions::Product;

/// The words to say once the screen is up, or none. Said when the agent's screen tells its model that the tools went, the Thread had some (its line says `--tools` with a scope that gives
/// tools) and Cursio is known not to be on the agent's own list (`not_on_its_list` is asked last, and only then, so that a file is read for nothing else). A Thread with no tools, a line that is
/// not known and a list that cannot be read say nothing.
pub(super) fn left_behind(product: Product, thread_line: Option<&str>, not_on_its_list: impl FnOnce() -> bool) -> Option<String> {
    let card = product.spec();
    if !crate::vendors::screen_tools::tells_its_model(card.id) || !card.mcp_install {
        return None;
    }
    if !thread_line.is_some_and(crate::agents::chat_line_has_tools) || !not_on_its_list() {
        return None;
    }
    Some(tr_f!("{agent}'s own screen has none of Cursio's tools: only the Thread has them. Give, in Settings, Tools, puts them on its own list.", agent = product.name()))
}

/// The words to say once the Thread is up again, for a Thread that comes back from the agent's own screen, or none. The model of a screen that tells it that Cursio's tools went says so to the
/// person after the first line sent there, and what it said stays among the rows of the Thread that comes back, which has the tools again: left alone it reads as if they were gone now. The pane
/// says that they are back, once, in its own words and never in the agent's. `thread_line` is the line as it will be typed (with the level of tools that the Thread is given), `sent_on_the_screen` is
/// whether a line was sent into the agent while its screen was up (a screen where nothing was sent has told its model nothing), and `not_on_its_list` is asked last, and only then, as `left_behind`
/// asks it. A Thread with no tools, a screen that sent nothing and a list that has Cursio say nothing.
pub(super) fn given_back(product: Product, thread_line: &str, sent_on_the_screen: bool, not_on_its_list: impl FnOnce() -> bool) -> Option<String> {
    if !crate::vendors::screen_tools::tells_its_model(product.spec().id) || !sent_on_the_screen || !crate::agents::chat_line_has_tools(thread_line) || !not_on_its_list() {
        return None;
    }
    Some(tr_f!("Cursio's tools are back in this Thread. {agent}'s own screen had none of them.", agent = product.name()))
}

/// Whether Cursio is known not to be on the agent's own list on this computer, as the Tools page reads it.
pub(super) fn not_on_its_list(product: Product) -> bool {
    Agent::try_from(product.id()).is_ok_and(|agent| lacks(agent, &crate::mcp_setup::list_of(agent)))
}

/// Whether the list at `path` is read and has no entry of Cursio's. A list that cannot be read is not known to lack it, and the Tools page says so on its own.
fn lacks(agent: Agent, path: &std::path::Path) -> bool {
    crate::mcp_setup::listed_in(agent, path) == Listed::Not
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;
    use std::cell::Cell;
    use std::path::PathBuf;

    /// What the window records for a Thread of Droid that was begun with the tools of the settings, and for one that was begun with none.
    const WITH_TOOLS: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" --tools panes -- droid exec --output-format acp";
    const WITHOUT: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" -- droid exec --output-format acp";

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-switch-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_thread_with_tools_that_goes_to_droids_screen_says_what_the_screen_lacks_and_where_the_way_is() {
        let words = left_behind(Product::Droid, Some(WITH_TOOLS), || true).expect("a line to say");
        assert!(words.contains("Droid") && words.contains("Settings"), "{words}");
        assert!(!words.contains('{'), "no hole is left in it: {words}");
    }

    #[test]
    fn nothing_is_said_for_a_thread_without_tools_a_line_that_is_not_known_or_a_list_that_has_cursio() {
        assert_eq!(left_behind(Product::Droid, Some(WITHOUT), || true), None);
        assert_eq!(left_behind(Product::Droid, Some("droid --resume 1"), || true), None);
        assert_eq!(left_behind(Product::Droid, None, || true), None);
        assert_eq!(left_behind(Product::Droid, Some(WITH_TOOLS), || false), None);
    }

    #[test]
    fn the_list_is_read_last_and_only_for_a_thread_with_tools_of_an_agent_that_says_it() {
        for product in Product::all() {
            let asked = Cell::new(false);
            let said = left_behind(*product, Some(WITH_TOOLS), || {
                asked.set(true);
                true
            });
            assert_eq!(said.is_some(), *product == Product::Droid, "{}", product.name());
            assert_eq!(asked.get(), *product == Product::Droid, "{}: the file is read for no other agent", product.name());
        }
        let asked = Cell::new(false);
        assert_eq!(
            left_behind(Product::Droid, Some(WITHOUT), || {
                asked.set(true);
                true
            }),
            None
        );
        assert!(!asked.get(), "a Thread with no tools has nothing to lose, so no file is read for it");
    }

    #[test]
    fn a_thread_that_comes_back_from_droids_screen_says_its_tools_are_back_only_where_a_line_was_sent_there() {
        let words = given_back(Product::Droid, WITH_TOOLS, true, || true).expect("a line to say");
        assert!(words.contains("Droid") && !words.contains('{'), "no hole is left in it: {words}");
        assert_eq!(given_back(Product::Droid, WITH_TOOLS, false, || true), None, "nothing was sent on the screen, so its model said nothing to the person");
        assert_eq!(given_back(Product::Droid, WITHOUT, true, || true), None, "a Thread that has no tools has none to say are back");
        assert_eq!(given_back(Product::Droid, "droid --resume 1", true, || true), None, "a line that is no Thread of Cursio's has none");
        assert_eq!(given_back(Product::Droid, WITH_TOOLS, true, || false), None, "Cursio is on the agent's own list, so the screen had the tools too");
    }

    #[test]
    fn the_list_is_read_last_and_for_no_agent_that_does_not_tell_its_model_when_a_thread_comes_back() {
        for product in Product::all() {
            let asked = Cell::new(false);
            let said = given_back(*product, WITH_TOOLS, true, || {
                asked.set(true);
                true
            });
            assert_eq!(said.is_some(), *product == Product::Droid, "{}", product.name());
            assert_eq!(asked.get(), *product == Product::Droid, "{}: the file is read for no other agent", product.name());
        }
        for (line, sent) in [(WITHOUT, true), (WITH_TOOLS, false)] {
            let asked = Cell::new(false);
            let said = given_back(Product::Droid, line, sent, || {
                asked.set(true);
                true
            });
            assert_eq!(said, None);
            assert!(!asked.get(), "a Thread with no tools, or a screen that sent nothing, has nothing to correct, so no file is read for it");
        }
    }

    #[test]
    fn a_list_without_cursio_or_with_no_file_lacks_it_and_one_that_has_it_or_cannot_be_read_does_not_say_so() {
        let agent = Agent::try_from(VendorId::Droid).expect("Droid is an agent that has a list");
        let dir = folder("lacks");
        let list = dir.join("mcp.json");
        // No file: nothing is on the list.
        assert!(lacks(agent, &list));
        std::fs::write(&list, r#"{"mcpServers": {"other": {"type": "stdio", "command": "/bin/other", "args": []}}}"#).unwrap();
        assert!(lacks(agent, &list), "a list of other servers");
        std::fs::write(&list, r#"{"mcpServers": {"cursio": {"type": "stdio", "command": "/opt/cursio/cursio", "args": ["mcp"], "disabled": false}}}"#).unwrap();
        assert!(!lacks(agent, &list), "Cursio is on it");
        std::fs::write(&list, "{ no").unwrap();
        assert!(!lacks(agent, &list), "a file that is not JSON is not known to lack Cursio");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
