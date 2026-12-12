//! The table of `links::apps`: what a press on a link to another program does for each setting, each trusted kind and each scheme, and the list
//! of trusted kinds (`State::trusted_link_schemes`). The web is never asked about.

use super::apps::*;
use crate::config::AppLinks;

fn door_of(setting: AppLinks, trusted: &[&str], uri: &str) -> Door {
    let trusted: Vec<String> = trusted.iter().map(|scheme| scheme.to_string()).collect();
    door(setting, &trusted, uri)
}

#[test]
fn a_web_address_is_never_asked_about_whatever_is_set_or_trusted() {
    for setting in [AppLinks::Ask, AppLinks::Always, AppLinks::Never] {
        for trusted in [&[][..], &["vscode"][..]] {
            assert_eq!(door_of(setting, trusted, "https://example.com/a?b=1"), Door::Open, "{setting:?}");
            assert_eq!(door_of(setting, trusted, "HTTP://EXAMPLE.COM"), Door::Open, "{setting:?}");
            assert_eq!(door_of(setting, trusted, "  https://example.com"), Door::Open, "a marked link may have blanks before it, as `allowed` reads it");
            // An address with nothing after its scheme is not one (`links::allowed`), so it is no link whatever the setting says.
            assert_eq!(door_of(setting, trusted, "https://"), Door::Refuse, "{setting:?}");
        }
    }
}

#[test]
fn the_table_of_the_setting_by_the_trusted_kinds_by_the_scheme() {
    use AppLinks::{Always, Ask, Never};
    // The setting, the kinds that were said `Always` for, the address, and what a press does.
    let table: &[(AppLinks, &[&str], &str, Door)] = &[
        // Ask first, which is what a config that says nothing says: a program's scheme is asked about, and a trusted kind is not.
        (Ask, &[], "vscode://file/Users/me/a.rs:3:1", Door::Ask),
        (Ask, &["vscode"], "vscode://file/Users/me/a.rs:3:1", Door::Open),
        (Ask, &["slack"], "vscode://file/Users/me/a.rs:3:1", Door::Ask),
        (Ask, &["vscode", "slack"], "slack://channel?team=T1&id=C2", Door::Open),
        (Ask, &[], "mailto:me@example.com", Door::Ask),
        (Ask, &[], "ssh://host.example", Door::Ask),
        (Ask, &[], "ftp://files.example/pub", Door::Ask),
        (Ask, &["vscode"], "VSCODE://file/x", Door::Open),
        (Ask, &[], "x-apple.systempreferences:com.apple.preference.security", Door::Ask),
        // Always: every program's scheme opens, trusted or not.
        (Always, &[], "slack://channel?team=T1", Door::Open),
        (Always, &["vscode"], "mailto:me@example.com", Door::Open),
        // Never: nothing opens, and a kind that was said `Always` for does not weigh against a person who then said never.
        (Never, &[], "slack://channel?team=T1", Door::Refuse),
        (Never, &["slack"], "slack://channel?team=T1", Door::Refuse),
        (Never, &[], "mailto:me@example.com", Door::Refuse),
    ];
    for (setting, trusted, uri, want) in table {
        assert_eq!(door_of(*setting, trusted, uri), *want, "{setting:?} {trusted:?} {uri}");
    }
}

#[test]
fn some_schemes_are_never_opened_whatever_is_set_or_trusted() {
    // `javascript:`, a scheme with a `+` or a space, a drive letter, and Cursio's own marks.
    let never = [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "vbscript:msgbox(1)",
        "data:text/html,<b>x</b>",
        "cursio-mark:prompt",
        "cursio:open",
        "cursio-x://y",
        "git+ssh://host/repo",
        "x y://z",
        "c:/Windows",
        "+x://y",
        "1abc://x",
        "://nothing",
        "no scheme at all",
    ];
    let trusted = ["javascript", "vbscript", "data", "cursio-mark", "cursio", "git+ssh", "x y", "c", "1abc", ""];
    for uri in never {
        for setting in [AppLinks::Ask, AppLinks::Always, AppLinks::Never] {
            assert_eq!(door_of(setting, &trusted, uri), Door::Refuse, "{setting:?} {uri}");
        }
        assert!(!is_link(uri), "{uri} is no link to a program");
        assert_eq!(scheme_of(uri), None, "{uri} has no scheme to name");
    }
}

#[test]
fn an_address_that_could_make_the_sheet_say_something_else_is_refused() {
    let long = format!("slack://{}", "a".repeat(LONGEST));
    for uri in ["slack://x\ny", "slack://x\u{1b}[2Jy", "slack://safe\u{202e}evil", "slack://zero\u{200b}width", "slack://\u{feff}x", long.as_str()] {
        assert_eq!(door_of(AppLinks::Always, &[], uri), Door::Refuse, "{uri:?}");
        assert!(!is_link(uri), "{uri:?}");
    }
    assert_eq!(door_of(AppLinks::Ask, &[], &format!("slack://{}", "a".repeat(LONGEST - 8))), Door::Ask, "the longest that is let through");
    // Spaces in the path are the program's own business: the system finds no program for the address, and the sheet shows them as they are.
    assert_eq!(door_of(AppLinks::Ask, &[], "vscode://file/Users/me/My Project/a.rs"), Door::Ask);
}

#[test]
fn the_scheme_is_what_stands_before_the_first_colon_in_lower_case() {
    assert_eq!(scheme_of("vscode://file/x").as_deref(), Some("vscode"));
    assert_eq!(scheme_of("MailTo:me@example.com").as_deref(), Some("mailto"));
    assert_eq!(scheme_of("x-apple.systempreferences:a").as_deref(), Some("x-apple.systempreferences"));
    assert_eq!(scheme_of("  slack://x").as_deref(), Some("slack"));
    for web_or_file in ["https://example.com", "http://example.com", "file:///etc/hosts"] {
        assert_eq!(scheme_of(web_or_file), None, "{web_or_file} is not a link to a program");
    }
    assert!(is_link("vscode://file/x") && is_link("mailto:a@b.c") && !is_link("https://example.com"));
}

#[test]
fn the_sheet_shows_a_long_address_cut_whole_and_a_short_one_as_it_is() {
    assert_eq!(shown("slack://channel?team=T1"), "slack://channel?team=T1");
    assert_eq!(shown("  slack://x  "), "slack://x");
    let long = format!("vscode://file/{}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(80));
    let cut = shown(&long);
    assert!(cut.ends_with('\u{2026}') && cut.chars().count() <= 121, "{cut}");
    assert!(cut.trim_end_matches('\u{2026}').ends_with('\u{1f467}'), "a family of emoji is never cut in the middle: {cut}");
}

#[test]
fn the_list_of_trusted_kinds_keeps_each_once_in_the_order_it_was_said_and_refuses_what_may_not_be_trusted() {
    reset();
    assert!(trusted().is_empty());
    assert!(trust("VSCode") && trust("slack"), "a kind is kept in lower case");
    assert!(!trust("vscode"), "once each");
    assert_eq!(trusted(), ["vscode", "slack"]);
    assert!(is_trusted("SLACK"));
    for refused in ["javascript", "vbscript", "data", "http", "https", "file", "cursio-mark", "cursio", "git+ssh", "x y", "", "c"] {
        assert!(!trust(refused), "{refused:?} may not be trusted");
    }
    assert_eq!(trusted(), ["vscode", "slack"]);
    assert!(forget("Slack"), "the row's Remove");
    assert!(!forget("slack"), "a kind that is gone is not removed twice");
    assert_eq!(trusted(), ["vscode"]);
    assert_eq!(door_of(AppLinks::Ask, &trusted().iter().map(String::as_str).collect::<Vec<_>>(), "slack://x"), Door::Ask, "and it asks again");
}

#[test]
fn a_saved_list_is_taken_once_by_the_first_window_and_only_what_is_fit() {
    reset();
    let saved: Vec<String> = ["vscode", "VSCODE", "javascript", "git+ssh", "slack", "  ", "http"].iter().map(|scheme| scheme.to_string()).collect();
    restore(&saved);
    assert_eq!(trusted(), ["vscode", "slack"], "once each, and none that may not be trusted");
    // A second window carries a list that was saved before a kind was removed: it must not bring the kind back.
    assert!(forget("slack"));
    restore(&["slack".to_string(), "vscode".to_string(), "ssh".to_string()]);
    assert_eq!(trusted(), ["vscode"]);
    // What is trusted after that is kept, and the list is what a window then saves.
    assert!(trust("ssh"));
    assert_eq!(trusted(), ["vscode", "ssh"]);
}

#[test]
fn the_list_of_trusted_kinds_has_a_least_of_room_a_person_will_not_reach() {
    reset();
    let saved: Vec<String> = (0..200).map(|number| format!("kind{number}")).collect();
    restore(&saved);
    assert_eq!(trusted().len(), 64);
    assert!(!trust("one-more"), "a list that is full takes no more");
}

#[test]
fn forgetting_all_empties_the_list_so_that_every_kind_asks_again_and_says_whether_there_was_any() {
    reset();
    assert!(!forget_all(), "an empty list has nothing to forget");
    assert!(trust("vscode") && trust("slack"));
    assert!(forget_all());
    assert!(trusted().is_empty());
    assert_eq!(door_of(AppLinks::Ask, &[], "slack://x"), Door::Ask, "and it asks again");
    assert!(!forget_all(), "once");
    assert!(trust("vscode"), "a kind can be trusted again after that");
}
