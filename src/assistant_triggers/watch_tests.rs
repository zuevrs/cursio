//! Looking at the files of a project on the disk: what makes a change, what is never looked at, and that a look that was cut is never taken for a change. Every look here is made on a folder of the
//! test's own.

use super::watch::{Cache, Disk, Eyes, MOST_FILES, MOST_FILE_BYTES, Seen, Trouble};
use std::path::{Path, PathBuf};

const GLOB: &str = "src/**/*.rs";

fn project(tag: &str) -> PathBuf {
    crate::testkit::scratch::fresh_project(&format!("assistant-triggers-watch-{tag}"))
}

fn write(project: &Path, name: &str, text: &str) {
    let path = project.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A look with nothing remembered from an earlier one.
fn seen(project: &Path, glob: &str) -> Result<Seen, Trouble> {
    Disk.look(project, glob, &mut Cache::default())
}

#[test]
fn the_same_files_with_the_same_content_are_the_same_fingerprint_whatever_their_times() {
    let root = project("same");
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, "src/b.rs", "fn b() {}");
    let first = seen(&root, GLOB).unwrap();
    assert_eq!(first.files, 2);
    write(&root, "src/a.rs", "fn a() {}");
    assert_eq!(seen(&root, GLOB).unwrap(), first, "a file that was only touched is no change");
    let mut cache = Cache::default();
    let one = Disk.look(&root, GLOB, &mut cache).unwrap();
    let two = Disk.look(&root, GLOB, &mut cache).unwrap();
    assert_eq!(one, two, "and what was learned at one look changes nothing at the next");
}

#[test]
fn an_edit_an_added_file_a_removed_file_and_a_rename_are_each_a_change() {
    let root = project("changes");
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, "src/b.rs", "fn b() {}");
    let before = seen(&root, GLOB).unwrap().fingerprint;
    write(&root, "src/a.rs", "fn a() { 1 }");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before, "an edit");
    write(&root, "src/a.rs", "fn a() {}");
    assert_eq!(seen(&root, GLOB).unwrap().fingerprint, before, "put back, it is what it was");
    write(&root, "src/c.rs", "fn c() {}");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before, "a file added");
    std::fs::remove_file(root.join("src/c.rs")).unwrap();
    assert_eq!(seen(&root, GLOB).unwrap().fingerprint, before, "and taken away again");
    std::fs::remove_file(root.join("src/b.rs")).unwrap();
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before, "a file removed");
    write(&root, "src/b.rs", "fn b() {}");
    std::fs::rename(root.join("src/b.rs"), root.join("src/d.rs")).unwrap();
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before, "the same content under another name");
}

#[test]
fn only_the_files_that_the_glob_names_are_looked_at() {
    let root = project("named");
    write(&root, "src/a.rs", "fn a() {}");
    let before = seen(&root, GLOB).unwrap();
    write(&root, "docs/readme.md", "words");
    write(&root, "src/notes.txt", "words");
    write(&root, "build/out.rs", "fn out() {}");
    assert_eq!(seen(&root, GLOB).unwrap(), before, "other files, in the project or beside the folder, are not its business");
    let shallow = seen(&root, "src/*.rs").unwrap();
    write(&root, "src/deep/er/x.rs", "fn x() {}");
    assert_eq!(seen(&root, "src/*.rs").unwrap(), shallow, "a glob that names one level does not go below it");
    assert_ne!(seen(&root, GLOB).unwrap(), before, "and one that names any depth does");
}

#[cfg(unix)]
#[test]
fn nothing_outside_the_project_is_looked_at_even_through_a_link() {
    let root = project("links");
    let outside = root.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("x.rs"), "fn x() {}").unwrap();
    write(&root, "src/a.rs", "fn a() {}");
    std::os::unix::fs::symlink(&outside, root.join("src/link")).unwrap();
    let before = seen(&root, GLOB).unwrap();
    assert_eq!(before.files, 1, "what is behind the link is not a file of the project");
    std::fs::write(outside.join("x.rs"), "fn x() { changed }").unwrap();
    assert_eq!(seen(&root, GLOB).unwrap(), before);
    std::fs::remove_dir_all(root.join("src")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("src")).unwrap();
    let looked = seen(&root, GLOB);
    assert!(matches!(looked, Err(Trouble::Unreadable(_))), "a folder that is a link to elsewhere is refused: {looked:?}");
}

#[test]
fn a_glob_that_leads_out_of_the_project_is_not_looked_at() {
    let root = project("out");
    std::fs::create_dir_all(root.parent().unwrap().join("other")).unwrap();
    let looked = seen(&root, "../other/**/*.rs");
    assert!(matches!(looked, Err(Trouble::Unreadable(_))), "{looked:?}");
}

#[test]
fn a_folder_that_is_not_there_yet_is_no_files_and_the_day_it_appears_is_a_change() {
    let root = project("late");
    let none = seen(&root, GLOB).unwrap();
    assert_eq!(none.files, 0);
    write(&root, "src/a.rs", "fn a() {}");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, none.fingerprint);
    std::fs::remove_dir_all(&root).unwrap();
    let gone = seen(&root, GLOB);
    assert!(matches!(gone, Err(Trouble::Missing(_))), "a project that is gone is trouble and not a change: {gone:?}");
}

#[test]
fn what_the_project_leaves_out_of_git_is_left_out_of_the_look_wherever_the_glob_starts() {
    let root = project("ignored");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    write(&root, ".gitignore", "src/generated/\n");
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, "src/generated/g.rs", "fn g() {}");
    for glob in [GLOB, "**/*.rs"] {
        let before = seen(&root, glob).unwrap();
        assert_eq!(before.files, 1, "{glob}");
        write(&root, "src/generated/g.rs", "fn g() { changed }");
        assert_eq!(seen(&root, glob).unwrap(), before, "{glob}");
        write(&root, "src/generated/g.rs", "fn g() {}");
    }
}

#[test]
fn a_glob_that_names_too_many_files_is_too_broad_and_never_a_look_that_was_cut() {
    let root = project("broad");
    std::fs::create_dir_all(root.join("src")).unwrap();
    for n in 0..=MOST_FILES {
        std::fs::write(root.join("src").join(format!("f{n}.rs")), "").unwrap();
    }
    let looked = seen(&root, GLOB);
    assert!(matches!(looked, Err(Trouble::TooBroad(_))), "{looked:?}");
    std::fs::remove_file(root.join("src/f0.rs")).unwrap();
    assert_eq!(seen(&root, GLOB).unwrap().files, MOST_FILES, "as many as it may name is a look like any other");
}

#[test]
fn a_file_too_large_to_read_is_told_by_its_size_and_the_look_goes_on() {
    let root = project("bigfile");
    write(&root, "src/a.rs", "fn a() {}");
    std::fs::write(root.join("src/big.rs"), vec![b'a'; MOST_FILE_BYTES as usize + 1]).unwrap();
    let looked = seen(&root, GLOB).unwrap();
    assert_eq!(looked.files, 2);
    write(&root, "src/a.rs", "fn a() { 2 }");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, looked.fingerprint, "the small file is still told by what is in it");
}

#[test]
fn replacing_a_watched_file_with_its_old_timestamp_is_compared_by_content() {
    let root = project("preserve-time");
    let path = root.join("src/nested/module.rs");
    write(&root, "src/nested/module.rs", "abcd");
    let at = path.metadata().unwrap().modified().unwrap();
    let mut cache = Cache::default();
    let mut scan = || Disk.look(&root, GLOB, &mut cache).unwrap();
    let original = scan();
    assert_eq!(original.files, 1);
    for text in ["abcd", "axcd", "abcd"] {
        let next = root.join("replacement");
        std::fs::write(&next, text).unwrap();
        std::fs::File::options().write(true).open(&next).unwrap().set_modified(at).unwrap();
        crate::os_fs::rename_over(next, &path).unwrap();
        let now = scan();
        assert_eq!(now == original, text == "abcd");
        assert_eq!(now, seen(&root, GLOB).unwrap());
    }
}

#[test]
fn a_literal_prefix_respects_ignored_ancestors_and_nested_exceptions() {
    let root = project("ancestor-rules");
    std::fs::create_dir(root.join(".git")).unwrap();
    write(&root, ".gitignore", "/packages/private/\n");
    write(&root, "packages/.gitignore", "/shared/*.rs\n!/shared/public.rs\n");
    write(&root, "packages/shared/public.rs", "visible");
    write(&root, "packages/shared/internal.rs", "ignored");
    write(&root, "packages/private/lib.rs", "ignored");
    let before = seen(&root, "packages/shared/*.rs").unwrap();
    assert_eq!(before.files, 1);
    assert_eq!(seen(&root, "packages/private/*.rs").unwrap().files, 0);
    write(&root, "packages/shared/internal.rs", "edited");
    assert_eq!(seen(&root, "packages/shared/*.rs").unwrap(), before);
    write(&root, "packages/.gitignore", "");
    assert_eq!(seen(&root, "packages/shared/*.rs").unwrap().files, 2);
}

#[test]
fn a_file_in_place_of_the_watch_folder_is_an_incomplete_scan_until_repaired() {
    let root = project("blocked-prefix");
    write(&root, "src/main.rs", "saved");
    let mut cache = Cache::default();
    let mut scan = || Disk.look(&root, GLOB, &mut cache);
    let before = scan().unwrap();
    std::fs::rename(root.join("src"), root.join("parked")).unwrap();
    write(&root, "src", "unrelated");
    assert!(matches!(scan(), Err(Trouble::Unreadable(_))));
    std::fs::remove_file(root.join("src")).unwrap();
    std::fs::rename(root.join("parked"), root.join("src")).unwrap();
    assert_eq!(scan().unwrap(), before);
}

#[cfg(unix)]
#[test]
fn a_link_in_a_literal_prefix_cannot_redirect_the_watch_to_another_project_subtree() {
    let root = project("prefix-link");
    write(&root, "real/data/item.rs", "local");
    std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();
    assert!(matches!(seen(&root, "alias/data/*.rs"), Err(Trouble::Unreadable(_))));
    assert_eq!(seen(&root, "real/data/*.rs").unwrap().files, 1);
}

#[test]
fn an_explicit_dot_folder_does_not_opt_in_its_hidden_descendants() {
    let root = project("dot-prefix");
    write(&root, ".tools/rules/a.rs", "visible");
    write(&root, ".tools/rules/.private/b.rs", "hidden");
    assert_eq!(seen(&root, ".tools/rules/**/*.rs").unwrap().files, 1);
    assert_eq!(seen(&root, "**/*.rs").unwrap().files, 0);
}
