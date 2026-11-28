//! What the one search says of a session, which is what the Sessions panel keeps of it (the third audit's F3-1): the name the person gave
//! it, `Archived` where the row says how long ago, after the sessions that are not put away; and a session opened from the search is
//! taken out of the archive, as one opened from the panel is.

use super::session_archive_tests::{key, mark_of, panel, past};
use super::*;
use crate::workspace::goto::{self, Given, Heard};
use gpui_kit::TestAppContext;

fn heard_of(list: &[sessions::Past]) -> Vec<Heard> {
    list.iter().map(|past| Heard { past: past.clone(), root: std::path::PathBuf::from("/work/project") }).collect()
}

#[test]
fn the_search_calls_a_session_by_its_name_and_says_archived_where_it_says_how_long_ago_and_lists_it_after_the_rest() {
    let list = vec![past("rows-away", "Tune the build", 10), past("rows-listed", "Fix the loader", 60), past("rows-named", "Write the changelog", 120)];
    let given = |past: &sessions::Past| match past.id.as_str() {
        "rows-away" => Given { name: None, archived: true, note: None },
        "rows-named" => Given { name: Some("Release notes".to_string()), archived: false, note: None },
        _ => Given::default(),
    };
    let entries = goto::session_entries_of(&heard_of(&list), given, crate::projects::name_of, SystemTime::now());
    let titles: Vec<&str> = entries.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["Fix the loader", "Release notes", "Tune the build"], "the name the person gave, and the archived one last though it is the newest");
    let detail = |at: usize| entries[at].detail.clone().unwrap_or_default();
    assert!(detail(2).ends_with(goto::ARCHIVED_SAID), "the archived session says so where the others say how long ago: {}", detail(2));
    assert!(!detail(2).contains(" ago"), "and does not say how long ago besides: {}", detail(2));
    assert!(detail(0).ends_with(" ago") && !detail(0).contains(goto::ARCHIVED_SAID), "a session that is not put away says how long ago: {}", detail(0));
}

#[gpui_kit::test]
fn the_search_reads_the_marks_of_the_panel_and_opening_a_session_from_it_takes_it_out_of_the_archive(cx: &mut TestAppContext) {
    let list = vec![past("search-away", "Tune the build", 10), past("search-listed", "Fix the loader", 60), past("search-named", "Write the changelog", 120)];
    let (_guard, _handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.mark_session(&key(&list[0]), session_marks::Edit::Archive(true), cx);
            ws.mark_session(&key(&list[2]), session_marks::Edit::Name(Some("Release notes".to_string())), cx);
            ws.goto.set_test_heard(heard_of(&list));
        })
    });
    let entries = cx.update(|cx| view.read(cx).session_entries(cx));
    let titles: Vec<&str> = entries.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["Fix the loader", "Release notes", "Tune the build"], "the name that the panel was given, and the archived session after the others");
    assert!(entries[2].detail.as_deref().is_some_and(|detail| detail.ends_with(goto::ARCHIVED_SAID)), "{:?}", entries[2].detail);
    assert!(entries[1].detail.as_deref().is_some_and(|detail| !detail.contains(goto::ARCHIVED_SAID)), "{:?}", entries[1].detail);

    // Opened from the search, the session that was put away is taken up (the rest of what `resume_found` does opens a tab and needs a
    // folder): it is out of the archive, and a session that has a name goes back to its tab with it.
    cx.update(|cx| view.update(cx, |ws, cx| ws.found_is_open(&list[0], false, cx)));
    assert!(mark_of(cx, &view, &list[0]).is_none_or(|mark| !mark.hidden), "a session opened from the search is no longer archived");
    cx.update(|cx| view.update(cx, |ws, cx| ws.found_is_open(&list[2], false, cx)));
    let tab_name = cx.update(|cx| view.read(cx).tabs.get(view.read(cx).active).and_then(|tab| tab.name.clone()));
    assert_eq!(tab_name.as_deref(), Some("Release notes"), "the name the person gave goes back to the tab with the session");
}
