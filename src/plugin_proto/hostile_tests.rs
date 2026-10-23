//! `source.json` of a plugin is a file in the data folder, so what it says may be anything: a revision that is not hex.

use super::*;
use crate::testkit::hostile;

fn source(rev: &str) -> PluginSource {
    PluginSource { url: "https://github.com/acme/tool.git".to_string(), rev: rev.to_string(), ..PluginSource::default() }
}

#[test]
fn a_revision_of_a_source_is_shown_by_its_first_seven_letters_whatever_they_are() {
    assert_eq!(source("0123456789abcdef").summary_label(), "acme/tool @ 0123456");
    for rev in ["ééééé", "日本語日本語日本語", "abcdef日", "abcdé", "abcdef\u{301}x", "👨\u{200d}👩\u{200d}👧\u{200d}👦abc", "ёёёёёёёёё"] {
        let label = source(rev).summary_label();
        let shown = label.strip_prefix("acme/tool @ ").unwrap_or_else(|| panic!("{label}"));
        assert!(shown.chars().count() <= 7 && rev.starts_with(shown) && !shown.is_empty(), "{rev:?} -> {shown:?}");
    }
}

#[test]
fn a_source_url_in_any_script_is_shortened_whole_and_never_cut() {
    assert_eq!(short_source_url("https://example.com/Иван/репо.git", None), "Иван/репо");
    assert_eq!(short_source_url("git@host:команда/инструмент.git", None), "команда/инструмент");
    hostile::each_cut(0, |text, _| {
        for url in [text.to_string(), format!("https://{text}/{text}.git"), format!("git@{text}:{text}"), format!("file:///{text}/{text}/")] {
            let short = short_source_url(&url, None);
            assert_eq!(short.is_empty(), url.trim().is_empty(), "{url:?} -> {short:?}");
            let _ = short_source_url(&url, Some(text));
        }
    });
}
