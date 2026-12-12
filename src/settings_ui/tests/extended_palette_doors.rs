//! The row of the extended palette and the palette (b3499): what a person types to find the extended palette lists `Enable extended palette` first, and no line that only opens
//! Settings stands before it.

use crate::settings_ui::rows;

/// A row that a switch names in the words of its own title has no door of its own, so the palette's command written by hand is the line for it (`rows::covered_by_a_switch`). The
/// two switches were named "for dark themes" and "for light themes" against the titles "in dark themes" and "in light themes": the doors stood in the palette, the dark one before
/// `Enable extended palette`, and Return on it opened Settings in place of turning the table on (found by `schemes_swipe_walk_gui` in a window, 2026-11-24).
#[test]
fn the_rows_of_the_extended_palette_have_no_door_that_would_stand_before_the_command() {
    // MENDED to the new fact: the two rows are one row now, `Extended palette`, on the Appearance page (they were two rows, one in the card of each mode's strip), so the table lists that one.
    // A title is the row's when it begins with `extended` and ends with `palette`, and not when it holds the two words side by side.
    let is_one_of_them = |title: &str| {
        let title = title.to_lowercase();
        title.starts_with("extended ") && title.ends_with(" palette")
    };
    let titles: Vec<&str> = rows::doors().iter().map(|door| door.title).filter(|title| is_one_of_them(title)).collect();
    assert_eq!(titles, ["Extended palette"], "the row is in the table of doors");
    assert!(rows::doors().iter().filter(|door| is_one_of_them(door.title)).all(|door| door.page == crate::settings_ui::Page::Appearance), "and the table puts it on the page that draws it");
    let listed: Vec<&str> = rows::listed().iter().map(|door| door.title).collect();
    for title in titles {
        assert!(!listed.contains(&title), "{title}: a switch is the door to the row already, so the palette lists no second line for it");
    }
}
