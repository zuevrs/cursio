//! The head of the host's own file is the account of what a plugin may declare that its author reads first, and a limit written there as a number in words stays as it was when the host's own number
//! moves: the layers of a scene were `sixty-four` there after the host held ninety-six. The head says the number that the host holds, or names the constant.

use crate::plugin_proto::{MAX_BACKGROUNDS, MAX_BACKGROUND_LAYERS};

/// The head of `plugin_host.rs` (its `//!` lines) as one run of words, so that a sentence that wraps to the next line is found as it is read.
fn head() -> String {
    let lines: Vec<&str> = crate::testkit::tree::read("core/src/plugin_host.rs").lines().take_while(|line| line.starts_with("//!")).map(|line| line.trim_start_matches("//!")).collect();
    lines.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_head_gives_the_layers_of_a_scene_and_the_scenes_of_a_plugin_as_the_host_holds_them() {
    let head = head();
    assert!(head.contains("`[[backgrounds]]`"), "the head has no account of the scenes any more: this test has nothing to read");
    assert!(
        head.contains(&format!("at most {MAX_BACKGROUNDS} for a plugin")),
        "the head does not say that a plugin may declare {MAX_BACKGROUNDS} scenes: {:?}",
        head.split("`[[backgrounds]]`").nth(1).map(|rest| rest.chars().take(120).collect::<String>())
    );
    assert!(
        head.contains(&format!("from one to {MAX_BACKGROUND_LAYERS} layers")) || head.contains("from one to `MAX_BACKGROUND_LAYERS` layers"),
        "the head does not say that a scene may have {MAX_BACKGROUND_LAYERS} layers: {:?}",
        head.split("A scene has").nth(1).map(|rest| rest.chars().take(80).collect::<String>())
    );
}
