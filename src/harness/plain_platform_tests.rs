//! The wrapper that stands in front of the platform answers for a script only while a script drives the run. The Mac's window has it too, for its text system (`text_of`), and
//! there every call that a script would answer must be the real platform's, so that the window does as it does without the wrapper.
//!
//! The platform cannot be made in a test (see `idle_sleep_tests`), so this reads the wrapper as it is written in the file: every method of it reaches the real platform, and a
//! method that has an answer of the script's own says `self.scripted` before it gives it. A method that the trait has a body for is left out of the wrapper without a compile error,
//! so after a new version of GPUI the list of what the Mac's own `impl Platform` answers is read again against the wrapper.
use super::*;

/// The methods of `impl gpui_kit::Platform for ScriptedPlatform`: the name of each and its text up to the next.
fn methods() -> Vec<(String, String)> {
    let source = crate::testkit::tree::read("src/harness.rs");
    let platform = source.split("impl gpui_kit::Platform for ScriptedPlatform {").nth(1).expect("the scripted platform is in the file");
    let platform = platform.split("\n}\n").next().expect("the scripted platform ends");
    platform
        .split("\n    fn ")
        .skip(1)
        .map(|method| {
            let name = method.split('(').next().expect("a method has a name").trim().to_string();
            (name, method.to_string())
        })
        .collect()
}

#[test]
fn every_method_of_the_wrapper_reaches_the_real_platform_but_the_text_system() {
    let methods = methods();
    assert!(methods.len() > 60, "the wrapper has its methods, found {}", methods.len());
    for (name, text) in &methods {
        if name == "text_system" {
            continue;
        }
        assert!(text.contains(&format!("self.inner.{name}(")), "`{name}` of the wrapper does not reach the platform's own `{name}`, so a window with no script would not have it: {text}");
    }
}

#[test]
fn an_answer_of_the_script_is_given_only_to_a_run_that_a_script_drives() {
    for (name, text) in methods() {
        let scripts_own = ["PATH_PROMPTS", "ask_for_a_new_path(", "no_idle_sleep_guard(", "self.clipboard."].iter().any(|word| text.contains(word));
        if scripts_own {
            assert!(text.contains("if !self.scripted"), "`{name}` gives an answer of the script's own to a window that no script drives: {text}");
        }
    }
}

#[test]
fn what_the_mac_answers_by_itself_and_the_trait_has_a_body_for_is_handed_on() {
    // The trait has a body for each of these (a refusal), and the Mac's platform answers each of them itself: left out, the wrapper would compile and give that refusal in the Mac's place.
    // Both versions of GPUI that the window is built with have the same methods, and this is the only one of them that the wrapper would otherwise miss.
    let methods = methods();
    for name in ["write_credentials_if_not_exists"] {
        let (_, text) = methods.iter().find(|(has, _)| has == name).unwrap_or_else(|| panic!("the wrapper has no `{name}`, which the Mac answers by itself"));
        assert!(text.contains(&format!("self.inner.{name}(")), "`{name}` must reach the Mac's own: {text}");
    }
}

#[test]
fn the_text_system_is_the_one_that_was_made_once() {
    let text_system = methods().into_iter().find(|(name, _)| name == "text_system").expect("the wrapper gives the text system").1;
    assert!(text_system.contains("self.text.clone()"), "every call must give the same text system, or the memory in front of the engine would be one of many: {text_system}");
}
