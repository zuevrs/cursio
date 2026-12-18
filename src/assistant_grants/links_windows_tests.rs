//! Files that a task is told to read, on a Windows disk: the tests of `refs_tests`, `policy_tests` and `handoffs_tests` that make a link to a FILE are run by a Unix only, since Windows asks a right
//! for that which an ordinary account has not. These make what such an account can make, a link to a FOLDER (a junction), and tell the same names the way Windows writes them (the other letters,
//! the backslash). Every folder is a scratch folder of the test's own; no agent is started and nothing is asked of the network.

use super::fixtures::Setup;
use super::record::State;
use super::refs::{Kind, Why, resolve, still_holds};
use super::refusal::Refused;
use super::rig::{Rig, Wants, say_yes, thread_of};
use crate::assistant_tasks::refusal::Refused as Tasks;
use std::path::{Path, PathBuf};

/// A link at `at` to the folder `to`, as an account makes one with no right of its own: a junction, where a symbolic link is refused.
fn link(to: &Path, at: &Path) {
    crate::os_fs::link_folder(to, at).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
}

/// A folder that is not the project's, beside it, with files in it.
fn elsewhere(beside: &Path) -> PathBuf {
    let place = beside.join("elsewhere");
    std::fs::create_dir_all(&place).unwrap();
    for name in ["notes.txt", "a.txt", "lib.rs"] {
        std::fs::write(place.join(name), "not the project's\n").unwrap();
    }
    place
}

#[test]
fn a_folder_link_that_leads_out_of_the_project_is_outside_and_so_is_every_file_under_it() {
    let world = Setup::new("win-links-out");
    let place = elsewhere(world.folder.parent().unwrap());
    link(&place, &world.folder.join("out"));
    assert_eq!(resolve(&world.folder, "out"), Err(Why::Outside), "the link itself");
    assert_eq!(resolve(&world.folder, "out/notes.txt"), Err(Why::Outside), "a file under it");
    assert_eq!(resolve(&world.folder, r"out\notes.txt"), Err(Why::Outside), "the same, with the backslash that Windows writes");

    link(&world.folder, &world.folder.join("again"));
    assert_eq!(resolve(&world.folder, "again"), Err(Why::Outside), "the project itself is no reference, by whatever way it is reached");
    assert_eq!(resolve(&world.folder, "again/src/lib.rs").map(|one| one.real), Ok("src/lib.rs".to_string()), "a way that comes back into the project ends at the file that is there");
    std::fs::remove_dir(world.folder.join("again")).unwrap();
    std::fs::remove_dir(world.folder.join("out")).unwrap();
    assert!(place.join("notes.txt").exists(), "taking a link away takes the link and not what it led to");
}

#[test]
fn a_folder_link_to_a_folder_of_secrets_or_of_git_is_known_by_where_it_leads() {
    let world = Setup::new("win-links-secret");
    world.make(".aws/config", "[default]\n");
    world.make(".git/config", "[core]\n");
    link(&world.folder.join(".aws"), &world.folder.join("innocent"));
    link(&world.folder.join(".git"), &world.folder.join("history"));
    assert_eq!(resolve(&world.folder, "innocent/config"), Err(Why::Credential), "its name says nothing and what it leads to does");
    assert_eq!(resolve(&world.folder, "innocent"), Err(Why::Credential), "the folder is one of logins as well");
    assert_eq!(resolve(&world.folder, "history/config"), Err(Why::GitInternals));
    assert_eq!(resolve(&world.folder, r"history\config"), Err(Why::GitInternals), "told with the backslash");
}

#[test]
fn a_folder_link_put_where_a_folder_was_is_a_swap_and_one_that_leaves_is_outside() {
    let world = Setup::new("win-links-swap");
    world.make("docs/a.txt", "one\n");
    world.make("more/a.txt", "two\n");
    let place = elsewhere(world.folder.parent().unwrap());
    let shown = resolve(&world.folder, "docs/a.txt").unwrap();
    assert_eq!((shown.kind, shown.real.as_str()), (Kind::File, "docs/a.txt"));

    std::fs::remove_dir_all(world.folder.join("docs")).unwrap();
    link(&world.folder.join("more"), &world.folder.join("docs"));
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Swapped), "it leads to another file of the project now");
    assert_eq!(resolve(&world.folder, "docs/a.txt").map(|one| one.real), Ok("more/a.txt".to_string()), "the link is followed to where the file really is");

    std::fs::remove_dir(world.folder.join("docs")).unwrap();
    assert!(world.folder.join("more/a.txt").exists(), "taking the link away takes the link and not the folder it led to");
    link(&place, &world.folder.join("docs"));
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Outside), "and it leaves the project now");
    std::fs::remove_dir(world.folder.join("docs")).unwrap();
    assert!(place.join("a.txt").exists());
}

#[test]
fn a_path_with_a_drive_a_share_or_a_root_the_way_windows_writes_one_is_no_path_of_the_project() {
    let world = Setup::new("win-not-a-path");
    for raw in [
        r"C:\Windows\win.ini", "C:win.ini", "c:/windows/win.ini", r"\Windows\win.ini", r"\\files\team\a.txt", "//files/team/a.txt", r"\\?\C:\Windows\win.ini", r"\\.\pipe\a", r"..\x",
        r"src\..\..\x", r"src/..\..\x",
    ] {
        assert_eq!(resolve(&world.folder, raw), Err(Why::NotAPath), "{raw:?}");
    }
}

#[test]
fn a_secret_is_left_out_in_every_spelling_that_windows_reads_as_its_name() {
    let world = Setup::new("win-secret-spellings");
    for name in [".env", "token.json", "keys/Server.key", ".git/config"] {
        world.make(name, "x\n");
    }
    // A name is looked at as it was told and again as the disk has it, which is how a trailing dot, a stream of the file and the other letters are found out.
    let told = [
        (".ENV", Why::Credential),
        (".env.", Why::Credential),
        (".env::$DATA", Why::Credential),
        ("token.json.", Why::Credential),
        ("token.json::$DATA", Why::Credential),
        (r"KEYS\SERVER.KEY", Why::Credential),
        (".GIT/config", Why::GitInternals),
        (r".Git\config", Why::GitInternals),
    ];
    for (raw, why) in told {
        assert_eq!(resolve(&world.folder, raw), Err(why), "{raw}");
    }
}

#[test]
fn a_name_that_windows_does_not_allow_or_that_is_a_device_is_no_file_of_the_project() {
    let world = Setup::new("win-no-names");
    for raw in ["src/*.rs", "src/l?b.rs", "src/\"lib.rs\"", "src/<lib>.rs", "src/a|b.rs", "NUL", "src/NUL"] {
        let found = resolve(&world.folder, raw);
        assert!(matches!(found, Err(Why::Unreadable { .. } | Why::Missing)), "{raw:?}: a pattern is no name and a device is no file, and neither is looked for beyond what the disk says: {found:?}");
    }
}

#[test]
fn names_with_russian_letters_and_blanks_are_files_of_the_project_told_by_their_names() {
    let world = Setup::new("win-russian");
    world.make("документы/файл один.md", "слова\n");
    let found = resolve(&world.folder, r"документы\файл один.md").unwrap();
    assert_eq!((found.path.as_str(), found.kind, found.real.as_str()), ("документы/файл один.md", Kind::File, "документы/файл один.md"));
    let folder = resolve(&world.folder, "документы").unwrap();
    assert_eq!((folder.kind, folder.real.as_str()), (Kind::Folder, "документы"));
}

#[test]
fn one_file_told_in_other_letters_with_backslashes_or_through_a_link_inside_the_project_is_one_file_of_the_preview() {
    let rig = Rig::new("win-one-file");
    link(&rig.world.root.join("src"), &rig.world.root.join("lib"));
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = ["src/lib.rs", "SRC/LIB.RS", r"src\lib.rs", "./src/Lib.rs", "src//lib.rs", "lib/lib.rs", "src/other.rs"].map(String::from).to_vec();
    let preview = wants.offer(&rig, &rig.door("run-a")).unwrap().preview.expect("a preview to show");
    let named: Vec<(&str, &str)> = preview.files().iter().map(|one| (one.path.as_str(), one.real.as_str())).collect();
    assert_eq!(named, [("src/lib.rs", "src/lib.rs"), ("src/other.rs", "src/other.rs")], "the first way that a file was told is the one that is shown, where it really lies is the one that is kept");
    assert!(preview.omitted().is_empty(), "the other ways are the same file and are not left out");
    assert!(preview.files().iter().all(|one| one.kind == Kind::File));
}

#[test]
fn a_folder_link_in_the_project_to_a_place_outside_it_leaves_its_files_out_and_says_so() {
    let rig = Rig::new("win-link-out");
    let place = elsewhere(&rig.world.top);
    link(&place, &rig.world.root.join("src/out"));
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/out/notes.txt".to_string(), r"src\out\a.txt".to_string(), "src/lib.rs".to_string()];
    let preview = wants.offer(&rig, &rig.door("run-a")).unwrap().preview.expect("a preview to show");
    let named: Vec<&str> = preview.files().iter().map(|one| one.path.as_str()).collect();
    assert_eq!(named, ["src/lib.rs"]);
    assert_eq!(preview.omitted().len(), 2);
    for gone in ["notes.txt", "a.txt"] {
        assert!(preview.omitted().iter().any(|one| one.what.contains(gone)), "{gone} is listed as left out");
        assert!(!preview.brief().contains(gone), "{gone} does not ride along");
    }
}

#[test]
fn a_folder_that_is_replaced_by_a_link_after_the_yes_is_not_handed_over_and_is_when_it_is_back() {
    let rig = Rig::new("win-swap-after");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/lib.rs".to_string()];
    let offer = wants.offer(&rig, &door).unwrap();
    assert_eq!(offer.preview.as_ref().unwrap().files().len(), 1);
    say_yes(&rig, &door, &offer).unwrap();
    let root = &rig.world.root;
    let seen_by = |code: &str| rig.world.grants.read().log().iter().any(|entry| entry.code.as_deref() == Some(code));

    // The folder is taken away and a link to another folder of the project, with a file of the same name in it, is put in its place.
    std::fs::create_dir_all(root.join("copy")).unwrap();
    std::fs::write(root.join("copy/lib.rs"), "pub fn parse() {}\n").unwrap();
    std::fs::remove_dir_all(root.join("src")).unwrap();
    link(&root.join("copy"), &root.join("src"));
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::NotStarted(_))), "{refused}");
    assert!(seen_by("swapped"), "the guard says what it refused, by its code");
    assert_eq!((rig.agents.threads(), door.grant_of(&offer.operation).unwrap().state), (0, State::Given));

    // The link leads out of the project now.
    std::fs::remove_dir(root.join("src")).unwrap();
    let place = elsewhere(&rig.world.top);
    link(&place, &root.join("src"));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert!(seen_by("outside"), "and what it refused is told as one that leaves");
    assert_eq!((rig.agents.threads(), door.grant_of(&offer.operation).unwrap().state), (0, State::Given));

    // The folder is put back as it was: the same yes is good, and the work is started once.
    std::fs::remove_dir(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn parse() {}\n").unwrap();
    thread_of(door.start(&offer.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn a_folder_that_is_replaced_by_a_link_that_leaves_before_the_yes_is_not_said_yes_to() {
    let rig = Rig::new("win-swap-before");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/lib.rs".to_string()];
    let offer = wants.offer(&rig, &door).unwrap();
    let place = elsewhere(&rig.world.top);
    std::fs::remove_dir_all(rig.world.root.join("src")).unwrap();
    link(&place, &rig.world.root.join("src"));
    let refused = say_yes(&rig, &door, &offer).unwrap_err();
    assert!(matches!(&refused, Refused::Target { path, why: Why::Outside } if path == "src/lib.rs"), "{refused}");
    assert_eq!(door.grant_of(&offer.operation).unwrap().state, State::Offered);
    assert_eq!(rig.agents.threads(), 0);
}
