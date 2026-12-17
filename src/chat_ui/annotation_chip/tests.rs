//! The plain rules of the chip of a picked element: its number, what it says when it is rested on, and how a card finds its words in the
//! file that it stands for. What the field does with the chips (the numbers after the draft's own, the x, the most) is
//! `window_tests/annotation_chip.rs`.

use super::*;
use crate::browser::annotate::{Annotation, Rect};

/// An element as the browser reads it: a plan card of a pricing page.
fn plan_card() -> Annotation {
    Annotation {
        n: 3,
        element: "article#plan-team.plan-card".to_string(),
        selector: "main > article#plan-team".to_string(),
        html: "<article id=\"plan-team\" class=\"plan-card\">\n<h3>Team</h3>\n<p>$12 a month</p>\n</article>".to_string(),
        rect: Rect { x: 40.0, y: 120.0, width: 320.4, height: 180.6 },
        viewport: (900, 640),
        url: "https://shop.example/pricing".to_string(),
        ..Annotation::default()
    }
}

#[test]
fn a_chip_is_given_the_number_after_the_greatest_one_in_the_field_and_the_numbers_begin_again_from_one() {
    assert_eq!(next_number(&[]), 1, "an empty field begins at 1");
    assert_eq!(next_number(&[1]), 2);
    assert_eq!(next_number(&[1, 2]), 3);
    assert_eq!(next_number(&[3, 1]), 4, "the greatest, not how many");
    assert_eq!(next_number(&[2]), 3, "Annotation 1 was taken off: the next is still not 2, which the agent may have read as another element");
    assert_eq!(next_number(&[u32::MAX]), u32::MAX, "a number that cannot grow is not wrapped round to 0");
}

#[test]
fn the_tip_says_the_element_its_size_and_the_first_lines_of_its_html() {
    let words = plan_card().file_text();
    let said = tip(&words).expect("a tip");
    assert!(said.starts_with("article#plan-team.plan-card \u{b7} 320\u{d7}181"), "{said}");
    assert!(said.contains("<article id=\"plan-team\" class=\"plan-card\">"), "{said}");
    assert!(said.contains("<h3>Team</h3>"), "{said}");
    assert_eq!(Kind::Annotation.tip(&words), Some(said), "the kind says the same");
    // What is not an element's file says nothing, and so does nothing.
    assert_eq!(tip(""), None);
    assert_eq!(tip("not an element"), None);
    assert_eq!(tip("{\"n\": \"three\"}"), None);
    assert_eq!(Kind::Diff.tip(&words), None);
}

#[test]
fn the_kind_is_the_ninth_and_is_a_json_file_called_by_its_word() {
    // `b1701` put the git kind after it, so the annotation is the ninth, no longer the last; `b2077` put the review after that, so the list had eleven; `b2604` put the window
    // after that (Mended to the NEW fact), so the list had twelve; MENDED again to the NEW fact: a quote, a citation and the words of a Terminal came after those, so the annotation is counted
    // from the start and the length of the list is no fact of it.
    assert_eq!(Kind::ALL.get(8), Some(&Kind::Annotation));
    assert_eq!(Kind::Annotation.word(), "annotation");
    assert_eq!(Kind::Annotation.title(), "Annotation");
    assert_eq!(Kind::Annotation.extension(), "json");
    assert_eq!(Kind::Annotation.icon(), crate::assets::ANNOTATE);
    assert_eq!(Kind::Annotation.lead(), "The annotation");
}

#[test]
fn a_card_finds_the_name_and_the_tip_of_its_element_in_the_file_and_a_file_that_is_gone_says_nothing() {
    let dir = crate::chat::context_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("annotation-0a1b2c3d4e5f.json");
    std::fs::write(&path, plan_card().file_text()).unwrap();
    let path = path.to_string_lossy().into_owned();
    let (label, tip) = sent_words(&path).expect("words");
    assert_eq!(label, "Annotation 3");
    assert!(tip.is_some_and(|tip| tip.contains("article#plan-team.plan-card")));
    let gone = dir.join("annotation-ffffffffffff.json").to_string_lossy().into_owned();
    assert_eq!(sent_words(&gone), None);
    // A file that is no element's, with the name of one, is not read as one.
    let other = dir.join("annotation-111111111111.json");
    std::fs::write(&other, "{\"hello\": 1}").unwrap();
    let other = other.to_string_lossy().into_owned();
    assert_eq!(sent_words(&other), None, "an object that is no element's is not an element");
    let _ = std::fs::remove_file(&path);
}
