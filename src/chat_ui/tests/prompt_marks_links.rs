//! What the bar over the field asks of the words: which marks, lists and link are on for the selection, and the link commands. The edits of the marks and the
//! lists are `prompt_marks_edits.rs`.

use crate::chat_ui::prompt_marks::{Active, Block, Edit, Mark, active, allows, link_at, set_link, unlink, url_of};
use std::ops::Range;

const OPEN: char = '«';
const CLOSE: char = '»';

/// A text with its selection written as `«` and `»`: the text without them, and the bytes that were between them.
fn read(shown: &str) -> (String, Range<usize>) {
    let start = shown.find(OPEN).expect("the selection opens with «");
    let without = shown.replacen(OPEN, "", 1);
    let end = without.find(CLOSE).expect("the selection closes with »");
    (without.replacen(CLOSE, "", 1), start..end)
}

/// The text once the edit is made, with what is selected then written as `«` and `»`.
fn show(text: &str, edit: &Edit) -> String {
    let now = edit.applied(text);
    format!("{}{OPEN}{}{CLOSE}{}", &now[..edit.select.start], &now[edit.select.clone()], &now[edit.select.end..])
}

fn on(shown: &str) -> Active {
    let (text, selection) = read(shown);
    active(&text, selection)
}

/// The marks that are on, as a word each.
fn marks_on(shown: &str) -> Vec<Mark> {
    let now = on(shown);
    Mark::ALL.into_iter().filter(|mark| now.mark(*mark)).collect()
}

fn blocks_on(shown: &str) -> Vec<Block> {
    let now = on(shown);
    [Block::Bullet, Block::Ordered, Block::Quote, Block::Code].into_iter().filter(|block| now.block(*block)).collect()
}

fn linked(shown: &str, url: &str) -> Option<String> {
    let (text, selection) = read(shown);
    set_link(&text, selection, url).map(|edit| show(&text, &edit))
}

#[test]
fn a_mark_is_on_when_every_word_that_is_selected_is_inside_it() {
    assert_eq!(marks_on("say **«hello»** now"), [Mark::Bold]);
    assert_eq!(marks_on("**a «b» c**"), [Mark::Bold]);
    assert_eq!(marks_on("*«x»*"), [Mark::Italic]);
    assert_eq!(marks_on("<u>«x»</u>"), [Mark::Underline]);
    assert_eq!(marks_on("~~«x»~~"), [Mark::Strike]);
    assert_eq!(marks_on("`«x»`"), [Mark::Code]);
    assert_eq!(marks_on("«`code`»"), [Mark::Code]);
    assert_eq!(marks_on("***«x»***"), [Mark::Bold, Mark::Italic]);
    assert_eq!(marks_on("**a «b»** c"), [Mark::Bold]);
    assert!(marks_on("**«a** b»").is_empty());
    assert!(marks_on("«a**b**»").is_empty());
    assert!(marks_on("«a»").is_empty());
    assert!(marks_on("«  »").is_empty());
    assert!(marks_on("a «»b").is_empty());
}

#[test]
fn a_mark_is_on_for_each_line_of_the_selection_or_for_none() {
    assert_eq!(marks_on("**«one**\n**two»**"), [Mark::Bold]);
    assert!(marks_on("**«one**\ntwo»").is_empty());
    assert_eq!(marks_on("- **«one**\n- **two»**"), [Mark::Bold]);
}

#[test]
fn a_caret_inside_a_mark_has_it_on() {
    assert_eq!(marks_on("**a«»b**"), [Mark::Bold]);
    assert!(marks_on("a«»**b**").is_empty());
}

#[test]
fn a_list_is_on_when_every_line_that_is_not_blank_has_its_lead() {
    assert_eq!(blocks_on("- «a\n- b»"), [Block::Bullet]);
    assert_eq!(blocks_on("- «a\n\n- b»"), [Block::Bullet]);
    assert_eq!(blocks_on("1. «a»"), [Block::Ordered]);
    assert_eq!(blocks_on("> «q»"), [Block::Quote]);
    assert_eq!(blocks_on("> - «a»"), [Block::Bullet, Block::Quote]);
    assert!(blocks_on("«- a\nb»").is_empty());
    assert!(blocks_on("«a»").is_empty());
    assert!(blocks_on("-«a»").is_empty(), "a dash with no space is a dash");
}

#[test]
fn inside_a_fence_the_block_is_code_and_no_mark_is_on() {
    assert_eq!(blocks_on("```\n**«x»**\n```"), [Block::Code]);
    assert!(marks_on("```\n**«x»**\n```").is_empty());
    assert_eq!(blocks_on("```\n«x»"), [Block::Code]);
    assert!(blocks_on("a\n```\nx\n```\n«b»").is_empty());
}

#[test]
fn the_bar_is_for_words_that_are_not_inside_a_fence() {
    let allowed = |shown: &str| {
        let (text, selection) = read(shown);
        allows(&text, selection)
    };
    assert!(allowed("«hello»"));
    assert!(allowed("a «b c» d"));
    assert!(allowed("«one\ntwo»"));
    assert!(!allowed("a«»b"));
    assert!(!allowed("«   »"));
    assert!(!allowed("«\n\n»"));
    assert!(!allowed("```\n«x»\n```"));
    assert!(allowed("«x»\n```\ny\n```"));
}

#[test]
fn the_link_that_holds_the_selection_is_found_with_its_label_and_its_address() {
    let found = |shown: &str| {
        let (text, selection) = read(shown);
        link_at(&text, &selection).map(|link| (text[link.label].to_string(), text[link.url].to_string()))
    };
    assert_eq!(found("see [«docs»](https://a.b/c) now"), Some(("docs".to_string(), "https://a.b/c".to_string())));
    assert_eq!(found("see «[docs](https://a.b/c)» now"), Some(("docs".to_string(), "https://a.b/c".to_string())));
    assert_eq!(found("see [do«»cs](u) now"), Some(("docs".to_string(), "u".to_string())));
    assert_eq!(found("[a [b] c](u) «x»"), None);
    assert_eq!(found("[a [«b»] c](u)"), Some(("a [b] c".to_string(), "u".to_string())));
    assert_eq!(found("[a](b(«c»))"), Some(("a".to_string(), "b(c)".to_string())));
    assert_eq!(found("«see [docs](u)»"), None);
    assert_eq!(found("![«img»](x.png)"), None);
    assert_eq!(found("`[«a»](b)`"), None);
    assert_eq!(found("[a]  («b»)"), None);
    assert_eq!(found("[«a»](b"), None);
    assert_eq!(found("[«a\nb»](u)"), None);
    assert_eq!(found(r"\[«a»](b)"), None);
}

#[test]
fn a_selection_becomes_a_link_with_the_address_given_and_the_label_selected() {
    assert_eq!(linked("say «hello» now", "https://x.dev").as_deref(), Some("say [«hello»](https://x.dev) now"));
    assert_eq!(linked("«two words»", "mailto:a@b.c").as_deref(), Some("[«two words»](mailto:a@b.c)"));
    assert_eq!(linked("«x»", "a b").as_deref(), Some("[«x»](a%20b)"));
    assert_eq!(linked("«x»", "  https://x.dev  ").as_deref(), Some("[«x»](https://x.dev)"));
}

#[test]
fn with_no_address_the_link_is_empty_parentheses_and_the_caret_stands_in_them() {
    assert_eq!(linked("say «hello» now", "").as_deref(), Some("say [hello](«») now"));
    assert_eq!(linked("«é🦀»", " ").as_deref(), Some("[é🦀](«»)"));
}

#[test]
fn a_link_that_holds_the_selection_gets_the_new_address_or_is_taken_away_for_none() {
    assert_eq!(linked("[«a»](old)", "new").as_deref(), Some("[«a»](new)"));
    assert_eq!(linked("[a«»b](old)", "new").as_deref(), Some("[«ab»](new)"));
    assert_eq!(linked("see [«a»](old) now", "").as_deref(), Some("see «a» now"));
}

#[test]
fn nothing_becomes_a_link_that_is_not_words_of_one_line_outside_a_fence() {
    assert_eq!(linked("«a\nb»", "u"), None);
    assert_eq!(linked("a«»b", "u"), None);
    assert_eq!(linked("«  »", "u"), None);
    assert_eq!(linked("```\n«x»\n```", "u"), None);
}

#[test]
fn unlinking_leaves_the_label_as_plain_words_and_selected() {
    let unlinked = |shown: &str| {
        let (text, selection) = read(shown);
        unlink(&text, selection).map(|edit| show(&text, &edit))
    };
    assert_eq!(unlinked("see [«docs»](u) now").as_deref(), Some("see «docs» now"));
    assert_eq!(unlinked("see [do«»cs](u) now").as_deref(), Some("see «docs» now"));
    assert_eq!(unlinked("see «docs» now"), None);
    assert_eq!(unlinked("«[a](b) and [c](d)»"), None);
}

#[test]
fn a_copied_address_is_taken_for_the_link_and_other_text_is_not() {
    for copied in ["https://a.b", " https://a.b/x?y=1#z\n", "http://localhost:3000", "mailto:a@b.c", "HTTPS://A.B"] {
        assert_eq!(url_of(copied).as_deref(), Some(copied.trim()), "{copied:?}");
    }
    for copied in ["", "   ", "https://", "mailto:", "see https://a.b", "https://a b", "ftp://x", "a.b", "[a](b)", "https://a\nhttps://b"] {
        assert_eq!(url_of(copied), None, "{copied:?}");
    }
}

#[test]
fn what_the_bar_reads_never_panics_on_any_selection_of_an_odd_text() {
    for text in ["", "[", "]", "[]", "[]()", "[a](", "[a](b", "((", "))", "[[[", "]]]", "![", "`[", "\\", "[\\", "[a]\\(b)", "[a](\\)", "- ", "1.", "> > >", "**", "*", "~~", "<u>", "</u>"] {
        for start in 0..=text.len() + 1 {
            for end in 0..=text.len() + 1 {
                let _ = active(text, start..end);
                let _ = allows(text, start..end);
                let _ = link_at(text, &(start..end));
                for url in ["", "u", "a b"] {
                    if let Some(edit) = set_link(text, start..end, url) {
                        let now = edit.applied(text);
                        assert!(edit.range.end <= text.len() && edit.select.end <= now.len(), "{text:?} {start}..{end}: {edit:?}");
                    }
                }
                let _ = unlink(text, start..end);
            }
        }
    }
}

#[test]
fn words_in_part_of_a_run_of_code_or_touching_a_link_get_no_link_and_code_that_they_hold_is_gone_round() {
    let url = "https://e.com/a";
    for before in ["say `«x»`", "say `«x`» now", "say «`x» now`", "[la«bel](https://e.com/a) and» more", "«[label](https://e.com/a) and» more"] {
        assert_eq!(linked(before, url), None, "{before}");
    }
    assert_eq!(linked("say «`x`» now", url).as_deref(), Some("say [«`x`»](https://e.com/a) now"));
    assert_eq!(linked("say «x» `y` now", url).as_deref(), Some("say [«x»](https://e.com/a) `y` now"));
}
