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
    // Mended to the new fact (`hung.rs`): a row of the list at the side is drawn only while the tabs stand in a list, and the row of a strip only while they stand in a strip, so the older title is
    // typed in a window of each kind and finds its row in the one that draws it.
    let mut found = vec![false; rows::RENAMED.len()];
    for config in [Config::default(), Config::parse("tabs = \"vertical\"\n").expect("a config with the tabs at the side")] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        for (at, (older, now)) in rows::RENAMED.iter().enumerate() {
            let hits = super::agent_list::found(cx, handle, &view, older);
            found[at] |= hits.iter().any(|hit| title_of(hit) == *now);
        }
    }
    let lost: Vec<String> = rows::RENAMED.iter().zip(&found).filter(|(_, found)| !**found).map(|((older, now), _)| format!("{older:?} should find {now:?}")).collect();
    assert!(lost.is_empty(), "an older title that finds nothing of the row that took its place:\n{}", lost.join("\n"));
}
