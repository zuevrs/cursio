//! What goes along with a message, and the three things that are called voice, for each of the ten. A message of words, a picture and a file is built by the real engine and held to what the view
//! says of pictures and files. Dictation, a spoken conversation and a native call of the agent's own are held to what each needs of the agent. No microphone is opened, nothing is read aloud and
//! no call is placed: the view is read, and the frames are the engine's.

use super::*;
use crate::vendors::native_live;
use crate::vendors::session_actions::tells_its_reply_apart;

/// The states that a Thread can be in as far as the view is concerned, as a person would say them: the `Live` of each.
pub(super) fn live_states() -> Vec<(&'static str, Live)> {
    let idle = Live::idle();
    vec![
        ("at rest", idle),
        ("at work", Live::at_work()),
        ("at work and stopping", Live { stopping: true, ..Live::at_work() }),
        ("starting", Live { ready: false, ..idle }),
        ("let go of", Live { asleep: true, ready: false, line: false, ..idle }),
        ("waking", Live { waking: true, ready: false, line: false, ..idle }),
        ("line down", Live { line: false, ..idle }),
        ("account moved", Live { account_moved: true, ..idle }),
        ("program ended", Live { over: true, ready: false, line: false, ..idle }),
        ("no agent", Live { agentless: true, ready: false, line: false, ..idle }),
    ]
}

/// What the engine puts in the prompt for words, a picture and a file, and what the window is told of it besides the view that it had before the message: the blocks and the notes (the words,
/// and whether the note is a fault).
fn sent_with_files(index: usize, line: &[String], answer: &Value) -> (SessionActions, Vec<Value>, Vec<(String, bool)>) {
    let dir = crate::testkit::scratch::fresh(&format!("said-others-files-{index}"));
    let picture = dir.join("shot.png");
    std::fs::write(&picture, [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "some notes").unwrap();
    let mut talk = open(line, answer, None);
    let mut log = ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    let view = log.session_actions(Target::default(), log.live(true, false, false));
    talk.says(chat::Input::Say { text: "what is in these".into(), files: vec![picture.to_string_lossy().into_owned(), notes.to_string_lossy().into_owned()] });
    let notes_told = talk
        .heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text, bad)),
            _ => None,
        })
        .collect();
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    let _ = std::fs::remove_dir_all(&dir);
    (view, prompt.as_array().cloned().unwrap_or_default(), notes_told)
}

#[test]
fn a_picture_goes_inside_the_message_where_the_agent_takes_pictures_and_is_left_out_with_a_word_where_it_does_not() {
    let mut without = Vec::new();
    for (index, (label, _, line, answer)) in every_answer().into_iter().enumerate() {
        let (view, blocks, notes) = sent_with_files(index, &line, &answer);
        let takes = view.pictures.confirmed_in_principle();
        assert!(view.pictures.is_confirmed() || view.pictures.is_unsupported(), "{label}: every start said one or the other: {:?}", view.pictures);
        assert_eq!(blocks[0], json!({"type": "text", "text": "what is in these"}), "{label}: the words go first: {blocks:?}");
        let pictures: Vec<&Value> = blocks.iter().filter(|block| block["type"] == "image").collect();
        assert_eq!(pictures.len(), usize::from(takes), "{label}: the picture goes inside the message where the agent takes one, and nowhere else: {blocks:?}");
        if takes {
            assert_eq!(pictures[0]["mimeType"], "image/png", "{label}");
            assert!(notes.is_empty(), "{label}: nothing was left out, so nothing is said of it: {notes:?}");
        } else {
            without.push(label.clone());
            assert_eq!(notes.len(), 1, "{label}: the picture that was left out is told in one line: {notes:?}");
            assert!(notes[0].1 && notes[0].0.starts_with("shot.png was not sent: ") && notes[0].0.ends_with(" takes no pictures"), "{label}: {:?}", notes[0]);
        }
        // What the engine reads from the answer is what the view reads: a start that says it takes pictures is one that is sent them.
        if road_of(&line) != Road::Bridge {
            assert_eq!(takes, words_of(&answer).image, "{label}: the view and the answer say the same");
        }
    }
    assert_eq!(without, ["deepseek-harness-acp 0.0.1"], "only dsh over its protocol said that it takes no pictures");
}

#[test]
fn a_file_goes_along_as_a_link_that_keeps_its_address_for_every_one_of_the_ten_and_the_view_says_so() {
    for (index, (label, _, line, answer)) in every_answer().into_iter().enumerate() {
        let (view, blocks, _) = sent_with_files(index + 100, &line, &answer);
        assert!(!view.file_ways.link_loses_address, "{label}: no card of the ten has an adapter that drops the address of a link");
        assert_eq!(view.files, Ability::Confirmed(Evidence::Ours), "{label}: a file is Cursio's own way of carrying words");
        let links: Vec<&Value> = blocks.iter().filter(|block| block["type"] == "resource_link").collect();
        assert_eq!(links.len(), 1, "{label}: one link for the one file that is not a picture: {blocks:?}");
        assert_eq!(links[0]["name"], "notes.txt", "{label}");
        assert!(links[0]["uri"].as_str().is_some_and(|uri| uri.starts_with("file:") && uri.ends_with("notes.txt")), "{label}: {}", links[0]);
        // Text that goes inside a message is for what Cursio wrote itself: a file of the person's is never read into the message, whatever the agent takes.
        assert!(!blocks.iter().any(|block| block["type"] == "resource"), "{label}: {blocks:?}");
        assert_eq!(view.file_ways.embeds_text, words_of(&answer).embedded, "{label}: what the view says of text inside a message is what the answer said");
    }
}

#[test]
fn pictures_wait_on_what_words_wait_on_and_never_on_the_turn_that_is_at_work() {
    for (label, _, started) in every_start() {
        for (state, live) in live_states() {
            let view = started.view(live);
            if view.pictures.confirmed_in_principle() {
                assert_eq!(view.pictures.blocked_by(), view.text.blocked_by(), "{label}, {state}: a picture goes where a message goes");
            } else {
                assert_eq!(view.pictures.blocked_by(), None, "{label}, {state}: what the agent does not take is not held back by anything");
            }
            assert_eq!(view.queue, view.text, "{label}, {state}: a message that waits for the turn takes what a message takes");
            assert_eq!(view.files, view.text, "{label}, {state}");
        }
    }
}

#[test]
fn dictation_is_cursios_own_for_every_agent_and_waits_only_for_there_to_be_an_agent_and_a_program() {
    for (label, _, started) in every_start() {
        for (state, live) in live_states() {
            let view = started.view(live);
            let expected = match state {
                "no agent" => Ability::Blocked(Block::NoAgent, Evidence::Ours),
                "program ended" => Ability::Blocked(Block::Over, Evidence::Ours),
                _ => Ability::Confirmed(Evidence::Ours),
            };
            assert_eq!(view.dictation, expected, "{label}, {state}: words are put in the field and nothing is sent, so the agent need not be up or free");
        }
    }
}

#[test]
fn a_conversation_by_voice_is_held_with_none_of_the_ten_and_no_call_of_the_agents_own_is_known_for_any_even_where_it_takes_audio_in_a_message() {
    let mut audio = Vec::new();
    for (label, card, line, answer) in every_answer() {
        assert!(!tells_its_reply_apart(card), "{label}: none of the ten has its last reply told apart from what it says on the way");
        let started = begin(&line, &answer);
        for (state, live) in live_states() {
            let view = started.view(live);
            assert_eq!(view.conversation, Ability::Unsupported(Evidence::Ours), "{label}, {state}: only an agent whose reply is told apart is spoken with");
            assert_eq!(view.native_call, Ability::Unknown, "{label}, {state}: nothing was shown of a call that the agent itself holds");
        }
        // The three are three: Cursio's dictation, Cursio's conversation (not there for these) and the agent's own call (not known), each by its own word.
        let view = started.at_rest();
        assert_eq!([token(view.dictation), token(view.conversation), token(view.native_call)], ["Y.o", "N.o", "?"], "{label}");
        for os in ["macos", "windows", "linux"] {
            assert_eq!(native_live::allowed(card, os), None, "{label} on {os}: the record of what was shown holds nothing of this agent");
        }
        if words_of(&answer).audio {
            audio.push(label.clone());
        }
    }
    assert!(!audio.is_empty(), "a start that says it takes audio in a message is the case that must not be taken for a call");
}
