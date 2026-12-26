//! Which model a word names among the models that an agent lists, and what a Thread says when it names none or more than one (b2375). The sentences are the engine's: the window reads them as
//! a model that is not there (`chat_states::plain_error`) and words them as its own line.

use super::*;

/// What a word is among the models of a list.
pub(super) enum Named {
    /// The one model that the word is the name of, as the list shows it, in the case that it was said in or another: its id.
    One(String),
    /// The name of more than one: none is guessed.
    Many,
    /// The name of none.
    None,
}

/// The id of the model that `word` names in `choices`, the list of the models that the agent offers: its exact id first, then its name as the list shows it, and where that is no name the same word in another
/// case (an id or a name). A name that two of them have (the same model by two providers) is not guessed (`Named::Many`).
pub(super) fn model_named(choices: &[chat::Choose], word: &str) -> Named {
    let word = word.trim();
    let one_of = |same: &dyn Fn(&chat::Choose) -> bool| -> Option<Named> {
        let mut ids: Vec<&str> = choices.iter().filter(|choice| !choice.value.trim().is_empty() && same(choice)).map(|choice| choice.value.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        match ids.as_slice() {
            [] => None,
            [only] => Some(Named::One((*only).to_string())),
            _ => Some(Named::Many),
        }
    };
    if word.is_empty() {
        return Named::None;
    }
    one_of(&|choice| choice.value == word)
        .or_else(|| one_of(&|choice| choice.name == word))
        .or_else(|| one_of(&|choice| choice.value.eq_ignore_ascii_case(word) || choice.name.eq_ignore_ascii_case(word)))
        .unwrap_or(Named::None)
}

/// What the Thread says of a word that names no model of the list, or (`several`) the name of more than one: a note in the words that the window reads as a model that is not there
/// (`model `x` is not offered by A`), of the agent `who` (the agent, where none is said).
pub(super) fn not_offered(word: &str, several: bool, who: &str) -> String {
    let who = if who.trim().is_empty() { "the agent" } else { who.trim() };
    if several {
        format!("`{word}` is the name of more than one model of {who}: pick one from the list")
    } else {
        format!("model `{word}` is not offered by {who}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(value: &str, name: &str) -> chat::Choose {
        chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() }
    }

    #[test]
    fn exact_route_wins_and_labels_never_break_provider_ties() {
        let choices = [model("a/m", "b/m"), model("b/m", "Shared"), model("c/m", "Shared")];
        assert!(matches!(model_named(&choices, "b/m"), Named::One(id) if id == "b/m"));
        assert!(matches!(model_named(&choices, "Shared"), Named::Many));
        assert!(matches!(model_named(&choices, "SHARED"), Named::Many));
        assert!(matches!(model_named(&[model("", "Shared")], "Shared"), Named::None));
    }
}
