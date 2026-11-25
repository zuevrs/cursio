//! What the sheet of an agent says of its permission rules, in the language of the window: each count is a sentence of the table with the number put in, and the
//! words that tell the three counts apart are the table's. With Russian forced the test reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};
use serde_json::json;

#[test]
fn the_count_of_the_rules_of_an_agent_is_said_with_the_sentences_of_the_table_and_the_number_put_in() {
    let some = json!({ "allow": ["a", "b", "c", "d"], "deny": ["x", "y"] });
    let all = json!({ "allow": ["a"], "ask": ["b", "c"], "deny": ["d"] });
    assert_eq!(rules_sentence(&some).as_deref(), Some("4 allowed \u{b7} 2 denied"));
    assert_eq!(rules_sentence(&all).as_deref(), Some("1 allowed \u{b7} 2 ask first \u{b7} 1 denied"));
    assert_eq!(rules_sentence(&json!({ "allow": [] })), None, "no rule is nothing to say");

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(rules_sentence(&some).as_deref(), Some("4 разрешено \u{b7} 2 запрещено"));
    assert_eq!(rules_sentence(&all).as_deref(), Some("1 разрешено \u{b7} 2 спрашивать \u{b7} 1 запрещено"));
    assert_eq!(rules_sentence(&json!({})), None);
}
