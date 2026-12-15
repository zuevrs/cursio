//! The blocks of an agent's answer that are not words. An audio block was `[audio]`, a link to a file was `[name]` with its
//! address lost, the text of a file that came with the answer was poured into the words with nothing to say whose it was, the bytes of one were `[address]`, and a
//! kind that the window does not know was dropped without a word. Each is now what a person can read and use. A stand-in agent, never a real one.

use super::*;

/// The base64 of `bytes` bytes of nothing: only its length matters to the words about a block.
fn base64_of(bytes: usize) -> String {
    "A".repeat(bytes.div_ceil(3) * 4)
}

fn words(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
}

fn block(id: &str, block: Value) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": block})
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

#[test]
fn a_link_to_a_file_is_a_link_and_stays_in_the_line_it_stands_in() {
    let link = json!({"type": "resource_link", "name": "main.rs", "uri": "file:///work/src/main.rs"});
    let said = said_by(vec![words("m1", "See "), block("m1", link), words("m1", " for the change.")]);
    assert_eq!(said, "See [main.rs](file:///work/src/main.rs) for the change.", "a link is a word of its line, and keeps its address");
}

#[test]
fn a_link_with_no_name_is_named_by_its_address_and_one_with_no_address_is_its_name_as_it_was() {
    let said = said_by(vec![block("m1", json!({"type": "resource_link", "uri": "https://example.com/docs/guide.html"}))]);
    assert_eq!(said, "[guide.html](https://example.com/docs/guide.html)");
    let said = said_by(vec![block("m1", json!({"type": "resource_link", "name": "the notes"}))]);
    assert_eq!(said, "[the notes]", "no address, no link: as before");
    let said = said_by(vec![block("m1", json!({"type": "resource_link"}))]);
    assert_eq!(said, "[link]");
}

/// A path of Windows has `\` between its names, and an agent that runs there may tell its files so: the name that a person calls the file by is the last of them,
/// whichever way the names are parted (a Unix has only the `/`, where a `\` is a letter of a name).
#[cfg(windows)]
#[test]
fn a_link_with_no_name_to_a_path_of_windows_is_named_by_the_last_name_of_the_path() {
    let said = said_by(vec![block("m1", json!({"type": "resource_link", "uri": r"C:\work\app\main.rs"}))]);
    assert_eq!(said, "[main.rs](C:%5Cwork%5Capp%5Cmain.rs)");
    let said = said_by(vec![block("m1", json!({"type": "resource_link", "uri": "file:///C:/work/app/guide.md"}))]);
    assert_eq!(said, "[guide.md](file:///C:/work/app/guide.md)", "an address is cut at its `/` as it was");
}

#[test]
fn what_would_break_the_link_is_written_so_that_it_does_not() {
    let link = json!({"type": "resource_link", "name": "a [one] *of* _two_\nlines", "uri": "file:///work/my docs/a (1).md"});
    let said = said_by(vec![block("m1", link)]);
    assert_eq!(said, "[a \\[one\\] \\*of\\* \\_two\\_ lines](file:///work/my%20docs/a%20%281%29.md)");
    // A name that is a mile long is cut at a whole letter; an address that is no address to open leaves the name alone.
    let long = json!({"type": "resource_link", "name": "n".repeat(5_000), "uri": format!("file:///{}", "p".repeat(300))});
    let said = said_by(vec![block("m1", long)]);
    assert!(said.len() < 500 && said.contains("](file:///ppp"), "a path of 300 letters is an address still, and the name is cut: {} bytes", said.len());
    let huge = json!({"type": "resource_link", "name": "big", "uri": format!("https://example.com/{}", "x".repeat(10_000))});
    assert_eq!(said_by(vec![block("m1", huge)]), "[big]", "an address of ten thousand letters is not one to open");
    let broken = json!({"type": "resource_link", "name": "two lines", "uri": "https://example.com/a\nb"});
    assert_eq!(said_by(vec![block("m1", broken)]), "[two lines]", "a line break in an address is not one");
}

#[test]
fn a_sound_says_what_it_is_and_how_big_on_a_line_of_its_own() {
    let sound = json!({"type": "audio", "mimeType": "audio/wav", "data": base64_of(12_288)});
    let said = said_by(vec![words("m1", "Listen:"), block("m1", sound), words("m1", "That was it.")]);
    let parts = paragraphs(&said);
    assert_eq!(parts, vec!["Listen:", "*Audio \u{b7} audio/wav \u{b7} 12 KB*", "That was it."], "{said:?}");
    // The bytes of a sound are never carried into the words, whatever its size, and a kind of a thousand letters is cut.
    let big = json!({"type": "audio", "mimeType": format!("audio/{}", "x".repeat(1_000)), "data": base64_of(4_500_000)});
    let said = said_by(vec![block("m1", big)]);
    assert!(said.len() < 200 && said.contains("4.3 MB") && !said.contains('\n'), "{said:?}");
    let none = said_by(vec![block("m1", json!({"type": "audio"}))]);
    assert_eq!(none, "*Audio*", "nothing is known of it but that it is a sound");
}

#[test]
fn the_text_of_a_file_that_came_with_the_answer_is_a_fence_titled_with_its_address() {
    let file = json!({"type": "resource", "resource": {"uri": "file:///work/notes.md", "mimeType": "text/markdown", "text": "# one\n\ntwo"}});
    let said = said_by(vec![words("m1", "The file:"), block("m1", file), words("m1", "Is that it?")]);
    assert_eq!(said, "The file:\n\n```file:///work/notes.md\n# one\n\ntwo\n```\n\nIs that it?", "{said:?}");
}

#[test]
fn a_fence_that_the_text_could_close_is_longer_than_any_run_of_ticks_in_it() {
    let text = "a\n```rust\nfn main() {}\n```\nb\n````\nc";
    let file = json!({"type": "resource", "resource": {"uri": "file:///work/a b`c.md", "text": text}});
    let said = said_by(vec![block("m1", file)]);
    assert!(said.starts_with("`````file:///work/a%20b%60c.md\n") && said.ends_with("\n`````"), "{said:?}");
    // The longest fence of the text is four ticks, and the fence round it is five: the lines of the text never close it.
    let inner = said.strip_prefix("`````file:///work/a%20b%60c.md\n").and_then(|rest| rest.strip_suffix("\n`````")).unwrap();
    assert_eq!(inner, text);
}

#[test]
fn a_file_of_five_thousand_lines_and_an_address_of_three_hundred_letters_stay_in_one_fence_and_one_line_of_title() {
    let text: String = (0..5_000).map(|at| format!("line {at}\n")).collect();
    let file = json!({"type": "resource", "resource": {"uri": format!("file:///{}/end.txt", "d".repeat(300)), "text": text}});
    let said = said_by(vec![block("m1", file)]);
    let title = said.lines().next().unwrap();
    assert!(title.starts_with("```") && title.chars().count() < 100 && title.ends_with("end.txt") && !title.contains(' '), "{title:?}");
    assert_eq!(said.lines().count(), 5_000 + 2, "the fence and the lines, none more");
    assert!(said.ends_with("line 4999\n```"), "the fence closes on the line after the last: {:?}", &said[said.len() - 30..]);
}

#[test]
fn bytes_that_came_with_the_answer_are_a_name_a_kind_and_a_size() {
    let blob = json!({"type": "resource", "resource": {"uri": "file:///work/report.pdf", "mimeType": "application/pdf", "blob": base64_of(3_072)}});
    let said = said_by(vec![words("m1", "Report:"), block("m1", blob)]);
    let report = format!("*report.pdf \u{b7} application/pdf \u{b7} {}*", crate::figures::size_words(3_072u64));
    assert_eq!(paragraphs(&said), vec!["Report:", report.as_str()], "{said:?}");
    let bare = said_by(vec![block("m1", json!({"type": "resource", "resource": {"blob": base64_of(9)}}))]);
    assert_eq!(bare, "*resource \u{b7} 9 B*");
    let empty = said_by(vec![block("m1", json!({"type": "resource", "resource": {}}))]);
    assert_eq!(empty, "*resource*");
}

#[test]
fn a_kind_that_the_window_does_not_know_says_so_once_and_in_few_letters() {
    let video = json!({"type": "video", "data": base64_of(30)});
    let said = said_by(vec![words("m1", "Look:"), block("m1", video.clone()), block("m1", video.clone()), block("m1", video), words("m1", "Done.")]);
    assert_eq!(paragraphs(&said), vec!["Look:", "*A block of kind video is not shown*", "Done."], "told once, not three times: {said:?}");
    // A kind of ten thousand letters with a tick and a line break in it is a short line, and its marks are letters.
    let odd = json!({"type": format!("a`b\n*c_{}", "z".repeat(10_000))});
    let said = said_by(vec![block("m1", odd)]);
    assert!(said.len() < 200 && !said.contains('\n') && said.starts_with("*A block of kind a\\`b \\*c\\_zzz"), "its marks are letters, not marks: {said:?}");
    // A new message may say it again.
    let again = said_by(vec![block("m1", json!({"type": "video"})), block("m2", json!({"type": "video"}))]);
    assert!(again.matches("is not shown").count() == 2, "{again:?}");
}

#[test]
fn words_and_pictures_are_told_as_they_were() {
    assert_eq!(said_by(vec![words("m1", "Just "), words("m1", "words.")]), "Just words.");
    let nothing = said_by(vec![block("m1", json!({"type": "text", "text": ""}))]);
    assert_eq!(nothing, "");
    let said = said_by(vec![words("m1", "A drawing:"), block("m1", json!({"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/svg+xml"})), words("m1", " and more.")]);
    assert_eq!(said, "A drawing:[image] and more.", "a picture that is not kept is as it was");
}
