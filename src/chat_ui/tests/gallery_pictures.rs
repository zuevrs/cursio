//! Which pictures the gallery of a Thread lists (`gallery::thread_pictures`): the ones the Thread itself draws as pictures, the newest first and each once, and nothing that it
//! draws as words. The files are real pictures in a folder of this run's own; nothing is fetched and no agent runs.

use super::*;
use crate::chat_ui::gallery::{self, MOST};
use crate::chat_ui::picture_menu::Of;
use std::path::{Path, PathBuf};

/// A real PNG of 4 by 4 pixels, in the folder of this run's pictures.
fn png(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::dir("gallery-pictures");
    let pixels: Vec<u8> = (0..16).flat_map(|at: u32| [(at * 16) as u8, 90, 200, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(4, 4, 6, &pixels).unwrap()).unwrap();
    path
}

/// The address of a file as the engine writes it: a Windows path is `file:///C:/...`, which `file://C:\...` is not.
fn address(path: &Path) -> String {
    crate::testkit::file_address(path)
}

/// A one-pixel PNG as the base64 of a `data:` address.
const DOT: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/q842iQAAAABJRU5ErkJggg==";

fn tool_printing(lines: Vec<&str>) -> Item {
    let details = lines.into_iter().map(|line| Detail::Output(line.to_string())).collect();
    Item::Tool(Tool { id: "t".into(), title: "Screenshot".into(), kind: "other".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

/// What each picture of the list is, in order: the name of its file, or `bytes` and its words.
fn named(list: &[picture_menu::ThreadPicture]) -> Vec<String> {
    list.iter()
        .map(|picture| match &picture.of {
            Of::File(path) => path.file_name().unwrap().to_string_lossy().into_owned(),
            Of::Bytes(_) => format!("bytes {}", picture.alt),
        })
        .collect()
}

#[test]
fn the_gallery_lists_the_pictures_that_the_thread_shows_newest_first_and_each_file_once() {
    let (sent, said_one, printed, again) = (png("sent.png"), png("said.png"), png("printed.png"), png("again.png"));
    let items = vec![
        Item::User { text: "look".into(), queued: false, files: vec![sent.display().to_string(), "/no/such/notes.txt".into()] },
        said(&format!("Here it is:\n\n![the shot]({})\n\nAnd words after it.", address(&said_one))),
        tool_printing(vec!["took a screenshot", &format!("![image]({})", address(&printed))]),
        // The file that the agent said first is said again, and is one picture.
        said(&format!("![the shot again]({})\n![another]({})", address(&said_one), address(&again))),
        Item::Footer { how: How::Fine, words: String::new(), secs: 3 },
    ];
    let list = gallery::thread_pictures(&items);
    assert_eq!(named(&list), ["again.png", "printed.png", "said.png", "sent.png"], "the newest first, and `said.png` once, where it was first said");
}

#[test]
fn what_the_thread_draws_as_words_or_cannot_draw_is_not_in_the_gallery() {
    let (kept, not_a_picture) = (png("kept.png"), png("kept-too.png"));
    // A file that has the name of a picture and is none, a picture that is not there, a folder with the name of one.
    let fake = not_a_picture.with_file_name("fake.png");
    std::fs::write(&fake, b"this is not a picture").unwrap();
    let folder = not_a_picture.with_file_name("folder.png");
    std::fs::create_dir_all(&folder).unwrap();
    let words = format!(
        "![on the web](https://example.com/a.png)\n\
         ```\n![in a block of code]({})\n```\n\
         a picture in the middle ![of a line]({}) is the library's\n\
         ![gone]({})\n\
         ![fake]({})\n\
         ![a folder]({})\n\
         ![an svg]({})\n\
         ![kept]({})",
        address(&kept),
        address(&kept),
        address(&kept.with_file_name("gone.png")),
        address(&fake),
        address(&folder),
        address(&kept.with_file_name("drawing.svg")),
        address(&kept),
    );
    let list = gallery::thread_pictures(&[said(&words)]);
    assert_eq!(named(&list), ["kept.png"], "only the line that is a picture, whose file is one");
    // A line that an agent printed and that only looks like a picture, and a tool that printed words, add none.
    let list = gallery::thread_pictures(&[tool_printing(vec!["see ![image](file:///x.png) here", "![image](https://example.com/x.png)", "plain"])]);
    assert!(list.is_empty(), "{:?}", named(&list));
}

#[test]
fn a_picture_that_came_as_bytes_is_listed_with_its_words_and_a_question_brings_its_pictures() {
    let asked = png("asked.png");
    let ask = chat::Ask {
        id: 1,
        what: chat::AskKind::Question,
        title: "Which one?".into(),
        details: Vec::new(),
        offers: vec!["This".into()],
        shape: chat::Shape { pictures: vec![chat::AskPicture { alt: "the options".into(), uri: address(&asked), data_uri: None }], ..chat::Shape::default() },
        answer: None,
    };
    let list = gallery::thread_pictures(&[said(&format!("![a dot]({DOT})")), Item::Ask(Box::new(ask))]);
    assert_eq!(named(&list), ["asked.png", "bytes a dot"]);
}

#[test]
fn the_gallery_lists_the_newest_of_a_thread_that_holds_more_than_it_shows() {
    let one = png("many.png");
    // Two hundred and some different files: the newest `MOST` of them are the list.
    let dir = one.parent().unwrap().join("many");
    std::fs::create_dir_all(&dir).unwrap();
    let items: Vec<Item> = (0..MOST + 5)
        .map(|at| {
            let path = dir.join(format!("p{at:03}.png"));
            std::fs::copy(&one, &path).unwrap();
            said(&format!("![{at}]({})", address(&path)))
        })
        .collect();
    let list = gallery::thread_pictures(&items);
    assert_eq!(list.len(), MOST);
    let names = named(&list);
    assert_eq!(names.first().map(String::as_str), Some(format!("p{:03}.png", MOST + 4).as_str()), "the newest is the first");
    assert_eq!(names.last().map(String::as_str), Some("p005.png"), "and the five oldest are left out");
}
