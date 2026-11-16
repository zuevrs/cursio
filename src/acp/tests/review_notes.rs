//! What an agent is told of the comments that were put on lines of a change (b2077, N22): the chip `Review` in the field has a file under it, and the agent
//! reads the very words that it always was told, as ONE text block right after the person's own, whatever the agent takes of files, and not as a link to a
//! file or a resource. The file is read again here (`diff::review_text_of_file`: bounded, and not trusted because the window wrote it). A stand-in agent,
//! never a real one.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::diff::{self, Comment, Hunk, Line, Side};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, Ordering};

/// The folder of Cursio's own files for a message, made as `keep_file` makes it: the user's alone.
#[cfg(unix)]
fn folder() -> PathBuf {
    let dir = chat::context_dir();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).unwrap();
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    dir
}

/// The words of a review of the given comments, as the window tells them to an agent.
#[cfg(unix)]
fn review_words(said: &[&str]) -> String {
    let hunk = Hunk {
        head: "@@ -10,2 +10,3 @@ fn main()".to_string(),
        lines: vec![
            Line { side: Side::Context, text: "let a = 1;".to_string(), old: Some(10), new: Some(10) },
            Line { side: Side::Added, text: "let b = 3;".to_string(), old: None, new: Some(11) },
        ],
    };
    let comments: Vec<Comment> = said.iter().map(|said| Comment::on("src/main.rs", &hunk.lines[1], said).in_hunk(&hunk, 1)).collect();
    diff::review_for_agent(&comments)
}

/// The file under a chip, as the window keeps it: `review-NAME.md` in the folder, with a name that no other test of this process takes.
#[cfg(unix)]
fn chip(words: &str) -> String {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let path = folder().join(format!("review-{:08x}{:04x}.md", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, words).unwrap();
    path.to_string_lossy().into_owned()
}

/// An agent that is up and idle, and takes pictures or does not.
#[cfg(unix)]
fn up_taking(image: bool) -> Talk {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": image}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// The content of each prompt that went to the agent.
#[cfg(unix)]
fn prompts(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

/// The words of a text block of a prompt.
#[cfg(unix)]
fn text_of(block: &Value) -> String {
    assert_eq!(block["type"], "text", "{block}");
    block["text"].as_str().expect("words").to_string()
}

#[test]
#[cfg(unix)]
fn the_review_is_one_text_block_of_the_same_words_after_the_persons_own_and_a_file_of_the_project_goes_as_it_did() {
    let words = review_words(&["Use the constant here.", "Say why this is capped."]);
    let review = chip(&words);
    let notes = crate::testkit::scratch::fresh("acp-of-the-project").join("notes.txt");
    std::fs::write(&notes, "a note").unwrap();
    let notes = notes.to_string_lossy().into_owned();
    let mut talk = up_taking(false);
    // The chip stands before a file of the project, as the field may have them.
    talk.says(chat::Input::Say { text: "fix these before I merge".into(), files: vec![review.clone(), notes.clone()] });
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 1);
    let blocks = sent[0].as_array().expect("blocks");
    assert_eq!(text_of(&blocks[0]), "fix these before I merge", "the person's own words come first and are as they were");
    assert_eq!(text_of(&blocks[1]), words, "the agent reads the very words that a review always was, in ONE block");
    // The chip is no file for the agent, and the file of the project is as it always was: a link to it, after the block.
    assert_eq!(blocks.len(), 3, "{sent:?}");
    assert!(blocks[2].to_string().contains("notes.txt"), "{}", blocks[2]);
    assert!(!sent[0].to_string().contains("review-"), "no path of a chip's file is in what the agent is told: {sent:?}");
    let _ = std::fs::remove_file(&review);
}

#[test]
#[cfg(unix)]
fn a_review_alone_is_the_whole_of_the_prompt_for_an_agent_that_takes_pictures_and_for_one_that_does_not() {
    for image in [true, false] {
        let words = review_words(&["Is this still needed?"]);
        let only = chip(&words);
        let mut talk = up_taking(image);
        talk.says(chat::Input::Say { text: String::new(), files: vec![only.clone()] });
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 1, "{:?}", talk.sent);
        let blocks = sent[0].as_array().expect("blocks");
        assert_eq!(blocks.len(), 1, "no block of words for the person and no block for a file: {sent:?}");
        assert_eq!(text_of(&blocks[0]), words);
        // The window is told what was said, as it was said: no words, and the chip's file.
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: false } if text.is_empty() && files == &vec![only.clone()])), "{told:?}");
        let _ = std::fs::remove_file(&only);
    }
}

#[test]
#[cfg(unix)]
fn a_file_with_the_name_of_a_review_that_holds_something_else_goes_as_any_other_file() {
    let odd = folder().join(format!("review-ffff{:08x}.md", std::process::id()));
    std::fs::write(&odd, "hello").unwrap();
    let odd = odd.to_string_lossy().into_owned();
    let mut talk = up_taking(false);
    talk.says(chat::Input::Say { text: "what is this?".into(), files: vec![odd.clone()] });
    let sent = prompts(&talk);
    let blocks = sent[0].as_array().expect("blocks");
    assert_eq!(blocks.len(), 2, "the person's words and the file, which is not told as a review: {sent:?}");
    assert_eq!(blocks[1]["type"], "resource_link", "{}", blocks[1]);
    let _ = std::fs::remove_file(&odd);
}
