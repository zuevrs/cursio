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
    ("Show thinking", "Thread detail"),
    ("Calls in a Thread", "Thread detail"),
    ("Hide calls", "Thread detail"),
    ("Window log", "Logs"),
    ("New scheme", "Scheme editor"),
    // Mended to the new fact: the lines of the note are drawn only while the note is on, so a person who types the old title of one comes to the switch that holds them all.
    ("Tell it where it is", "Start note"),
    ("Tell the agent where it runs", "Thread briefing"),
    ("Tell a Thread\u{2019}s agent where it runs", "Thread briefing"),
    // The helpers are workers, and the two caps are named for them.
    ("Helpers", "Workers"),
    ("Levels down", "Worker depth"),
    ("Agents each", "Workers per agent"),
    // The rows of the Appearance page that were joined or given a shorter name (the quiet pages): each older title, typed whole, finds the row that has its words now.
    ("Activity in tabs", "Tab status"),
    ("Words on tabs", "Tab status"),
    ("Programs in Activity", "Programs in list"),
    ("Line per pane", "Busy pane lines"),
    ("Fill the strip", "Stretch tabs"),
    ("Window follows list", "Resize with list"),
    ("Tint with theme", "Tint bars"),
    ("Extended light palette", "Extended palette"),
    ("Extended dark palette", "Extended palette"),
    ("Bell", "Bell banner"),
    ("Visual bell", "Bell flash"),
    ("Exit code", "Exit code banner"),
    ("Limit resets", "Limit reset banner"),
    ("Build", "Version"),
    // The row that puts Cursio into the agents said Bring in; the palette and the first screen say Set up.
    ("Bring in agents", "Set up agents"),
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
