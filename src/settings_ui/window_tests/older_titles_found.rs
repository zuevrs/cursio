//! The older titles of the rows that were joined (his A1163d) still bring up the row that took their place: a person who remembers `Weight`, `Hide calls` or `Window log`, and a script that typed one
//! of them, finds ONE row. Each older title is typed whole, as it stood on its page. The words of the search are the row's own (`searchable_of`), so this is the test of the promise that the older
//! words stay. The table of the older titles is `rows::RENAMED`, which the palette's own test reads as well.

use super::*;

/// The title of a hit (`page/title`) without its page.
fn title_of(hit: &str) -> &str {
    hit.split_once('/').map_or(hit, |(_, title)| title)
}

#[gpui_kit::test]
fn every_older_title_of_a_joined_row_finds_the_row_that_took_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let mut lost = Vec::new();
    for (older, now) in rows::RENAMED {
        let hits = super::agent_list::found(cx, handle, &view, older);
        if !hits.iter().any(|hit| title_of(hit) == *now) {
            lost.push(format!("{older:?} should find {now:?}: {hits:?}"));
        }
    }
    assert!(lost.is_empty(), "an older title that finds nothing of the row that took its place:\n{}", lost.join("\n"));
}
