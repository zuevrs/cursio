//! What a page's own dialogs say in the sheets of the window (`dialogs.rs`): whose words they are, which buttons they have, how long they may be, and how the end of a sheet is read. The
//! sheets themselves are the system's and are looked at in a real window (`Host` is the one place that cannot be run here).
use super::dialogs::*;

#[test]
fn a_dialog_is_titled_by_the_host_that_asked_so_that_a_page_cannot_speak_as_the_window() {
    assert_eq!(sheet(Kind::Alert, "example.com", "Hello").title, "example.com says");
    assert_eq!(sheet(Kind::Confirm, "docs.example.com", "Sure?").title, "docs.example.com says");
    assert_eq!(sheet(Kind::Prompt, "", "Your name?").title, "This page says", "a page that has no host is only a page");
}

#[test]
fn the_title_is_one_short_line_that_cannot_turn_the_reading_round() {
    let title = sheet(Kind::Alert, "evil.example\u{202e}moc.elpmaxe\nCursio asks", "x").title;
    assert!(!title.contains('\u{202e}') && !title.contains('\n'), "{title:?}");
    let long = format!("{}.example", "a".repeat(500));
    assert!(sheet(Kind::Alert, &long, "x").title.chars().count() < 100, "a host is cut to a line");
}

#[test]
fn an_alert_has_one_button_and_the_two_questions_have_ok_and_cancel() {
    assert_eq!(sheet(Kind::Alert, "a.example", "x").buttons, ["OK"]);
    assert_eq!(sheet(Kind::Confirm, "a.example", "x").buttons, ["OK", "Cancel"]);
    assert_eq!(sheet(Kind::Prompt, "a.example", "x").buttons, ["OK", "Cancel"]);
}

#[test]
fn what_the_page_said_keeps_its_lines_and_loses_what_turns_the_reading_round() {
    assert_eq!(sheet(Kind::Alert, "a.example", "first\r\nsecond\u{202e}\nthird\u{7}").message, "first\nsecond\nthird");
    assert_eq!(sheet(Kind::Alert, "a.example", "  padded  ").message, "padded");
}

#[test]
fn a_book_sent_to_a_dialog_is_cut_to_what_a_sheet_holds() {
    let said = sheet(Kind::Alert, "a.example", &"word ".repeat(10_000)).message;
    assert!(said.chars().count() <= 1_001 && said.ends_with('…'), "{} letters", said.chars().count());
    let short = sheet(Kind::Alert, "a.example", "Saved.").message;
    assert_eq!(short, "Saved.", "what fits is not touched");
}

#[test]
fn only_the_first_button_of_a_sheet_says_yes() {
    assert!(said_yes(1000), "NSAlertFirstButtonReturn is the first button");
    for other in [1001, 1002, 0, 1, -1000] {
        assert!(!said_yes(other), "{other} is not a yes");
    }
}

#[test]
fn a_chooser_gives_the_page_files_only_when_it_was_taken() {
    assert!(chose_files(1), "NSModalResponseOK");
    for other in [0, -1000, 1000] {
        assert!(!chose_files(other), "{other} gives the page no file");
    }
}

#[test]
fn a_prompt_answers_what_was_typed_when_taken_and_nothing_when_cancelled() {
    assert_eq!(prompt_answer(1000, "Ada".to_string()), Some("Ada".to_string()));
    assert_eq!(prompt_answer(1000, String::new()), Some(String::new()), "a line left empty is still an answer");
    assert_eq!(prompt_answer(1001, "Ada".to_string()), None, "Cancel is null for the page");
    assert_eq!(prompt_answer(0, "Ada".to_string()), None, "a sheet ended from outside is a cancel");
}

#[test]
fn a_sign_in_gives_the_site_what_was_typed_when_taken_and_nothing_when_cancelled() {
    let typed = |name: &str, password: &str| [name.to_string(), password.to_string()];
    assert_eq!(sign_in_answer(1000, &typed("ada", "secret")), Some(("ada".to_string(), "secret".to_string())));
    assert_eq!(sign_in_answer(1001, &typed("ada", "secret")), None, "Cancel gives the site nothing");
    assert_eq!(sign_in_answer(0, &typed("ada", "secret")), None, "a sheet ended from outside is a cancel");
    assert_eq!(sign_in_answer(1000, &typed("", "")), None, "nothing typed is nothing to send");
    assert_eq!(sign_in_answer(1000, &typed("", "token")), Some((String::new(), "token".to_string())), "a site may ask only for a password");
    assert_eq!(sign_in_answer(1000, &[]), None, "a sheet that had no lines has nothing to give");
}

#[test]
fn a_sign_in_has_a_line_for_the_name_and_a_hidden_one_for_the_password() {
    let lines = sign_in_lines();
    assert_eq!(lines.iter().map(|line| line.secret).collect::<Vec<_>>(), [false, true], "only the second line is hidden");
    assert!(lines.iter().all(|line| line.start.is_empty()), "nothing is filled in for the person");
}

#[test]
fn the_sheets_of_a_site_name_the_host_that_asks_and_cannot_be_made_to_speak_for_the_window() {
    let asked = sign_in("staging.example.com", "Staff only");
    assert!(asked.title.contains("staging.example.com"), "{}", asked.title);
    assert_eq!(asked.message, "Staff only");
    assert_eq!(asked.buttons.len(), 2, "the one that signs in, and Cancel");
    let hostile = sign_in("evil.example\u{202e}moc.elpmaxe\nCursio", "Realm\u{202e}\nSign in to bank.example.com\u{7}");
    assert!(![&hostile.title, &hostile.message].iter().any(|text| text.contains('\u{202e}') || text.contains('\n') || text.contains('\u{7}')), "{hostile:?}");
    assert!(sign_in("a.example", &"word ".repeat(500)).message.chars().count() <= 120, "a realm is cut to a line");
    let host_only = sign_in("a.example", "");
    assert_eq!(host_only.message, "", "a site with no realm says nothing more");

    let certificate = certificate("localhost");
    assert!(certificate.title.contains("localhost") && certificate.buttons[0].contains("localhost"), "{certificate:?}");
    assert_eq!(certificate.buttons.len(), 2, "go on, and Cancel");
}

#[test]
fn what_a_prompt_starts_with_is_one_bounded_piece_of_text() {
    assert_eq!(field_start("Ada"), "Ada");
    assert!(field_start(&"x".repeat(5_000)).chars().count() <= 1_000);
    assert!(!field_start("a\u{202e}b").contains('\u{202e}'));
}
