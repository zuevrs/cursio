//! Tests only: what the page that tells a person where Cursor Agent's hooks go says of it (b2818). Cursio writes them to `hooks.json` in the `.cursor` folder of the home
//! folder whatever `CURSOR_CONFIG_DIR` says (`env_folders_tests` pins that, with the variable set in a child of the test binary), because the program reads its hooks
//! from there and from nowhere else; its own folder for the rest (`cursor_store::base_of`) follows the variable, and its hooks do not. The page said that every agent's
//! settings move with its variable and listed this one, which sent a person who set the variable to look for hooks in a folder that Cursor Agent never reads.

/// The paragraphs of the page about the agents, which the blank lines divide.
fn paragraphs() -> Vec<String> {
    crate::testkit::tree::read("docs/agents.md").replace("\r\n", "\n").split("\n\n").map(str::to_string).collect()
}

#[test]
fn the_page_says_where_the_hooks_of_cursor_agent_are_and_that_its_variable_does_not_move_them() {
    let about_it: Vec<String> = paragraphs().into_iter().filter(|paragraph| paragraph.contains("CURSOR_CONFIG_DIR") && paragraph.contains("hooks.json")).collect();
    assert_eq!(about_it.len(), 1, "one paragraph of docs/agents.md says where Cursor Agent's hooks.json is and what `CURSOR_CONFIG_DIR` has to do with it: {about_it:?}");
    let said = &about_it[0];
    for fact in ["Cursor Agent", "`hooks.json`", "`.cursor`", "home folder", "whatever `CURSOR_CONFIG_DIR` says"] {
        assert!(said.contains(fact), "the paragraph does not say {fact}: {said}");
    }
}
