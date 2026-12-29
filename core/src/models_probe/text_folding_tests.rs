//! The models that a command prints are an agent's words, and they come to the tab of the agent as titles and as values. A name is one line and has nothing in it that acts on the screen, and a value that
//! has a character in it that turns the text round is no value (a text that is not what the reader takes gives no model, and never a part of one).

use super::*;

/// The nine characters that set a stretch of text to run the other way round, from `wire::is_turning`.
fn turning() -> Vec<char> {
    ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect()
}

fn pair(value: &str, name: &str) -> (String, String) {
    (value.to_string(), name.to_string())
}

#[test]
fn the_name_of_a_model_has_none_of_the_characters_that_turn_the_text_round() {
    let turning = turning();
    assert_eq!(turning.len(), 9);
    for ch in turning {
        let said = format!("fast - Fast{ch}Model (default)\nplain - Plain Model\n");
        assert_eq!(parse(Parse::IdDashName, &said), [pair("fast", "FastModel"), pair("plain", "Plain Model")], "{ch:?} in a name of `id - Name`");
        let json = serde_json::json!({"models": [{"selector": "acme/fast", "name": format!("Fast{ch} Model")}]}).to_string();
        assert_eq!(parse(Parse::OmpJson, &json), [pair("acme/fast", "Fast Model")], "{ch:?} in a name of the JSON list");
    }
}

#[test]
fn a_name_that_is_only_the_characters_that_turn_the_text_round_is_the_value_in_its_place() {
    let only: String = turning().into_iter().collect();
    assert_eq!(parse(Parse::IdDashName, &format!("fast - {only}\n")), [pair("fast", "fast")]);
    let json = serde_json::json!({"models": [{"selector": "acme/fast", "name": only}]}).to_string();
    assert_eq!(parse(Parse::OmpJson, &json), [pair("acme/fast", "acme/fast")]);
}

#[test]
fn a_model_whose_value_has_a_character_in_it_that_turns_the_text_round_is_no_model() {
    for ch in turning() {
        let table = format!("provider model context max-out thinking images\nacme fa{ch}st 128K 8K yes no\nacme plain 128K 8K yes no\n");
        assert_eq!(parse(Parse::PiTable, &table), [pair("acme/plain", "plain")], "{ch:?} in a row of the table");
        assert_eq!(parse(Parse::Slugs, &format!("acme/fa{ch}st\nacme/plain\n")), [pair("acme/plain", "acme/plain")], "{ch:?} in a slug");
        assert_eq!(parse(Parse::IdDashName, &format!("fa{ch}st - Fast\nplain - Plain\n")), [pair("plain", "Plain")], "{ch:?} in the id of `id - Name`");
        let json = serde_json::json!({"models": [{"selector": format!("acme/fa{ch}st"), "name": "Fast"}, {"selector": "acme/plain", "name": "Plain"}]}).to_string();
        assert_eq!(parse(Parse::OmpJson, &json), [pair("acme/plain", "Plain")], "{ch:?} in a selector of the JSON list");
    }
}

#[test]
fn what_a_name_and_a_value_were_before_they_are_so_still() {
    let said = "fast - Fast \u{41c}\u{43e}\u{434}\u{435}\u{43b}\u{44c} (current)\nslow - Slow  \t Model\n";
    assert_eq!(parse(Parse::IdDashName, said), [pair("fast", "Fast \u{41c}\u{43e}\u{434}\u{435}\u{43b}\u{44c}"), pair("slow", "Slow Model")]);
    let table = "provider model context max-out thinking images\nacme big 200K 8K yes no\n";
    assert_eq!(parse(Parse::PiTable, table), [pair("acme/big", "big")]);
    assert_eq!(parse(Parse::Slugs, "acme/one\nnot a model\nacme/two\n"), [pair("acme/one", "acme/one"), pair("acme/two", "acme/two")]);
    // A value with a joiner or a zero width space in it is as it was: only what turns the text round is held against here.
    assert_eq!(parse(Parse::Slugs, "acme/a\u{200d}b\n"), [pair("acme/a\u{200d}b", "acme/a\u{200d}b")]);
}
