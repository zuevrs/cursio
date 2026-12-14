//! The forms of the settings are ONE kit (`form.rs`): a line that a person types is a `field_row` (its name, one hint, and the well under them), and what is done with it is a word
//! inside the well. The rule is about how the pages are put together and not about how they look, so it is read from the sources: the older ways to draw a form are gone, and a well
//! is drawn by hand only where it is not the line of a form.

use std::path::Path;

/// The text of a source file up to its test module, if it has one: a `#[cfg(test)]` on a field, a literal or the line that names a file of tests is not the start of the tests.
fn live_text(text: &str) -> String {
    text.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or_default().to_string()
}

/// The sources of the settings without their tests, each with its path under `src/` and its text up to the first test module.
fn settings_sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, found: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).expect("a folder of the sources").map(|entry| entry.expect("an entry of the folder").path()).collect();
        entries.sort();
        for path in entries {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
            if path.is_dir() {
                if !matches!(name.as_str(), "tests" | "window_tests") {
                    walk(&path, root, found);
                }
            } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
                let relative = path.strip_prefix(root).expect("a file under the sources").to_string_lossy().replace('\\', "/");
                let text = std::fs::read_to_string(&path).expect("a source file");
                found.push((relative, live_text(&text)));
            }
        }
    }
    let root = crate::testkit::tree::root().join("src");
    let mut found = vec![("settings_ui.rs".to_string(), live_text(&std::fs::read_to_string(root.join("settings_ui.rs")).expect("the settings source")))];
    walk(&root.join("settings_ui"), &root, &mut found);
    found
}

/// The files that draw a well by hand, and why each is not the line of a form of a page: the kit itself, the lines that search or filter, the well that records a key, and the one text
/// setting of a plugin, which has no `Use` (Return keeps it). A file that is mended goes out of the list, and a new one is a decision.
const WELLS_BY_HAND: &[(&str, &str)] = &[
    ("settings_ui/form.rs", "the kit"),
    ("settings_ui.rs", "the search of the window"),
    ("settings_ui/customize/strip.rs", "the search of the sheet"),
    ("settings_ui/own_themes.rs", "the filter of the list of themes"),
    ("settings_ui/keyboard_page.rs", "the well that records a key"),
    ("settings_ui/plugins_page.rs", "the text setting of a plugin"),
];

#[test]
fn the_older_ways_to_draw_a_form_are_gone_and_no_page_goes_round_the_kit() {
    let sources = settings_sources();
    assert!(sources.len() > 50, "the sources of the settings were found: {}", sources.len());
    for (path, text) in &sources {
        for gone in ["calm_field(", "field_control_of(", "FIELD_WIDTH"] {
            assert!(!text.contains(gone), "{path} still draws a form the way that `{gone}` did: a typed line is a `field_row` of the kit (`form.rs`)");
        }
    }
    let by_hand: Vec<&str> = sources.iter().filter(|(_, text)| text.contains("controls::field_well(")).map(|(path, _)| path.as_str()).collect();
    let listed: Vec<&str> = WELLS_BY_HAND.iter().map(|(path, _)| *path).collect();
    for path in &by_hand {
        assert!(listed.contains(path), "{path} draws a well by hand: a line to type is `form_well` inside a `field_row`, or the file is listed here with the reason that it is not a form");
    }
    for path in &listed {
        assert!(by_hand.contains(path), "{path} is listed as a file that draws a well by hand and does not: it is mended, so it goes out of the list");
    }
}

#[test]
fn the_row_that_holds_a_field_is_made_only_by_the_kit() {
    // A row that asks for the room of a field is a `RowFit::Field` row, and only `field_row` makes one: a page that sets it itself has its own well and its own width again.
    let sources = settings_sources();
    for (path, text) in &sources {
        let made = text.matches("RowFit::Field").count();
        let allowed = match path.as_str() {
            "settings_ui/form.rs" => made <= 2,
            "settings_ui/calm.rs" | "settings_ui.rs" => true,
            _ => made == 0,
        };
        assert!(allowed, "{path} names `RowFit::Field` {made} times: a row with a field is made by `field_row` of the kit");
    }
}
