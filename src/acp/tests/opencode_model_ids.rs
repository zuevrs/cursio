//! A model that OpenCode is asked for by anything but its id (b2375). OpenCode names its models `provider/model` and refuses any other word in its own sentence, `OpenCode models use
//! provider/model ids. Wait for the catalog to load, then pick a model.`, which a Thread showed as the AGENT'S ANSWER under a footer that said `DeepSeek V4 Flash worked for 3s`. Two things
//! are owed: the engine never sends a model that the Thread's catalog does not list (a name that the list shows is looked up in it and the id is what is sent; a word that no model of the
//! list has is said so, and nothing is sent), and that sentence, when OpenCode does say it as its answer, is a failure of the model that is not to be had, which the window words as its own
//! line with the press that picks another model (`chat_states::plain_error`), never a green `Done`. No real agent runs here: the answers are made up in the shape of the sentence that was seen,
//! so that what a real OpenCode does with the catalog of a real account is still to be looked at once.

use super::*;
use crate::vendors::{FailureCause, SaidFailure, VendorId};

/// What OpenCode says when it is given a model that is not an id, as it said it.
const REFUSAL: &str = "OpenCode models use provider/model ids. Wait for the catalog to load, then pick a model.";

/// The model of the footer in the report: its id, as OpenCode lists it, and the name that the footer shows.
const FLASH: &str = "deepseek/deepseek-v4-flash";
const FLASH_NAME: &str = "DeepSeek V4 Flash";

/// What the card of OpenCode says of an answer.
fn card(answer: &str) -> Option<SaidFailure> {
    VendorId::OpenCode.spec().acp_quirks.failure_in_answer(answer)
}

/// OpenCode as a stand-in ACP, up with a catalog of models as it lists them (`models` of `session/new`): ids with a provider in front, and the names that its footer shows.
fn opencode() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], ..chatty() });
    talk.engine.tries_again_by(|| false, None);
    talk.up_saying(json!({"models": {
        "currentModelId": "opencode/big-pickle",
        "availableModels": [
            {"modelId": "opencode/big-pickle", "name": "Big Pickle"},
            {"modelId": FLASH, "name": FLASH_NAME},
            {"modelId": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"},
            {"modelId": "openrouter/anthropic/claude-sonnet-4.5", "name": "Claude Sonnet 4.5"},
        ],
    }}));
    talk.heard();
    talk
}

/// What the agent was asked to take as its model, in the order that it was asked: the method and the id that went.
fn models_asked(talk: &Talk) -> Vec<(String, String)> {
    talk.sent
        .iter()
        .filter_map(|request| {
            let method = request["method"].as_str()?;
            let id = match method {
                "session/set_model" => request["params"]["modelId"].as_str()?,
                "session/set_config_option" if request["params"]["configId"] == "model" => request["params"]["value"].as_str()?,
                _ => return None,
            };
            Some((method.to_string(), id.to_string()))
        })
        .collect()
}

/// The notes of the window's own that the Thread was told since it last looked, with whether each is bad.
fn notes_told(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_sentence_that_opencode_refuses_a_model_with_is_a_model_that_is_not_to_be_had_when_it_is_the_whole_answer() {
    let failure = card(REFUSAL).expect("the whole answer is the refusal");
    assert_eq!(failure.cause, Some(FailureCause::ModelGone));
    // Nothing is added to it and nothing is taken from it: the words are the agent's.
    assert_eq!(failure.said, REFUSAL);
    // The agent leaves a full stop out or puts blanks round the line: it is the same line.
    assert!(card(&format!("  {}\n", REFUSAL.trim_end_matches('.'))).is_some());
    // Among other words, or cut short, it is an answer.
    for answer in [
        format!("I asked for it and got: {REFUSAL}"),
        format!("{REFUSAL} Please try another."),
        format!("{REFUSAL}\n\nI will try again."),
        "OpenCode models use provider/model ids.".to_string(),
        "Wait for the catalog to load, then pick a model.".to_string(),
        String::new(),
    ] {
        assert_eq!(card(&answer), None, "{answer:?}");
    }
    // No other card says it, and the card of OpenCode says no sentence that is another card's.
    for id in VendorId::ALL {
        assert_eq!(id.spec().acp_quirks.failure_in_answer(REFUSAL).is_some(), id == VendorId::OpenCode, "{id:?}");
    }
    assert_eq!(card("Please sign in to continue"), None);
}

/// OpenCode says `answer` as what it has to say and ends the turn well: how the turn ended, and the words that it was ended with.
fn ends_after(answer: &str) -> (Talk, chat::How, String) {
    let mut talk = opencode();
    talk.says(chat::Input::Say { text: "write the tests".into(), files: vec![] });
    talk.update(said(answer));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    let (how, words) = ends[0].clone();
    (talk, how, words)
}

#[test]
fn a_turn_in_which_opencode_says_its_refusal_of_a_model_as_the_answer_is_a_failed_turn_and_not_a_done_one() {
    let (talk, how, words) = ends_after(REFUSAL);
    assert_eq!(how, chat::How::Failed, "a green Done under the agent's own refusal is a lie: {words:?}");
    // The lead of the cause comes first, and what the agent said stays whole behind it.
    assert!(words.contains("OpenCode says the model is not available: "), "{words:?}");
    assert!(words.ends_with(REFUSAL), "{words:?}");
    assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Error));
    // The same words inside an answer leave the turn done.
    for answer in [format!("I got: {REFUSAL}"), "The build passes.".to_string()] {
        let (_, how, words) = ends_after(&answer);
        assert_eq!(how, chat::How::Fine, "{answer:?} is an answer: {words:?}");
    }
}

// The words of a failure are the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn the_window_says_the_refusal_in_its_own_line_with_the_press_that_picks_a_model() {
    use crate::chat_states::{Action, plain_error, words};
    let (_, how, said_words) = ends_after(REFUSAL);
    assert_eq!(how, chat::How::Failed);
    let plain = plain_error(&said_words);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::MODEL_NOT_AVAILABLE, Some(Action::SwitchModel)), "the window's line and the press, not the agent's words: {said_words:?}");
    assert!(plain.details.contains(&REFUSAL.to_string()), "what OpenCode said is behind more: {plain:?}");
}

#[test]
fn a_model_that_is_said_by_the_name_that_the_catalog_shows_is_asked_for_by_its_id() {
    let mut talk = opencode();
    talk.says(chat::Input::Set { id: "model".into(), value: FLASH_NAME.into() });
    assert_eq!(models_asked(&talk), [("session/set_model".to_string(), FLASH.to_string())], "the id of the model is what OpenCode is asked to take, not the name");
    assert_eq!(picked(&talk.heard(), "model"), FLASH, "and the window is told that it is so");
    // The same name in the other case is the same model; a name that is also the id of no other model is taken once only.
    let mut talk = opencode();
    talk.says(chat::Input::Set { id: "model".into(), value: "deepseek v4 flash".into() });
    assert_eq!(models_asked(&talk), [("session/set_model".to_string(), FLASH.to_string())]);
}

#[test]
fn a_model_that_is_said_by_its_id_is_asked_for_by_that_id() {
    let mut talk = opencode();
    talk.says(chat::Input::Set { id: "model".into(), value: FLASH.into() });
    assert_eq!(models_asked(&talk), [("session/set_model".to_string(), FLASH.to_string())]);
    // The model that is the one that the Thread is on is no change, whatever it is called.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: FLASH.into() });
    talk.says(chat::Input::Set { id: "model".into(), value: FLASH_NAME.into() });
    assert_eq!(talk.sent.len(), sent, "asked once");
}

#[test]
fn a_model_that_the_catalog_does_not_list_is_said_so_and_nothing_is_sent() {
    let mut talk = opencode();
    let sent = talk.sent.len();
    for word in ["Flash", "deepseek-v4-flash", "no/such-model", ""] {
        talk.says(chat::Input::Set { id: "model".into(), value: word.into() });
    }
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent_methods());
    let notes = notes_told(&talk.heard());
    assert_eq!(notes.len(), 4, "the Thread says so for each: {notes:?}");
    for (word, (text, bad)) in ["Flash", "deepseek-v4-flash", "no/such-model", ""].iter().zip(&notes) {
        assert!(*bad && text.contains(&format!("model `{word}` is not offered by OpenCode")), "{word:?}: {text:?}");
    }
    // The model that the Thread is on is still the one that it was on.
    talk.says(chat::Input::Resend);
    let now = settings_told(&talk.heard());
    assert_eq!(now.iter().find(|setting| setting.id == "model").map(|setting| setting.current.as_str()), Some("opencode/big-pickle"));
    // A name that two models of the catalog have is not guessed.
    talk.says(chat::Input::Set { id: "model".into(), value: "Claude Sonnet 4.5".into() });
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent_methods());
    let notes = notes_told(&talk.heard());
    assert!(notes.len() == 1 && notes[0].1 && notes[0].0.contains("Claude Sonnet 4.5"), "{notes:?}");
}

// What the window's own line says of a model that the list does not hold is the line of the same cause as the one of the refusal: the sentence of the note is the one that
// `chat_states` reads as a model that is not there, so that the Thread's words for it are the window's.
#[cfg(feature = "gui")]
#[test]
fn the_note_of_a_model_that_is_not_listed_is_read_by_the_window_as_a_model_that_is_not_there() {
    use crate::chat_states::{Action, plain_error, words};
    let mut talk = opencode();
    talk.says(chat::Input::Set { id: "model".into(), value: "no/such-model".into() });
    let notes = notes_told(&talk.heard());
    let plain = plain_error(&notes.first().expect("a note").0);
    assert_eq!((plain.line.as_str(), plain.action), (words::MODEL_NOT_AVAILABLE, Some(Action::SwitchModel)));
}
