//! A message that holds two passages of the Thread that the person picked and wrote something about (`cited`) and two pictures that stand in its words (`inline_media`) at once: each picture goes
//! with the paragraph it was put in, the passages go as ONE block after the words, and neither is ever counted among the other. An agent whose adapter keeps the order of the blocks is sent the
//! pictures between the paragraphs; any other is sent the words whole with numbered labels and the pictures after them in the order that the labels count. The words and the files are what the field
//! says (`inline_media::said`) and then what the box that edits a message, the queue and the way back to the field make of them: a file taken off, paragraphs that changed places, messages that were
//! combined, a message that was taken back and said again; and the message that an agent tells again from its own record after it was started again (`Transcript`). The agents are stand-ins:
//! nothing starts.

use super::cited_prompt::{chip, passage};
use super::inline_pictures::{image, picture, prompts, up_as, words, KEEP_THE_ORDER, LOSE_THE_ORDER};
use super::*;
use crate::cited::{self, Whose};
use crate::inline_media::{self, Place};

mod replay;

/// What the messages of these tests are made of: two pictures (of one name, in two folders), two passages with a comment each and the chips of their files.
struct Fixture {
    dir: PathBuf,
    now: String,
    wanted: String,
    step2: String,
    step8: String,
    cited: [cited::Cited; 2],
}

fn fixture(name: &str) -> Fixture {
    let dir = crate::testkit::scratch::fresh(name);
    let (now, wanted) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    // The words of a block are what a record of what was sent is by (`cited::sent`): each test quotes words of its own, so that two tests of one process never make the same block of different files.
    let cited = [passage(Whose::Plan, &format!("2. Move the tables first. ({name})"), "keep this one"), passage(Whose::Plan, &format!("8. Drop the old views. ({name})"), "not this one")];
    let (step2, step8) = (chip(&cited[0]), chip(&cited[1]));
    Fixture { dir, now, wanted, step2, step8, cited }
}

impl Fixture {
    /// What the field says for two paragraphs that each hold the chip of a picture (`now` and `wanted` name the files), where the row of the field holds a passage, a picture, a passage, a picture.
    fn said_of(&self, now: &str, wanted: &str) -> inline_media::Said {
        let mark = inline_media::CHIP_WORDS;
        let raw = format!("Now:\n\n{mark}\n\nWanted:\n\n{mark}\n\nWhich?");
        let (first, second) = (raw.find(mark).unwrap(), raw.rfind(mark).unwrap());
        let places = [Place { range: first..first + mark.len(), path: now.to_string() }, Place { range: second..second + mark.len(), path: wanted.to_string() }];
        let row = [self.step2.clone(), now.to_string(), self.step8.clone(), wanted.to_string()];
        inline_media::said(&raw, &places, &row)
    }

    fn said(&self) -> inline_media::Said {
        self.said_of(&self.now, &self.wanted)
    }

    /// The block of words that the two passages make, as the agent is given it.
    fn block(&self) -> String {
        cited::block_of(&self.cited)
    }

    fn done(self) {
        for file in [&self.step2, &self.step8] {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// What the agent is sent of the message that `Fixture::said` makes: the pictures between the paragraphs, or the words whole with their labels and the pictures after.
fn went(fixture: &Fixture, keeps_the_order: bool) -> Value {
    if keeps_the_order {
        json!([words("Now:\n\n"), image(1), words("\n\nWanted:\n\n"), image(2), words("\n\nWhich?"), words(&fixture.block())])
    } else {
        json!([words("Now:\n\n[Attachment 1]\n\nWanted:\n\n[Attachment 2]\n\nWhich?"), words(&fixture.block()), image(1), image(2)])
    }
}

/// The words and the files of a message after the x of the file at `file` in the box that edits it: the file goes, and so does its label (`ChatView::edit_drop`).
fn taken_off(said: &inline_media::Said, file: usize) -> (String, Vec<String>) {
    let text = inline_media::without_label(&said.text, said.files.len(), file);
    let mut files = said.files.clone();
    files.remove(file);
    (text, files)
}

/// The names that the queue gave the messages that wait, as the program told them last.
fn names(told: &[chat::Event]) -> Vec<u64> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::QueueFacts { lines, .. } => Some(lines.iter().map(|fact| fact.id).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The words and the files of the one message that the program made of the messages it was asked to combine.
fn combined(told: &[chat::Event]) -> (String, Vec<String>) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::QueueReplaced { count: 2, with, .. } => with.first().map(|words| (words.text.clone(), words.files.clone())),
            _ => None,
        })
        .expect("the program tells the combination it made")
}

/// An agent at work on a turn ("first"), with two messages behind it that wait: each has the words and the files that it is given. The id of the turn and the names of the messages come back.
fn at_work_with_two_waiting(talk: &mut Talk, one: (&str, Vec<String>), two: (&str, Vec<String>)) -> (u64, Vec<u64>) {
    talk.says(chat::Input::Say { text: "first".into(), files: Vec::new() });
    let turn = last_prompt(talk);
    talk.heard();
    talk.says(chat::Input::Say { text: one.0.into(), files: one.1 });
    talk.says(chat::Input::Say { text: two.0.into(), files: two.1 });
    (turn, names(&talk.heard()))
}

fn end_the_turn(talk: &mut Talk, turn: u64) {
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
}

/// The messages of the person that a transcript draws when an agent that was started again tells its record of `prompt`, one chunk for each block as it was given, all of one message: the words
/// and the files of each, as the Thread is told them.
fn told_again(prompt: &Value) -> Vec<(String, Vec<String>)> {
    let mut transcript = Transcript::default();
    let mut draws: Vec<Draw> = Vec::new();
    for block in prompt.as_array().expect("a prompt is a list of blocks") {
        draws.extend(transcript.update(&json!({"sessionUpdate": "user_message_chunk", "messageId": "m1", "content": block})));
    }
    draws.extend(transcript.whole_asked());
    draws.into_iter().filter_map(|draw| if let Draw::Asked(words, files) = draw { Some((words, files)) } else { None }).collect()
}

#[test]
fn an_agent_that_keeps_the_order_is_sent_each_picture_in_its_paragraph_and_the_two_passages_as_one_block_after_the_words() {
    let fixture = fixture("cited-pictures-kept");
    let said = fixture.said();
    assert_eq!(said.files, [fixture.now.clone(), fixture.wanted.clone(), fixture.step2.clone(), fixture.step8.clone()], "the pictures that the words place come first, the passages after them in the order of the chips");
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        assert_eq!(prompts(&talk), [went(&fixture, true)], "{command:?}: each picture once at its label, and ONE block of passages after the words");
    }
    fixture.done();
}

#[test]
fn an_agent_that_loses_the_order_is_sent_the_words_whole_with_numbered_labels_then_the_passages_and_the_pictures_in_the_order_of_the_labels() {
    let fixture = fixture("cited-pictures-lost");
    let said = fixture.said();
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        assert_eq!(prompts(&talk), [went(&fixture, false)], "{command:?}: the labels name the pictures that follow, and no passage has a number among them");
    }
    fixture.done();
}

#[test]
fn a_picture_that_the_agent_takes_none_of_says_so_where_it_stood_and_the_passages_still_go() {
    let fixture = fixture("cited-pictures-refused");
    let said = fixture.said();
    for command in KEEP_THE_ORDER.iter().chain(LOSE_THE_ORDER.iter()) {
        let mut talk = up_as(command, false);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        assert_eq!(
            prompts(&talk),
            [json!([words("Now:\n\n[Attachment was not sent]\n\nWanted:\n\n[Attachment was not sent]\n\nWhich?"), words(&fixture.block())])],
            "{command:?}: no label claims a picture that did not go, and the passages are not among the files that were left out"
        );
    }
    fixture.done();
}

#[test]
fn a_picture_that_is_too_large_leaves_the_labels_counting_the_pictures_that_went_and_not_the_passages() {
    let fixture = fixture("cited-pictures-large");
    let folder = fixture.dir.join("large");
    std::fs::create_dir_all(&folder).unwrap();
    let big = folder.join("big.png");
    std::fs::File::create(&big).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    // The first picture is too large; the second one and the two passages go.
    let said = fixture.said_of(&big.to_string_lossy(), &fixture.wanted);
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        assert_eq!(
            prompts(&talk),
            [json!([words("Now:\n\n[Attachment was not sent]\n\nWanted:\n\n"), image(2), words("\n\nWhich?"), words(&fixture.block())])],
            "{command:?}"
        );
    }
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        assert_eq!(
            prompts(&talk),
            [json!([words("Now:\n\n[Attachment was not sent]\n\nWanted:\n\n[Attachment 1]\n\nWhich?"), words(&fixture.block()), image(2)])],
            "{command:?}: the one that went is the first of the pictures that went"
        );
    }
    fixture.done();
}

#[test]
fn a_picture_taken_off_in_the_box_that_edits_the_message_leaves_the_other_with_its_paragraph_and_the_passages_alone() {
    let fixture = fixture("cited-pictures-edit-picture");
    let said = fixture.said();
    // The x of the second picture: its label goes out of the words, and the file out of the message.
    let (text, files) = taken_off(&said, 1);
    assert_eq!(files, [fixture.now.clone(), fixture.step2.clone(), fixture.step8.clone()]);
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: text.clone(), files: files.clone() });
        assert_eq!(
            prompts(&talk),
            [json!([words("Now:\n\n"), image(1), words("\n\nWanted:\n\n\n\nWhich?"), words(&fixture.block())])],
            "{command:?}: the picture that stays is where it was, and nothing is sent of the one that went"
        );
    }
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: text.clone(), files: files.clone() });
        assert_eq!(prompts(&talk), [json!([words("Now:\n\n[Attachment 1]\n\nWanted:\n\n\n\nWhich?"), words(&fixture.block()), image(1)])], "{command:?}");
    }
    fixture.done();
}

#[test]
fn a_passage_taken_off_in_the_box_that_edits_the_message_leaves_both_pictures_with_their_paragraphs() {
    let fixture = fixture("cited-pictures-edit-passage");
    let said = fixture.said();
    // The x of the first passage: no label names it, so the words are what they were, and the block is the second passage alone.
    let (text, files) = taken_off(&said, 2);
    assert_eq!(text, said.text);
    assert_eq!(files, [fixture.now.clone(), fixture.wanted.clone(), fixture.step8.clone()]);
    let block = cited::block_of(&fixture.cited[1..]);
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: text.clone(), files: files.clone() });
        assert_eq!(prompts(&talk), [json!([words("Now:\n\n"), image(1), words("\n\nWanted:\n\n"), image(2), words("\n\nWhich?"), words(&block)])], "{command:?}");
    }
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: text.clone(), files: files.clone() });
        assert_eq!(prompts(&talk), [json!([words(&text), words(&block), image(1), image(2)])], "{command:?}");
    }
    fixture.done();
}

#[test]
fn paragraphs_that_changed_places_in_the_box_keep_their_pictures_and_the_passages_are_not_touched() {
    let fixture = fixture("cited-pictures-moved");
    let said = fixture.said();
    // The paragraph about the second picture was cut and put in front of the first one with its label, so the numbers of the labels go back.
    let moved = "Wanted:\n\n[Attachment 2]\n\nNow:\n\n[Attachment 1]\n\nWhich?";
    let counted = "Wanted:\n\n[Attachment 1]\n\nNow:\n\n[Attachment 2]\n\nWhich?";
    let in_their_places = vec![fixture.wanted.clone(), fixture.now.clone(), fixture.step2.clone(), fixture.step8.clone()];
    for (commands, keeps_the_order) in [(KEEP_THE_ORDER, true), (LOSE_THE_ORDER, false)] {
        for command in commands {
            let mut talk = up_as(command, true);
            talk.says(chat::Input::Say { text: moved.into(), files: said.files.clone() });
            let expected = if keeps_the_order {
                json!([words("Wanted:\n\n"), image(2), words("\n\nNow:\n\n"), image(1), words("\n\nWhich?"), words(&fixture.block())])
            } else {
                json!([words(counted), words(&fixture.block()), image(2), image(1)])
            };
            assert_eq!(prompts(&talk), [expected], "{command:?}: each picture with its own paragraph, or the labels in the order that the pictures follow");
            // The window is told the message as it was said, so that its row draws each picture in its paragraph.
            let told = talk.heard();
            assert!(
                told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: false } if text == counted && files == &in_their_places)),
                "{command:?}: {told:?}"
            );
        }
    }
    fixture.done();
}

#[test]
fn a_message_that_was_taken_back_to_the_field_and_said_again_goes_as_it_went_the_first_time() {
    let fixture = fixture("cited-pictures-undo");
    let said = fixture.said();
    // The way back to the field and out of it again: the chips stand where the labels stood, and the words and the files are the same.
    let back = inline_media::back_to_draft(&said.text, &said.files);
    assert_eq!(back.places.len(), 2, "a chip for each picture, and none for a passage");
    assert_eq!(inline_media::said(&back.text, &back.places, &said.files), said);
    for (commands, keeps_the_order) in [(KEEP_THE_ORDER, true), (LOSE_THE_ORDER, false)] {
        for command in commands {
            let mut talk = up_as(command, true);
            talk.says(chat::Input::Say { text: "first".into(), files: Vec::new() });
            let turn = last_prompt(&talk);
            talk.heard();
            talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
            // It is taken back before its turn comes, and said again from the field as the field says it.
            talk.says(chat::Input::Unqueue { at: 0, text: said.text.clone() });
            let again = inline_media::said(&back.text, &back.places, &said.files);
            talk.says(chat::Input::Say { text: again.text, files: again.files });
            end_the_turn(&mut talk, turn);
            let sent = prompts(&talk);
            assert_eq!(sent.len(), 2, "{command:?}: the turn, and the message once: {:?}", talk.sent_methods());
            assert_eq!(sent[1], went(&fixture, keeps_the_order), "{command:?}");
        }
    }
    fixture.done();
}

#[test]
fn two_waiting_messages_that_are_combined_go_with_each_picture_in_its_paragraph_and_labels_that_count_the_files_of_the_whole_request() {
    let fixture = fixture("cited-pictures-joined");
    // Two messages, each with a picture in its words and a passage of its own, said one after the other while the agent works.
    let (one, two) = (("Now:\n\n[Attachment 1]", vec![fixture.now.clone(), fixture.step2.clone()]), ("Wanted:\n\n[Attachment 1]", vec![fixture.wanted.clone(), fixture.step8.clone()]));
    let (block_one, block_two) = (cited::block_of(&fixture.cited[..1]), cited::block_of(&fixture.cited[1..]));
    for (commands, keeps_the_order) in [(KEEP_THE_ORDER, true), (LOSE_THE_ORDER, false)] {
        for command in commands {
            let mut talk = up_as(command, true);
            let (turn, ids) = at_work_with_two_waiting(&mut talk, one.clone(), two.clone());
            assert_eq!(ids.len(), 2, "{command:?}: both wait, with a name each");
            talk.says(chat::Input::QueueJoin { ids });
            let (text, files) = combined(&talk.heard());
            assert_eq!(text, "Now:\n\n[Attachment 1]\n\nWanted:\n\n[Attachment 3]", "{command:?}: the row of the window counts the files of the combination, the passage of the first message among them");
            assert_eq!(files, [fixture.now.clone(), fixture.step2.clone(), fixture.wanted.clone(), fixture.step8.clone()]);
            end_the_turn(&mut talk, turn);
            let sent = prompts(&talk);
            assert_eq!(sent.len(), 2, "{command:?}: the turn, and ONE request for the combination: {:?}", talk.sent_methods());
            // Each message is in its own place with its own passage after it. Where the words go whole, the second picture is `[Attachment 2]`, the second file that the agent is sent, and no two
            // pictures are called `[Attachment 1]`.
            let expected = if keeps_the_order {
                json!([words("Now:\n\n"), image(1), words(&block_one), words("Wanted:\n\n"), image(2), words(&block_two)])
            } else {
                json!([words("Now:\n\n[Attachment 1]"), words(&block_one), image(1), words("Wanted:\n\n[Attachment 2]"), words(&block_two), image(2)])
            };
            assert_eq!(sent[1], expected, "{command:?}");
        }
    }
    fixture.done();
}

#[test]
fn a_combination_that_is_taken_back_and_said_again_goes_as_one_message_with_its_pictures_in_their_paragraphs() {
    let fixture = fixture("cited-pictures-joined-undo");
    let (one, two) = (("Now:\n\n[Attachment 1]", vec![fixture.now.clone(), fixture.step2.clone()]), ("Wanted:\n\n[Attachment 1]", vec![fixture.wanted.clone(), fixture.step8.clone()]));
    for (commands, keeps_the_order) in [(KEEP_THE_ORDER, true), (LOSE_THE_ORDER, false)] {
        for command in commands {
            let mut talk = up_as(command, true);
            let (turn, ids) = at_work_with_two_waiting(&mut talk, one.clone(), two.clone());
            talk.says(chat::Input::QueueJoin { ids });
            let told = talk.heard();
            let (text, files) = combined(&told);
            let was = names(&told)[0];
            // The person takes the combination back to change it: its pictures are chips again, in the paragraphs that hold them, and the field says it as it says any message.
            talk.says(chat::Input::Unqueue { at: 0, text: text.clone() });
            let back = inline_media::back_to_draft(&text, &files);
            assert_eq!(back.places.len(), 2, "{command:?}: a chip for each picture and none for a passage");
            let again = inline_media::said(&back.text, &back.places, &files);
            assert_eq!(again.text, "Now:\n\n[Attachment 1]\n\nWanted:\n\n[Attachment 2]", "{command:?}");
            assert_eq!(again.files, [fixture.now.clone(), fixture.wanted.clone(), fixture.step2.clone(), fixture.step8.clone()]);
            talk.says(chat::Input::SayAgain { text: again.text, files: again.files, was });
            end_the_turn(&mut talk, turn);
            let sent = prompts(&talk);
            assert_eq!(sent.len(), 2, "{command:?}: {:?}", talk.sent_methods());
            let block = fixture.block();
            let expected = if keeps_the_order {
                json!([words("Now:\n\n"), image(1), words("\n\nWanted:\n\n"), image(2), words(&block)])
            } else {
                json!([words("Now:\n\n[Attachment 1]\n\nWanted:\n\n[Attachment 2]"), words(&block), image(1), image(2)])
            };
            assert_eq!(sent[1], expected, "{command:?}: one message, one block of passages, each picture counted once");
        }
    }
    fixture.done();
}

#[test]
fn a_message_that_an_agent_tells_again_has_the_pictures_its_labels_name_before_the_passages_that_came_back_as_chips() {
    let fixture = fixture("cited-pictures-told-again");
    let said = fixture.said();
    let kept = crate::kept_pictures::images_dir();
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
        // The record of such an agent holds the blocks as it was given them: the words whole, the block of passages, then the pictures.
        let sent = prompts(&talk);
        let told = told_again(&sent[0]);
        assert_eq!(told.len(), 1, "{command:?}: {told:?}");
        let (words, files) = (&told[0].0, &told[0].1);
        assert_eq!(words, &said.text, "{command:?}");
        assert_eq!(files.len(), 4, "{command:?}: {files:?}");
        assert_eq!(files[2..].to_vec(), vec![fixture.step2.clone(), fixture.step8.clone()], "{command:?}: the passages are the chips that they were, behind the pictures");
        // Each label names a picture that was kept, as it did when the message was sent, and none names a passage.
        let pieces = inline_media::pieces(words, files.len()).expect("the labels still make sense for the files");
        let named: Vec<&String> = pieces.iter().filter_map(|piece| if let inline_media::Piece::File(at) = piece { Some(&files[*at]) } else { None }).collect();
        assert_eq!(named.len(), 2, "{command:?}: {pieces:?}");
        assert!(named.iter().all(|file| std::path::Path::new(file.as_str()).parent() == Some(kept.as_path())), "{command:?}: {named:?}");
    }
    fixture.done();
}

#[test]
fn words_that_name_no_file_are_told_again_with_the_files_in_the_order_they_came_back() {
    let fixture = fixture("cited-pictures-told-again-plain");
    // A picture that no label names and a passage: the block stands right after the words, and the picture after the block.
    let mut talk = up_as(LOSE_THE_ORDER[1], true);
    talk.says(chat::Input::Say { text: "Which?".into(), files: vec![fixture.now.clone(), fixture.step2.clone()] });
    let sent = prompts(&talk);
    let told = told_again(&sent[0]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, "Which?");
    assert_eq!(told[0].1.len(), 2, "{told:?}");
    assert_eq!(told[0].1[0], fixture.step2, "no label names a file, so the files stay as they came back: the passage, then the picture");
    fixture.done();
}
