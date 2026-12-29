//! A file that has the name of a picture and is none (the pointer that Git LFS leaves in the place of a big picture, the page of an error that a download saved under the name of a picture, an empty
//! file) is not sent as a picture: a service behind an agent can refuse a request whole for one picture that it cannot read, and a message that is kept in the history is sent again with every turn
//! after it. It goes as the file that it is, a link that the agent opens with its own tools. A picture goes as the kind that its bytes say, whatever its name says. A stand-in agent that records the request,
//! never a real one.

use super::picture_sent_smaller::{file_of, pictures_sent, up_taking_pictures};
use super::*;

/// The blocks of the one prompt that went to the agent.
fn blocks_sent(talk: &Talk) -> Vec<Value> {
    let prompts: Vec<&Value> = talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| &frame["params"]["prompt"]).collect();
    assert_eq!(prompts.len(), 1, "one prompt went, of {} frames", talk.sent.len());
    prompts[0].as_array().expect("blocks").clone()
}

#[test]
fn a_file_that_is_called_a_picture_and_is_none_goes_as_a_link_and_not_as_an_image() {
    let pointer = b"version https://git-lfs.github.com/spec/v1\noid sha256:4d7a\nsize 12345\n".to_vec();
    let page = b"<!DOCTYPE html><html><body>403 Forbidden</body></html>".to_vec();
    // The head that macOS keeps in a file of its own beside a picture (`._shot.png`).
    let beside = vec![0x00, 0x05, 0x16, 0x07, 0x00, 0x02, 0x00, 0x00];
    for (what, bytes) in [("a pointer of Git LFS", pointer), ("a page of an error", page), ("a head of macOS", beside), ("an empty file", Vec::new())] {
        let shot = file_of("acp-not-a-picture", &bytes);
        let mut talk = up_taking_pictures();
        talk.says(chat::Input::Say { text: "what is this".into(), files: vec![shot.clone()] });
        talk.heard();
        assert!(pictures_sent(&talk).is_empty(), "{what}: no picture went");
        let blocks = blocks_sent(&talk);
        let link = blocks.iter().find(|block| block["type"] == "resource_link").unwrap_or_else(|| panic!("{what}: the file went as a link: {blocks:?}"));
        assert!(link["uri"].as_str().is_some_and(|uri| uri.ends_with("shot.png")), "{what}: {link}");
        assert!(link.get("mimeType").is_none(), "{what}: the link does not say that it is a picture: {link}");
    }
}

#[test]
fn a_picture_goes_as_the_kind_that_its_bytes_say_and_not_the_kind_that_its_name_says() {
    // Not whole pictures: what the engine looks at is the first bytes.
    let cases: [(&str, &[u8], &str); 4] = [
        ("a PNG", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", "image/png"),
        ("a JPEG", &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10], "image/jpeg"),
        ("a GIF", b"GIF89a\x01\x00\x01\x00", "image/gif"),
        ("a WebP", b"RIFF\x24\0\0\0WEBPVP8 ", "image/webp"),
    ];
    for (what, bytes, mime) in cases {
        // Every one of them is called `shot.png`.
        let shot = file_of("acp-picture-kind", bytes);
        let mut talk = up_taking_pictures();
        talk.says(chat::Input::Say { text: String::new(), files: vec![shot] });
        talk.heard();
        let sent = pictures_sent(&talk);
        assert_eq!(sent.len(), 1, "{what}: it goes inside the message");
        assert_eq!(sent[0].0, mime, "{what}: it goes as what it is");
        assert!(sent[0].1 == bytes, "{what}: byte for byte");
    }
}
