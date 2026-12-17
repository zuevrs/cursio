//! The plain rules of the chip of a window (b2604): what it says when it is rested on, what a file of a window says for a card, and that the kind is the twelfth and the last and is a
//! markdown file called by its word. What the field does with it is `window_tests/window_chip.rs`, and how it gets there from the key is `workspace::capture_door_tests`.

use super::*;

#[test]
fn the_kind_is_the_twelfth_and_is_a_markdown_file_called_by_its_word() {
    // MENDED to the NEW fact: kinds came after the window (a quote of an earlier Thread, a citation, words of a Terminal), so it is the twelfth and no longer the last, counted from the start.
    assert_eq!(Kind::ALL.get(11), Some(&Kind::Window), "a new kind goes at the end of the list, after the window");
    assert_eq!(Kind::ALL.get(10), Some(&Kind::Review), "and the review is the one before the window");
    assert_eq!(Kind::Window.word(), "window");
    assert_eq!(Kind::Window.title(), "Window");
    assert_eq!(Kind::Window.extension(), "md");
    assert_eq!(Kind::Window.icon(), crate::assets::FILE_IMAGE, "the picture's own glyph: the chip stands beside a picture");
    assert_eq!(Kind::Window.lead(), "The window");
    let dir = std::path::Path::new("/tmp/cursio-context");
    assert_eq!(context::kind_of_file("/tmp/cursio-context/window-3fa2b1c4d5e6.md", dir), Some(Kind::Window));
    assert_eq!(context::kind_of_file("/tmp/other/window-3fa2b1c4d5e6.md", dir), None);
}

#[test]
fn the_chip_says_the_app_the_title_and_the_size_of_the_text_when_it_is_rested_on() {
    let words = Glimpse::new("Notes", "Shopping list", None).words();
    assert_eq!(tip_of(&words).as_deref(), Some("Window of Notes\nShopping list"));
    let with_text = Glimpse::new("Notes", "Shopping list", Some("Milk\nEggs")).words();
    assert_eq!(tip_of(&with_text).as_deref(), Some("Window of Notes\nShopping list\nIts text goes along: 9 characters"));
    let one = Glimpse::new("Notes", "", Some("x")).words();
    assert_eq!(tip_of(&one).as_deref(), Some("Window of Notes\nIts text goes along: 1 character"));
    let no_app = Glimpse::new("", "Docs", None).words();
    assert_eq!(tip_of(&no_app).as_deref(), Some("Window\nDocs"));
    // What is not a window's says nothing, and so does nothing.
    assert_eq!(tip_of(""), None);
    assert_eq!(tip_of("hello"), None);
    assert_eq!(Kind::Window.tip(&words), tip_of(&words), "the kind says the same");
    assert_eq!(Kind::Diff.tip(&words), None);
}

#[test]
fn a_card_finds_what_it_says_in_the_file_and_a_file_that_is_no_window_says_nothing() {
    let dir = crate::chat::context_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("window-0a1b2c3d{:04x}.md", std::process::id() & 0xffff));
    std::fs::write(&path, Glimpse::new("Notes", "Shopping list", None).words()).unwrap();
    let path = path.to_string_lossy().into_owned();
    let (name, tip) = sent_words(&path).expect("words");
    assert_eq!(name, "Notes \u{b7} Shopping list");
    assert_eq!(tip, "Window of Notes\nShopping list");
    let gone = dir.join("window-ffffffffffff.md").to_string_lossy().into_owned();
    assert_eq!(sent_words(&gone), None);
    // A file that is no window's, with the name of one, is not read as one, and neither is one that is not text.
    let other = dir.join(format!("window-111111{:06x}.md", std::process::id() & 0xffffff));
    std::fs::write(&other, "hello").unwrap();
    let other_text = other.to_string_lossy().into_owned();
    assert_eq!(sent_words(&other_text), None, "words that are no window's are not one");
    let binary = dir.join(format!("window-222222{:06x}.md", std::process::id() & 0xffffff));
    std::fs::write(&binary, [0xff, 0xfe, 0x00, 0x80]).unwrap();
    assert_eq!(sent_words(&binary.to_string_lossy()), None);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&other);
    let _ = std::fs::remove_file(&binary);
}

#[test]
fn a_window_with_neither_app_nor_title_is_called_by_its_kind() {
    let glimpse = Glimpse { app: String::new(), title: String::new(), text: Some("x".to_string()) };
    assert_eq!(name_of(&glimpse), "Window");
    assert_eq!(name_of(&Glimpse::new("Notes", "Docs", None)), "Notes \u{b7} Docs");
}
