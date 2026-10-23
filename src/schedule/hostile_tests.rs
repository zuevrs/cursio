//! The language of a schedule is typed by a person who writes Russian, and a glob names files that may be written in any script:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;

fn said(spec: &str) {
    if let Err(error) = Spec::parse(spec) {
        assert!(error.at <= spec.chars().count() + 1, "{spec:?}: column {}", error.at);
        let _ = (error.pointed(spec), error.to_string());
    }
}

#[test]
fn a_spec_in_any_script_is_a_spec_or_an_error_that_points_into_it() {
    hostile::each_cut(0, |text, _| said(text));
    for base in [
        "every 30m",
        "daily 09:00,17:30",
        "weekdays 18:30",
        "weekly mon,thu 10:00",
        "*/15 9-17 * * mon-fri",
        "@daily",
        "on file_changed \"src/**/*.rs\" debounce 30s",
        "on agent_done \"review/builder\"",
    ] {
        hostile::each_splice(base, said);
    }
}

#[test]
fn a_glob_and_a_path_in_any_script_are_matched_or_not_and_the_folder_of_a_glob_is_the_start_of_it() {
    hostile::each_cut(0, |text, _| {
        for glob in [text.to_string(), format!("{text}/**/*.rs"), format!("**/{text}"), format!("src/{text}*")] {
            let _ = glob_matches(&glob, text);
            let _ = glob_matches(&glob, &format!("src/{text}/a.rs"));
            assert!(glob.starts_with(glob_folder(&glob)), "{glob:?}");
        }
    });
}
