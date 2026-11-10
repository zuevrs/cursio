//! A picture that an agent says after words (`build215_thread_content_polish`, 5.1). The Thread draws a picture only where it stands in a paragraph of its
//! own, and the picture was told as the link of a file straight after the words of its message, so it joined their line and drew nothing. It is now set
//! apart by a blank line in front of it, and so are the words that come after it; a picture that begins a message is told as it always was. A stand-in
//! agent, never a real one.

use super::*;

/// A picture of one pixel (a PNG), as an agent sends it: in base64.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn words(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
}

fn picture(id: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "image", "data": PIXEL, "mimeType": "image/png"}})
}

/// What the window is told the answer says, in the order it is told, as the rows of the Thread join it.
fn said_by(updates: Vec<Value>) -> String {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    for update in updates {
        talk.update(update);
    }
    talk.heard()
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The paragraphs of an answer, as Markdown reads them: the runs of lines that blank lines part.
fn paragraphs(said: &str) -> Vec<&str> {
    said.split("\n\n").map(str::trim).filter(|part| !part.is_empty()).collect()
}

fn is_a_picture(paragraph: &str) -> bool {
    crate::chat::picture_address(paragraph).is_some()
}

#[test]
fn a_picture_after_words_is_a_paragraph_of_its_own_and_so_are_the_words_after_it() {
    let said = said_by(vec![words("m1", "Here is the chart:"), picture("m1"), words("m1", "It shows "), words("m1", "the rise.")]);
    let parts = paragraphs(&said);
    assert_eq!(parts.len(), 3, "{said:?}");
    assert_eq!(parts[0], "Here is the chart:");
    assert!(is_a_picture(parts[1]), "the picture stands alone, as the Thread draws one: {said:?}");
    assert_eq!(parts[2], "It shows the rise.", "only the first words after the picture begin a paragraph: {said:?}");
}

#[test]
fn a_picture_that_begins_a_message_is_told_as_it_was_and_two_pictures_part_from_each_other() {
    let alone = said_by(vec![picture("m1")]);
    assert!(is_a_picture(&alone) && alone.starts_with("![image]("), "no blank line in front of a picture that begins the answer: {alone:?}");
    let two = said_by(vec![picture("m1"), picture("m1")]);
    let parts = paragraphs(&two);
    assert!(parts.len() == 2 && parts.iter().all(|part| is_a_picture(part)), "{two:?}");
    // A new message after a picture is a message: nothing of the old one is carried into it.
    let next = said_by(vec![picture("m1"), words("m2", "Next.")]);
    assert!(next.ends_with("Next.") && !next.contains("\n\nNext."), "{next:?}");
}

#[test]
fn a_blank_line_that_is_there_is_not_made_two_and_a_picture_that_cannot_be_kept_is_words_as_before() {
    let said = said_by(vec![words("m1", "Look:\n\n"), picture("m1"), words("m1", "\nDone.")]);
    assert_eq!(said.matches("\n\n\n").count(), 0, "no more blank lines than one: {said:?}");
    assert_eq!(paragraphs(&said).len(), 3, "{said:?}");
    // A kind that is not shown as it is (a drawing) is `[image]`, and stays in the line of its words.
    let svg = json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "image", "data": PIXEL, "mimeType": "image/svg+xml"}});
    let said = said_by(vec![words("m1", "A drawing:"), svg, words("m1", " and more.")]);
    assert_eq!(said, "A drawing:[image] and more.");
}

#[test]
fn a_flood_of_pictures_and_words_is_one_pass_and_keeps_the_answer_in_bounds() {
    let mut updates = Vec::new();
    for at in 0..400 {
        updates.push(words("m1", &format!("part {at} ")));
        updates.push(picture("m1"));
    }
    let said = said_by(updates);
    assert!(paragraphs(&said).iter().filter(|part| is_a_picture(part)).count() >= 1, "pictures stand alone");
    assert!(!said.contains("part 0 ![image]"), "none of them joins the words before it: {:.200}", said);
}
