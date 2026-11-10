//! A rule between two paragraphs of an answer is one hairline across it (`build215_thread_content_polish`, 4.3; the logic is in `tests/rule_block.rs`): a box of
//! one point, as wide as the answer, with the words above it and the words below it, and in no pane does it reach outside the row of its answer.

use super::*;
use crate::chat::How;

fn turn(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// The boxes of the rules that are drawn: `chat-rule-N`.
fn rules_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<(f32, f32, f32, f32)> {
    boxes.iter().filter(|(name, _)| name.starts_with("chat-rule-")).map(|(_, found)| *found).collect()
}

#[gpui_kit::test]
fn a_rule_between_two_paragraphs_is_a_line_of_one_point_across_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn("Above the rule.\n\n---\n\nBelow the rule."));
    for width in [860.0f32, 410.0, 240.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width}px");
            let rules = rules_of(&boxes);
            assert_eq!(rules.len(), 1, "one rule is drawn {when}: {:?}", names_with(&boxes, "chat-"));
            let (rule, said) = (rules[0], boxes.iter().filter(|(name, _)| name.strip_prefix("chat-said-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))).map(|(_, found)| *found).next().unwrap_or_else(|| panic!("the answer is drawn {when}: {:?}", names_with(&boxes, "chat-"))));
            assert!((rule.3 - 1.0).abs() <= 0.01, "the line is one point high {when}: {rule:?}");
            assert!(rule.0 >= said.0 - 0.5 && rule.0 + rule.2 <= said.0 + said.2 + 0.5, "inside the answer {when}: rule {rule:?}, answer {said:?}");
            assert!(rule.2 >= said.2 * 0.9, "and across it {when}: rule {rule:?}, answer {said:?}");
            // A paragraph above it and one below it: the rule is neither at the top nor at the bottom of its answer.
            assert!(rule.1 - said.1 >= 20.0 && (said.1 + said.3) - (rule.1 + rule.3) >= 20.0, "words stand above it and below it {when}: rule {rule:?}, answer {said:?}");
        })
        .unwrap();
    }
}

// A model that puts a rule between every two lines: three hundred of them, in a pane that is not wide. Each is a line inside its answer, and the pane draws.
#[gpui_kit::test]
fn three_hundred_rules_are_three_hundred_lines_inside_their_answer(cx: &mut TestAppContext) {
    let text: String = (0..300).map(|n| format!("Part {n}.\n\n---\n\n")).collect();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(&text));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 410.0);
        let rules = rules_of(&boxes);
        assert!(!rules.is_empty(), "the rules in sight are drawn: {:?}", names_with(&boxes, "chat-").len());
        for rule in &rules {
            assert!((rule.3 - 1.0).abs() <= 0.01 && rule.0 >= 0.0 && rule.0 + rule.2 <= 410.5, "a line inside the pane: {rule:?}");
        }
    })
    .unwrap();
}
