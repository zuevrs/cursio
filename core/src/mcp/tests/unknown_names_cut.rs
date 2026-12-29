//! The name that an agent gave and a tool does not take is told back to it in the refusal, cut at 40 letters (a misspelt name is what the agent has to find). The cut is
//! where a whole cluster ends, so a flag, a family of emoji, a letter with its accent or a key cap that stands at the 40th letter is left out whole and never torn
//! (`Params::exactly` and the records of a list took `chars().take(40)`).

use super::*;
use crate::testkit::hostile;

fn tool_named(name: &str) -> Tool {
    all_tools(&Options::default()).into_iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is not a tool any more"))
}

#[test]
fn a_name_that_a_strict_tool_does_not_take_is_told_back_cut_between_whole_clusters() {
    let tool = tool_named("git_status");
    assert!(tool.strict, "the tool refuses a name that it does not list");
    hostile::each_cluster_at_the_cut(40, "yy", |what, name, kept| {
        let told = tool.take(&json!({ name: 1 })).err().expect("a name that is not listed is refused");
        assert!(told.starts_with(&format!("{kept:?} is not an argument of this tool")), "{what} at the 40th letter: {told}");
    });
}

#[test]
fn a_field_that_a_record_does_not_take_is_told_back_cut_between_whole_clusters() {
    let tool = tool_named("agent_start");
    hostile::each_cluster_at_the_cut(40, "yy", |what, name, kept| {
        let told = tool.take(&json!({ "helpers": [{ name: "x" }] })).err().expect("a field that is not listed is refused");
        assert!(told.contains(&format!("has {kept:?}, which it does not take")), "{what} at the 40th letter: {told}");
    });
}
