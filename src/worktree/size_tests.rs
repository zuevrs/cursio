//! The sizes of a Task's Worktree and the clearing of its build output (`build99_back_forward_and_worktree_clean`, t6 to t8): the measuring is
//! bounded, never follows a link, passes over what it cannot read and says `at least` where it stopped; the clearing takes the folders that a build
//! makes again and nothing else, refuses while an agent is at work, and does not trip on a read-only folder, a link, a folder that is gone or a
//! second press.

use super::size::*;
use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

/// A folder of its own for a test, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-size-{name}-{}", std::process::id()));
    let _ = make_removable(&dir);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    crate::os_fs::canonical(&dir).unwrap()
}

/// Gives a folder back what a test took from it, so that it can be removed after.
fn make_removable(dir: &Path) -> std::io::Result<()> {
    for entry in walkdir(dir) {
        if fs::symlink_metadata(&entry).is_ok_and(|meta| meta.is_dir()) {
            crate::os_fs::set_mode(&entry, 0o755)?;
        }
    }
    Ok(())
}

fn walkdir(dir: &Path) -> Vec<PathBuf> {
    let mut all = vec![dir.to_path_buf()];
    let mut at = 0;
    while at < all.len() {
        let here = all[at].clone();
        at += 1;
        if fs::symlink_metadata(&here).is_ok_and(|meta| meta.is_dir())
            && let Ok(entries) = fs::read_dir(&here)
        {
            all.extend(entries.flatten().map(|entry| entry.path()));
        }
    }
    all
}

fn put(dir: &Path, name: &str, bytes: usize) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn done(dir: &Path) {
    let _ = make_removable(dir);
    let _ = fs::remove_dir_all(dir);
}

// ---- the measuring ------------------------------------------------------------------------------------------------

#[test]
fn an_empty_folder_is_nothing_and_has_no_words() {
    let dir = folder("empty");
    let sizes = measure(&dir, Limits::default());
    assert_eq!(sizes, Sizes::default());
    assert_eq!(sizes.words(), None, "a Worktree with nothing in it says nothing");
    done(&dir);
}

#[test]
fn a_folder_that_is_gone_or_is_a_file_is_nothing_too() {
    let dir = folder("gone");
    assert_eq!(measure(&dir.join("not-there"), Limits::default()), Sizes::default());
    put(&dir, "a-file", 10);
    assert_eq!(measure(&dir.join("a-file"), Limits::default()), Sizes::default(), "a file is no Worktree");
    done(&dir);
}

#[test]
fn the_size_is_what_the_files_take_down_to_the_deepest_folder() {
    let dir = folder("adds");
    put(&dir, "a.bin", 100_000);
    put(&dir, "deep/er/and/deeper/b.bin", 200_000);
    let sizes = measure(&dir, Limits::default());
    assert!(!sizes.worktree.at_least, "{sizes:?}");
    assert!(sizes.worktree.bytes >= 300_000, "it takes at least what the files hold: {sizes:?}");
    assert!(sizes.worktree.bytes < 300_000 + 64 * 4096, "and not much more than that: {sizes:?}");
    assert_eq!(sizes.build, Size::default(), "no build output here");
    done(&dir);
}

#[test]
fn it_stops_at_its_entries_and_says_at_least_and_a_roomier_bound_does_not() {
    let dir = folder("entries");
    for ix in 0..300 {
        put(&dir, &format!("many/file-{ix}"), 10);
    }
    let cut = measure(&dir, Limits { entries: 100, ..Limits::default() });
    assert!(cut.worktree.at_least, "{cut:?}");
    let all = measure(&dir, Limits { entries: 1_000, ..Limits::default() });
    assert!(!all.worktree.at_least, "{all:?}");
    assert!(all.worktree.bytes > cut.worktree.bytes, "{cut:?} {all:?}");
    done(&dir);
}

#[test]
fn it_stops_at_its_time_and_says_at_least() {
    let dir = folder("time");
    for ix in 0..300 {
        put(&dir, &format!("many/file-{ix}"), 10);
    }
    let started = Instant::now();
    let cut = measure(&dir, Limits { time: Duration::ZERO, ..Limits::default() });
    assert!(cut.worktree.at_least, "{cut:?}");
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "a bound that is used up ends the walk at once");
    done(&dir);
}

#[test]
fn the_bounds_are_five_seconds_and_fifty_thousand_entries() {
    assert_eq!((MOST_TIME, MOST_ENTRIES), (Duration::from_secs(5), 50_000));
    assert_eq!(Limits::default(), Limits { time: Duration::from_secs(5), entries: 50_000 });
}

#[test]
fn a_huge_folder_of_small_files_is_cut_at_fifty_thousand_entries() {
    let dir = folder("huge");
    // 52 folders of 1,000 files: more than the bound, and each file is the one byte that a block holds the most of.
    for folder_ix in 0..52 {
        let sub = dir.join(format!("d{folder_ix}"));
        fs::create_dir_all(&sub).unwrap();
        for ix in 0..1_000 {
            fs::write(sub.join(format!("f{ix}")), b"x").unwrap();
        }
    }
    let started = Instant::now();
    let sizes = measure(&dir, Limits::default());
    let took = started.elapsed();
    assert!(sizes.worktree.at_least, "{sizes:?}");
    assert!(sizes.worktree.bytes > 0, "{sizes:?}");
    assert!(took < MOST_TIME + crate::testkit::slack_for(Duration::from_secs(5)), "it came back within its bound, not after the whole folder: {took:?}");
    assert!(sizes.words().unwrap_or_default().starts_with("Worktree at least "), "{sizes:?}");
    done(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_is_counted_as_a_link_and_never_followed_out_of_the_folder() {
    let outside = folder("link-outside");
    put(&outside, "big.bin", 3_000_000);
    let dir = folder("link");
    put(&dir, "small.txt", 10);
    crate::os_fs::symlink(&outside, dir.join("to-outside")).unwrap();
    crate::os_fs::symlink(outside.join("big.bin"), dir.join("to-file")).unwrap();
    let sizes = measure(&dir, Limits::default());
    assert!(sizes.worktree.bytes < 1_000_000, "what a link points at is not counted: {sizes:?}");
    done(&dir);
    done(&outside);
}

#[cfg(unix)]
#[test]
fn a_link_that_goes_round_to_the_folder_itself_ends_the_walk() {
    let dir = folder("loop");
    put(&dir, "a/b.txt", 10);
    crate::os_fs::symlink(&dir, dir.join("a").join("again")).unwrap();
    crate::os_fs::symlink("..", dir.join("a").join("up")).unwrap();
    let sizes = measure(&dir, Limits::default());
    assert!(!sizes.worktree.at_least, "the links were not entered, so there was nothing to run out of: {sizes:?}");
    done(&dir);
}

#[cfg_attr(windows, ignore = "a file with two names is counted twice on Windows: the size counts by inode numbers, which Windows files do not give")]
#[test]
fn a_file_with_two_names_is_counted_once() {
    let dir = folder("hard");
    put(&dir, "one.bin", 500_000);
    let alone = measure(&dir, Limits::default()).worktree.bytes;
    fs::hard_link(dir.join("one.bin"), dir.join("two.bin")).unwrap();
    let twice = measure(&dir, Limits::default()).worktree.bytes;
    assert_eq!(alone, twice, "the second name of the same file takes no more room");
    done(&dir);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_passed_over_and_the_rest_is_counted() {
    let dir = folder("unreadable");
    put(&dir, "open/a.bin", 100_000);
    put(&dir, "shut/b.bin", 100_000);
    fs::set_permissions(dir.join("shut"), fs::Permissions::from_mode(0o000)).unwrap();
    let sizes = measure(&dir, Limits::default());
    let readable = fs::read_dir(dir.join("shut")).is_ok();
    assert!(sizes.worktree.bytes >= 100_000, "the folder that can be read is counted: {sizes:?}");
    assert!(readable || sizes.worktree.bytes < 200_000, "and the one that cannot is passed over: {sizes:?}");
    assert!(!sizes.worktree.at_least);
    done(&dir);
}

#[test]
fn names_with_emoji_flags_accents_and_right_to_left_letters_are_counted_like_any_other() {
    let dir = folder("names");
    for name in ["👨‍👩‍👧‍👦", "🇯🇵", "é\u{301}", "שלום", "مرحبا", "a b", "-dash", "\u{202e}rtl"] {
        put(&dir, &format!("{name}/inside.txt"), 1000);
    }
    let sizes = measure(&dir, Limits::default());
    assert!(!sizes.worktree.at_least && sizes.worktree.bytes >= 8_000, "{sizes:?}");
    done(&dir);
}

#[test]
fn the_words_say_the_two_sizes_and_at_least_where_the_walk_stopped() {
    let gb = 1u64 << 30;
    let mb = 1u64 << 20;
    let said = |worktree: Size, build: Size| Sizes { worktree, build }.words();
    let exact = |bytes| Size { bytes, at_least: false };
    let least = |bytes| Size { bytes, at_least: true };
    assert_eq!(said(exact(gb + gb / 5), exact(900 * mb)).as_deref(), Some("Worktree 1.2 GB, build output 900 MB"));
    assert_eq!(said(exact(40 * mb), exact(0)).as_deref(), Some("Worktree 40 MB"), "no build output: only the Worktree");
    assert_eq!(said(least(gb), least(900 * mb)).as_deref(), Some("Worktree at least 1.0 GB, build output at least 900 MB"));
    assert_eq!(said(least(0), exact(0)).as_deref(), Some("Worktree at least 0 B"), "a walk that stopped before it found anything still says so");
    assert_eq!(said(exact(0), exact(0)), None);
    assert_eq!([0, 812, 1023, 1024, 15 * 1024, 150_000, 2_000_000, 10 * mb, gb].map(bytes_said), ["0 B", "812 B", "1023 B", "1.0 KB", "15 KB", "146 KB", "1.9 MB", "10 MB", "1.0 GB"]);
}

#[test]
fn what_is_cleared_is_a_part_of_what_a_task_is_given_and_leaves_out_the_reinstalls() {
    for name in BUILD_OUTPUT {
        assert!(COW_CACHES.contains(&name), "{name} is a folder that a new task is given from the project");
    }
    for name in ["node_modules", ".venv"] {
        assert!(!BUILD_OUTPUT.contains(&name), "{name} costs a reinstall and is never cleared");
    }
}

// ---- a Task, and the clearing --------------------------------------------------------------------------------------

/// A git of the test's own: none of the user's settings are read or touched.
fn git_of(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(disk::git().expect("git"))
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap()
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let said = git_of(dir, args);
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project with one commit (`file.txt` and a `.gitignore` that names `target`, `.next`, `node_modules` and `.venv`) and a Task made from it.
/// Where there is no git, or it is refused its hooks folder (the sandbox of an agent), the test is told so, as `SKIPPED`, and the answer is `None`.
fn task(name: &str, ignore: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    if disk::git().is_none() {
        println!("SKIPPED: {name}: there is no git here");
        return None;
    }
    let dir = std::env::temp_dir().join(format!("cursio-clear-{name}-{}", std::process::id()));
    let _ = make_removable(&dir);
    let _ = fs::remove_dir_all(&dir);
    let top = dir.join("app");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("file.txt"), "hello\n").unwrap();
    fs::write(top.join(".gitignore"), ignore).unwrap();
    let init = git_of(&top, &["init", "-q"]);
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr);
        if said.contains(".git/hooks") && said.contains("Operation not permitted") {
            println!("SKIPPED: {name}: git is refused its hooks folder here (Operation not permitted)");
            let _ = fs::remove_dir_all(&dir);
            return None;
        }
        panic!("init: {said}");
    }
    git_ok(&top, &["add", "."]);
    git_ok(&top, &["commit", "-q", "-m", "first"]);
    let top = crate::os_fs::canonical(&top).unwrap();
    let project = look(&top).unwrap();
    let made = make(&plan(&project, "work", None, &Options::default()).unwrap(), false).unwrap();
    Some((crate::os_fs::canonical(&dir).unwrap(), top, crate::os_fs::canonical(&made.path).unwrap()))
}

const IGNORED: &str = "target/\n.next/\nnode_modules/\n.venv/\n";

/// What a build leaves in a Task, and what a reinstall leaves.
fn build_in(path: &Path) {
    put(path, "target/debug/deps/big.rlib", 2_000_000);
    put(path, "target/debug/small", 100);
    put(path, ".next/cache/page.js", 300_000);
    put(path, "node_modules/dep/index.js", 5_000);
    put(path, ".venv/bin/python", 5_000);
}

#[test]
fn clearing_takes_the_two_folders_that_a_build_makes_again_and_nothing_else() {
    let Some((dir, _top, path)) = task("takes", IGNORED) else { return };
    build_in(&path);
    let sizes = measure(&path, Limits::default());
    assert!(sizes.build.bytes >= 2_300_000 && !sizes.build.at_least, "{sizes:?}");
    assert!(sizes.worktree.bytes >= sizes.build.bytes + 10_000, "the Worktree is more than its build output: {sizes:?}");
    let cleared = clear_build(&path, None).unwrap();
    assert_eq!(cleared.removed, ["target", ".next"], "{cleared:?}");
    assert!(cleared.kept.is_empty(), "{cleared:?}");
    assert!(cleared.freed.bytes >= 2_300_000, "it says how much it cleared: {cleared:?}");
    assert!(cleared.words().starts_with("Cleared "), "{}", cleared.words());
    assert!(!path.join("target").exists() && !path.join(".next").exists());
    assert!(path.join("node_modules/dep/index.js").exists(), "a reinstall costs: node_modules stays");
    assert!(path.join(".venv/bin/python").exists(), "and so does the virtual environment");
    assert!(path.join("file.txt").exists() && path.join(".git").exists(), "no tracked file is touched");
    assert_eq!(measure(&path, Limits::default()).build, Size::default(), "and what is measured after has no build output");
    done(&dir);
}

#[test]
fn it_refuses_while_an_agent_is_at_work_and_touches_nothing() {
    let Some((dir, _top, path)) = task("refuses", IGNORED) else { return };
    build_in(&path);
    let said = clear_build(&path, Some("Claude (pane 3)")).unwrap_err();
    assert!(said.starts_with(REFUSED) && said.contains("Claude (pane 3)") && said.contains("when it is done"), "{said}");
    assert!(path.join("target/debug/small").exists() && path.join(".next/cache/page.js").exists(), "nothing was taken");
    done(&dir);
}

#[test]
fn a_second_press_finds_nothing_and_is_no_error() {
    let Some((dir, _top, path)) = task("twice", IGNORED) else { return };
    build_in(&path);
    assert_eq!(clear_build(&path, None).unwrap().removed.len(), 2);
    let again = clear_build(&path, None).unwrap();
    assert_eq!((again.removed.len(), again.kept.len(), again.freed), (0, 0, Size::default()), "{again:?}");
    assert_eq!(again.words(), "There was no build output to clear.");
    done(&dir);
}

#[test]
fn a_folder_that_is_not_there_is_not_an_error_either() {
    let Some((dir, _top, path)) = task("not-there", IGNORED) else { return };
    let cleared = clear_build(&path, None).unwrap();
    assert!(cleared.removed.is_empty() && cleared.kept.is_empty(), "{cleared:?}");
    assert_eq!(find_build_output(&path), Vec::new());
    done(&dir);
}

#[test]
fn a_folder_that_git_does_not_ignore_is_kept_and_says_why() {
    let Some((dir, _top, path)) = task("not-ignored", "node_modules/\n.venv/\n.next/\n") else { return };
    put(&path, "target/debug/x", 1000);
    let cleared = clear_build(&path, None).unwrap();
    assert!(cleared.removed.is_empty(), "{cleared:?}");
    assert_eq!(cleared.kept, [Kept { name: "target".to_string(), why: "git does not ignore it".to_string(), failed: false }]);
    assert!(path.join("target/debug/x").exists());
    assert!(cleared.words().contains("target was kept: git does not ignore it."), "{}", cleared.words());
    done(&dir);
}

#[test]
fn a_folder_that_holds_a_file_git_tracks_is_kept_whole() {
    let Some((dir, _top, path)) = task("tracked", IGNORED) else { return };
    put(&path, "target/keep.txt", 100);
    put(&path, "target/debug/x", 1000);
    git_ok(&path, &["add", "-f", "target/keep.txt"]);
    let cleared = clear_build(&path, None).unwrap();
    assert!(cleared.removed.is_empty(), "{cleared:?}");
    assert_eq!(cleared.kept, [Kept { name: "target".to_string(), why: "git tracks files in it".to_string(), failed: false }]);
    assert!(path.join("target/keep.txt").exists() && path.join("target/debug/x").exists(), "none of it was touched");
    done(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_that_is_the_folder_itself_is_never_followed() {
    let Some((dir, _top, path)) = task("link-folder", IGNORED) else { return };
    let shared = dir.join("shared-target");
    put(&shared, "debug/x", 1000);
    crate::os_fs::symlink(&shared, path.join("target")).unwrap();
    let cleared = clear_build(&path, None).unwrap();
    assert!(cleared.removed.is_empty(), "{cleared:?}");
    assert_eq!(cleared.kept.len(), 1);
    assert!(cleared.kept[0].why.contains("link"), "{cleared:?}");
    assert!(shared.join("debug/x").exists(), "what the link points at is not touched");
    assert!(fs::symlink_metadata(path.join("target")).is_ok_and(|meta| meta.file_type().is_symlink()), "and the link stays");
    done(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_inside_is_removed_as_a_link_and_what_it_points_at_stays() {
    let Some((dir, _top, path)) = task("link-inside", IGNORED) else { return };
    let outside = dir.join("outside");
    put(&outside, "precious.txt", 1000);
    put(&path, "target/debug/x", 1000);
    crate::os_fs::symlink(&outside, path.join("target/to-outside")).unwrap();
    crate::os_fs::symlink(outside.join("precious.txt"), path.join("target/to-file")).unwrap();
    let cleared = clear_build(&path, None).unwrap();
    assert_eq!(cleared.removed, ["target"], "{cleared:?}");
    assert_eq!(fs::read_to_string(outside.join("precious.txt")).unwrap().len(), 1000, "the folder the link pointed at is whole");
    done(&dir);
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_and_a_read_only_file_inside_do_not_stop_it() {
    let Some((dir, _top, path)) = task("read-only", IGNORED) else { return };
    put(&path, "target/ro/inner/file.bin", 5000);
    put(&path, "target/ro/file.bin", 5000);
    fs::set_permissions(path.join("target/ro/file.bin"), fs::Permissions::from_mode(0o444)).unwrap();
    fs::set_permissions(path.join("target/ro/inner"), fs::Permissions::from_mode(0o555)).unwrap();
    fs::set_permissions(path.join("target/ro"), fs::Permissions::from_mode(0o555)).unwrap();
    let cleared = clear_build(&path, None).unwrap();
    assert_eq!(cleared.removed, ["target"], "{cleared:?}");
    assert!(!path.join("target").exists());
    done(&dir);
}

/// The read-only mark of a file on Windows is the file's own (and stops its removal); a Unix keeps the mark that stops it in the folder, which
/// the test above makes.
#[cfg(windows)]
#[test]
fn a_read_only_file_inside_does_not_stop_it_on_windows() {
    let Some((dir, _top, path)) = task("read-only-win", IGNORED) else { return };
    put(&path, "target/ro/inner/file.bin", 5000);
    put(&path, "target/ro/file.bin", 5000);
    for file in ["target/ro/file.bin", "target/ro/inner/file.bin"] {
        let mut permissions = fs::metadata(path.join(file)).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path.join(file), permissions).unwrap();
    }
    let cleared = clear_build(&path, None).unwrap();
    assert_eq!(cleared.removed, ["target"], "{cleared:?}");
    assert!(!path.join("target").exists());
    done(&dir);
}

#[test]
fn the_project_itself_and_a_folder_inside_a_task_are_not_cleared() {
    let Some((dir, top, path)) = task("not-a-task", IGNORED) else { return };
    put(&top, "target/debug/x", 1000);
    put(&path, "sub/target/x", 1000);
    let said = clear_build(&top, None).unwrap_err();
    assert!(said.contains("not a Worktree that Cursio made"), "{said}");
    assert!(top.join("target/debug/x").exists(), "the project's own build output is not touched");
    let said = clear_build(&path.join("sub"), None).unwrap_err();
    assert!(said.contains("not a Worktree that Cursio made") || said.contains("inside a Worktree"), "{said}");
    assert!(path.join("sub/target/x").exists());
    done(&dir);
}

#[test]
fn a_build_output_with_a_very_long_name_inside_or_emoji_names_is_cleared_all_the_same() {
    let Some((dir, _top, path)) = task("odd-names", IGNORED) else { return };
    for name in ["👨‍👩‍👧‍👦.o", "🇯🇵.o", "é\u{301}.o", "שלום.o", &"n".repeat(200)] {
        put(&path, &format!("target/{name}"), 100);
    }
    let cleared = clear_build(&path, None).unwrap();
    assert_eq!(cleared.removed, ["target"], "{cleared:?}");
    done(&dir);
}
