//! What an attached file goes in for every agent but Gemini CLI: the address of the file as `wire::escaped_file_uri` writes it (`gemini_links.rs` is the other road, where the agent is given the path as it is), through the
//! engine and the stand-in's wire. A path that no address tells as it is goes in words (`wire::link_block`) and never as the address of a computer that is not there or of another file (`escaped_addresses.rs` has the paths that
//! no disk has; the files here are the ones that a disk can have).
//!
//! What is pinned is the request that the engine writes, read back from the stand-in's wire. The stand-in answers nothing of any file, and no agent reads one here: that an agent opens the address that it is given is not shown.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::gemini_dialect::session;
use super::gemini_links::PNG;
use super::*;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// Names that a system lets a file have and that something on the way may read as more than a name: a space, letters beyond ASCII (Cyrillic, accents, Japanese, a character beyond the first plane), an `@`, and the
/// marks of a shell, a pattern, an address and a mark-up.
const NAMES: [&str; 6] = [
    "my notes.txt",
    "\u{43e}\u{442}\u{447}\u{451}\u{442} \u{437}\u{430} \u{43a}\u{432}\u{430}\u{440}\u{442}\u{430}\u{43b}.txt",
    "anna@example.com mail.txt",
    "100% done #1 & more!.txt",
    "it's (1) [v2] {x} +y =z ,w ;q ^p ~t $s `u.txt",
    "na\u{ef}ve caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f600}.txt",
];

/// The address of a file that is on a plain path as the rule of the format writes it, written here apart from the engine's own code: on Windows a slash for each backslash and one more before the drive (its colon stays),
/// and what is no letter, digit or one of `-_.~/` as `%` and the two digits of each of its bytes.
fn address_by_rule(path: &Path) -> String {
    let spelled = path.to_string_lossy().into_owned();
    let spelled = if cfg!(windows) { spelled.replace('\\', "/") } else { spelled };
    let (drive, rest) = if cfg!(windows) { spelled.split_at(2) } else { ("", spelled.as_str()) };
    let encoded: String = rest.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    if cfg!(windows) { format!("file:///{drive}{encoded}") } else { format!("file://{encoded}") }
}

/// A Thread of `vendor` that is up, takes pictures and takes the text of a mention in the message, and has its session.
fn up_taking(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    up_with(&mut talk, json!({"promptCapabilities": {"image": true, "embeddedContext": true}}));
    let new = talk.sent.iter().find(|frame| frame["method"] == "session/new").map(|frame| frame["id"].clone());
    let new = new.unwrap_or_else(|| panic!("no session/new in {:?}", talk.sent_methods()));
    talk.hears(json!({"jsonrpc": "2.0", "id": new, "result": session()}));
    talk.heard();
    talk
}

/// The blocks of the prompt that `talk` sent for the words "read these" and the files `files`.
fn blocks_for(talk: &mut Talk, files: &[&Path]) -> Vec<Value> {
    talk.says(chat::Input::Say { text: "read these".into(), files: files.iter().map(|file| file.to_string_lossy().into_owned()).collect() });
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    prompt.as_array().cloned().unwrap_or_default()
}

/// A file for each name, in a folder with a space in its name, the text of each saying which it is (`note 0`, six bytes, `note 1`...).
fn files_named(tag: &str, names: &[&str]) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(tag).join("my folder");
    std::fs::create_dir_all(&dir).unwrap();
    names
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let file = dir.join(name);
            std::fs::write(&file, format!("note {at}")).unwrap();
            file
        })
        .collect()
}

/// The link that the engine writes for a text file of six bytes called `my notes \u{43e}.txt` that is at `file`.
fn link_of(file: &Path) -> Value {
    json!({"type": "resource_link", "uri": address_by_rule(file), "name": "my notes \u{43e}.txt", "size": 6, "mimeType": "text/plain"})
}

/// The blocks of each prompt that the agent was sent, in the order that they went.
fn prompts_of(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

fn paths_of(files: &[PathBuf]) -> Vec<&Path> {
    files.iter().map(PathBuf::as_path).collect()
}

#[test]
fn a_file_with_a_hard_name_goes_to_an_agent_as_the_address_that_reads_back_as_that_file() {
    let files = files_named("escaped-names", &NAMES);
    for vendor in [VendorId::Droid, VendorId::Grok] {
        let key = vendor.spec().key;
        let blocks = blocks_for(&mut up_taking(vendor), &paths_of(&files));
        assert_eq!(blocks.len(), 1 + NAMES.len(), "{key}: the words, and one link for each file: {blocks:?}");
        assert_eq!(blocks[0], json!({"type": "text", "text": "read these"}), "{key}");
        for (at, file) in files.iter().enumerate() {
            let link = &blocks[1 + at];
            let wanted = json!({"type": "resource_link", "uri": address_by_rule(file), "name": NAMES[at], "size": 6, "mimeType": "text/plain"});
            assert_eq!(link, &wanted, "{key}: {}", NAMES[at]);
            // Read back by the reader that pi's bridge reads the addresses of the engine with, the address is the very file: its text is what was written to it.
            let back = crate::acp::dialect::normalize_path(link["uri"].as_str().unwrap()).expect("an address says a path").path;
            assert_eq!(std::fs::read_to_string(back).unwrap(), format!("note {at}"), "{key}: {}", NAMES[at]);
        }
    }
}

#[test]
fn files_of_one_name_in_distinct_roots_go_as_distinct_addresses_each_with_its_own_folder_and_in_the_order_that_they_were_attached() {
    let root = crate::testkit::scratch::fresh("escaped-twins");
    let twins: Vec<PathBuf> = ["one", "two", "three"].iter().map(|folder| root.join(folder).join("notes.txt")).collect();
    for (at, file) in twins.iter().enumerate() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("note {at}")).unwrap();
    }
    // Not in the order of their folders: the order is the order that the person gave.
    let given = [&twins[1], &twins[0], &twins[2]];
    let blocks = blocks_for(&mut up_taking(VendorId::Droid), &given.map(PathBuf::as_path));
    assert_eq!(blocks.len(), 4, "{blocks:?}");
    for (at, file) in given.iter().enumerate() {
        let wanted = json!({"type": "resource_link", "uri": address_by_rule(file), "name": "notes.txt", "size": 6, "mimeType": "text/plain"});
        assert_eq!(blocks[1 + at], wanted, "{blocks:?}");
    }
    let mut addresses: Vec<&str> = blocks[1..].iter().filter_map(|block| block["uri"].as_str()).collect();
    addresses.sort_unstable();
    addresses.dedup();
    assert_eq!(addresses.len(), 3, "one name, three files, three addresses: {blocks:?}");
}

/// A drive letter is the one part of a path of Windows that reads the same in either case. The engine writes it as it was given, and one link for each file that was said: it does not fold the letter and does not drop the
/// second of two that name one file.
#[cfg(windows)]
#[test]
fn a_drive_letter_goes_as_it_was_given_and_one_file_said_in_both_cases_goes_twice() {
    let file = crate::testkit::scratch::fresh("escaped-drive").join("notes.txt");
    std::fs::write(&file, "note 0").unwrap();
    let given = file.to_string_lossy().into_owned();
    let (drive, rest) = given.split_at(1);
    assert!(rest.starts_with(":\\") && drive.chars().all(|letter| letter.is_ascii_alphabetic()), "a path with a drive: {given}");
    let (upper, lower) = (PathBuf::from(format!("{}{rest}", drive.to_ascii_uppercase())), PathBuf::from(format!("{}{rest}", drive.to_ascii_lowercase())));
    let blocks = blocks_for(&mut up_taking(VendorId::Droid), &[&upper, &lower]);
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    assert_eq!(blocks[1]["uri"], address_by_rule(&upper), "{blocks:?}");
    assert_eq!(blocks[2]["uri"], address_by_rule(&lower), "{blocks:?}");
    assert_ne!(blocks[1]["uri"], blocks[2]["uri"], "{blocks:?}");
}

/// A path whose links were followed has `\\?\` before its drive (`std::fs::canonicalize`). The address is the one of the drive, which is what a reader of addresses looks for: `file:///C:/...`, with nothing of the prefix.
#[cfg(windows)]
#[test]
fn a_path_with_the_long_prefix_goes_as_the_address_of_its_drive_and_has_nothing_of_the_prefix_in_it() {
    let files = files_named("escaped-followed", &NAMES[..2]);
    let followed: Vec<PathBuf> = files.iter().map(|file| std::fs::canonicalize(file).unwrap()).collect();
    assert!(followed.iter().all(|file| file.to_string_lossy().starts_with(r"\\?\")), "a followed path has the prefix: {followed:?}");
    for vendor in [VendorId::Droid, VendorId::Grok] {
        let blocks = blocks_for(&mut up_taking(vendor), &paths_of(&followed));
        assert_eq!(blocks.len(), 3, "{blocks:?}");
        for (at, file) in followed.iter().enumerate() {
            let shown = file.to_string_lossy();
            let bare = shown.strip_prefix(r"\\?\").unwrap();
            let uri = blocks[1 + at]["uri"].as_str().unwrap_or_default();
            assert_eq!(uri, address_by_rule(Path::new(bare)), "{blocks:?}");
            assert!(uri.starts_with("file:///") && !uri.contains("%3F") && !uri.contains("%5C"), "{uri}");
        }
    }
}

/// A name that ends in a dot or a space can be made, and opened, only with the long prefix: the rest of the system cleans it off, so with the prefix left off the path is another file's (or none). The file goes in words, as the
/// path that it was attached by, and no address of another file goes for it.
#[cfg(windows)]
#[test]
fn a_file_that_only_the_long_prefix_can_name_goes_in_words_and_not_as_the_address_of_another_file() {
    use crate::testkit::scratch::Made;
    let dir = std::fs::canonicalize(crate::testkit::scratch::fresh("escaped-uncleaned")).unwrap().join("my folder");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(dir.to_string_lossy().starts_with(r"\\?\"), "a followed path has the prefix: {dir:?}");
    // The file goes away with the test, also when an assert fails: only the prefix can name it, and a removal of the folder by its plain name would leave it.
    let mut made = Made::default();
    let files: Vec<PathBuf> = ["ends in a dot.", "ends in a space "].iter().map(|name| dir.join(name)).collect();
    for file in &files {
        made.add(file);
        std::fs::write(file, "note 0").unwrap();
    }
    for vendor in [VendorId::Droid, VendorId::Grok] {
        for file in &files {
            let blocks = blocks_for(&mut up_taking(vendor), &[file]);
            let wanted = json!([{"type": "text", "text": "read these"}, {"type": "text", "text": format!("Attached file: {}", file.display())}]);
            assert_eq!(Value::Array(blocks), wanted, "{}: the file is named, whole, and is no link: {file:?}", vendor.spec().key);
        }
    }
}

#[test]
fn a_prompt_that_is_sent_again_after_a_refusal_is_the_same_blocks_in_the_same_order_and_goes_once_more_and_no_more() {
    fn on() -> bool {
        true
    }
    let root = crate::testkit::scratch::fresh("escaped-resend");
    let (note, twin, picture) = (root.join("one").join("my notes \u{43e}.txt"), root.join("two").join("my notes \u{43e}.txt"), root.join("one").join("shot \u{e9}.png"));
    for (file, bytes) in [(&note, b"note 0".to_vec()), (&twin, b"note 1".to_vec()), (&picture, PNG.to_vec())] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let mut talk = up_taking(VendorId::Droid);
    talk.engine.tries_again_by(on, None);
    let files = [&note, &picture, &twin].iter().map(|file| file.to_string_lossy().into_owned()).collect();
    talk.says(chat::Input::Say { text: "read these".into(), files });
    let first = prompts_of(&talk).pop().expect("the first prompt");
    assert_eq!(prompts_of(&talk).len(), 1, "one request for one message: {:?}", talk.sent_methods());
    // The service refuses the request before the agent said anything: the turn waits and then goes again, as a new request of the same turn.
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let sent = prompts_of(&talk);
    assert_eq!(sent.len(), 2, "{:?}", talk.sent_methods());
    assert_ne!(last_prompt(&talk), id, "it is another request");
    assert_eq!(sent[1], first, "the same blocks in the same order");
    let wanted = json!([
        {"type": "text", "text": "read these"},
        link_of(&note),
        {"type": "image", "data": crate::mcp::base64(&PNG), "mimeType": "image/png"},
        link_of(&twin),
    ]);
    assert_eq!(first, wanted, "the words, then each file in the order that it was attached");
}

/// A Thread of an agent at work on a turn with two messages that wait behind it, each with a file: the two files are one name in two folders. What a window of the Thread has of the queue comes with it.
fn two_waiting(tag: &str) -> (Talk, chat::ChatLog, [PathBuf; 2]) {
    let root = crate::testkit::scratch::fresh(tag);
    let files = ["one", "two"].map(|folder| root.join(folder).join("my notes \u{43e}.txt"));
    for (at, file) in files.iter().enumerate() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("note {at}")).unwrap();
    }
    let mut talk = up_taking(VendorId::Droid);
    say(&mut talk, "the turn");
    for (words, file) in [("first words", &files[0]), ("second words", &files[1])] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![file.to_string_lossy().into_owned()] });
    }
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    (talk, log, files)
}

/// The names of the rows that wait, as a window would pick them.
fn names_of(log: &chat::ChatLog) -> Vec<u64> {
    log.queue_facts_by_row().into_iter().flatten().map(|fact| fact.id).collect()
}

#[test]
fn messages_that_were_queued_and_combined_go_each_in_its_own_place_with_its_own_address_once_and_the_same_when_sent_again() {
    fn on() -> bool {
        true
    }
    let (mut talk, mut log, twins) = two_waiting("escaped-parts");
    talk.engine.tries_again_by(on, None);
    let ids = names_of(&log);
    assert_eq!(ids.len(), 2, "both messages wait behind the turn");
    assert_eq!(prompts_of(&talk).len(), 1, "only the turn has gone: {:?}", talk.sent_methods());
    talk.says(chat::Input::QueueJoin { ids });
    for event in talk.heard() {
        log.apply(event);
    }
    ends_turn(&mut talk, "end_turn");
    let wanted = json!([{"type": "text", "text": "first words"}, link_of(&twins[0]), {"type": "text", "text": "second words"}, link_of(&twins[1])]);
    assert_eq!(prompts_of(&talk), [json!([{"type": "text", "text": "the turn"}]), wanted.clone()], "one request, each message in its own place");
    assert_ne!(link_of(&twins[0])["uri"], link_of(&twins[1])["uri"], "one name, two files, two addresses");
    // The service refuses it before the agent said anything, and it is sent again.
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let sent = prompts_of(&talk);
    assert_eq!(sent.len(), 3, "{:?}", talk.sent_methods());
    assert_eq!(sent[2], wanted, "the same blocks in the same order");
}

#[test]
fn the_same_message_queued_twice_goes_as_two_requests_each_once_and_with_the_same_blocks() {
    let file = crate::testkit::scratch::fresh("escaped-twice").join("my notes \u{43e}.txt");
    std::fs::write(&file, "note 0").unwrap();
    let mut talk = up_taking(VendorId::Droid);
    say(&mut talk, "the turn");
    for _ in 0..2 {
        talk.says(chat::Input::Say { text: "same words".into(), files: vec![file.to_string_lossy().into_owned()] });
    }
    assert_eq!(prompts_of(&talk).len(), 1, "both messages wait behind the turn: {:?}", talk.sent_methods());
    ends_turn(&mut talk, "end_turn");
    ends_turn(&mut talk, "end_turn");
    let wanted = json!([{"type": "text", "text": "same words"}, link_of(&file)]);
    assert_eq!(prompts_of(&talk), [json!([{"type": "text", "text": "the turn"}]), wanted.clone(), wanted], "{:?}", talk.sent_methods());
}

#[test]
fn a_file_said_in_two_queued_messages_that_were_combined_goes_in_each_of_them_and_the_one_request_goes_once() {
    let file = crate::testkit::scratch::fresh("escaped-combined-twice").join("my notes \u{43e}.txt");
    std::fs::write(&file, "note 0").unwrap();
    let mut talk = up_taking(VendorId::Droid);
    say(&mut talk, "the turn");
    for words in ["first words", "second words"] {
        talk.says(chat::Input::Say { text: words.into(), files: vec![file.to_string_lossy().into_owned()] });
    }
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    let ids = names_of(&log);
    assert_eq!(ids.len(), 2, "both messages wait behind the turn");
    talk.says(chat::Input::QueueJoin { ids });
    ends_turn(&mut talk, "end_turn");
    let wanted = json!([{"type": "text", "text": "first words"}, link_of(&file), {"type": "text", "text": "second words"}, link_of(&file)]);
    assert_eq!(prompts_of(&talk), [json!([{"type": "text", "text": "the turn"}]), wanted], "no file is dropped or said once that was said twice: {:?}", talk.sent_methods());
}

#[test]
fn the_text_that_a_mention_read_goes_in_the_message_under_the_address_of_its_file() {
    // What the window wrote for a mention is Cursio's own, and an agent that takes embedded context is given its text, under the address of the file that holds it.
    let dir = crate::chat::context_dir().join(format!("escaped-links-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("terminal notes \u{e9}.md");
    std::fs::write(&file, "# changes\n+ one line\n").unwrap();
    let blocks = blocks_for(&mut up_taking(VendorId::Droid), &[&file]);
    let wanted = json!([
        {"type": "text", "text": "read these"},
        {"type": "resource", "resource": {"uri": address_by_rule(&file), "mimeType": "text/markdown", "text": "# changes\n+ one line\n"}},
    ]);
    assert_eq!(Value::Array(blocks), wanted);
    let _ = std::fs::remove_dir_all(dir);
}
