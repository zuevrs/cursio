//! A model that reads text only, sent a picture (b797; C73 of the matrix of real checks: real omp, a picture, and the whole turn failed with the provider's
//! raw 400 `messages.content.type is invalid, allowed values: ['text']`, the file of the request after it). omp takes pictures (`promptCapabilities.image`)
//! whatever the model reads, so the engine sent one and the model's provider refused it. What a Thread does now: the footer says in ONE plain line that this
//! model reads text only; the person's words and files come back to the field to be sent again; and for as long as the model is the same a picture is left out
//! before the message goes, as an agent that takes none is (`dsh`). The words that tell this are a fact of the CARD (`text_only_failure_words`), and the same
//! words after a send with no picture in it are the agent's own words, as they were. A stand-in agent, never a real one.

use super::*;

/// The first bytes of a PNG: the engine looks at the name and the size of a file, not at what is in it.
const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// What omp wrote to the person in C73, as its bridge hands it over: the provider's 400, its type, and the file of the request that omp keeps.
const OMPS_WORDS: &str =
    "400 messages.content.type is invalid, allowed values: ['text'] (type=1210) raw-http-request=/Users/someone/.omp/agent/http-400-requests/2026-11-04T07-01-00.json";
/// What the footer says of it, in the agent's own name.
const LINE: &str = "The model omp is using reads text only, so the picture did not go";
/// What the person is told of the next picture that is meant for this model.
const NEXT: &str = "square.png was not sent: this model takes no pictures";

/// The model whose provider reads text only, and one that reads pictures: both are in the list that `omp_session` offers.
const TEXT_ONLY: &str = "openai/gpt-5.2";
const SEES: &str = "anthropic/claude-sonnet-4-5";

/// A picture called `square.png`, as in the real check, in a folder of this run's own.
fn square(folder: &str) -> String {
    let dir = crate::testkit::scratch::fresh(folder);
    let path = dir.join("square.png");
    std::fs::write(&path, PNG).unwrap();
    path.to_string_lossy().into_owned()
}

/// omp, up and idle, in this model.
fn omp_in(model: &str) -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session(model, "off", &[], "default")}));
    talk.heard();
    talk
}

/// The content of each prompt that went to the agent.
fn prompts(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

/// Whether a prompt has a picture in it as a picture (an `image` block), and not as the words of a path.
fn has_picture(prompt: &Value) -> bool {
    prompt.as_array().is_some_and(|blocks| blocks.iter().any(|block| block["type"] == "image"))
}

/// The agent fails the request that is at work, with these words.
fn fails_with(talk: &mut Talk, words: &str) -> Vec<chat::Event> {
    let turn = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").expect("a prompt was sent")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "error": {"code": -32603, "message": words}}));
    talk.heard()
}

/// What the footer was told, as the window gets it: how a turn ended, and with which words.
fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

/// What the pane's status was last given for a failure, which is what the rail and the cards of a pane keep.
fn failure_message(talk: &Talk) -> Option<String> {
    talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Error)).and_then(|told| told.message.clone())
}

/// The words and files that were given back to the field, as the window is told them.
fn given_back(told: &[chat::Event]) -> Vec<(Vec<String>, Vec<Vec<String>>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, files } => Some((texts.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

fn bad_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

/// A picture with words, sent to a model that reads text only, and the turn fails with omp's words. Returns what the window was told then.
fn refused_once(talk: &mut Talk, shot: &str) -> Vec<chat::Event> {
    talk.says(chat::Input::Say { text: "what is in it".into(), files: vec![shot.to_string()] });
    let sent = prompts(talk);
    assert!(sent.last().is_some_and(has_picture), "omp takes pictures, so the engine sent it as one: {sent:?}");
    talk.heard();
    fails_with(talk, OMPS_WORDS)
}

// ---- the failure

#[test]
fn a_picture_that_a_text_only_model_refused_is_one_plain_line_in_the_agent_s_name_and_not_the_providers_words() {
    let shot = square("text-only-footer");
    let mut talk = omp_in(TEXT_ONLY);
    let told = refused_once(&mut talk, &shot);
    // The footer of the Thread: the plain fact, with no word of the provider's and no path of omp's log.
    assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {LINE}"))], "{told:?}");
    // The pane's status, which the rail, the card of a pane that needs the person and the tooltip of the chip keep, says the same line.
    assert_eq!(failure_message(&talk).as_deref(), Some(LINE), "{:?}", talk.told);
    // And so does the screen of the terminal, where the footer is a line of its own.
    let screen = talk.plain();
    assert!(screen.contains(&format!("it failed: {LINE}")), "{screen}");
    assert!(!screen.contains("raw-http-request") && !screen.contains("/Users/someone"), "no path of omp's log is drawn: {screen}");
}

#[test]
fn the_words_and_the_picture_come_back_to_the_field_and_the_window_is_not_told_that_the_agent_takes_none() {
    let shot = square("text-only-back");
    let mut talk = omp_in(TEXT_ONLY);
    let told = refused_once(&mut talk, &shot);
    // The person's words, and the file that went along with them, as a Stop gives back what waited: the field is where they are sent again.
    assert_eq!(given_back(&told), [(vec!["what is in it".to_string()], vec![vec![shot.clone()]])], "{told:?}");
    // The window is not told `Takes { image: false }`: it would refuse the picture as it comes back (and say that OMP takes none, which is not so:
    // it is the model). What the model takes is the engine's to say, at the next send.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Takes { .. })), "{told:?}");
}

#[test]
fn a_picture_alone_that_failed_that_way_comes_back_as_the_picture_alone() {
    let shot = square("text-only-alone");
    let mut talk = omp_in(TEXT_ONLY);
    talk.says(chat::Input::Say { text: String::new(), files: vec![shot.clone()] });
    talk.heard();
    let told = fails_with(&mut talk, OMPS_WORDS);
    assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {LINE}"))], "{told:?}");
    assert_eq!(given_back(&told), [(vec![String::new()], vec![vec![shot]])], "no words are made for a message that had none: {told:?}");
}

// ---- the next send

#[test]
fn the_next_send_of_the_picture_says_it_is_not_sent_before_the_message_goes_and_the_words_go_alone() {
    let shot = square("text-only-next");
    let mut talk = omp_in(TEXT_ONLY);
    refused_once(&mut talk, &shot);
    // The person sends what came back, as it is: the same words and the same picture.
    talk.says(chat::Input::Say { text: "what is in it".into(), files: vec![shot.clone()] });
    let told = talk.heard();
    assert_eq!(bad_notes(&told), [NEXT.to_string()], "said before the message goes, as an agent that takes no picture says it: {told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: false } if text == "what is in it" && files.is_empty())),
        "the message is said without the picture: {told:?}"
    );
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 2, "{:?}", talk.sent);
    assert_eq!(sent[1], json!([{"type": "text", "text": "what is in it"}]), "no picture goes to that model");
}

#[test]
fn a_picture_alone_is_not_sent_to_that_model_at_all() {
    let shot = square("text-only-alone-next");
    let mut talk = omp_in(TEXT_ONLY);
    refused_once(&mut talk, &shot);
    talk.says(chat::Input::Say { text: String::new(), files: vec![shot] });
    let told = talk.heard();
    assert_eq!(bad_notes(&told), [NEXT.to_string()], "{told:?}");
    assert_eq!(prompts(&talk).len(), 1, "an empty message is no message, and the agent is not asked for a turn on it: {:?}", talk.sent);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Started)), "{told:?}");
}

#[test]
fn a_file_that_is_no_picture_still_goes_to_that_model_and_so_does_a_picture_too_large_to_go_as_one() {
    let shot = square("text-only-files");
    let dir = std::path::Path::new(&shot).parent().unwrap().to_path_buf();
    let notes = dir.join("notes.md");
    std::fs::write(&notes, "a few words").unwrap();
    // A picture over the most that goes in a message is given to omp as the words of its path, which a model that reads text takes.
    let big = dir.join("big.png");
    std::fs::File::create(&big).unwrap().set_len(crate::acp::wire::MOST_IMAGE + 1).unwrap();
    let mut talk = omp_in(TEXT_ONLY);
    refused_once(&mut talk, &shot);
    talk.says(chat::Input::Say { text: "look".into(), files: vec![notes.to_string_lossy().into_owned(), big.to_string_lossy().into_owned()] });
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty(), "nothing is said to be left out: {told:?}");
    let sent = prompts(&talk);
    let blocks = sent[1].as_array().expect("blocks");
    assert_eq!(blocks.len(), 3, "the words and each file: {sent:?}");
    assert!(!has_picture(&sent[1]), "{sent:?}");
}

#[test]
fn another_model_is_given_the_picture_as_it_was_before() {
    let shot = square("text-only-model-changed");
    let mut talk = omp_in(TEXT_ONLY);
    refused_once(&mut talk, &shot);
    // The person picks a model that reads pictures: omp is asked for it, and says it is so.
    talk.says(chat::Input::Set { id: "model".into(), value: SEES.into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    let now = omp_session(SEES, "off", &[], "default");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": now["configOptions"]}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "and now".into(), files: vec![shot.clone()] });
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty(), "the memory is of THAT model: {told:?}");
    let sent = prompts(&talk);
    assert!(has_picture(&sent[1]), "{sent:?}");
}

// ---- what is not it

#[test]
fn the_same_words_after_a_send_with_no_picture_are_the_agent_s_own_words_and_nothing_comes_back() {
    let mut talk = omp_in(TEXT_ONLY);
    talk.says(chat::Input::Say { text: "just words".into(), files: Vec::new() });
    talk.heard();
    let told = fails_with(&mut talk, OMPS_WORDS);
    let done = dones(&told);
    assert_eq!(done.len(), 1, "{told:?}");
    assert_eq!(done[0].0, chat::How::Failed);
    assert!(done[0].1.contains("allowed values: ['text']"), "the agent's words, as they were: {:?}", done[0]);
    assert!(!done[0].1.contains("reads text only"), "{:?}", done[0]);
    assert!(given_back(&told).is_empty(), "no message is given back: {told:?}");
    // And nothing is remembered of the model: a picture is sent to it.
    talk.says(chat::Input::Say { text: "now a picture".into(), files: vec![square("text-only-no-picture")] });
    assert!(has_picture(prompts(&talk).last().unwrap()), "{:?}", talk.sent);
}

#[test]
fn the_same_words_after_a_send_that_carried_only_a_text_file_are_the_agent_s_own_words() {
    let dir = crate::testkit::scratch::fresh("text-only-text-file");
    let notes = dir.join("notes.md");
    std::fs::write(&notes, "a few words").unwrap();
    let mut talk = omp_in(TEXT_ONLY);
    talk.says(chat::Input::Say { text: "read this".into(), files: vec![notes.to_string_lossy().into_owned()] });
    assert!(!has_picture(prompts(&talk).last().unwrap()), "{:?}", talk.sent);
    talk.heard();
    let told = fails_with(&mut talk, OMPS_WORDS);
    let done = dones(&told);
    assert!(done.len() == 1 && done[0].1.contains("allowed values: ['text']") && !done[0].1.contains("reads text only"), "{told:?}");
    assert!(given_back(&told).is_empty(), "{told:?}");
}

#[test]
fn another_failure_of_a_send_that_carried_a_picture_is_an_ordinary_failure() {
    let shot = square("text-only-other-failure");
    let mut talk = omp_in(TEXT_ONLY);
    talk.says(chat::Input::Say { text: "what is in it".into(), files: vec![shot.clone()] });
    talk.heard();
    let told = fails_with(&mut talk, "Connection reset by peer (ECONNRESET)");
    assert_eq!(dones(&told), [(chat::How::Failed, "it failed: Connection reset by peer (ECONNRESET)".to_string())], "{told:?}");
    assert!(given_back(&told).is_empty(), "{told:?}");
    // The model is not said to read text only: the picture goes again.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![shot] });
    assert!(has_picture(prompts(&talk).last().unwrap()), "{:?}", talk.sent);
}

#[test]
fn an_agent_whose_card_names_no_such_words_has_the_same_failure_as_it_said_it() {
    let shot = square("text-only-claude");
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
    up_with(&mut talk, json!({"promptCapabilities": {"image": true}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "what is in it".into(), files: vec![shot.clone()] });
    assert!(has_picture(prompts(&talk).last().unwrap()), "{:?}", talk.sent);
    talk.heard();
    let told = fails_with(&mut talk, OMPS_WORDS);
    let done = dones(&told);
    assert!(done.len() == 1 && done[0].1.contains("allowed values: ['text']") && !done[0].1.contains("reads text only"), "{told:?}");
    assert!(given_back(&told).is_empty(), "{told:?}");
    talk.says(chat::Input::Say { text: "again".into(), files: vec![shot] });
    assert!(has_picture(prompts(&talk).last().unwrap()), "no memory of a model that no card knows: {:?}", talk.sent);
}

#[test]
fn only_omp_s_card_names_words_of_a_text_only_model_and_they_are_the_ones_that_were_seen() {
    for id in crate::vendors::all() {
        let words = id.spec().acp_quirks.text_only_failure_words();
        if *id == crate::vendors::VendorId::Omp {
            assert_eq!(words, ["allowed values: ['text']"], "the one phrase that a real omp was seen to say (C73)");
        } else {
            assert!(words.is_empty(), "{id:?} names no words of its own: a number such as 400 alone is no word of a model that reads text only: {words:?}");
        }
    }
}
