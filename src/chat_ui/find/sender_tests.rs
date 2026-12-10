//! The find bar over the Thread of a helper: a prompt that another agent sent has its mark in front of its words (`control::tagged`), and the row shows the words under a head that names the sender.
//! What is looked in is what the row shows, so a word of the mark that the window leaves off is no match.
use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn a_prompt_that_another_agent_sent_is_found_by_its_words_and_by_the_name_in_its_head_and_not_by_its_mark() {
    let items = vec![user("[cursio: from pane 3 (lead)] fix the build"), user("[cursio: from pane 4] run the tests"), user("a pane of glass")];
    assert_eq!(matches(&items, "fix the build"), vec![0]);
    assert_eq!(matches(&items, "lead"), vec![0], "the head says who sent it");
    assert!(matches(&items, "cursio").is_empty(), "the mark is not shown");
    assert!(matches(&items, "from").is_empty(), "nor is any word of it");
    // A sender whose pane has no name is `pane 4` in its head, and that is shown.
    assert_eq!(matches(&items, "pane 4"), vec![1]);
    assert_eq!(matches(&items, "pane"), vec![1, 2], "the pane of the first one is in the mark, which is no word of the row");
    // A word in two lines is read over the head and the words, as the row shows them.
    assert_eq!(matches(&items, "lead\nfix the"), vec![0]);
}
