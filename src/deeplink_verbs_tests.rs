//! The two links that open the settings without naming a row (`cursio://settings` and `cursio://diagnostics`, b5156): what `deeplink::parse` makes of them, and that a link
//! that would act on the session server is none of ours. A link is written by a stranger, so the refusals are the ones that matter.

use crate::deeplink::{Link, Refusal, parse};

fn taken(url: &str) -> Link {
    match parse(url) {
        Some(Ok(link)) => link,
        other => panic!("{url:?} should be a link, and is {other:?}"),
    }
}

fn refused(url: &str) -> Refusal {
    match parse(url) {
        Some(Err(why)) => why,
        other => panic!("{url:?} should be refused, and is {other:?}"),
    }
}

#[test]
fn the_diagnostics_link_is_the_link_of_the_diagnostics_page_in_any_case_with_or_without_a_slash() {
    let page = Link::Settings("cursio://settings/diagnostics".to_string());
    assert_eq!(taken("cursio://diagnostics"), page);
    assert_eq!(taken("CURSIO://Diagnostics/"), page, "the act is read in any case and a slash at its end is fine");
    assert_eq!(taken("cursio://diagnostics?x=1#y"), page, "a field or a fragment is none of its business");
}

#[test]
fn the_link_of_the_settings_with_no_page_is_kept_as_the_whole_settings() {
    let whole = Link::Settings("cursio://settings".to_string());
    assert_eq!(taken("cursio://settings"), whole);
    assert_eq!(taken("cursio://Settings/"), whole);
}

#[test]
fn a_link_that_would_start_or_stop_the_session_server_or_name_more_than_the_page_is_refused() {
    for url in ["cursio://start", "cursio://stop", "cursio://server/stop", "cursio://diagnostics/stop", "cursio://diagnostics/extra/words", "cursio://diagnosticsx", "cursio://xdiagnostics"] {
        assert_eq!(refused(url), Refusal::Unknown, "{url:?}");
    }
    assert_eq!(refused("cursio:diagnostics"), Refusal::Malformed, "no `//` after the scheme");
    assert_eq!(refused("cursio://diagnostics?a=1&a=2"), Refusal::Malformed, "a field that comes twice makes the link unreadable, whatever the act");
}
