//! The words of the rows that the `+` offers for a window (b2604, d): what each says is decided here, apart from the list that draws them.

use super::*;

fn window(app: &str, title: &str) -> Seen {
    Seen { id: 7, pid: 4101, app: app.to_string(), title: title.to_string(), layer: 0, alpha: 1.0, x: 0.0, y: 0.0, width: 640.0, height: 480.0 }
}

#[test]
fn the_first_row_names_the_app_of_the_window_behind_cursio_and_a_row_of_the_list_names_the_app_and_the_title() {
    assert_eq!(attach_words(&window("Notes", "Shopping list")), "Attach Notes");
    assert_eq!(choice_words(&window("Safari", "Cursio docs")), "Safari \u{b7} Cursio docs");
    assert_eq!(choice_words(&window("Notes", "")), "Notes", "a window with no title is called by its app");
}

#[test]
fn a_name_that_is_a_paragraph_is_cut_to_what_a_row_holds_and_a_window_with_no_name_is_still_a_row() {
    let long = "A".repeat(200);
    let said = attach_words(&window(&long, ""));
    assert!(said.starts_with("Attach A") && said.chars().count() <= "Attach ".len() + 41 && said.ends_with('\u{2026}'), "{said}");
    let many = choice_words(&window(&long, &long));
    assert!(many.chars().count() <= 24 + 3 + 40 + 2, "{many}");
    assert_eq!(attach_words(&window("", "x")), "Attach a window", "no app to name");
    assert_eq!(choice_words(&window("", "")), "A window");
    // A title is one line, whatever the app wrote in it.
    assert_eq!(choice_words(&window("Mail", "Inbox\n\t(3)")), "Mail \u{b7} Inbox (3)");
}
