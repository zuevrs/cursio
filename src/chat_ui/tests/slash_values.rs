//! What the small tags of the first rows of the slash list say (`/model`, `/thinking`, `/mode`), on the words that Claude Code, Codex and omp
//! give for them: each value once, and no `Default` that tells nothing (T2-12). The words come from the agent; the list only lays them out.

use crate::chat_offer::{self, Offer, Talk};
use crate::testkit::chat_options::fixtures;

fn talk_of(who: &str, said: serde_json::Value) -> Talk {
    Talk { who: who.into(), ready: true, settings: fixtures::learned(&said), commands: Vec::new(), last_user: Some(1), working: false, screen: true, git: false, side: false }
}

/// The tags of the rows that tell where a setting stands, as `(title, tag)`, in the order of the list.
fn tags(talk: &Talk, typed: &str) -> Vec<(String, Option<String>)> {
    chat_offer::offers(talk, &[], typed, 40)
        .into_iter()
        .filter(|row| matches!(row, Offer::Builtin(own) if own.which.has_picks()))
        .map(|row| (row.title(), row.badge().map(str::to_string)))
        .collect()
}

#[test]
fn the_first_rows_of_the_slash_list_say_each_value_once_for_claude_codex_and_omp() {
    // What the three rows said before: Claude `Default (recommended) · Default`, `Default`, `Default`; Codex `gpt-5.4 · Medium`, `Medium`, `Default`.
    let rows = |tags: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> { tags.iter().map(|(title, tag)| (title.to_string(), tag.map(str::to_string))).collect() };
    let agents = [
        // Its own word for the usual value is said once, as the name of the model; the level and the mode that are only that word say nothing.
        ("Claude Code", fixtures::claude_code(), rows(&[("/model", Some("Default (recommended)")), ("/thinking", None), ("/mode", None)])),
        // A level that the row above says is not said again; a mode that is only called Default says nothing.
        ("Codex", fixtures::codex(), rows(&[("/model", Some("gpt-5.4 \u{b7} Medium")), ("/thinking", None), ("/mode", None)])),
        ("omp", fixtures::omp_reasoning(), rows(&[("/model", Some("GLM-5.3-FlashX \u{b7} High")), ("/thinking", None), ("/mode", None)])),
        // An agent with no modes has two rows, and a thinking level that is `Off` is a value like another.
        ("pi", fixtures::pi(), rows(&[("/model", Some("Claude Sonnet 4.5 \u{b7} Medium")), ("/thinking", None)])),
        ("omp", fixtures::omp_non_reasoning(), rows(&[("/model", Some("DeepSeek-V4.1-Flash \u{b7} Off")), ("/thinking", None), ("/mode", None)])),
    ];
    for (who, said, wanted) in agents {
        assert_eq!(tags(&talk_of(who, said), ""), wanted, "{who}: the tags of the first rows");
    }
}

#[test]
fn no_word_is_said_twice_down_the_tags_of_the_list_in_any_filter_of_any_agent() {
    for (who, said) in [("Claude Code", fixtures::claude_code()), ("Codex", fixtures::codex()), ("omp", fixtures::omp_reasoning()), ("pi", fixtures::pi()), ("Codex", fixtures::codex_new())] {
        let talk = talk_of(who, said);
        for typed in ["", "m", "mo", "th", "e", "/"] {
            let mut said: Vec<String> = Vec::new();
            for (title, tag) in tags(&talk, typed) {
                for part in tag.iter().flat_map(|tag| tag.split(" \u{b7} ")) {
                    assert!(!said.iter().any(|seen| seen.eq_ignore_ascii_case(part)), "{who} `/{typed}`: {part:?} is said again by {title}: {said:?}");
                    said.push(part.to_string());
                }
            }
        }
    }
}

#[test]
fn a_row_with_nothing_above_it_says_its_value_and_a_mode_that_is_not_the_default_is_said() {
    // Typed down to `/thinking` alone, nothing above it says the level, so it does.
    let codex = talk_of("Codex", fixtures::codex());
    assert_eq!(tags(&codex, "think"), [("/thinking".to_string(), Some("Medium".to_string()))]);
    // The agent's own name for a mode that is on, where it is not the usual one.
    let mut claude = talk_of("Claude Code", fixtures::claude_code());
    let mode = claude.settings.iter_mut().find(|setting| setting.category == "mode").expect("Claude Code has a mode");
    let other = mode.choices.iter().find(|choice| choice.value != mode.current).expect("and another one").clone();
    mode.current = other.value.clone();
    let tags = tags(&claude, "");
    let said = tags.iter().find(|(title, _)| title == "/mode").and_then(|(_, tag)| tag.clone());
    assert_eq!(said.as_deref(), Some(other.name.as_str()), "the mode that is on is said in the agent's words: {tags:?}");
}
