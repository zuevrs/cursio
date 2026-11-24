//! The head of a group of a project in the Sessions says what the file gives the project (`name` and `logo` of `[projects."folder"]`, what Settings, Projects writes), the way the chip of the strip
//! and the palette do (`project_name_tests`), and the folder's name where the file gives none. The words are put over the memo of the card at each draw, so a name changed in Settings is the one drawn.

use super::session_archive_tests::{ROOT, described, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::{AnyWindowHandle, TestAppContext};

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
