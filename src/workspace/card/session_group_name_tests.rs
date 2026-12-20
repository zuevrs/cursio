//! The head of a group of a project in the Sessions says what the file gives the project (`name` and `logo` of `[projects."folder"]`, what Settings, Projects writes), the way the chip of the strip
//! and the palette do (`project_name_tests`), and the folder's name where the file gives none. The words are put over the memo of the card at each draw, so a name changed in Settings is the one drawn.
//! The folder that Cursio made for an assistant that works in no Project is called by what the assistant is called now, in the heads, the rows and the search, whatever the last part of the folder says.

use super::session_archive_tests::{ROOT, described, line_of, panel, past, settle};
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::sheet::settle_home;
use crate::assistants::store::Store;
use crate::testkit::assistants::{personal, place, store_at};
use crate::workspace::assistants_tests::changed;
use crate::workspace::goto::Heard;
use crate::workspace::popover_kit::click;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The funnel opened, and one of its lines pressed.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &str) {
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", line);
    settle(cx, handle);
}

/// A config that looks for repositories in a folder of the test's own (the scan of the window would otherwise read the folders of the computer the test runs on), and says `about` of the folder `ROOT`.
fn config_of(about: &str) -> crate::config::Config {
    let roots = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).display().to_string();
    let text = if about.is_empty() { format!("project_roots = ['{roots}']\n") } else { format!("project_roots = ['{roots}']\n[projects.'{ROOT}']\n{about}") };
    crate::config::Config::parse(&text).expect("a config")
}

/// The lines of the groups in the harness's words.
fn groups_in(out: &str) -> Vec<&str> {
    out.lines().filter(|line| line.starts_with("sessions group ")).collect()
}

#[gpui_kit::test]
fn the_head_of_a_group_of_a_project_says_the_name_and_the_logo_the_file_gives_it(cx: &mut TestAppContext) {
    let other = format!("{ROOT}-other");
    let list = vec![
        past("group-name-1", "Fix the loader", 10),
        sessions::Past { cwd: PathBuf::from(&other), ..past("group-name-2", "Write the changelog", 20) },
        past("group-name-3", "Add the cache", 30),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    choose(cx, handle, "session-group-by-project");

    // Nothing was given: each head says the name of its folder, as it did.
    let out = described(cx, &view);
    let heads = groups_in(&out);
    assert_eq!(heads.len(), 2, "one head for each project: {out}");
    assert!(heads[0].ends_with("\"sessions-archive-on-hover\" 2 rows, open"), "{out}");
    assert!(heads[1].ends_with("\"sessions-archive-on-hover-other\" 1 rows, open"), "{out}");

    // A name and a logo were given to one of them: its head says both, the other's says its folder, and the folder's name of the first is nowhere.
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&config_of("name = \"Daily pages\"\nlogo = \"\u{1f680}\"\n"), cx)));
    let out = described(cx, &view);
    let heads = groups_in(&out);
    assert_eq!(heads.len(), 2, "{out}");
    assert!(heads[0].ends_with("\"\u{1f680} Daily pages\" 2 rows, open"), "the head of a project that was given a name and a logo says them: {out}");
    assert!(heads[1].ends_with("\"sessions-archive-on-hover-other\" 1 rows, open"), "{out}");
    assert!(!out.contains("\"sessions-archive-on-hover\""), "the first head says the folder's name no more: {out}");

    // The name is changed in Settings after the list was drawn: the next draw says the new one, and a name that is given back is the folder's again.
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&config_of("name = \"Weekly pages\"\n"), cx)));
    let out = described(cx, &view);
    assert!(groups_in(&out)[0].ends_with("\"Weekly pages\" 2 rows, open"), "a name that was changed is the one drawn, with no logo where none was given: {out}");
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&config_of(""), cx)));
    let out = described(cx, &view);
    assert!(groups_in(&out)[0].ends_with("\"sessions-archive-on-hover\" 2 rows, open"), "{out}");
}

/// An assistant that works in no Project, called `name`, and the folder of its own that it is made (`settle_home`): the last part of that folder is `name`, and it stays so.
fn made(store: &Store, name: &str) -> (AssistantId, PathBuf) {
    let id = store.create(personal(name)).expect("made");
    assert_eq!(settle_home(store, &id), Ok(true), "its folder of its own is made");
    let home = store.home_of(&id, name);
    (id, home)
}

/// The window is given `store` for its assistants, `list` as what the search was told, and the way of grouping `by`; the file of the assistants is read again.
fn with_helpers(cx: &mut TestAppContext, view: &Entity<Workspace>, store: &Store, list: &[sessions::Past], by: GroupBy) {
    let (store, list) = (store.clone(), list.to_vec());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.assistants.store = store;
            ws.goto.set_test_heard(list.iter().map(|past| Heard { past: past.clone(), root: past.cwd.clone() }).collect());
            ws.set_group_by(by, cx);
        })
    });
    changed(cx, view);
}

/// What the row of the search for the session called `title` says beside its agent: where it is.
fn search_says(cx: &mut TestAppContext, view: &Entity<Workspace>, title: &str) -> String {
    let entries = cx.update(|cx| view.read(cx).session_entries(cx));
    entries.iter().find(|entry| entry.title == title).and_then(|entry| entry.detail.clone()).unwrap_or_default()
}

fn revision_of(store: &Store, id: &AssistantId) -> u64 {
    store.read().get(id).expect("the assistant is kept").revision
}

#[gpui_kit::test]
fn the_sessions_of_a_helper_that_was_renamed_are_under_the_name_it_has_now_in_both_ways_of_grouping_and_in_the_search_and_under_the_old_one_when_it_is_gone(cx: &mut TestAppContext) {
    let store = store_at(&place("sessions-home-name"));
    let (id, home) = made(&store, "Mira");
    let list = vec![sessions::Past { cwd: home.clone(), ..past("home-name-1", "Write the release notes", 10) }, past("home-name-2", "Fix the loader", 20)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    with_helpers(cx, &view, &store, &list, GroupBy::Folder);
    settle(cx, handle);

    // As it was made, the folder ends in the name that the helper has.
    let out = described(cx, &view);
    assert!(groups_in(&out).iter().any(|head| head.ends_with("\"Mira\" 1 rows, open")), "{out}");

    // Renamed: the folder is where it was and still ends in the old name, and every list says the new one, the heads of both ways, the rows, and the search.
    store.rename(&id, "Robin", revision_of(&store, &id)).expect("renamed");
    changed(cx, &view);
    for way in [GroupBy::Folder, GroupBy::Project] {
        cx.update(|cx| view.update(cx, |ws, cx| ws.set_group_by(way, cx)));
        let out = described(cx, &view);
        let heads = groups_in(&out);
        assert!(heads.iter().any(|head| head.ends_with("\"Robin\" 1 rows, open")), "{}: the group of the helper says what it is called now: {out}", way.key());
        assert!(heads.iter().any(|head| head.ends_with("\"sessions-archive-on-hover\" 1 rows, open")), "{}: and the other keeps the name of its folder: {out}", way.key());
        assert!(!out.contains("\"Mira\""), "{}: the name that the folder was made with is said nowhere: {out}", way.key());
        assert!(line_of(&out, "Write the release notes").contains(", Robin)"), "{}: its row says where it is by the name it has now: {out}", way.key());
    }
    assert!(search_says(cx, &view, "Write the release notes").contains(" \u{b7} Robin \u{b7} "), "the search says the same");
    assert!(search_says(cx, &view, "Fix the loader").contains(" \u{b7} sessions-archive-on-hover \u{b7} "), "and the folder of any other session as it did");

    // Put away and let go of: there is nobody to ask, and the lists say what the disk says of the folder.
    store.archive(&id, revision_of(&store, &id)).expect("put away");
    store.let_go(&id, revision_of(&store, &id)).expect("let go of");
    changed(cx, &view);
    let out = described(cx, &view);
    assert!(groups_in(&out).iter().any(|head| head.ends_with("\"Mira\" 1 rows, open")), "{out}");
    assert!(line_of(&out, "Write the release notes").contains(", Mira)"), "{out}");
    assert!(search_says(cx, &view, "Write the release notes").contains(" \u{b7} Mira \u{b7} "), "the search too");
    assert!(home.is_dir(), "nothing was done to the folder");
}

#[gpui_kit::test]
fn two_folders_that_end_in_one_name_are_each_called_by_their_own_helper_in_the_sessions_and_the_search(cx: &mut TestAppContext) {
    let store = store_at(&place("sessions-home-alike"));
    let (first, old) = made(&store, "Mira");
    store.rename(&first, "Ada", revision_of(&store, &first)).expect("renamed");
    // The name that it left is kept for it until it lets go of it: only then can another helper be called that.
    store.release_former_name(&first, "Mira").expect("the old name is let go of");
    let (_second, new) = made(&store, "Mira");
    assert_eq!(old.file_name(), new.file_name(), "the premise: two folders that end in one name");
    let list = vec![
        sessions::Past { cwd: old.clone(), ..past("home-alike-1", "Write the release notes", 10) },
        sessions::Past { cwd: new.clone(), ..past("home-alike-2", "Fix the loader", 20) },
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    with_helpers(cx, &view, &store, &list, GroupBy::Folder);
    settle(cx, handle);

    let out = described(cx, &view);
    let heads = groups_in(&out);
    assert_eq!(heads.len(), 2, "{out}");
    assert!(heads[0].ends_with("\"Ada\" 1 rows, open"), "the first folder is the first helper's and says the name it has now: {out}");
    assert!(heads[1].ends_with("\"Mira\" 1 rows, open"), "the second is the other helper's, which has the name: {out}");
    assert!(line_of(&out, "Write the release notes").contains(", Ada)") && line_of(&out, "Fix the loader").contains(", Mira)"), "{out}");
    assert!(search_says(cx, &view, "Write the release notes").contains(" \u{b7} Ada \u{b7} "), "the search says each by its own helper");
    assert!(search_says(cx, &view, "Fix the loader").contains(" \u{b7} Mira \u{b7} "));
}
