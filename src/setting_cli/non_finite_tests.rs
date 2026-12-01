//! A number that is not a number (`nan`) or has no end (`inf`), put in any key of the template: the reader reads what the file says, and what the window works with has none of them
//! (a font size of `nan` was a window of cells one pixel wide), whichever key it was put in. Five keys keep the number as it was said and the window asks for it through a function that
//! holds it to its range (`read_by_the_window`); a key that is not one of the five and keeps one is a leak, which the test says by its name.

use super::*;

/// The words of a config as `Debug` says them, taken apart: a `NaN`, an `inf` or a `-inf` is a word of its own.
fn non_finite_in(shown: &str) -> Vec<String> {
    shown
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '-' || letter == '.' || letter == '_'))
        .filter(|word| matches!(*word, "NaN" | "inf" | "-inf"))
        .map(str::to_string)
        .collect()
}

/// The keys that keep a number without an end as it was said, with the numbers that the window reads for them: each is held to its range, and a number that is none is the usual one.
/// None for every other key.
fn read_by_the_window(table: &str, key: &str, config: &Config) -> Option<Vec<f32>> {
    Some(match (table, key) {
        ("terminal", "padding" | "padding_x" | "padding_y") => vec![config.terminal.room_x(), config.terminal.room_y()],
        ("", "fade_amount") => vec![crate::config::fade_amount_of(config.fade_amount)],
        ("", "focus_border_opacity") => vec![crate::config::line_opacity_of(config.focus_border_opacity)],
        _ => return None,
    })
}

#[test]
fn a_number_without_an_end_put_in_any_key_does_not_reach_what_the_window_works_with() {
    assert_eq!(non_finite_in(&format!("{:?}", Config::default())), Vec::<String>::new(), "the config that has no file holds none");
    let (mut leaks, mut kept) = (Vec::<String>::new(), Vec::<String>::new());
    for entry in entries() {
        for value in ["nan", "+nan", "inf", "-inf"] {
            let text = if entry.table.is_empty() { format!("{} = {value}\n", entry.key) } else { format!("[{}]\n{} = {value}\n", entry.table, entry.key) };
            let Ok((config, _)) = Config::parse_keeping_the_good_keys(&text) else { continue };
            let found = non_finite_in(&format!("{config:?}"));
            if found.is_empty() {
                continue;
            }
            match read_by_the_window(entry.table, entry.key, &config) {
                Some(numbers) if numbers.iter().all(|number| number.is_finite()) => kept.push(entry.id()),
                _ => leaks.push(format!("{} = {value}: {}", entry.id(), found.join(" "))),
            }
        }
    }
    assert!(leaks.is_empty(), "keys that hand a number without an end on:\n{}", leaks.join("\n"));
    kept.sort();
    kept.dedup();
    assert!(!kept.is_empty(), "no key keeps a number without an end now: `read_by_the_window` has nothing to say, take it out");
}
