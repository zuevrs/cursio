//! Looking at the files of a project on a Windows disk: what an account of Windows can make with no right of its own (a junction) never takes a look out of the project, a file that another
//! program keeps for itself is no change while the look remembers it, one project told in two spellings is one look, and names with Russian letters and blanks are files like any other. Every
//! look here is made on a folder of the test's own. A path longer than old programs of Windows can hold is no hindrance, in the project or to a file of it.

use super::watch::{Cache, Disk, Eyes, Seen, Trouble};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

const GLOB: &str = "src/**/*.rs";

fn project(tag: &str) -> PathBuf {
    crate::testkit::scratch::fresh_project(&format!("assistant-triggers-watch-windows-{tag}"))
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

/// A junction at `link` to the folder `to`: the link that an account makes with no right of its own.
fn junction(to: &Path, link: &Path) {
    crate::os_fs::link_folder(to, link).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
}

#[test]
fn nothing_outside_the_project_is_looked_at_even_through_a_junction() {
    let root = project("junction");
    let outside = root.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("x.rs"), "fn x() {}").unwrap();
    write(&root, "src/a.rs", "fn a() {}");
    junction(&outside, &root.join("src").join("link"));
    let before = seen(&root, GLOB).unwrap();
    assert_eq!(before.files, 1, "what is behind the junction is not a file of the project");
    std::fs::write(outside.join("x.rs"), "fn x() { changed }").unwrap();
    assert_eq!(seen(&root, GLOB).unwrap(), before, "and a change of it is no change of the project");
    std::fs::remove_dir_all(root.join("src")).unwrap();
    assert!(outside.join("x.rs").exists(), "taking the folder away took the junction and not what it led to");
    junction(&outside, &root.join("src"));
    let looked = seen(&root, GLOB);
    assert!(matches!(looked, Err(Trouble::Unreadable(_))), "a folder that is a junction to elsewhere is refused: {looked:?}");
}

#[test]
fn a_file_that_another_program_keeps_for_itself_is_no_change_while_the_look_remembers_it() {
    let root = project("held");
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, "src/b.rs", "fn b() {}");
    let mut cache = Cache::default();
    let before = Disk.look(&root, GLOB, &mut cache).unwrap();
    // Windows lets a program keep a file so that no other program opens it, not even to read it.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(root.join("src").join("a.rs")).unwrap();
    assert!(std::fs::File::open(root.join("src").join("a.rs")).is_err(), "the file is kept: it cannot be opened for a look");
    assert_eq!(Disk.look(&root, GLOB, &mut cache).unwrap(), before, "what was read is not read again while the size and the time are as they were");
    drop(held);
    assert_eq!(Disk.look(&root, GLOB, &mut cache).unwrap(), before, "and when it is let go it is still what it was");
}

#[test]
fn one_project_told_with_the_drive_in_the_other_case_or_with_slashes_is_one_look() {
    let root = project("spelling");
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, "src/deep/b.rs", "fn b() {}");
    let first = seen(&root, GLOB).unwrap();
    assert_eq!(first.files, 2);
    let text = root.to_string_lossy().into_owned();
    assert_eq!(text.as_bytes().get(1), Some(&b':'), "the scratch place of the test begins with a drive: {text}");
    let drive = text.chars().next().unwrap();
    let other = if drive.is_ascii_uppercase() { drive.to_ascii_lowercase() } else { drive.to_ascii_uppercase() };
    let spellings = [format!("{other}{}", &text[1..]), text.replace('\\', "/"), format!("{other}{}", text[1..].replace('\\', "/"))];
    for spelling in &spellings {
        assert_eq!(seen(Path::new(spelling), GLOB).unwrap(), first, "{spelling}: the same files are the same look");
    }
}

#[test]
fn files_with_russian_letters_and_blanks_in_their_names_are_looked_at_and_told_by_their_names() {
    let root = project("names");
    let one = "src/папка с пробелом/файл один.rs";
    write(&root, "src/a.rs", "fn a() {}");
    write(&root, one, "fn one() {}");
    let before = seen(&root, GLOB).unwrap();
    assert_eq!(before.files, 2, "a name that is not ASCII, with blanks in it, is a file of the project as any other");
    write(&root, one, "fn one() { 2 }");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before.fingerprint, "an edit of it");
    write(&root, one, "fn one() {}");
    assert_eq!(seen(&root, GLOB).unwrap(), before, "put back, it is what it was");
    assert_eq!(seen(&root, "src/папка с пробелом/*.rs").unwrap().files, 1, "a glob that names the folder as it is written finds it");
    std::fs::rename(root.join("src").join("папка с пробелом"), root.join("src").join("папка")).unwrap();
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before.fingerprint, "the same content under another name");
}

/// `under` and below it six folders of forty letters: a path far past the 260 characters that old programs of Windows can hold.
fn past_the_old_limit(under: &Path) -> PathBuf {
    let mut deep = under.to_path_buf();
    for n in 1..=6 {
        deep = deep.join(format!("{}{n}", "d".repeat(40)));
    }
    deep
}

#[test]
fn a_project_whose_own_path_is_past_the_old_limit_is_looked_at_as_any_other_and_a_change_in_it_is_seen() {
    let top = crate::testkit::scratch::fresh("assistant-triggers-watch-windows-deep-project");
    let root = past_the_old_limit(&top.join("work")).join("app");
    write(&root, "src/a.rs", "fn a() {}");
    assert!(root.to_string_lossy().chars().count() > 300, "the way to the project is long: {root:?}");
    let before = seen(&root, GLOB).unwrap();
    assert_eq!(before.files, 1);
    write(&root, "src/a.rs", "fn a() { 2 }");
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before.fingerprint, "an edit of the file is seen");
    write(&root, "src/a.rs", "fn a() {}");
    assert_eq!(seen(&root, GLOB).unwrap(), before, "put back, it is what it was");
}

#[test]
fn a_file_past_the_old_limit_inside_a_project_is_a_file_of_the_project_and_a_change_in_it_is_seen() {
    let root = project("deep-file");
    let deep = past_the_old_limit(&root.join("src"));
    write(&root, "src/b.rs", "fn b() {}");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("a.rs"), "fn a() {}").unwrap();
    assert!(deep.join("a.rs").to_string_lossy().chars().count() > 300, "the way to the file is long: {deep:?}");
    let before = seen(&root, GLOB).unwrap();
    assert_eq!(before.files, 2, "the file at the end of the long way is one of the files of the project");
    std::fs::write(deep.join("a.rs"), "fn a() { 2 }").unwrap();
    assert_ne!(seen(&root, GLOB).unwrap().fingerprint, before.fingerprint, "an edit of it is seen");
    std::fs::write(deep.join("a.rs"), "fn a() {}").unwrap();
    assert_eq!(seen(&root, GLOB).unwrap(), before, "put back, it is what it was");
}
