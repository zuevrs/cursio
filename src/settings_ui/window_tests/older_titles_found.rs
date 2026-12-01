//! The older titles of the rows that were joined (his A1163d) still bring up the row that took their place: a person who remembers `Weight`, `Hide calls` or `Window log`, and a script that typed one
//! of them, finds ONE row. Each older title is typed whole, as it stood on its page. The words of the search are the row's own (`searchable_of`), so this is the test of the promise that the older
//! words stay.

use super::*;

/// The older title and the title of the row that took its place.
const OLDER: &[(&str, &str)] = &[
    ("Reduce motion", "Animation style"),
    ("Weight", "Stroke weight"),
    ("Thicker text", "Stroke weight"),
    ("Thinner text", "Stroke weight"),
    ("Force bold and italic styles", "Bold and italic"),
    ("Density", "Compact layout"),
    ("Pane style", "Compact layout"),
    ("Bar when the list is away", "Tab list"),
    ("Show thinking", "What a Thread shows"),
    ("Calls in a Thread", "What a Thread shows"),
    ("Hide calls", "What a Thread shows"),
    ("Window log", "Logs"),
    ("New scheme", "Scheme editor"),
    ("Tell it where it is", "Tell it where it is, in the note"),
    ("Tell the agent where it runs", "Tell a Thread\u{2019}s agent where it runs"),
];

/// The title of a hit (`page/title`) without its page.
fn title_of(hit: &str) -> &str {
    hit.split_once('/').map_or(hit, |(_, title)| title)
}

#[gpui_kit::test]
fn every_older_title_of_a_joined_row_finds_the_row_that_took_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut lost = Vec::new();
    for (older, now) in OLDER {
        let hits = super::agent_list::found(cx, handle, &view, older);
        if !hits.iter().any(|hit| title_of(hit) == *now) {
            lost.push(format!("{older:?} should find {now:?}: {hits:?}"));
        }
    }
    assert!(lost.is_empty(), "an older title that finds nothing of the row that took its place:\n{}", lost.join("\n"));
}
