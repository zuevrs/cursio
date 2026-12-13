//! How Hermes Agent's card says the calls of its tools that write a file, patch one and search for files (`reword_call`). The titles are the real ones of 0.23.2 and 1.0.0
//! (`captures/hermes-0.23.2-search-run-read-write`: `write_file: /tmp/work/AGENTS.md` and `search_files: *`; `captures/hermes-1.0.0-edit`: `patch: big.txt`), each with the kind that the agent gave it.
//! The rest are the shapes that only look like those, which must be left as they came.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

/// What the card says of a call with this kind and title, and the places it named.
fn said(kind: &str, title: &str, places: Option<&Value>) -> Option<Reworded> {
    VendorId::Hermes.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places })
}

#[test]
fn a_write_a_patch_and_a_search_are_said_without_the_agents_name_for_the_tool() {
    let written = json!({"locations": [{"path": "/tmp/work/AGENTS.md"}]});
    assert_eq!(said("edit", "write_file: /tmp/work/AGENTS.md", Some(&written)), Some(Reworded::titled("Write /tmp/work/AGENTS.md")));
    // The file is the one that the call named, which is the whole path where the title gave a short one, and the name after the colon where the call named none.
    let patched = json!({"locations": [{"path": "/tmp/work/big.txt"}]});
    assert_eq!(said("edit", "patch: big.txt", Some(&patched)), Some(Reworded::titled("Edit /tmp/work/big.txt")));
    assert_eq!(said("edit", "patch: big.txt", None), Some(Reworded::titled("Edit big.txt")));
    assert_eq!(said("edit", "  write_file:   my notes.txt ", None), Some(Reworded::titled("Write my notes.txt")));
    // What a search was for is what the agent gave it, the places that it names are not the pattern.
    let searched = json!({"locations": [{"path": "/tmp/work"}]});
    assert_eq!(said("search", "search_files: *", Some(&searched)), Some(Reworded::titled("Search *")));
    assert_eq!(said("search", "search_files: TODO", None), Some(Reworded::titled("Search TODO")));
}

#[test]
fn a_title_that_only_looks_like_one_of_them_is_left_as_it_came() {
    for (kind, title) in [
        // The tool of another kind: only the kind that the agent gave the tool says that the call is this one.
        ("other", "write_file: a.txt"),
        ("read", "patch: a.txt"),
        ("edit", "search_files: a"),
        ("search", "write_file: a.txt"),
        ("execute", "search_files: a"),
        // Nothing after the colon, or a line break in it.
        ("edit", "write_file:"),
        ("edit", "write_file:   "),
        ("edit", "patch: a\nb"),
        ("search", "search_files:"),
        ("search", "search_files: a\nb"),
        // Another name, another case and words that only end or begin like the name of the tool.
        ("edit", "overwrite_file: a.txt"),
        ("edit", "Write_file: a.txt"),
        ("edit", "write_file a.txt"),
        ("edit", "do write_file: a.txt"),
        ("edit", "Write a.txt"),
        ("search", "Search *"),
        ("search", "research_files: a"),
        ("edit", ""),
    ] {
        assert_eq!(said(kind, title, None), None, "{kind} {title:?}");
    }
}
