//! `plugin list`, `doctor` and `outdated` are given no word: one that was typed was dropped and every plugin was looked at, as if it had been a filter.

use super::*;

#[test]
fn a_word_after_outdated_is_refused_before_anything_is_looked_at() {
    assert_eq!(outdated_plugin_cmd(&["notes".to_string()]), Err("usage: cursio plugin outdated [--json]".to_string()));
}

#[test]
fn a_word_after_list_or_doctor_is_refused_before_any_plugin_is_looked_at() {
    assert_eq!(list(&["notes".to_string()]), Err("usage: cursio plugin list [--json]".to_string()));
    assert_eq!(doctor(&["notes".to_string()]), Err("usage: cursio plugin doctor [--json]".to_string()));
}
