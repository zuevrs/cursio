//! One large picture can fail the whole turn: the service behind an agent refuses a request whole when a picture in it is over a size of its own, and the person's words and the other pictures fail with
//! it. A picture over what is sent as it is (`dialect::MOST_PICTURE_SENT`) goes as a smaller copy of itself, in the request only: the file and what the window shows stay as they were, and a picture
//! that is not over it goes byte for byte. A stand-in agent that records the request, never a real one.

use super::*;

/// A PNG of `side` by `side` pixels in three colours a pixel that no run of them repeats, so that its size is that of its pixels (`encode_uncompressed_png` does not compress): `side * side * 3` bytes and a few more.
fn picture_of(side: u32) -> Vec<u8> {
    let mut seed = 0x2545_f491_u32;
    let pixels: Vec<u8> = (0..side as usize * side as usize * 3)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .collect();
    crate::term_images::encode_uncompressed_png(side, side, 2, &pixels).expect("a PNG of these pixels")
}

/// The side of a picture that weighs about `part` of what is sent as it is (a part of 1.5 is a picture one half over).
fn side_for(part: f64) -> u32 {
    (((crate::acp::dialect::MOST_PICTURE_SENT as f64 * part) / 3.0).sqrt()) as u32
}

/// The picture as a file in a folder of this run's own, and its path as the window says it.
pub(super) fn file_of(folder: &str, bytes: &[u8]) -> String {
    let path = crate::testkit::scratch::fresh(folder).join("shot.png");
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

/// An agent that is up and idle and takes pictures.
pub(super) fn up_taking_pictures() -> Talk {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": true}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// The `image` blocks of the one prompt that went to the agent, as the picture each carries: its mime type and its bytes.
pub(super) fn pictures_sent(talk: &Talk) -> Vec<(String, Vec<u8>)> {
    let prompts: Vec<&Value> = talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| &frame["params"]["prompt"]).collect();
    assert_eq!(prompts.len(), 1, "one prompt went, of {} frames", talk.sent.len());
    prompts[0]
        .as_array()
        .expect("blocks")
        .iter()
        .filter(|block| block["type"] == "image")
        .map(|block| {
            let data = block["data"].as_str().expect("the picture is base64");
            (block["mimeType"].as_str().unwrap_or_default().to_string(), crate::term_images::decode_base64(data.as_bytes()).expect("base64"))
        })
        .collect()
}

const BOUND: u64 = crate::acp::dialect::MOST_PICTURE_SENT;

#[test]
fn a_picture_over_what_is_sent_as_it_is_reaches_the_agent_smaller_and_still_a_picture_and_the_file_is_left_alone() {
    // A picture a half over the bound, which is still a picture that goes inside the message (`wire::MOST_IMAGE`), as the one that fails a turn is.
    const { assert!(BOUND * 3 / 2 < crate::acp::wire::MOST_IMAGE) };
    let side = side_for(1.5);
    let original = picture_of(side);
    assert!(original.len() as u64 > BOUND && (original.len() as u64) < crate::acp::wire::MOST_IMAGE, "the picture is over the bound: {} bytes", original.len());
    let shot = file_of("acp-picture-over-bound", &original);
    let mut talk = up_taking_pictures();
    talk.says(chat::Input::Say { text: "what is this".into(), files: vec![shot.clone()] });
    let told = talk.heard();
    let sent = pictures_sent(&talk);
    assert_eq!(sent.len(), 1, "the picture goes inside the message, of {} frames", talk.sent.len());
    let (mime, bytes) = &sent[0];
    // What the stand-in was given weighs no more than the bound...
    assert!(bytes.len() as u64 <= BOUND, "the request carried the picture as it was, {} bytes of {} that may go: {mime}", bytes.len(), BOUND);
    // ...and is a picture: a PNG that says what it is, whose sides are a part of the original's and in the proportion of them.
    assert_eq!(mime, "image/png");
    let (wide, high) = crate::term_images::image_dimensions(bytes).expect("what went is a picture that says its size");
    assert!(wide > 0 && high > 0 && wide < side && high < side, "smaller than the picture it is a copy of: {wide} by {high} of {side} by {side}");
    assert!(wide.abs_diff(high) <= 1, "in the proportion of the original: {wide} by {high}");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    // The file is as the person left it, and the window is told the file and not the copy.
    assert!(std::fs::read(&shot).unwrap() == original, "the file is untouched");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, .. } if text == "what is this" && files == &vec![shot.clone()])),
        "the window shows the picture that the person sent: {told:?}"
    );
}

#[test]
fn a_picture_that_is_not_over_the_bound_reaches_the_agent_byte_for_byte() {
    for part in [0.5, 0.95] {
        let original = picture_of(side_for(part));
        assert!((original.len() as u64) <= BOUND, "the picture is under the bound: {} bytes", original.len());
        let shot = file_of("acp-picture-under-bound", &original);
        let mut talk = up_taking_pictures();
        talk.says(chat::Input::Say { text: String::new(), files: vec![shot] });
        talk.heard();
        let sent = pictures_sent(&talk);
        assert_eq!(sent.len(), 1, "{part}: the picture goes inside the message");
        assert_eq!(sent[0].0, "image/png");
        // Compared as a whole and not by `assert_eq!`, which would print megabytes where it fails.
        assert!(sent[0].1 == original, "{part}: the picture goes as it is: {} bytes sent of {}", sent[0].1.len(), original.len());
    }
}
