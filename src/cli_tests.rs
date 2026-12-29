//! The tests of the command line that name what the root (`main.rs`) holds: `help`, `usage_of`, `verb_help`, `far_verb`, `windows_refusal` and the tables
//! behind them. The engine does not name the root, so these cannot be built with the engine alone and live beside it, one file for each topic; each
//! test keeps the name it had where it came from.

mod action_list_tests;
mod action_windows_tests;
mod hooks_tests;
mod plugin_teaching_tests;
mod server_words_tests;
mod windows_words_tests;

#[test]
fn voice_health_accepts_only_the_optional_json_flag() {
    let parse = |words: &str| crate::voice_health_json(&words.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
    assert_eq!(parse("health"), Some(false));
    assert_eq!(parse("health --json"), Some(true));
    for invalid in ["", "--json", "other", "health extra", "health --json --json"] {
        assert_eq!(parse(invalid), None);
    }
    assert!(crate::verb_help("voice").is_some());
}

fn register_verbs() {
    crate::cli_hooks::register(crate::usage_of, |verb| crate::far_verb(verb).is_some());
}
