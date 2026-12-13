//! One line for one project in the list (`listed`): a folder written two ways is one project, a linked Worktree is its project's and no project of its own, and two folders that only share
//! a name stay two lines (telling those apart is `tell_apart`'s).

use super::*;
#[cfg(unix)]
use crate::stuck_disk::{hold_out, until_back};
use std::fs;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// `listed` with notes of its own: the disk answers at once in these tests, and what it said to one test is not for another to lean on.
fn listed(recent: &[PathBuf], scanned: &[PathBuf]) -> Vec<PathBuf> {
    super::listed(&crate::disk_seen::Notes::default(), recent, scanned)
}

/// `listed_with`, with notes of its own as above.
fn listed_with(recent: &[PathBuf], scanned: &[PathBuf], keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    super::listed_with(&crate::disk_seen::Notes::default(), recent, scanned, keep)
}

/// A new empty folder as the disk spells it: the temporary folder of a Mac is under `/var`, which is `/private/var`.
fn real_dir(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(name);
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// A repository somebody worked in: a folder with a `.git` of its own.
fn repo(path: &Path) -> PathBuf {
    fs::create_dir_all(path.join(".git")).unwrap();
    fs::write(path.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    path.to_path_buf()
}

/// `side` as a linked Worktree of the repository `main`, as git leaves one: a `.git` file that says where its own entry is, and the entry.
fn linked(main: &Path, side: &Path) {
    let entry = main.join(".git/worktrees").join(side.file_name().unwrap());
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("HEAD"), "ref: refs/heads/side\n").unwrap();
    fs::create_dir_all(side).unwrap();
    fs::write(side.join(".git"), format!("gitdir: {}\n", entry.display())).unwrap();
}

#[cfg(unix)]
#[test]
fn one_folder_written_through_a_link_is_one_line_and_the_spelling_worked_in_last_is_the_one() {
    let dir = real_dir("one-line-link");
    let app = repo(&dir.join("code/app"));
    crate::os_fs::symlink(dir.join("code"), dir.join("shortcut")).unwrap();
    let through = dir.join("shortcut/app");
    assert_eq!(listed(&[through.clone(), app.clone()], &[]), std::slice::from_ref(&through), "the latest first: the link was worked in last");
    assert_eq!(listed(&[app.clone(), through.clone()], &[]), std::slice::from_ref(&app), "and the other way about");
    assert_eq!(listed(std::slice::from_ref(&through), std::slice::from_ref(&app)), std::slice::from_ref(&through), "what was worked in is the line that stays when a scan found the same folder");
    assert_eq!(listed(&[], &[app.clone(), through]), [app], "a scan that finds a folder twice lists it once");
}

#[cfg(unix)]
#[test]
fn a_path_under_private_and_the_same_without_private_are_one_line() {
    let dir = real_dir("one-line-private");
    let app = repo(&dir.join("app"));
    // The temporary folder of a Mac is a link (`/var` and `/tmp` are `/private/var` and `/private/tmp`); where it is not one there is nothing to spell twice.
    let Ok(rest) = app.strip_prefix("/private") else { return };
    let short = Path::new("/").join(rest);
    assert!(short.is_dir(), "the short spelling names the same folder");
    assert_eq!(listed(&[app.clone(), short.clone()], &[]), std::slice::from_ref(&app));
    assert_eq!(listed(&[short.clone(), app], &[]), [short]);
}

#[test]
fn a_slash_at_the_end_is_no_second_line() {
    let dir = real_dir("one-line-slash");
    let app = repo(&dir.join("app"));
    let slashed = PathBuf::from(format!("{}{}", app.display(), std::path::MAIN_SEPARATOR));
    assert_eq!(listed(&[slashed.clone(), app.clone()], &[]).len(), 1);
    assert_eq!(listed(&[app.clone(), slashed], &[app]).len(), 1);
}

#[cfg(unix)]
#[test]
fn another_case_is_one_line_where_the_disk_reads_the_two_alike() {
    let dir = real_dir("one-line-case");
    let app = repo(&dir.join("MyApp"));
    // Where the disk tells the letters apart the other spelling is no folder at all and is not listed; where it does not (a Mac's own), it is the same folder.
    assert_eq!(listed(&[app.clone(), dir.join("myapp")], &[]), std::slice::from_ref(&app));
    assert_eq!(listed(&[dir.join("myapp"), app.clone()], &[]).len(), 1);
}

#[test]
fn a_linked_worktree_is_a_copy_of_its_project_and_no_line_of_its_own() {
    let dir = real_dir("one-line-copy");
    let main = repo(&dir.join("main"));
    let side = dir.join("side");
    linked(&main, &side);
    for recent in [vec![main.clone(), side.clone()], vec![side.clone(), main.clone()]] {
        assert_eq!(listed(&recent, &[]), std::slice::from_ref(&main), "{recent:?}");
    }
    assert_eq!(listed(std::slice::from_ref(&side), &[]), std::slice::from_ref(&main), "a copy that was worked in stands for its project, which was never worked in itself");
    assert_eq!(listed(std::slice::from_ref(&side), std::slice::from_ref(&main)), std::slice::from_ref(&main));
    let inside = side.join("src");
    fs::create_dir_all(&inside).unwrap();
    assert_eq!(listed(&[inside], &[]), [main], "a folder in a copy is a place of the project too");
}

#[test]
fn a_folder_that_only_shares_its_name_with_another_is_a_line_of_its_own() {
    let dir = real_dir("one-line-same-name");
    let inner = repo(&dir.join("cursio-dev/cursio"));
    let outer = repo(&dir.join("cursio"));
    assert_eq!(listed(&[inner.clone(), outer.clone()], &[]), [inner, outer], "two folders are two projects, whatever they are called");
}

#[test]
fn a_spelling_that_was_taken_out_of_the_list_does_not_hide_the_one_that_was_not() {
    let dir = real_dir("one-line-taken-out");
    let main = repo(&dir.join("main"));
    let side = dir.join("side");
    linked(&main, &side);
    let kept = repo(&dir.join("kept"));
    assert_eq!(listed_with(&[side.clone(), main.clone(), kept.clone()], &[], |root| root != main), std::slice::from_ref(&kept), "a project that was taken out is not listed in the place of its copy either");
    assert_eq!(listed_with(&[side, main.clone(), kept.clone()], &[], |_| true), [main.clone(), kept.clone()]);
    #[cfg(unix)]
    {
        crate::os_fs::symlink(dir.join("kept"), dir.join("kept-link")).unwrap();
        let link = dir.join("kept-link");
        assert_eq!(listed_with(&[link.clone(), kept.clone()], &[], |root| root != link), [kept], "the line of the other spelling stays");
    }
}

#[cfg(unix)]
#[test]
fn a_disk_that_does_not_say_where_a_folder_is_holds_no_list_and_the_roots_stay_as_they_were_spelled() {
    let dir = real_dir("one-line-stuck");
    let (first, second) = (repo(&dir.join("code/app")), repo(&dir.join("code/lib")));
    crate::os_fs::symlink(dir.join("code"), dir.join("early")).unwrap();
    crate::os_fs::symlink(dir.join("code"), dir.join("late")).unwrap();
    let (early, late) = (dir.join("early/app"), dir.join("late/lib"));
    // The folder that holds `early/app` stops saying where its folders really are, before it has said anything: the two spellings cannot be told to be one folder, so both are listed as they were, and at once.
    let place = crate::stuck_disk::place_of("project_place", &dir.join("early"));
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(listed(&[early.clone(), first.clone()], &[]), [early.clone(), first.clone()]);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(listed(&[early.clone(), first], &[]), [early], "and once it has answered the two are one");
    // What it said before is what stays while it does not answer.
    assert_eq!(listed(&[late.clone(), second.clone()], &[]), std::slice::from_ref(&late));
    let place = crate::stuck_disk::place_of("project_place", &dir.join("late"));
    let release = hold_out(&place);
    let began = Instant::now();
    assert_eq!(listed(&[late.clone(), second], &[]), [late]);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
}
