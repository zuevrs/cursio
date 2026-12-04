//! The plan that Antigravity's `plan` mode writes as a file (`VendorAcpQuirks::plan_in_file`): the one call that is that plan, and the calls that are near it and are not. What a real run of its `plan` mode
//! showed: no plan update and no permission, a `write_file` to `brain/ID/plan-NAME.md` in its own folder whose input has `ArtifactMetadata` (`RequestFeedback`, `UserFacing`, `Summary`) and `Content`.

use super::{CallWords, VendorId};
use serde_json::{Value, json};

const PATH: &str = "/Users/someone/.gemini/antigravity-cli/brain/7c1b2d/plan-hello-txt.md";

fn plan_input() -> Value {
    json!({
        "ArtifactMetadata": {"RequestFeedback": true, "UserFacing": true, "Summary": "Plan to make hello.txt"},
        "Content": "\n# Plan: hello.txt\n\n1. Make the file\n2. Say so\n\n",
    })
}

/// The plan's input with one of its keys left out.
fn without(key: &str) -> Value {
    let mut input = plan_input();
    input.as_object_mut().expect("the input is an object").remove(key);
    input
}

fn places(path: &str) -> Value {
    json!({"locations": [{"path": path}]})
}

/// What the card of Antigravity reads of a call of this tool, with these words.
fn read(name: Option<&str>, title: &str, input: &Value, places: Option<&Value>) -> Option<String> {
    VendorId::Antigravity.spec().acp_quirks.plan_in_file(&CallWords { title, kind: "edit", meta: None, input: Some(input), places }, name)
}

#[test]
fn the_plan_is_the_content_of_the_write_of_a_plan_file_in_its_own_folder_and_the_words_are_all_of_it() {
    let at = places(PATH);
    assert_eq!(
        read(Some("write_file"), "File ../.gemini/antigravity-cli/brain/7c1b2d/plan-hello-txt.md", &plan_input(), Some(&at)),
        Some("# Plan: hello.txt\n\n1. Make the file\n2. Say so".to_string()),
        "the plan as written, with the blank lines round it taken off"
    );
}

#[test]
fn the_file_is_known_by_the_input_or_by_the_title_where_the_frame_names_no_place() {
    let mut input = plan_input();
    input["Path"] = json!(PATH);
    assert!(read(Some("write_file"), "File x", &input, None).is_some(), "the path in the input");
    assert!(read(Some("write_file"), "File ../.gemini/antigravity-cli/brain/7c1b2d/plan-hello-txt.md", &plan_input(), None).is_some(), "the title of a frame that names no place");
    assert!(read(Some("write_file"), "write_file", &plan_input(), None).is_none(), "nothing names the file, so it is not known to be a plan");
}

#[test]
fn a_windows_path_is_read_with_either_slash() {
    let at = places(r"C:\Users\someone\.gemini\antigravity-cli\brain\7c1b2d\plan-hello-txt.md");
    assert!(read(Some("write_file"), "File x", &plan_input(), Some(&at)).is_some());
}

#[test]
fn every_other_write_is_an_ordinary_file_row() {
    let at = places(PATH);
    let with = |change: &dyn Fn(&mut Value)| {
        let mut input = plan_input();
        change(&mut input);
        input
    };
    // Another tool, or a frame that says no name of its tool.
    assert!(read(Some("read_file"), "File x", &plan_input(), Some(&at)).is_none());
    assert!(read(Some("write_to_file"), "File x", &plan_input(), Some(&at)).is_none());
    assert!(read(None, "File x", &plan_input(), Some(&at)).is_none());
    // Another word of the feedback: false, none, the word as text, no metadata at all.
    for input in [
        with(&|input| input["ArtifactMetadata"]["RequestFeedback"] = json!(false)),
        with(&|input| input["ArtifactMetadata"] = json!({"UserFacing": true})),
        with(&|input| input["ArtifactMetadata"]["RequestFeedback"] = json!("true")),
        with(&|input| input["ArtifactMetadata"] = json!(null)),
        without("ArtifactMetadata"),
    ] {
        assert!(read(Some("write_file"), "File x", &input, Some(&at)).is_none(), "{input}");
    }
    // Another path: not a plan, no dash, not Markdown, a folder that only starts with the word, a file of the project's own.
    for path in [
        "/Users/someone/.gemini/antigravity-cli/brain/7c1b2d/notes.md",
        "/Users/someone/.gemini/antigravity-cli/brain/7c1b2d/plan.md",
        "/Users/someone/.gemini/antigravity-cli/brain/7c1b2d/plan-hello.txt",
        "/Users/someone/brainy/7c1b2d/plan-hello-txt.md",
        "/Users/someone/work/project/plan-hello-txt.md",
        "/Users/someone/.gemini/antigravity-cli/brain/7c1b2d/plan-folder-md/hello.txt",
        "",
    ] {
        assert!(read(Some("write_file"), "File x", &plan_input(), Some(&places(path))).is_none(), "{path:?}");
    }
    // No words to say: no `Content`, a content that is not text, one that is blank.
    for input in [
        without("Content"),
        with(&|input| input["Content"] = json!(42)),
        with(&|input| input["Content"] = json!(" \n\t ")),
    ] {
        assert!(read(Some("write_file"), "File x", &input, Some(&at)).is_none(), "{input}");
    }
}

#[test]
fn no_other_card_reads_a_plan_from_a_file() {
    let at = places(PATH);
    for id in VendorId::ALL.into_iter().filter(|id| *id != VendorId::Antigravity) {
        let call = CallWords { title: "File x", kind: "edit", meta: None, input: Some(&plan_input()), places: Some(&at) };
        assert_eq!(id.spec().acp_quirks.plan_in_file(&call, Some("write_file")), None, "{}", id.spec().key);
    }
}
