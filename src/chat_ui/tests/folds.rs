//! `<details>` cut out of an answer (`build227`, L2): which lines of an answer are a fold and which are words. A fold is a `<details>` with its closing tag, found by one
//! pass over the lines that leaves fences and spans of code alone, and what nothing closes stays the words that it was said in. The window side is `window_tests/details_fold.rs`.

use crate::chat_ui::folds::{Part, may_hold, parts};

/// What `parts` makes of `text`, as words one can compare: `w` and the words that are words, `f` and the summary, whether it is open, and the words of the body.
fn seen(text: &str) -> Vec<String> {
    parts(text)
        .into_iter()
        .map(|part| match part {
            Part::Words(range) => format!("w {:?}", &text[range]),
            Part::Fold { summary, open, body } => format!("f {summary:?} {} {:?}", if open { "open" } else { "shut" }, &text[body]),
        })
        .collect()
}

#[test]
fn a_details_with_its_summary_is_a_fold_that_is_shut_and_the_words_round_it_are_words() {
    let text = "Intro.\n\n<details>\n<summary>Why it fails</summary>\n\nThe body has `code` and a list:\n\n- one\n- two\n\n</details>\n\nAfter.";
    assert_eq!(
        seen(text),
        [
            r#"w "Intro.\n\n""#,
            r#"f "Why it fails" shut "\n\nThe body has `code` and a list:\n\n- one\n- two\n\n""#,
            r#"w "\n\nAfter.""#,
        ]
    );
}

#[test]
fn the_tag_says_open_in_any_case_and_a_summary_may_stand_on_the_line_of_the_tag_or_over_lines() {
    assert_eq!(seen("<details open>\n<summary>S</summary>\nbody\n</details>"), [r#"f "S" open "\nbody\n""#]);
    assert_eq!(seen("<DETAILS OPEN=\"\"><SUMMARY>S</SUMMARY>\nbody\n</DETAILS>"), [r#"f "S" open "\nbody\n""#]);
    assert_eq!(seen("<details><summary>S</summary>body</details>"), [r#"f "S" shut "body""#]);
    assert_eq!(seen("<details>\n<summary>\nA long\n  title\n</summary>\nbody\n</details>"), [r#"f "A long title" shut "\nbody\n""#]);
    assert_eq!(seen("<details>\n<summary>Bold <b>word</b> and **marks**</summary>\nbody\n</details>"), [r#"f "Bold word and marks" shut "\nbody\n""#]);
}

#[test]
fn a_details_with_no_summary_says_the_word_a_browser_says_and_a_summary_that_is_not_first_is_words_of_the_body() {
    assert_eq!(seen("<details>\nbody\n</details>"), [r#"f "Details" shut "\nbody\n""#]);
    assert_eq!(seen("<details>\nfirst\n<summary>late</summary>\n</details>"), [r#"f "Details" shut "\nfirst\n<summary>late</summary>\n""#]);
    assert_eq!(seen("<details>\n<summary></summary>\nbody\n</details>"), [r#"f "Details" shut "\nbody\n""#]);
}

#[test]
fn a_fold_in_a_fold_is_in_the_body_of_the_outer_one_and_is_found_when_that_is_cut() {
    let text = "<details>\n<summary>Outer</summary>\nbefore\n<details>\n<summary>Inner</summary>\nthe inner body\n</details>\nafter\n</details>";
    let outer = parts(text);
    assert_eq!(outer.len(), 1, "{outer:?}");
    let Part::Fold { summary, body, .. } = &outer[0] else { panic!("a fold: {outer:?}") };
    assert_eq!(summary, "Outer");
    let inside = &text[body.clone()];
    assert_eq!(seen(inside), [r#"w "\nbefore\n""#, r#"f "Inner" shut "\nthe inner body\n""#, r#"w "\nafter\n""#]);
}

#[test]
fn what_nothing_closes_is_words_and_does_not_take_the_rest_of_the_answer() {
    let text = "<details>\n<summary>Never closed</summary>\nbody\n\nA paragraph after.";
    assert_eq!(seen(text), [format!("w {text:?}")]);
    // An opener with a fold after it: the fold is a fold, the opener is words.
    let text = "<details>\nlost\n\n<details>\n<summary>Found</summary>\nbody\n</details>\nafter";
    assert_eq!(seen(text), [r#"w "<details>\nlost\n\n""#, r#"f "Found" shut "\nbody\n""#, r#"w "\nafter""#]);
    // A closer with nothing to close.
    assert_eq!(seen("words\n</details>\nmore"), [r#"w "words\n</details>\nmore""#]);
}

#[test]
fn what_is_in_a_fence_or_a_span_of_code_or_an_indented_block_or_a_sentence_is_no_tag_of_a_fold() {
    let fenced = "```html\n<details>\n<summary>S</summary>\n</details>\n```";
    assert_eq!(seen(fenced), [format!("w {fenced:?}")]);
    let tilde = "~~~\n<details>\nx\n</details>\n~~~";
    assert_eq!(seen(tilde), [format!("w {tilde:?}")]);
    let sentence = "Wrap it in the <details> tag and close it with </details> after.";
    assert_eq!(seen(sentence), [format!("w {sentence:?}")]);
    let indented = "    <details>\n    <summary>S</summary>\n    </details>";
    assert_eq!(seen(indented), [format!("w {indented:?}")]);
    let spanned = "<details>\n<summary>S</summary>\nclose it with `</details>` on a line of its own\n</details>";
    assert_eq!(seen(spanned), [r#"f "S" shut "\nclose it with `</details>` on a line of its own\n""#]);
    // A fence inside a fold keeps its own `</details>` too.
    let inside = "<details>\n<summary>S</summary>\n```\n</details>\n```\n</details>\nafter";
    assert_eq!(seen(inside), [r#"f "S" shut "\n```\n</details>\n```\n""#, r#"w "\nafter""#]);
}

#[test]
fn words_that_follow_the_closing_tag_on_its_line_are_words_after_the_fold() {
    assert_eq!(seen("<details><summary>S</summary>b</details> and then words\nmore"), [r#"f "S" shut "b""#, r#"w " and then words\nmore""#]);
}

#[test]
fn a_summary_of_a_whole_page_is_one_line_cut_to_a_head() {
    let long = "word ".repeat(400);
    let parts = parts(&format!("<details><summary>{long}</summary>x</details>"));
    let Part::Fold { summary, .. } = &parts[0] else { panic!("a fold") };
    assert_eq!(summary.chars().count(), 200);
    assert!(!summary.contains('\n'));
}

#[test]
fn a_hundred_thousand_openers_that_nothing_closes_cost_a_pass_and_no_more() {
    let text = "<details>\n".repeat(100_000);
    let started = std::time::Instant::now();
    assert_eq!(seen(&text).len(), 1);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
    // And as many closed ones in a row, each one a fold.
    let text = "<details>\n<summary>s</summary>\nb\n</details>\n".repeat(20_000);
    let started = std::time::Instant::now();
    assert_eq!(parts(&text).iter().filter(|part| matches!(part, Part::Fold { .. })).count(), 20_000);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
}

#[test]
fn text_without_a_details_is_not_looked_at_for_folds() {
    assert!(!may_hold("no tag here <b>bold</b> and <detail>"));
    assert!(may_hold("a <details> here"));
    assert!(may_hold("a <DETAILS> here"));
}
