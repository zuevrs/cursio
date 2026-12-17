//! A link in the words of an answer whose destination is a picture of the Thread's folder is a chip, so that the card of the picture can hang from it (`peek`); every other link is the library's, as it was.
//! The words are what the link said where they are short, and what the link said is never taken away: a link that holds a picture, a break or a sentence is left alone.

use super::*;
use crate::testkit::{picture_heads, scratch};

/// A folder of a Thread with `docs/login.png`, `my docs/a.png` and `docs/notes.md` in it.
fn project() -> PathBuf {
    let root = scratch::fresh("picture-links");
    std::fs::create_dir_all(root.join("docs")).expect("make a folder");
    std::fs::create_dir_all(root.join("my docs")).expect("make a folder");
    std::fs::write(root.join("docs/login.png"), picture_heads::png(8, 8)).expect("write a picture");
    std::fs::write(root.join("my docs/a.png"), picture_heads::png(8, 8)).expect("write a picture");
    std::fs::write(root.join("docs/notes.md"), "words").expect("write a text");
    root
}

fn text(words: &str) -> markdown_ast::Node {
    markdown_ast::Node::Text(markdown_ast::Text { value: words.to_string(), position: None })
}

fn link(url: &str, children: Vec<markdown_ast::Node>) -> markdown_ast::Link {
    markdown_ast::Link { children, position: None, url: url.to_string(), title: None }
}

fn said(root: &Path, url: &str, words: &str) -> Option<Chip> {
    picture_link_of(root, &link(url, vec![text(words)]))
}

#[test]
fn a_link_to_a_picture_that_is_there_is_a_chip_that_says_what_the_link_said() {
    let root = project();
    let chip = said(&root, "docs/login.png", "the login screen").expect("a chip");
    assert_eq!(chip.words.as_deref(), Some("the login screen"));
    assert_eq!(chip.name, "login.png");
    assert_eq!(chip.path, root.join("docs/login.png"));
    assert_eq!(chip.said, "docs/login.png", "a press opens what the link named, as it did");
    assert_eq!(chip.lines, None);
}

#[test]
fn a_link_with_no_words_is_the_chip_of_the_name_of_its_file() {
    let root = project();
    let chip = picture_link_of(&root, &link("docs/login.png", Vec::new())).expect("a chip");
    assert_eq!(chip.words, None);
    assert_eq!(chip.name, "login.png");
}

#[test]
fn the_marks_of_stress_in_the_words_of_a_link_are_left_out_and_the_blanks_are_one() {
    let root = project();
    let strong = markdown_ast::Node::Strong(markdown_ast::Strong { children: vec![text("login")], position: None });
    let code = markdown_ast::Node::InlineCode(markdown_ast::InlineCode { value: "ui".to_string(), position: None });
    let chip = picture_link_of(&root, &link("docs/login.png", vec![text("the  "), strong, text("\n screen of "), code])).expect("a chip");
    assert_eq!(chip.words.as_deref(), Some("the login screen of ui"));
}

#[test]
fn the_escapes_of_a_blank_in_the_destination_are_read() {
    let root = project();
    let chip = said(&root, "my%20docs/a.png", "a").expect("a chip");
    assert_eq!(chip.path, root.join("my docs/a.png"));
}

#[test]
fn a_link_that_names_no_picture_of_the_folder_stays_the_librarys() {
    let root = project();
    for (url, why) in [
        ("https://example.com/a.png", "an address"),
        ("http://localhost:3000/docs/login.png", "an address"),
        ("#top", "an anchor"),
        ("docs/notes.md", "a file that is no picture"),
        ("docs/login.png#L12", "a place in the file"),
        ("docs/missing.png", "a picture that is not there"),
        ("docs/", "a folder"),
        ("", "no destination"),
    ] {
        assert!(said(&root, url, "words").is_none(), "{why}: {url:?}");
    }
}

#[test]
fn a_link_that_holds_more_than_words_or_says_a_sentence_is_not_taken_away() {
    let root = project();
    let picture = markdown_ast::Node::Image(markdown_ast::Image { alt: "shot".to_string(), position: None, url: "docs/login.png".to_string(), title: None });
    assert!(picture_link_of(&root, &link("docs/login.png", vec![picture])).is_none(), "a link that holds a picture");
    let broken = markdown_ast::Node::Break(markdown_ast::Break { position: None });
    assert!(picture_link_of(&root, &link("docs/login.png", vec![text("a"), broken, text("b")])).is_none(), "a link that holds a break");
    let sentence = "the screen that the person sees first, before anything else is asked of them";
    assert!(said(&root, "docs/login.png", sentence).is_none(), "a sentence of {} letters", sentence.len());
    let most = "x".repeat(MOST_LINK_WORDS);
    assert!(said(&root, "docs/login.png", &most).is_some(), "the most that a chip says");
    let more = "x".repeat(MOST_LINK_WORDS + 1);
    assert!(said(&root, "docs/login.png", &more).is_none(), "one letter more");
}

#[test]
fn a_picture_that_the_words_put_outside_the_folder_is_not_a_chip() {
    let root = project();
    assert!(said(&root, "/etc/hosts.png", "words").is_none());
    assert!(said(&root, "C:/Windows/logo.png", "words").is_none());
}
