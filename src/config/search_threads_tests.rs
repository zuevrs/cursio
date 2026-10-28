//! The key `search_threads_mb`: how many megabytes the index of the words said in the Threads may take, `0` for off. Left out it is the
//! size that `session_index` gives, and a default is never written out.

use super::*;

#[test]
fn the_words_are_searched_at_the_default_size_unless_the_file_says_another_number() {
    assert_eq!(Config::default().search_threads_mb(), crate::session_index::DEFAULT_MB);
    assert_eq!(Config::default().search_threads_mb, None, "a default is not written out");
    assert!(Config::default().search_threads());
    assert_eq!(Config::parse("").unwrap().search_threads_mb(), crate::session_index::DEFAULT_MB);
    assert_eq!(Config::parse("search_threads_mb = 200").unwrap().search_threads_mb(), 200);
    assert!(Config::parse("search_threads_mb = 200").unwrap().search_threads());
}

#[test]
fn zero_is_off_and_what_is_not_a_whole_number_of_megabytes_is_refused() {
    let off = Config::parse("search_threads_mb = 0").unwrap();
    assert_eq!((off.search_threads_mb(), off.search_threads()), (0, false));
    assert_eq!(crate::session_index::limit_of(off.search_threads_mb()), None, "off builds no index");
    assert!(Config::parse("search_threads_mb = -1").is_err());
    assert!(Config::parse("search_threads_mb = 1.5").is_err());
    assert!(Config::parse("search_threads_mb = true").is_err());
    assert!(Config::parse("search_threads_mb = \"64\"").is_err());
}

#[test]
fn the_template_says_the_key_at_its_default_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# search_threads_mb")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().search_threads_mb, Some(crate::session_index::DEFAULT_MB));
    assert!(Config::parse(TEMPLATE).unwrap().search_threads(), "the template's line is a comment: nothing is written until it is changed");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("search_threads_mb")));
}

#[test]
fn the_template_says_where_the_index_is_and_that_it_stays_on_this_mac() {
    let said: String = TEMPLATE.lines().skip_while(|line| !line.contains("finds a message by the words")).take(8).collect::<Vec<_>>().join("\n");
    for word in [crate::session_index::FILE, "never leaves this Mac", "0600", "0 builds no index"] {
        assert!(said.contains(word), "{word}: {said}");
    }
}

#[test]
fn the_switch_of_settings_writes_zero_for_off_and_the_default_size_for_on_and_it_is_read_back() {
    use crate::config_edit::{Pick, apply};
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let off = apply(start, &Pick::SearchThreads(false).changes()).unwrap();
        let read = Config::parse(&off).unwrap();
        assert_eq!((read.search_threads_mb, read.search_threads()), (Some(0), false), "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("search_threads_mb = ")).count(), 1, "{off}");
        let on = apply(&off, &Pick::SearchThreads(true).changes()).unwrap();
        let read = Config::parse(&on).unwrap();
        assert_eq!((read.search_threads_mb(), read.search_threads()), (crate::session_index::DEFAULT_MB, true), "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("search_threads_mb = ")).count(), 1, "{on}");
    }
}
