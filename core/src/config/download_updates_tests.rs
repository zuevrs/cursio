//! The keys `download_updates` and `update_channel` (`build135_updates_download` t2 and t5): whether a newer Cursio that the look found is downloaded in the
//! background, and which releases the look reads. Each is on or `stable` unless the file says otherwise, is never written out as a default, is written by
//! the choices of Settings, Updates (`Pick::UpdateAutomation`, `Pick::UpdateChannel`) and by nothing else, and an unknown word is an error and
//! never a quiet default. A download is wanted only where the look is (`downloads()`).
use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn a_download_is_on_unless_the_file_says_false_and_a_default_is_not_written_out() {
    assert!(Config::default().download_updates());
    assert_eq!(Config::default().download_updates, None, "a default is not written out");
    assert!(Config::parse("").unwrap().download_updates());
    assert!(Config::parse("download_updates = true").unwrap().download_updates());
    assert!(!Config::parse("download_updates = false").unwrap().download_updates());
    assert!(Config::parse("download_updates = \"no\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("download_updates = 1").is_err());
}

#[test]
fn a_download_is_wanted_only_while_the_look_is_on() {
    for (look, download, wanted) in [(None, None, true), (Some(true), Some(true), true), (Some(true), Some(false), false), (Some(false), None, false), (Some(false), Some(true), false)] {
        let config = Config { check_updates: look, download_updates: download, ..Config::default() };
        assert_eq!(config.downloads(), wanted, "look {look:?}, download {download:?}");
    }
    // The word of the file is kept where the look is off: it comes back as it was said when the look is turned on again.
    let off = Config::parse("check_updates = false\ndownload_updates = true").unwrap();
    assert!(!off.downloads() && off.download_updates());
}

#[test]
fn the_channel_is_stable_unless_the_file_says_preview_and_a_word_it_does_not_know_is_an_error() {
    assert_eq!(Config::default().update_channel(), UpdateChannel::Stable);
    assert_eq!(Config::default().update_channel, None, "a default is not written out");
    assert_eq!(Config::parse("").unwrap().update_channel(), UpdateChannel::Stable);
    for (word, channel) in [("stable", UpdateChannel::Stable), ("preview", UpdateChannel::Preview)] {
        let config = Config::parse(&format!("update_channel = \"{word}\"")).unwrap();
        assert_eq!(config.update_channel(), channel, "{word}");
        assert_eq!(config.update_channel.map(UpdateChannel::word), Some(word), "the word comes back as it was said");
    }
    for bad in ["update_channel = \"nightly\"", "update_channel = \"bleeding-edge\"", "update_channel = true", "update_channel = 2", "update_channel = \"\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_each_key_in_as_many_words_as_the_default_and_writes_nothing() {
    for (key, line) in [("download_updates", "download_updates = true\n"), ("update_channel", "update_channel = \"stable\"\n")] {
        let said: String = TEMPLATE.lines().filter(|text| text.starts_with(&format!("# {key}"))).map(|text| format!("{}\n", &text[2..])).collect();
        assert_eq!(said, line, "{key}: one line, a comment in the template");
        assert!(Config::parse(&said).is_ok(), "{key}: the template's line is a line of the file");
        assert!(!TEMPLATE.lines().any(|text| text.starts_with(key)), "{key}: nothing is written until the person picks");
    }
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# check_updates") < at("# download_updates") && at("# download_updates") < at("# update_channel"), "they stand with the look, in that order");
    assert!(Config::parse(TEMPLATE).unwrap().downloads(), "the template's lines are comments: the defaults stand");
}

// MENDED to the new fact (his b6167): the switch of the download is gone, and the pick of the choice `Update automatically` writes it (with the look, which every pick of it writes).
#[test]
fn the_picks_of_the_settings_write_their_key_once_and_it_is_read_back() {
    let download = |on| Pick::UpdateAutomation { check: true, download: Some(on), install: None };
    for start in [TEMPLATE, ""] {
        for on in [false, true] {
            let text = apply(start, &download(on).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().download_updates(), on, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("download_updates = ")).count(), 1, "{text}");
            let again = apply(&text, &download(!on).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().download_updates(), !on, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("download_updates = ")).count(), 1, "{again}");
        }
        for channel in [UpdateChannel::Preview, UpdateChannel::Stable] {
            let text = apply(start, &Pick::UpdateChannel(channel).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().update_channel(), channel, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("update_channel = ")).count(), 1, "{text}");
        }
        // The two keys do not touch the look's own key or each other.
        let both = apply(&apply(start, &download(false).changes()).unwrap(), &Pick::UpdateChannel(UpdateChannel::Preview).changes()).unwrap();
        let config = Config::parse(&both).unwrap();
        assert!(config.check_updates() && !config.download_updates() && config.update_channel() == UpdateChannel::Preview, "{both}");
    }
}
