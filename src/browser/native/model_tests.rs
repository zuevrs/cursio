use super::model::*;
use crate::config::BrowserView;
use std::path::Path;

const FULL: Caps = Caps { composition: true, persistent_store: true };

#[test]
fn the_file_and_the_system_decide_the_view_together() {
    assert_eq!(resolve(Some(BrowserView::Native), FULL), BrowserView::Native);
    assert_eq!(resolve(Some(BrowserView::Mirror), FULL), BrowserView::Mirror);
    assert_eq!(resolve(Some(BrowserView::Native), Caps { composition: false, ..FULL }), BrowserView::Mirror, "no view between content and overlays");
    assert_eq!(resolve(Some(BrowserView::Native), Caps { persistent_store: false, ..FULL }), BrowserView::Mirror, "no login that stays");
    assert_eq!(resolve(Some(BrowserView::Native), Caps::default()), BrowserView::Mirror);
}

#[test]
fn the_zoom_is_said_as_a_percent_of_the_real_level() {
    assert_eq!(zoom_words(1.0), "Zoom 100%");
    assert_eq!(zoom_words(1.1), "Zoom 110%");
    assert_eq!(zoom_words(0.5), "Zoom 50%");
    assert_eq!(zoom_words(step_zoom(1.0, 1)), "Zoom 110%", "the level that the menu's step reaches is the one it says");
}

#[test]
fn a_file_that_says_nothing_gets_the_system_page_where_the_system_can_show_it_and_the_pictures_where_it_cannot() {
    assert_eq!(DEFAULT_VIEW, BrowserView::Native);
    assert_eq!(resolve(None, FULL), BrowserView::Native);
    assert_eq!(resolve(None, Caps::default()), BrowserView::Mirror, "a system that cannot show it keeps the pictures");
    assert_eq!(resolve(None, Caps { composition: false, ..FULL }), BrowserView::Mirror, "a build with no layers in the window keeps the pictures");
    assert_eq!(resolve(None, Caps { persistent_store: false, ..FULL }), BrowserView::Mirror, "a system with no login that stays keeps the pictures");
    assert_eq!(resolve(Some(BrowserView::Mirror), FULL), BrowserView::Mirror, "and a file can still ask for them");
}

#[test]
fn only_the_web_is_a_page_the_person_may_be_taken_to() {
    for good in [
        "https://example.com",
        "http://example.com/a?b=c#d",
        "https://localhost:8080/",
        "http://127.0.0.1:3000",
        "http://[::1]:8080/x",
        "HTTPS://EXAMPLE.COM/Path",
        "  https://example.com/  ",
    ] {
        assert!(allowed_page(good), "{good:?}");
    }
    for bad in [
        "",
        "example.com",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "blob:https://example.com/1",
        "ftp://example.com",
        "about:blank",
        "mailto:a@b.c",
        "https://",
        "https:///path",
        "https://:80/",
        "https://user@example.com/",
        "https://example.com@evil.example/",
        "https://user:pass@example.com/",
        "https://exa mple.com",
        "https://example.com/a b",
        "https://example.com/\u{0}",
        "https://exam\nple.com/",
        "https://example.com\u{7}/",
        "ht\u{0}tps://example.com",
        "https:/example.com",
    ] {
        assert!(!allowed_page(bad), "{bad:?}");
    }
}

#[test]
fn the_page_itself_goes_to_the_web_and_nowhere_else() {
    assert_eq!(navigation("https://example.com/", Place::Main), Navigation::Allow);
    assert_eq!(navigation("about:blank", Place::Main), Navigation::Allow);
    for bad in ["file:///etc/passwd", "javascript:alert(1)", "data:text/html,x", "blob:https://e.com/1", "about:srcdoc", "mailto:a@b.c", "x-apple.systempreferences:", "https://u@e.com/"] {
        assert_eq!(navigation(bad, Place::Main), Navigation::Cancel, "{bad:?}");
    }
}

#[test]
fn a_frame_may_also_have_the_documents_a_page_makes_and_none_that_run_a_script() {
    for good in ["https://example.com/", "about:blank", "about:srcdoc", "data:text/html,x", "blob:https://example.com/1"] {
        assert_eq!(navigation(good, Place::Frame), Navigation::Allow, "{good:?}");
    }
    for bad in ["javascript:alert(1)", "file:///etc/passwd", "mailto:a@b.c"] {
        assert_eq!(navigation(bad, Place::Frame), Navigation::Cancel, "{bad:?}");
    }
}

#[test]
fn a_new_window_is_a_new_tab_at_an_address_of_the_web_and_nothing_else() {
    assert_eq!(navigation("  https://example.com/x  ", Place::NewWindow), Navigation::NewTab("https://example.com/x".to_string()));
    for bad in ["about:blank", "javascript:alert(1)", "file:///etc/passwd", "data:text/html,x", ""] {
        assert_eq!(navigation(bad, Place::NewWindow), Navigation::Cancel, "{bad:?}");
    }
}

#[test]
fn zoom_goes_by_the_steps_a_browser_has_and_stops_at_the_ends() {
    assert_eq!(step_zoom(1.0, 1), 1.1);
    assert_eq!(step_zoom(1.0, -1), 0.9);
    assert_eq!(step_zoom(1.7, 5), 1.75);
    assert_eq!(step_zoom(2.3, 1), 2.5);
    assert_eq!(step_zoom(1.05, 1), 1.1, "between two steps the larger is the next one up");
    assert_eq!(step_zoom(1.05, -1), 1.0, "and the smaller is the next one down");
    assert_eq!(step_zoom(3.0, 1), 3.0);
    assert_eq!(step_zoom(0.5, -1), 0.5);
    assert_eq!(step_zoom(2.0, 0), 1.0, "a step of nothing is the actual size");
    assert_eq!(step_zoom(f64::NAN, 1), 1.1);
    assert_eq!(step_zoom(f64::INFINITY, -1), 0.9);
    let mut zoom = 0.5;
    for _ in 0..40 {
        zoom = step_zoom(zoom, 1);
    }
    assert_eq!(zoom, 3.0);
}

#[test]
fn the_menu_says_zoom_as_a_percent() {
    assert_eq!(percent(1.0), 100);
    assert_eq!(percent(1.1), 110);
    assert_eq!(percent(0.67), 67);
    assert_eq!(percent(3.0), 300);
    assert_eq!(percent(-1.0), 0);
    assert_eq!(percent(f64::NAN), 0);
}

fn chord(key: &str, secondary: bool, shift: bool) -> Chord<'_> {
    Chord { key, secondary, ctrl: false, alt: false, shift }
}

#[test]
fn a_key_with_no_command_is_typed_in_the_page() {
    for key in ["a", "l", "r", "f", "[", "=", "0", "tab", "escape", "enter", "left", "backspace", "space"] {
        assert_eq!(route(&chord(key, false, false), false), Route::Page, "{key}");
        assert_eq!(route(&chord(key, false, true), false), Route::Page, "shift {key}");
    }
}

#[test]
fn the_browsers_own_keys_are_the_browsers_where_command_is_held() {
    let mac = |key: &str| route(&chord(key, true, false), false);
    assert_eq!(mac("l"), Route::Browser(Act::Address));
    assert_eq!(mac("r"), Route::Browser(Act::Reload));
    assert_eq!(mac("["), Route::Browser(Act::Back));
    assert_eq!(mac("]"), Route::Browser(Act::Forward));
    assert_eq!(mac("f"), Route::Browser(Act::Find));
    assert_eq!(mac("."), Route::Browser(Act::ToTerminal));
    assert_eq!(mac("="), Route::Browser(Act::ZoomIn));
    assert_eq!(mac("+"), Route::Browser(Act::ZoomIn));
    assert_eq!(mac("-"), Route::Browser(Act::ZoomOut));
    assert_eq!(mac("_"), Route::Browser(Act::ZoomOut));
    assert_eq!(mac("0"), Route::Browser(Act::ZoomReset));
    assert_eq!(route(&chord("f", true, true), false), Route::Window, "Shift-Command-F is the window's (the search of the project), not a find in the page");
}

#[test]
fn shift_with_the_reload_key_is_the_hard_reload_on_a_mac_and_on_a_pc() {
    assert_eq!(route(&chord("r", true, true), false), Route::Browser(Act::HardReload));
    assert_eq!(route(&chord("r", true, true), true), Route::Browser(Act::HardReload));
    assert_eq!(route(&chord("r", true, false), false), Route::Browser(Act::Reload), "the plain key is the reload it was");
    assert_eq!(route(&chord("r", false, true), false), Route::Page, "Shift alone is typed in the page");
}

#[test]
fn a_chord_with_option_or_control_on_top_of_command_is_not_the_browsers() {
    for key in ["l", "r", "f", "=", "-", "0", "[", "."] {
        let held = |ctrl: bool, alt: bool| Chord { key, secondary: true, ctrl, alt, shift: false };
        assert_eq!(route(&held(false, true), false), Route::Window, "option {key}");
        assert_eq!(route(&held(true, false), false), Route::Window, "control {key}");
        assert!(matches!(route(&held(false, false), false), Route::Browser(_)), "plain {key} is the browser's");
    }
}

#[test]
fn editing_keys_go_on_to_the_page_so_that_copy_and_paste_work_in_it() {
    for key in ["c", "x", "v", "a", "z", "left", "right", "up", "down", "backspace", "delete"] {
        assert_eq!(route(&chord(key, true, false), false), Route::Page, "{key}");
        assert_eq!(route(&chord(key, true, true), false), Route::Page, "shift {key}");
    }
    assert_eq!(route(&chord("y", true, false), true), Route::Page, "redo is Control-Y on a PC");
    assert_eq!(route(&chord("y", true, false), false), Route::Window);
}

#[test]
fn every_other_key_with_command_is_the_windows_and_the_page_never_sees_it() {
    for key in ["t", "w", "n", "k", "p", "1", "9", "tab", "\\", ",", "d", "e", "g", "h", "j", "m", "o", "q", "s", "u", "b", "i"] {
        assert_eq!(route(&chord(key, true, false), false), Route::Window, "{key}");
    }
}

#[test]
fn on_a_pc_back_and_forward_are_not_the_brackets() {
    assert_eq!(route(&chord("[", true, false), true), Route::Window);
    assert_eq!(route(&chord("]", true, false), true), Route::Window);
    assert_eq!(route(&chord("l", true, false), true), Route::Browser(Act::Address));
}

#[test]
fn a_store_has_one_name_for_one_folder_and_another_for_another() {
    let a = store_identifier(Path::new("/Users/x/.cursio/person-web"));
    assert_eq!(a, store_identifier(Path::new("/Users/x/.cursio/person-web")), "the same folder, the same store at every start");
    assert_ne!(a, store_identifier(Path::new("/Users/x/.cursio-trial/person-web")), "a trial window shares no login");
    assert_ne!(a, store_identifier(Path::new("/Users/x/.cursio/person-web/")), "a different path is a different name; the caller gives one form");
}

#[test]
fn the_name_is_a_uuid_of_version_8_with_the_variant_of_rfc_4122() {
    for folder in ["/a", "/b/c", "/Users/someone/Library/Application Support/Cursio/person-web", ""] {
        let id = store_identifier(Path::new(folder));
        assert_eq!(id[6] >> 4, 8, "version, {folder}");
        assert_eq!(id[8] >> 6, 0b10, "variant, {folder}");
        let text = uuid_text(id);
        assert_eq!(text.len(), 36);
        for at in [8, 13, 18, 23] {
            assert_eq!(text.as_bytes()[at], b'-', "{text}");
        }
        assert!(text.chars().all(|ch| ch == '-' || ch.is_ascii_digit() || ('a'..='f').contains(&ch)), "{text}");
        assert_eq!(text.as_bytes()[14], b'8', "{text}");
        assert!(matches!(text.as_bytes()[19], b'8' | b'9' | b'a' | b'b'), "{text}");
    }
}

#[test]
fn a_uuid_is_written_in_groups_of_eight_four_four_four_and_twelve() {
    let id: [u8; 16] = std::array::from_fn(|at| at as u8);
    assert_eq!(uuid_text(id), "00010203-0405-0607-0809-0a0b0c0d0e0f");
}

#[test]
fn a_page_takes_what_it_says_of_itself_in() {
    let mut page = PageState::default();
    assert_eq!(page.zoom, 1.0);
    page.apply(Change::Url("https://a.example/".to_string()));
    page.apply(Change::Title("A".to_string()));
    page.apply(Change::Loading(true));
    page.apply(Change::History { back: true, forward: false });
    assert_eq!((page.url.as_str(), page.title.as_str(), page.loading, page.can_back, page.can_forward), ("https://a.example/", "A", true, true, false));
    page.apply(Change::Failed("the server's name could not be found".to_string()));
    assert!(!page.loading, "a page that failed is not loading");
    assert_eq!(page.failed.as_deref(), Some("the server's name could not be found"));
}

#[test]
fn a_failure_is_forgotten_when_the_page_goes_on_to_another_address_or_loads_again() {
    let mut page = PageState::default();
    page.apply(Change::Url("https://a.example/".to_string()));
    page.apply(Change::Failed("no".to_string()));
    page.apply(Change::Url("https://a.example/".to_string()));
    assert!(page.failed.is_some(), "the same address, still failed");
    page.apply(Change::Url("https://b.example/".to_string()));
    assert!(page.failed.is_none(), "another address");
    page.apply(Change::Failed("no".to_string()));
    page.apply(Change::Loading(false));
    assert!(page.failed.is_some(), "a page that stops loading does not mend");
    page.apply(Change::Loading(true));
    assert!(page.failed.is_none(), "a page that loads again has not failed yet");
}

#[test]
fn a_page_that_did_not_load_has_no_title_of_its_own_and_the_title_of_the_page_before_it_is_not_its_name() {
    let mut page = PageState::default();
    page.apply(Change::Url("https://a.example/".to_string()));
    page.apply(Change::Title("A".to_string()));
    assert_eq!(page.own_title(), "A", "a page that loaded is called what it says");
    page.apply(Change::Url("https://b.example/".to_string()));
    page.apply(Change::Failed("the connection was refused".to_string()));
    assert_eq!(page.own_title(), "", "the address that did not open is no page of A's");
    assert_eq!(page.title, "A", "what the system last said of the title is kept, as it says nothing again for a page that has the same one");
    page.apply(Change::Loading(true));
    page.apply(Change::Title("B".to_string()));
    assert_eq!(page.own_title(), "B", "a page that loads is called what it says again");
}

#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
#[test]
fn a_window_that_a_page_opened_by_itself_is_told_and_a_press_that_leaves_the_web_is_told_and_a_blank_window_and_a_tab_are_not() {
    for address in ["https://example.com/", "mailto:a@b.c", "about:blank", ""] {
        assert_eq!(window_refusal(address, false), Some(Refusal::Popup), "{address:?}: nobody asked, whatever the address");
    }
    for address in ["mailto:a@b.c", "javascript:alert(1)", "file:///etc/hosts", "https://example.com@elsewhere.test/"] {
        assert_eq!(window_refusal(address, true), Some(Refusal::Address), "{address:?}");
    }
    for address in ["https://example.com/a?b=c", "about:blank", "  about:blank  ", "", "  "] {
        assert_eq!(window_refusal(address, true), None, "{address:?}: a tab opens, or the page asked for a blank window to fill in itself");
    }
}

#[test]
fn a_page_that_was_loaded_again_is_told_of_where_it_is_the_one_in_front_and_for_no_other() {
    assert!(crash_is_told(3, Some(3)), "the page in front stopped: the foot says so");
    assert!(!crash_is_told(2, Some(3)), "a page in another tab is brought back with no word: the foot speaks of the page in view");
    assert!(!crash_is_told(3, None), "where the agent's page is in view, none of the person's is in front");
}
