//! What an agent is given of the files of one message when they are the files that a Windows folder has: the parts stand in the order of the files and each file is one part; a picture goes as the kind that its
//! bytes say whatever its name says (capitals, none, the ending of another kind); a picture of a kind that no agent takes, and every ordinary file, goes as a link and never as a picture; a file that was
//! taken away or changed after it was attached is dealt with as it is when the message goes; and a picture for an agent that takes none does not keep a document from going. A stand-in agent that records the
//! request, never a real one: nothing is sent.

use super::picture_sent_smaller::{pictures_sent, up_taking_pictures};
use super::*;
use std::path::Path;

/// The first bytes of a PNG, a JPEG and a GIF: what the engine looks at (`dialect::picture_mime`).
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0];
const GIF: &[u8] = b"GIF89a\x01\0\x01\0";

/// The blocks of the one prompt that went to the agent.
fn blocks_sent(talk: &Talk) -> Vec<Value> {
    let prompts: Vec<&Value> = talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| &frame["params"]["prompt"]).collect();
    assert_eq!(prompts.len(), 1, "one prompt went, of {} frames", talk.sent.len());
    prompts[0].as_array().expect("blocks").clone()
}

/// A file of `bytes` called `name` in `dir`, as the path that the window says.
fn file(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

/// An agent that is up and idle and takes no pictures.
fn up_taking_no_pictures() -> Talk {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": false}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

#[test]
fn the_files_of_a_message_go_in_the_order_they_stand_each_as_one_part_and_as_the_kind_that_its_bytes_say() {
    let dir = crate::testkit::scratch::fresh("acp-parts-order");
    let files = vec![
        file(&dir, "IMG_0001.JPG", JPEG),
        file(&dir, "notes.md", b"a few words"),
        file(&dir, "Screenshot 2026-12-16 070000.png", PNG),
        file(&dir, "report.pdf", b"%PDF-1.7\n"),
        // A JPEG that is called a PNG: it goes as what it is.
        file(&dir, "holiday.png", JPEG),
        file(&dir, "снимок 1.GIF", GIF),
        file(&dir, "scan.tif", b"II*\0\x08\0\0\0"),
        // A picture that is called nothing is no picture to an agent that is told its kind by the name, and it goes as the file that it is.
        file(&dir, "Photo", PNG),
    ];
    let mut talk = up_taking_pictures();
    talk.says(chat::Input::Say { text: "compare these".into(), files: files.clone() });
    let told = talk.heard();
    let blocks = blocks_sent(&talk);
    // The words, and then one part for each file, in the order of the files.
    let expected: [(&str, &str); 9] = [
        ("text", ""),
        ("image", "image/jpeg"),
        ("resource_link", "notes.md"),
        ("image", "image/png"),
        ("resource_link", "report.pdf"),
        ("image", "image/jpeg"),
        ("image", "image/gif"),
        ("resource_link", "scan.tif"),
        ("resource_link", "Photo"),
    ];
    assert_eq!(blocks.len(), expected.len(), "the words and one part for each of the eight files, and no more: {blocks:?}");
    for (at, (block, (kind, detail))) in blocks.iter().zip(expected).enumerate() {
        assert_eq!(block["type"], kind, "part {at}: {block}");
        match kind {
            "image" => assert_eq!(block["mimeType"], detail, "part {at}"),
            "resource_link" => assert_eq!(block["name"], detail, "part {at}"),
            _ => {}
        }
    }
    // The links say what the name says of the file and no more: a TIFF and a file of no ending say no picture.
    let links: Vec<&Value> = blocks.iter().filter(|block| block["type"] == "resource_link").collect();
    assert_eq!((links[0]["mimeType"].as_str(), links[1]["mimeType"].as_str()), (Some("text/markdown"), Some("application/pdf")));
    assert!(links[2].get("mimeType").is_none() && links[3].get("mimeType").is_none(), "{links:?}");
    // No two parts are one file.
    let mut addresses: Vec<&str> = links.iter().filter_map(|link| link["uri"].as_str()).collect();
    addresses.sort_unstable();
    addresses.dedup();
    assert_eq!(addresses.len(), links.len(), "{links:?}");
    // The pictures that went inside are the bytes of their files, as they are.
    let sent = pictures_sent(&talk);
    assert_eq!(sent.iter().map(|(mime, _)| mime.as_str()).collect::<Vec<_>>(), ["image/jpeg", "image/png", "image/jpeg", "image/gif"]);
    assert!(sent[0].1 == JPEG && sent[1].1 == PNG && sent[2].1 == JPEG && sent[3].1 == GIF, "byte for byte");
    // The window is told the message as it was said: the words and the files, in the order that they were given, and nothing is said that was not asked.
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, files: said, .. } if text == "compare these" && said == &files)), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
}

#[test]
fn a_picture_of_a_kind_that_no_agent_takes_goes_as_a_link_under_any_name_and_is_never_an_image() {
    let mut bmp = b"BM".to_vec();
    bmp.extend([0u8; 12]);
    bmp.extend(40u32.to_le_bytes());
    bmp.extend([0u8; 16]);
    let kinds: [(&str, &[u8]); 6] = [
        ("a TIFF", b"II*\0\x08\0\0\0\x01\0"),
        ("a BMP", &bmp),
        ("a HEIC", b"\0\0\0\x18ftypheic\0\0\0\0mif1heic"),
        ("an icon", b"\0\0\x01\0\x01\0\x10\x10\0\0\x01\0\x20\0"),
        ("an AVIF", b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf"),
        ("a JPEG XR", b"II\xBC\x01\x08\0\0\0\x10\0\0\0"),
    ];
    let dir = crate::testkit::scratch::fresh("acp-parts-unsupported");
    for (what, bytes) in kinds {
        for name in ["a.png", "a.JPG", "a.gif", "a.webp", "a.tiff", "a"] {
            let path = file(&dir, name, bytes);
            let mut talk = up_taking_pictures();
            talk.says(chat::Input::Say { text: String::new(), files: vec![path] });
            talk.heard();
            assert!(pictures_sent(&talk).is_empty(), "{what} called {name}: no picture went");
            let blocks = blocks_sent(&talk);
            assert_eq!(blocks.len(), 1, "{what} called {name}: one part, for the one file: {blocks:?}");
            assert_eq!(blocks[0]["type"], "resource_link", "{what} called {name}: {}", blocks[0]);
            assert!(blocks[0].get("mimeType").is_none(), "{what} called {name}: the link does not say that it is a picture: {}", blocks[0]);
        }
    }
}

#[test]
fn a_file_that_was_taken_away_or_changed_after_it_was_attached_is_dealt_with_as_it_is_when_the_message_goes() {
    let dir = crate::testkit::scratch::fresh("acp-parts-changed");
    let files = vec![
        file(&dir, "keep.png", PNG),
        file(&dir, "gone.jpg", JPEG),
        // A picture that grew over what goes inside a message, and one that grew over what goes with it at all.
        file(&dir, "grown.png", PNG),
        file(&dir, "huge.png", PNG),
        file(&dir, "last.jpg", JPEG),
    ];
    std::fs::remove_file(dir.join("gone.jpg")).unwrap();
    std::fs::OpenOptions::new().write(true).open(dir.join("grown.png")).unwrap().set_len(crate::acp::wire::MOST_IMAGE + 1).unwrap();
    std::fs::OpenOptions::new().write(true).open(dir.join("huge.png")).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let mut talk = up_taking_pictures();
    talk.says(chat::Input::Say { text: "these".into(), files: files.clone() });
    let told = talk.heard();
    let blocks = blocks_sent(&talk);
    let (kinds, last): (Vec<&str>, &Value) = (blocks.iter().map(|block| block["type"].as_str().unwrap_or("?")).collect(), &blocks[blocks.len() - 1]);
    // The words, the picture that is there, the one that grew (a link that still says what its name says), the last, and the note of the one that is gone, after them.
    assert_eq!(kinds, ["text", "image", "resource_link", "image", "text"], "{blocks:?}");
    assert_eq!(blocks[2]["name"], "grown.png");
    assert_eq!(blocks[2]["mimeType"], "image/png");
    assert!(last["text"].as_str().is_some_and(|words| words.contains("gone.jpg") && words.contains("it is gone")), "the agent is told which file was meant: {last}");
    assert!(!blocks.iter().any(|block| block.to_string().contains("huge.png")), "the file that is over any message is not in it: {blocks:?}");
    // The picture that is there and the last go inside as they are, in their order.
    let sent = pictures_sent(&talk);
    assert_eq!(sent.len(), 2);
    assert!(sent[0].1 == PNG && sent[1].1 == JPEG, "byte for byte, in the order of the files");
    // The person is told of the one file that cannot go at all, once.
    let notes: Vec<&String> = told.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text) } else { None }).collect();
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(notes[0].contains("huge.png") && notes[0].contains("was not sent"), "{notes:?}");
}

#[test]
fn a_picture_for_an_agent_that_takes_none_is_said_not_to_be_sent_and_the_documents_beside_it_go_in_their_order() {
    let dir = crate::testkit::scratch::fresh("acp-parts-no-pictures");
    let files = vec![file(&dir, "notes.txt", b"a few words"), file(&dir, "shot.png", PNG), file(&dir, "report.pdf", b"%PDF-1.7\n"), file(&dir, "scan.tif", b"II*\0\x08\0\0\0")];
    let mut talk = up_taking_no_pictures();
    talk.says(chat::Input::Say { text: "look".into(), files });
    let told = talk.heard();
    let blocks = blocks_sent(&talk);
    let names: Vec<&str> = blocks.iter().map(|block| block["name"].as_str().unwrap_or("-")).collect();
    assert_eq!(names, ["-", "notes.txt", "report.pdf", "scan.tif"], "the words and the three files that can go, in their order: {blocks:?}");
    assert!(blocks.iter().all(|block| block["type"] != "image"), "{blocks:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("shot.png was not sent"))), "the picture is said not to be sent: {told:?}");
}

#[test]
fn a_file_that_is_empty_or_ends_inside_the_sign_of_a_picture_goes_as_a_link_under_the_name_of_a_picture_and_is_never_an_image() {
    let dir = crate::testkit::scratch::fresh("acp-parts-cut");
    let cut: [(&str, &[u8]); 6] = [
        // An empty file, a byte of a JPEG, two bytes of it, three of a PNG, five of a GIF, eleven of a WebP.
        ("empty.png", b""),
        ("one.jpg", &[0xFF]),
        ("two.jpeg", &[0xFF, 0xD8]),
        ("part.png", b"\x89PN"),
        ("part.gif", b"GIF89"),
        ("part.webp", b"RIFF\0\0\0\0WEB"),
    ];
    let mut files: Vec<String> = cut.iter().map(|(name, bytes)| file(&dir, name, bytes)).collect();
    // A picture that is whole goes inside, as it did, and keeps its place among them.
    files.insert(3, file(&dir, "whole.png", PNG));
    let mut talk = up_taking_pictures();
    talk.says(chat::Input::Say { text: "these".into(), files });
    let told = talk.heard();
    let blocks = blocks_sent(&talk);
    assert_eq!(blocks.len(), 1 + 7, "the words and one part for each file: {blocks:?}");
    assert_eq!(pictures_sent(&talk).len(), 1, "only the one that is whole went inside");
    assert_eq!(blocks[4]["type"], "image", "the whole one, in its place: {blocks:?}");
    let names: Vec<&str> = blocks[1..].iter().map(|block| block["name"].as_str().unwrap_or("-")).collect();
    assert_eq!(names, ["empty.png", "one.jpg", "two.jpeg", "-", "part.png", "part.gif", "part.webp"], "in the order of the files: {blocks:?}");
    for block in blocks[1..].iter().filter(|block| block["type"] != "image") {
        assert_eq!(block["type"], "resource_link", "{block}");
    }
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "nothing is said to be refused: {told:?}");
}

/// A picture that another program has open as it saves it (`ERROR_SHARING_VIOLATION`): Windows says how large it is and does not let it be read, and it goes as a link that names it, in the place where it stands.
#[cfg(windows)]
#[test]
fn a_picture_that_another_program_holds_open_when_the_message_goes_goes_as_a_link_in_its_place_and_the_files_beside_it_go_as_they_do() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let dir = crate::testkit::scratch::fresh("acp-parts-held");
    let files = vec![file(&dir, "before.png", PNG), file(&dir, "saving.png", PNG), file(&dir, "notes.txt", b"a few words"), file(&dir, "after.jpg", JPEG)];
    let holder = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("saving.png")).expect("the first open is the holder's");
    let mut talk = up_taking_pictures();
    talk.says(chat::Input::Say { text: "these".into(), files });
    let told = talk.heard();
    drop(holder);
    let blocks = blocks_sent(&talk);
    let kinds: Vec<&str> = blocks.iter().map(|block| block["type"].as_str().unwrap_or("?")).collect();
    assert_eq!(kinds, ["text", "image", "resource_link", "resource_link", "image"], "one part for each file, in their order: {blocks:?}");
    assert_eq!((blocks[2]["name"].as_str(), blocks[2]["mimeType"].as_str()), (Some("saving.png"), Some("image/png")), "{}", blocks[2]);
    assert_eq!(blocks[3]["name"], "notes.txt", "{}", blocks[3]);
    let sent = pictures_sent(&talk);
    assert!(sent.len() == 2 && sent[0].1 == PNG && sent[1].1 == JPEG, "the pictures that were free went inside, byte for byte");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
}
