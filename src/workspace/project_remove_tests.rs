//! A project that was taken out of Cursio's list (`removed = true` in `[projects."folder"]`, what the button `Remove` of Settings, Projects writes): the lists of the window leave it out, nothing on
//! the disk is touched (the folder and the Worktrees of it are where they were), and putting it back lists it where it was. A folder that a person opens on purpose puts it back; a project that was
//! not taken out is listed, as it was.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::palette::Choice;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// The folders of the palette's list of projects, in the order it has them.
fn listed(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Vec<PathBuf> {
    cx.update(|cx| {
        workspace
            .read(cx)
            .project_entries(cx)
            .into_iter()
            .filter_map(|(entry, _)| match entry.choice {
                Choice::Project(root) => Some(root),
                _ => None,
            })
            .collect()
    })
}

/// Three folders of the test's own: two projects, and a Worktree of the second.
fn folders(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-project-removed-{name}-{}", std::process::id()));
    let (kept, gone, worktree) = (base.join("kept"), base.join("gone"), base.join("gone-worktrees").join("fix"));
    for folder in [&kept, &gone, &worktree] {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    std::fs::write(gone.join("notes.txt"), "mine\n").expect("a file");
    std::fs::write(worktree.join("work.txt"), "mine too\n").expect("a file");
    (base, kept, gone, worktree)
}

/// The window is told a config that looks for repositories nowhere but in `base` and says `more` of the projects.
fn said(workspace: &Entity<Workspace>, base: &Path, more: &str, cx: &mut TestAppContext) {
    let text = format!("project_roots = ['{}']\n{more}", base.display());
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&Config::parse(&text).expect("a config"), cx)));
}

#[gpui_kit::test]
fn a_project_that_was_taken_out_is_in_no_list_and_its_folder_and_worktrees_stay_on_the_disk_and_putting_it_back_lists_it_where_it_was(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let (base, kept, gone, worktree) = folders("lists");
    // The scan of the window looks nowhere but in `base`, and `gone` is a project that was worked in as well as found.
    said(&workspace, &base, "", cx);
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.projects.recents = projects::Recents::new(&[]);
            ws.projects.scanned = vec![kept.clone(), gone.clone()];
            ws.projects.recents.know(&gone);
            ws.strip_scope = Some(gone.clone());
        })
    });
    let before = listed(&workspace, cx);
    assert_eq!(before, [gone.clone(), kept.clone()], "both are in the list before one is taken out: what was worked in lately first");

    // Taken out: it is in no list, the strip is not scoped to it any more, and the lists that Settings and the pickers read leave it out too.
    said(&workspace, &base, &format!("[projects.'{}']\nremoved = true\n", gone.display()), cx);
    assert_eq!(listed(&workspace, cx), std::slice::from_ref(&kept), "the project that was taken out is not in the list of projects");
    assert_eq!(cx.update(|cx| workspace.read(cx).known_projects()), std::slice::from_ref(&kept), "nor in the list that Settings, Projects makes its fold of");
    assert_eq!(cx.update(|cx| workspace.read(cx).strip_scope.clone()), None, "a strip that showed it shows every project again");
    assert!(gone.join("notes.txt").is_file() && worktree.join("work.txt").is_file(), "the folder and its Worktrees stay on the disk, as they were");

    // Put back (the key is gone): it is listed again, in the place it had.
    said(&workspace, &base, "", cx);
    assert_eq!(listed(&workspace, cx), before, "a project that is not taken out is in the list, where it was");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn a_folder_that_is_opened_on_purpose_puts_back_the_project_that_was_taken_out_and_one_that_was_not_asks_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (base, kept, gone, _) = folders("reopen");
    let heard = Rc::new(RefCell::new(Vec::<crate::config_edit::Pick>::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, _| ws.projects.recents = projects::Recents::new(&[])));
    said(&workspace, &base, &format!("[projects.'{}']\nremoved = true\n", gone.display()), cx);
    let open = |cx: &mut TestAppContext, folder: &Path| {
        let folder = folder.to_path_buf();
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_folder_chosen(folder, window, cx))).expect("the window is open");
        cx.run_until_parked();
    };
    open(cx, &kept);
    assert!(heard.borrow().is_empty(), "a project that was not taken out asks for nothing: {:?}", heard.borrow());
    open(cx, &gone);
    assert_eq!(*heard.borrow(), [crate::config_edit::Pick::ProjectRemoved(gone.display().to_string(), false)], "a folder opened on purpose is put back, by the key being taken out");
    let _ = std::fs::remove_dir_all(&base);
}
