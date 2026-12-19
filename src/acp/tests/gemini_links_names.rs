//! The files of a message whose names are the hard cases, as the engine writes them for Gemini CLI: a space, letters beyond ASCII, an `@`, and the marks that a shell, a pattern or an address reads. Windows lets a
//! file have every one of these names. The tests that need a drive, the long prefix of a followed path or a name that only that prefix can make are Windows's own; the rest runs on every system and pins the same.
//!
//! What is pinned is the request that the engine writes, read back from the stand-in's wire. The stand-in answers nothing of any file: that Gemini CLI opened one, read a name with a `[` or a `{` in it as the file that
//! it is and not as a pattern, or took `c:` and `C:` for one folder, is not shown here, for no real run of Gemini CLI has been given such a name (`gemini_links.rs`). No reply of the stand-in is taken for it.

use super::dialect_helpers::{ends_turn, say};
use super::gemini_links::{PNG, blocks_sent, slashed, up_as};
use super::*;
use crate::acp::wire::{link_block, plain_windows_path as plain};
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// Names that a system lets a file have and that something on the way may read as more than a name: a space; letters beyond ASCII (Cyrillic, accents, Japanese, a character beyond the first plane); an `@` at the head, in the
/// middle and in a mail address; and the marks of a shell, a pattern, an address and a mark-up (`% # & ! ' ( ) [ ] { } + = , ; ^ ~ $` and a backtick).
const NAMES: [&str; 8] = [
    "my notes.txt",
    "\u{43e}\u{442}\u{447}\u{451}\u{442} \u{437}\u{430} \u{43a}\u{432}\u{430}\u{440}\u{442}\u{430}\u{43b}.txt",
    "a@b.txt",
    "@types notes.txt",
    "anna@example.com mail.txt",
    "100% done #1 & more!.txt",
    "it's (1) [v2] {x} +y =z ,w ;q ^p ~t $s `u.txt",
    "na\u{ef}ve caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f600}.txt",
];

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

/// The link that Gemini CLI's card has the engine write for a text file of six bytes called `my notes \u{43e}.txt` that is at `file`.
fn link_of(file: &Path) -> Value {
    json!({"type": "resource_link", "uri": format!("file://{}", slashed(file)), "name": "my notes \u{43e}.txt", "size": 6, "mimeType": "text/plain"})
}

/// The blocks of each prompt that the agent was sent, in the order that they went.
fn prompts_of(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

/// A Thread of Gemini CLI at work on a turn with two messages that wait behind it, each with a file: the two files are one name in two folders. What a window of the Thread has of the queue comes with it.
fn two_waiting(tag: &str) -> (Talk, chat::ChatLog, [PathBuf; 2]) {
    let root = crate::testkit::scratch::fresh(tag);
    let files = ["one", "two"].map(|folder| root.join(folder).join("my notes \u{43e}.txt"));
    for (at, file) in files.iter().enumerate() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("note {at}")).unwrap();
    }
    let mut talk = up_as(VendorId::Gemini);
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

/// The two messages are combined, and the window is told.
fn combine(talk: &mut Talk, log: &mut chat::ChatLog) {
    let ids = names_of(log);
    assert_eq!(ids.len(), 2, "both messages wait behind the turn");
    talk.says(chat::Input::QueueJoin { ids });
    for event in talk.heard() {
        log.apply(event);
    }
}

#[test]
fn a_name_that_a_shell_or_a_pattern_may_read_goes_to_gemini_as_the_path_that_it_is() {
    let files = files_named("link-names", &NAMES);
    let blocks = blocks_sent(VendorId::Gemini, &files.iter().collect::<Vec<_>>());
    assert_eq!(blocks.len(), 1 + NAMES.len(), "the words, and one link for each file: {blocks:?}");
    for (at, file) in files.iter().enumerate() {
        let link = &blocks[1 + at];
        let wanted = json!({"type": "resource_link", "uri": format!("file://{}", slashed(file)), "name": NAMES[at], "size": 6, "mimeType": "text/plain"});
        assert_eq!(link, &wanted, "{}", NAMES[at]);
        // What stands after the scheme is the very file: our own read of it, the way that the card says Gemini CLI reads it, finds the text that was written to it. Nothing here says what Gemini CLI does.
        let after = link["uri"].as_str().unwrap().strip_prefix("file://").unwrap();
        assert_eq!(std::fs::read_to_string(after).unwrap(), format!("note {at}"), "{}", NAMES[at]);
    }
}

/// The request as the engine writes it to the stand-in's wire, whole: its envelope, the session that it is for, and the blocks. It says what the engine sent and nothing of what Gemini CLI does with it.
#[test]
fn the_request_that_carries_two_files_to_gemini_is_pinned_whole() {
    let files = files_named("link-frame", &NAMES[..2]);
    let mut talk = up_as(VendorId::Gemini);
    talk.says(chat::Input::Say { text: "read these".into(), files: files.iter().map(|file| file.to_string_lossy().into_owned()).collect() });
    let frame = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").expect("a prompt was sent").clone();
    let wanted = json!({
        "jsonrpc": "2.0",
        "id": last_prompt(&talk),
        "method": "session/prompt",
        "params": {
            "sessionId": "s1",
            "prompt": [
                {"type": "text", "text": "read these"},
                {"type": "resource_link", "uri": format!("file://{}", slashed(&files[0])), "name": NAMES[0], "size": 6, "mimeType": "text/plain"},
                {"type": "resource_link", "uri": format!("file://{}", slashed(&files[1])), "name": NAMES[1], "size": 6, "mimeType": "text/plain"},
            ],
        },
    });
    assert_eq!(frame, wanted);
}

#[test]
fn two_files_of_one_name_in_two_folders_go_as_two_links_each_with_its_own_folder() {
    let root = crate::testkit::scratch::fresh("link-twins");
    let twins: Vec<PathBuf> = ["one", "two"].iter().map(|folder| root.join(folder).join("notes.txt")).collect();
    for (at, file) in twins.iter().enumerate() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("note {at}")).unwrap();
    }
    let blocks = blocks_sent(VendorId::Gemini, &[&twins[0], &twins[1]]);
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    for (at, file) in twins.iter().enumerate() {
        let wanted = json!({"type": "resource_link", "uri": format!("file://{}", slashed(file)), "name": "notes.txt", "size": 6, "mimeType": "text/plain"});
        assert_eq!(blocks[1 + at], wanted, "{blocks:?}");
    }
    assert_ne!(blocks[1]["uri"], blocks[2]["uri"], "one name, two files, two addresses");
}

/// A drive letter is the one part of a path of Windows that reads the same in either case. The engine writes it as it was given and one link for each file that was said: it does not fold the letter and does not drop the
/// second of two that name one file. Whether Gemini CLI takes `c:` and `C:` for one folder where it asks if a file is in the project is not shown here.
#[cfg(windows)]
#[test]
fn a_drive_letter_goes_as_it_was_given_and_one_file_said_in_both_cases_goes_twice() {
    let file = crate::testkit::scratch::fresh("link-drive").join("notes.txt");
    std::fs::write(&file, "note 0").unwrap();
    let given = file.to_string_lossy().into_owned();
    let (drive, rest) = given.split_at(1);
    assert!(rest.starts_with(":\\") && drive.chars().all(|letter| letter.is_ascii_alphabetic()), "a path with a drive: {given}");
    let (upper, lower) = (PathBuf::from(format!("{}{rest}", drive.to_ascii_uppercase())), PathBuf::from(format!("{}{rest}", drive.to_ascii_lowercase())));
    let blocks = blocks_sent(VendorId::Gemini, &[&upper, &lower]);
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    assert_eq!(blocks[1]["uri"], format!("file://{}", slashed(&upper)), "{blocks:?}");
    assert_eq!(blocks[2]["uri"], format!("file://{}", slashed(&lower)), "{blocks:?}");
    assert_ne!(blocks[1]["uri"], blocks[2]["uri"], "{blocks:?}");
}

/// A path whose links were followed has `\\?\` before its drive (`std::fs::canonicalize`). The address is the path without it: `file://C:/...`, which is what Gemini CLI's cut of the scheme leaves a drive path as.
#[cfg(windows)]
#[test]
fn a_path_with_the_long_prefix_goes_to_gemini_without_it() {
    let files = files_named("link-followed", &NAMES[..2]);
    let followed: Vec<PathBuf> = files.iter().map(|file| std::fs::canonicalize(file).unwrap()).collect();
    assert!(followed.iter().all(|file| file.to_string_lossy().starts_with(r"\\?\")), "a followed path has the prefix: {followed:?}");
    let blocks = blocks_sent(VendorId::Gemini, &followed.iter().collect::<Vec<_>>());
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    for (at, file) in followed.iter().enumerate() {
        let shown = file.to_string_lossy();
        let bare = shown.strip_prefix(r"\\?\").unwrap();
        assert_eq!(blocks[1 + at]["uri"], format!("file://{}", bare.replace('\\', "/")), "{blocks:?}");
    }
}

/// A name that ends in a dot or a space can be made, and opened, only with the long prefix: the rest of the system cleans it off, so with the prefix left off the path is another file's (or none). The file goes in words, as the
/// path that it was attached by, and no address of another file goes for it.
#[cfg(windows)]
#[test]
fn a_file_that_only_the_long_prefix_can_name_goes_in_words_and_not_as_another_file() {
    use crate::testkit::scratch::Made;
    let dir = std::fs::canonicalize(crate::testkit::scratch::fresh("link-uncleaned")).unwrap().join("my folder");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(dir.to_string_lossy().starts_with(r"\\?\"), "a followed path has the prefix: {dir:?}");
    // The file goes away with the test, also when an assert fails: only the prefix can name it, and a removal of the folder by its plain name would leave it.
    let mut made = Made::default();
    let files: Vec<PathBuf> = ["ends in a dot.", "ends in a space "].iter().map(|name| dir.join(name)).collect();
    for file in &files {
        made.add(file);
        std::fs::write(file, "note 0").unwrap();
    }
    for file in &files {
        let blocks = blocks_sent(VendorId::Gemini, &[file]);
        let wanted = json!([{"type": "text", "text": "read these"}, {"type": "text", "text": format!("Attached file: {}", file.display())}]);
        assert_eq!(Value::Array(blocks), wanted, "the file is named, whole, and is no link: {file:?}");
    }
}

#[test]
fn a_prompt_that_is_sent_again_is_the_same_blocks_in_the_same_order() {
    fn on() -> bool {
        true
    }
    let root = crate::testkit::scratch::fresh("link-resend");
    let (note, twin, picture) = (root.join("one").join("my notes \u{43e}.txt"), root.join("two").join("my notes \u{43e}.txt"), root.join("one").join("shot \u{e9}.png"));
    for (file, bytes) in [(&note, b"note 0".to_vec()), (&twin, b"note 1".to_vec()), (&picture, PNG.to_vec())] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let mut talk = up_as(VendorId::Gemini);
    talk.engine.tries_again_by(on, None);
    let files = [&note, &picture, &twin].iter().map(|file| file.to_string_lossy().into_owned()).collect();
    talk.says(chat::Input::Say { text: "read these".into(), files });
    let first = prompts_of(&talk).pop().expect("the first prompt");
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

#[test]
fn messages_that_were_combined_go_each_in_its_own_place_and_go_the_same_when_sent_again() {
    fn on() -> bool {
        true
    }
    let (mut talk, mut log, twins) = two_waiting("link-parts");
    talk.engine.tries_again_by(on, None);
    combine(&mut talk, &mut log);
    ends_turn(&mut talk, "end_turn");
    let wanted = json!([{"type": "text", "text": "first words"}, link_of(&twins[0]), {"type": "text", "text": "second words"}, link_of(&twins[1])]);
    assert_eq!(prompts_of(&talk), [json!([{"type": "text", "text": "the turn"}]), wanted.clone()], "one request, each message in its own place");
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
fn a_combination_taken_back_keeps_its_parts_in_place_where_its_words_are_as_they_were_and_is_one_message_where_they_were_changed() {
    for changed in [false, true] {
        let (mut talk, mut log, twins) = two_waiting("link-again");
        combine(&mut talk, &mut log);
        let combined = names_of(&log)[0];
        talk.says(chat::Input::Unqueue { at: 0, text: "first words\n\nsecond words".into() });
        // The person leaves the files as they are and sends it again, with the words as they were or changed.
        let words = if changed { "both of them, changed" } else { "first words\n\nsecond words" };
        let files = twins.iter().map(|file| file.to_string_lossy().into_owned()).collect();
        talk.says(chat::Input::SayAgain { text: words.into(), files, was: combined });
        ends_turn(&mut talk, "end_turn");
        let wanted = if changed {
            json!([{"type": "text", "text": words}, link_of(&twins[0]), link_of(&twins[1])])
        } else {
            json!([{"type": "text", "text": "first words"}, link_of(&twins[0]), {"type": "text", "text": "second words"}, link_of(&twins[1])])
        };
        let sent = prompts_of(&talk);
        assert_eq!(sent.len(), 2, "changed: {changed}: {:?}", talk.sent_methods());
        assert_eq!(sent[1], wanted, "changed: {changed}");
    }
}

#[test]
fn the_names_of_windows_pass_through_the_plain_address_whole() {
    for name in NAMES {
        assert_eq!(plain(&format!(r"C:\Users\Ivan\My Documents\{name}")), Some(format!("C:/Users/Ivan/My Documents/{name}")), "{name}");
        assert_eq!(plain(&format!(r"\\?\C:\Users\Ivan\{name}")), Some(format!("C:/Users/Ivan/{name}")), "{name}");
        assert_eq!(plain(&format!(r"\\server\share\my folder\{name}")), Some(format!("//server/share/my folder/{name}")), "{name}");
        assert_eq!(plain(&format!(r"\\?\UNC\server\share\{name}")), Some(format!("//server/share/{name}")), "{name}");
    }
}

#[test]
fn a_path_of_windows_has_a_plain_address_where_a_drive_or_a_share_says_where_it_is_and_none_elsewhere() {
    assert_eq!(plain(r"c:\work\a.png").as_deref(), Some("c:/work/a.png"), "a letter in either case is kept as it is");
    assert_eq!(plain(r"C:\work/mixed\a.png").as_deref(), Some("C:/work/mixed/a.png"));
    assert_eq!(plain(r"\\?\unc\server\share\a.png").as_deref(), Some("//server/share/a.png"), "UNC in either case");
    assert_eq!(plain(r"\\wsl$\Ubuntu\home\me\a b.txt").as_deref(), Some("//wsl$/Ubuntu/home/me/a b.txt"));
    // The long prefix with a name that is no drive and no share (a volume that has no letter, the device tree, a pipe): the rest of the path is not under any place that an address can say. Left as `Volume{...}/work/a.txt` it
    // was a path of the project, which is another file than the one that was attached, so there is none, and the file goes in words.
    assert_eq!(plain(r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\work\a.txt"), None);
    assert_eq!(plain(r"\\?\GLOBALROOT\Device\HarddiskVolume3\a.txt"), None);
    assert_eq!(plain(r"\\?\pipe\x"), None);
    assert_eq!(plain(r"\\?\"), None);
    assert_eq!(plain(r"\\?\C:\").as_deref(), Some("C:/"), "the root of a drive is a drive");
}

#[test]
fn a_path_with_the_long_prefix_is_given_without_it_only_where_the_rest_of_the_system_reads_it_the_same() {
    // With the prefix a name is taken as it stands; without it a name that ends in a dot or a space loses it, and `.` and `..` are places.
    assert_eq!(plain(r"\\?\C:\work\ends in a dot."), None);
    assert_eq!(plain(r"\\?\C:\work\ends in a space \a.txt"), None);
    assert_eq!(plain(r"\\?\C:\work\..\a.txt"), None);
    assert_eq!(plain(r"\\?\UNC\server\share\dir.\a.txt"), None);
    // A dot or a space inside a name, a dot at the head, and the path with no prefix (which the system cleans for whoever opens it, as it did for us) are as they are.
    assert_eq!(plain(r"\\?\C:\work\.hidden\a. b.txt").as_deref(), Some("C:/work/.hidden/a. b.txt"));
    assert_eq!(plain(r"C:\work\ends in a dot.").as_deref(), Some("C:/work/ends in a dot."));
}

#[test]
fn a_file_with_no_address_goes_in_words_and_one_with_an_address_is_a_link_with_what_the_engine_knows_of_it() {
    let words = link_block(r"\\?\Volume{1}\work\a b.txt", None, "a b.txt", 10, Some("text/plain"));
    assert_eq!(words, json!({"type": "text", "text": r"Attached file: \\?\Volume{1}\work\a b.txt"}), "the path as it was attached, whole");
    let link = link_block("/w/a b.txt", Some("file:///w/a b.txt".to_string()), "a b.txt", 10, Some("text/plain"));
    assert_eq!(link, json!({"type": "resource_link", "uri": "file:///w/a b.txt", "name": "a b.txt", "size": 10, "mimeType": "text/plain"}));
    let bare = link_block("/w/a", Some("file:///w/a".to_string()), "a", 0, None);
    assert_eq!(bare, json!({"type": "resource_link", "uri": "file:///w/a", "name": "a", "size": 0}), "no kind that is known, no `mimeType`");
}
