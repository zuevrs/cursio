//! How Antigravity's card says the calls that write a file (`reword_call`). The frames are the real ones of 1.5.14 (`captures/antigravity-2026-12-11-edit`): kind `edit`, the title `File big.txt`, and the whole path in
//! `locations`. The plan that the agent writes into its own folder has the same title where no place is named, and `plan_in_file` finds the plan by it, so that file is left as it came.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

/// What the card says of a call with this kind and title, and the places it named.
fn said(kind: &str, title: &str, places: Option<&Value>) -> Option<Reworded> {
    VendorId::Antigravity.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places })
}

#[test]
fn a_write_titled_file_and_a_name_is_said_as_an_edit_of_the_path_that_the_call_named() {
    let named = json!({"locations": [{"path": "/tmp/work/big.txt"}]});
    assert_eq!(said("edit", "File big.txt", Some(&named)), Some(Reworded::titled("Edit /tmp/work/big.txt")));
    // Where it named no place the name is what there is.
    assert_eq!(said("edit", "File big.txt", None), Some(Reworded::titled("Edit big.txt")));
    assert_eq!(said("edit", "  File my notes.txt ", None), Some(Reworded::titled("Edit my notes.txt")));
}

#[test]
fn a_file_of_the_agents_own_folder_and_a_title_that_only_looks_like_a_write_are_left_as_they_came() {
    let plan = json!({"locations": [{"path": "/home/someone/.gemini/antigravity-cli/brain/S1/plan.md"}]});
    assert_eq!(said("edit", "File plan.md", Some(&plan)), None, "the plan is found by `plan_in_file`, not worded as a file");
    assert_eq!(said("edit", "File ../home/.gemini/antigravity-cli/brain/S1/plan.md", None), None, "a frame that names the place only by its title");
    for (kind, title) in [
        ("other", "File big.txt"),
        ("execute", "File big.txt"),
        ("edit", "File"),
        ("edit", "File   "),
        ("edit", "Files big.txt"),
        ("edit", "file big.txt"),
        ("edit", "Create and Overwrite big.txt"),
        ("edit", "File a\nb"),
        ("edit", "Edit big.txt"),
    ] {
        assert_eq!(said(kind, title, None), None, "{kind} {title:?}");
    }
}
