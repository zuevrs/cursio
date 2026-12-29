use super::*;


#[test]
fn files_go_along_with_what_is_said_a_picture_in_itself_and_another_file_as_a_link() {
    let dir = crate::testkit::scratch::fresh("acp-files");
    let (picture, note, gone) = (dir.join("shot one.png"), dir.join("note.md"), dir.join("gone.txt"));
    std::fs::write(&picture, [0x89, b'P', b'N', b'G']).unwrap();
    std::fs::write(&note, "# hello").unwrap();
    let named = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let files = vec![named(&picture), named(&note), named(&gone)];

    // An agent that takes pictures is given the picture.
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": true}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "what is this".into(), files: files.clone() });
    let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
    assert_eq!(prompt[0], json!({"type": "text", "text": "what is this"}));
    assert_eq!((&prompt[1]["type"], &prompt[1]["mimeType"]), (&json!("image"), &json!("image/png")));
    assert_eq!(prompt[1]["data"], crate::mcp::base64(&[0x89, b'P', b'N', b'G']));
    assert_eq!((&prompt[2]["type"], &prompt[2]["name"], &prompt[2]["mimeType"]), (&json!("resource_link"), &json!("note.md"), &json!("text/markdown")));
    // The address of a file in the form of its system: on Windows a slash for each backslash, and one more before the drive (its colon stays). What is no letter, digit or one of `-_.~/`
    // is written as `%` and the two digits of each of its bytes, as in the temporary folder of a computer where a name has a space or a letter of another alphabet.
    let slashed = format!("{}/note.md", dir.display()).replace('\\', "/");
    let (drive, rest) = if cfg!(windows) { slashed.split_at(2) } else { ("", slashed.as_str()) };
    let encoded: String = rest.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    let address = if cfg!(windows) { format!("file:///{drive}{encoded}") } else { format!("file://{drive}{encoded}") };
    assert_eq!(prompt[2]["uri"], address);
    // A file that is not there is not sent as a file, and the agent is told in words which it was (`gone_files`).
    assert_eq!(prompt.as_array().unwrap().len(), 4, "{prompt}");
    assert_eq!(prompt[3]["type"], "text", "{prompt}");
    assert!(prompt[3]["text"].as_str().unwrap().starts_with(&format!("Attached file: {} (it is gone", named(&gone))), "{prompt}");
    // A window is told of it, files and all.
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files: sent, .. } if text == "what is this" && sent == &files)),
        "{told:?}"
    );
    assert!(talk.plain().contains("[shot one.png, note.md, gone.txt]"), "{}", talk.plain());

    // An agent that does not is given any other file as a link, which every agent takes (the address is written out), and the
    // picture is left out, with a note that says so: there is no message of nothing else.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: String::new(), files: vec![named(&picture)] });
    assert!(talk.sent.iter().all(|frame| frame["method"] != "session/prompt"), "{:?}", talk.sent);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("shot one.png was not sent"))), "{told:?}");
    talk.says(chat::Input::Say { text: String::new(), files: vec![named(&picture), named(&note)] });
    let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
    assert_eq!(prompt.as_array().unwrap().len(), 1, "{prompt}");
    assert_eq!((&prompt[0]["type"], &prompt[0]["mimeType"]), (&json!("resource_link"), &json!("text/markdown")));
    assert!(prompt[0]["uri"].as_str().unwrap().ends_with("/note.md"), "{prompt}");
    // Nothing at all is not a message.
    let before = talk.sent.len();
    talk.says(chat::Input::Say { text: "  ".into(), files: Vec::new() });
    assert_eq!(talk.sent.len(), before);
}

/// A file in a folder of the test's own, which is deleted when it goes out of scope.
struct Scrap(PathBuf);

impl Scrap {
    fn next_id() -> usize {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn own(name: &str, bytes: &[u8]) -> Scrap {
        let dir = std::env::temp_dir().join(format!("cursio-shapes-{}-{}", std::process::id(), Self::next_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Scrap(path)
    }

    fn context(name: &str, bytes: &[u8]) -> Scrap {
        let ctx = crate::chat::context_dir();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&ctx);
            let _ = std::fs::set_permissions(&ctx, std::fs::Permissions::from_mode(0o700));
        }
        #[cfg(not(unix))]
        let _ = std::fs::create_dir_all(&ctx);
        let dir = ctx.join(format!("test-{}-{}", std::process::id(), Self::next_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Scrap(path)
    }

    fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Scrap {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// The prompt that an agent with these capabilities is given for `files`, said with `words`; the agent is the command `command`.
fn prompt_for(command: &str, capabilities: Value, words: &str, files: Vec<String>) -> (Value, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { command: vec![command.into(), "acp".into()], ..chatty() });
    up_with(&mut talk, capabilities);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let began = talk.heard();
    talk.says(chat::Input::Say { text: words.into(), files });
    let told = talk.heard();
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    (prompt, [began, told].concat())
}

#[test]
fn what_an_agent_says_it_takes_in_a_prompt_is_told_to_the_window() {
    let (_, told) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "hi", Vec::new());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
    let (_, told) = prompt_for("agent", json!({}), "hi", Vec::new());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: false })), "{told:?}");
    // And it is no part of the conversation: a window that comes later is told it as well.
    let mut log = chat::ChatLog::default();
    assert!(!log.no_images);
    log.apply(chat::Event::Takes { image: false });
    assert!(log.no_images);
    log.apply(chat::Event::Reset);
    assert!(log.no_images, "what the agent can do is not forgotten with the conversation");
    log.apply(chat::Event::Takes { image: true });
    assert!(!log.no_images);
}

#[test]
fn a_picture_goes_in_the_message_for_an_agent_that_takes_pictures_and_is_left_out_with_a_note_for_one_that_does_not() {
    let picture = Scrap::own("shot.png", &[0x89, b'P', b'N', b'G']);
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "look", vec![picture.text()]);
    assert_eq!(prompt[1]["type"], "image", "{prompt}");
    assert_eq!(prompt[1]["mimeType"], "image/png");
    let (prompt, told) = prompt_for("agent", json!({"promptCapabilities": {"image": false}}), "look", vec![picture.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "look"}]), "the words go and the picture does not");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "shot.png was not sent: Fake Agent 1.2 takes no pictures")),
        "{told:?}"
    );
}

#[test]
fn what_a_mention_read_goes_in_the_message_as_text_for_an_agent_that_takes_it_and_as_a_link_for_one_that_does_not() {
    let kept = Scrap::context("diff-test.md", b"# changes\n+ one line\n");
    // An agent that takes embedded context is given the text itself, which it cannot fail to find.
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "review", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource", "{prompt}");
    assert_eq!(prompt[1]["resource"]["text"], "# changes\n+ one line\n");
    assert_eq!(prompt[1]["resource"]["mimeType"], "text/markdown");
    assert!(prompt[1]["resource"]["uri"].as_str().unwrap().starts_with("file://"), "{prompt}");
    // One that does not is given a link to the file.
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "review", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // A file of the person's own is a link in either case: only what Cursio wrote for the message is put in it.
    let own = Scrap::own("notes.md", b"mine");
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "read", vec![own.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // And text that is too much for a message is a link too.
    let big = Scrap::context("terminal-big.txt", &vec![b'x'; (dialect::MOST_EMBEDDED + 1) as usize]);
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "read", vec![big.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
}

#[test]
fn omp_is_given_the_path_of_a_file_in_words_as_its_link_loses_the_address() {
    let own = Scrap::own("plan.md", b"steps");
    let (prompt, _) = prompt_for("omp", json!({"promptCapabilities": {"embeddedContext": true}}), "follow", vec![own.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "follow"}, {"type": "text", "text": format!("Attached file: {}", own.text())}]));
    // The others keep the address of a link, and are given one.
    let (prompt, _) = prompt_for("codex-acp", json!({}), "follow", vec![own.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // What a mention read is the text itself for omp too, where it takes it.
    let kept = Scrap::context("terminal-omp.txt", b"$ cargo test\nok\n");
    let (prompt, _) = prompt_for("omp", json!({"promptCapabilities": {"embeddedContext": true}}), "why", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource", "{prompt}");
}

#[test]
fn a_file_over_the_most_that_goes_with_a_message_is_left_out_with_a_note() {
    let huge = Scrap::own("huge.bin", &[]);
    std::fs::File::create(&huge.0).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let (prompt, told) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "here", vec![huge.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "here"}]));
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "huge.bin was not sent: it is larger than 50 MB")), "{told:?}");
}

// ---- pictures that an agent sends in what it says and in what a tool gives back

/// A picture of one pixel (a PNG), as an agent sends it: in base64.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

#[cfg(unix)]
fn pixel() -> Value {
    json!({"type": "image", "data": PIXEL, "mimeType": "image/png"})
}

/// The file that a picture said as `![image](file://...)` is kept in.
#[cfg(unix)]
fn picture_in(text: &str) -> std::path::PathBuf {
    let uri = text.strip_prefix("![image](").and_then(|rest| rest.strip_suffix(')')).unwrap_or_else(|| panic!("a picture in {text:?}"));
    crate::osc::file_path(uri.as_bytes()).unwrap_or_else(|| panic!("a file in {uri:?}")).into()
}

fn said_in(told: &[chat::Event]) -> String {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("words in {told:?}"))
}

/// What a tool shows of what it gave back, as a line of its output.
fn output_of(told: &[chat::Event]) -> Vec<Detail> {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { details, .. } => Some(details.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a tool that ended in {told:?}"))
}

#[cfg(unix)]
fn is_the_pixel_kept_privately(path: &std::path::Path) {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    assert_eq!(std::fs::read(path).expect("the file"), crate::term_images::decode_base64(PIXEL.as_bytes()).unwrap());
    assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600, "{path:?}");
    assert_eq!(std::fs::metadata(path.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700, "{path:?}");
    assert_eq!(path.extension().and_then(|extension| extension.to_str()), Some("png"));
}

#[cfg(unix)]
#[test]
fn a_picture_that_the_agent_says_is_kept_in_a_file_of_the_users_alone_and_said_as_a_link_to_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    let text = said_in(&talk.heard());
    assert!(text.starts_with("![image](file:///"), "{text}");
    let path = picture_in(&text);
    is_the_pixel_kept_privately(&path);
    // It is named by what it is made of: the same picture again is the one file, and it still is whole. Mended to the new fact: a picture that comes after
    // another one stands on a paragraph of its own (the Thread draws a picture only where it is the whole of one), so what is said of it begins with the
    // blank line that parts them.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    let again = said_in(&talk.heard());
    assert_eq!(picture_in(again.strip_prefix("\n\n").unwrap_or_else(|| panic!("a blank line before the second picture: {again:?}"))), path);
    is_the_pixel_kept_privately(&path);
    // Words that go with it stay what they were, and the picture after them is a paragraph of its own, with the same blank line in front.
    talk.update(said("Here it is: "));
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    assert!(said_in(&talk.heard()).starts_with("\n\n![image](file:///"));
}

#[cfg(unix)]
#[test]
fn a_picture_that_a_tool_gives_back_is_a_link_to_a_file_in_what_the_tool_shows() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(call("t1", "Take a screenshot", "other", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "content": [{"type": "content", "content": pixel()}]}));
    let details = output_of(&talk.heard());
    let [Detail::Output(line)] = details.as_slice() else { panic!("{details:?}") };
    assert!(line.starts_with("![image](file:///"), "{line}");
    is_the_pixel_kept_privately(&picture_in(line));
}

#[test]
fn a_picture_that_cannot_be_kept_is_said_as_it_was() {
    let too_big = "A".repeat((crate::acp::wire::MOST_IMAGE * 4 / 3 + 64) as usize);
    let blocks = [
        ("not base64", json!({"type": "image", "data": "!!not base64!!", "mimeType": "image/png"})),
        ("too short to be a picture", json!({"type": "image", "data": "x", "mimeType": "image/png"})),
        ("empty", json!({"type": "image", "data": "", "mimeType": "image/png"})),
        ("no data", json!({"type": "image", "mimeType": "image/png"})),
        ("no kind", json!({"type": "image", "data": PIXEL})),
        ("not a picture", json!({"type": "image", "data": PIXEL, "mimeType": "text/html"})),
        ("a drawing, which can ask for more", json!({"type": "image", "data": PIXEL, "mimeType": "image/svg+xml"})),
        ("too big", json!({"type": "image", "data": too_big, "mimeType": "image/png"})),
    ];
    for (why, block) in blocks {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": block.clone()}));
        assert_eq!(said_in(&talk.heard()), "[image]", "{why}");
        talk.update(call("t1", "Take a screenshot", "other", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "content": [{"type": "content", "content": block}]}));
        assert_eq!(output_of(&talk.heard()), [Detail::Output("[image]".into())], "{why}");
    }
}

#[test]
fn extract_pictures_accepts_local_and_file_uri_strips_tokens_caps_at_four_and_downscales_large_png() {
    let base = crate::testkit::scratch::fresh("ask-pic-ok");

    let small_png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap();
    for i in 1..=5 {
        std::fs::write(base.join(format!("p{i}.png")), &small_png).unwrap();
    }
    let file_uri_2 = super::wire::file_uri(&crate::os_fs::canonical(base.join("p2.png")).unwrap());
    let prompt = format!(
        "Compare these designs:\n\n![One]({})\n![Two]({file_uri_2})\n![Three](p3.png)\n![Four](p4.png)\n![Five](p5.png)\n\nWhich one?",
        base.join("p1.png").display()
    );
    let (cleaned, pics) = super::transcript::extract_pictures(&prompt, &base);
    assert_eq!(cleaned, "Compare these designs:\n\nWhich one?");
    assert_eq!(pics.len(), 4, "capped at 4 pictures");
    assert_eq!(pics[0].alt, "One");
    assert_eq!(pics[1].alt, "Two");
    assert_eq!(pics[2].alt, "Three");
    assert_eq!(pics[3].alt, "Four");
    for pic in &pics {
        assert!(pic.uri.starts_with("file:///"), "uri = {}", pic.uri);
        let data = pic.data_uri.as_deref().expect("small png has data_uri");
        assert!(data.starts_with("data:image/png;base64,"), "data_uri = {data}");
        assert!(data.len() <= 128 * 1024);
    }

    // A PNG larger than 128 KiB is downscaled so data_uri <= 128 KiB.
    let big_rgb = vec![180u8; 320 * 320 * 3];
    let big_png = crate::term_images::encode_uncompressed_png(320, 320, 2, &big_rgb).unwrap();
    assert!(big_png.len() > 128 * 1024, "big_png len = {}", big_png.len());
    let big_path = base.join("big.png");
    std::fs::write(&big_path, &big_png).unwrap();
    let (big_text, big_pics) = super::transcript::extract_pictures(&format!("Big:\n![Big]({})", big_path.display()), &base);
    assert_eq!(big_text, "Big:");
    assert_eq!(big_pics.len(), 1);
    let big_data = big_pics[0].data_uri.as_ref().expect("downscaled data_uri");
    assert!(big_data.starts_with("data:image/png;base64,"));
    assert!(big_data.len() <= 128 * 1024, "downscaled data_uri len = {}", big_data.len());
}

#[cfg(unix)]
#[test]
fn extract_pictures_refuses_https_svg_oversize_parent_escape_and_symlink_outside_cwd() {
    let root = crate::testkit::scratch::fresh("ask-pic-refuse");
    let cwd = root.join("project");
    let outside = root.join("outside");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(&outside).unwrap();

    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[1, 2, 3]).unwrap();
    let outside_png = outside.join("secret.png");
    std::fs::write(&outside_png, &png).unwrap();

    let svg_path = cwd.join("vector.svg");
    std::fs::write(&svg_path, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();

    let fake_png = cwd.join("not-really.png");
    std::fs::write(&fake_png, b"<svg>not a png</svg>").unwrap();

    let huge_path = cwd.join("huge.png");
    let mut huge = png.clone();
    huge.resize((10 << 20) + 64, 0);
    std::fs::write(&huge_path, &huge).unwrap();

    let symlink_path = cwd.join("linked.png");
    crate::os_fs::symlink(&outside_png, &symlink_path).unwrap();

    for token in [
        "![web](https://example.com/pic.png)".to_string(),
        format!("![svg]({})", svg_path.display()),
        format!("![fake]({})", fake_png.display()),
        format!("![huge]({})", huge_path.display()),
        "![escape](../outside/secret.png)".to_string(),
        format!("![outside]({})", outside_png.display()),
        format!("![symlink]({})", symlink_path.display()),
    ] {
        let input = format!("Check this: {token}");
        let (cleaned, pics) = super::transcript::extract_pictures(&input, &cwd);
        assert!(pics.is_empty(), "must refuse {token}, got {pics:?}");
        assert_eq!(cleaned, input, "refused token must stay in text: {token}");
    }
}

/// A picture that a question names by a path that leaves the disks of this computer (a share, a device: `os_fs::is_far`) is not asked of the disk, which would be the network with the name of the
/// person. The test names a picture of the folder by the spelling of a device (`\\.\C:\...`), which the disk answers for with no network, so it shows whether the disk was asked.
#[cfg(windows)]
#[test]
fn extract_pictures_does_not_ask_the_disk_for_a_path_that_leaves_the_disks_of_this_computer() {
    let cwd = crate::testkit::scratch::fresh("ask-pic-far");
    let shot = cwd.join("shot.png");
    std::fs::write(&shot, crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap()).unwrap();
    let by_device = format!(r"\\.\{}", shot.display());
    assert!(crate::os_fs::is_far(std::path::Path::new(&by_device)) && !crate::os_fs::is_far(&shot), "the spellings are what the test takes them for: {by_device}");
    let input = format!("Look: ![shot]({by_device})");
    let (cleaned, pictures) = super::transcript::extract_pictures(&input, &cwd);
    assert!(pictures.is_empty(), "a path of a device is not asked of the disk, though it is a picture of the folder: {pictures:?}");
    assert_eq!(cleaned, input, "and it stays in the text");
    let (_, pictures) = super::transcript::extract_pictures(&format!("Look: ![shot]({})", shot.display()), &cwd);
    assert_eq!(pictures.len(), 1, "the same picture by the name of its drive is one");
    // A Thread that works in a folder that is named so (a share, as a Thread may) has the pictures below it asked of the disk, as it did.
    let (_, pictures) = super::transcript::extract_pictures(&input, std::path::Path::new(&format!(r"\\.\{}", cwd.display())));
    assert_eq!(pictures.len(), 1, "a picture below the folder of the Thread is one");
}

#[test]
fn ask_question_elicit_and_request_permission_carry_pictures_in_ask_event() {
    let scratch = crate::testkit::scratch::Scratch::new("ask-pic-engine");
    let cwd = scratch.create().to_path_buf();
    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[9, 9, 9]).unwrap();
    let pic_path = cwd.join("shot.png");
    std::fs::write(&pic_path, &png).unwrap();

    let mut talk = Talk::new(Options { cwd: cwd.clone(), ..chatty() });
    talk.up();

    // 1. cursor/ask_question with ![alt](/abs/path.png) in prompt (and an image token in option label that must NOT be stripped).
    let opt_with_img = format!("Keep ![opt]({})", pic_path.display());
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 41,
        "method": "cursor/ask_question",
        "params": {
            "toolCallId": "q-call-1",
            "questions": [{
                "id": "q1",
                "prompt": format!("Which design should we ship?\n\n![Mock A]({})", pic_path.display()),
                "options": [
                    {"id": "a", "label": opt_with_img},
                    {"id": "b", "label": "Discard"}
                ]
            }]
        }
    }));
    let events = talk.heard();
    let (ask_id, title, offers, shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, title, offers, shape, .. } => {
                Some((*id, title.clone(), offers.clone(), shape.clone()))
            }
            _ => None,
        })
        .expect("cursor/ask_question Event::Ask");
    assert_eq!(title, "Which design should we ship?");
    assert_eq!(offers[0], opt_with_img, "option labels must not be inspected");
    assert_eq!(shape.pictures.len(), 1);
    assert_eq!(shape.pictures[0].alt, "Mock A");
    talk.says(chat::Input::Answer { ask: ask_id, choice: Some(0) });

    // 2. elicitation/create with ![alt](/abs/path.png) in message.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 42,
        "method": "elicitation/create",
        "params": {
            "mode": "form",
            "message": format!("Approve this diagram?\n\n![Diagram]({})", pic_path.display()),
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "confirm": {"type": "boolean", "title": "confirm"}
                }
            }
        }
    }));
    let events = talk.heard();
    let (elicit_id, elicit_title, elicit_shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, title, shape, .. } => {
                Some((*id, title.clone(), shape.clone()))
            }
            _ => None,
        })
        .expect("elicitation/create Event::Ask");
    assert_eq!(elicit_title, "Approve this diagram?");
    assert_eq!(elicit_shape.pictures.len(), 1);
    assert_eq!(elicit_shape.pictures[0].alt, "Diagram");
    talk.says(chat::Input::Answer { ask: elicit_id, choice: Some(0) });

    // 3. session/request_permission with an image block in toolCall.content.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 43,
        "method": "session/request_permission",
        "params": {
            "sessionId": "s1",
            "toolCall": {
                "toolCallId": "perm-pic-1",
                "title": "Click Submit button",
                "kind": "other",
                "status": "pending",
                "content": [
                    {"type": "content", "content": {"type": "text", "text": "About to click (240, 180)"}},
                    {"type": "content", "content": {"type": "image", "mimeType": "image/png", "data": crate::mcp::base64(&png)}},
                    {"type": "content", "content": {"type": "image", "mimeType": "image/svg+xml", "data": crate::mcp::base64(b"<svg/>")}}
                ]
            },
            "options": [
                {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"}
            ]
        }
    }));
    let events = talk.heard();
    let (perm_details, perm_shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { what: chat::AskKind::Permission, details, shape, .. } => Some((details.clone(), shape.clone())),
            _ => None,
        })
        .expect("session/request_permission Event::Ask");
    assert_eq!(perm_shape.pictures.len(), 1);
    assert!(perm_shape.pictures[0].uri.starts_with("file:///"));
    assert!(perm_shape.pictures[0].data_uri.as_deref().is_some_and(|d| d.starts_with("data:image/png;base64,")));
    assert!(
        !perm_details.iter().any(|d| matches!(d, Detail::Output(line) if line.contains("![image]("))),
        "accepted permission image must not also appear as ![image](file:///...) in details: {perm_details:?}"
    );
    assert!(perm_details.contains(&Detail::Output("About to click (240, 180)".into())));
    assert!(
        perm_details.contains(&Detail::Output("[image]".into())),
        "rejected permission image block must remain [image] in details: {perm_details:?}"
    );
}
