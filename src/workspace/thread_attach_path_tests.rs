//! What the window finds when it looks at the folder that was chosen for a Thread to go on in (`look_at_target`), and what it makes of the folder that the new program says it works in
//! (`untidied`, `proof`), on the disk of the system the tests run on. On Windows a folder has more than one spelling: the drive letter in either case, `/` or `\` between the parts, a name in
//! capitals or in small letters, a path that begins with `\\?\`, dots and steps back; and some words are no folder at all (a drive's own current folder `C:`, a name that Windows keeps for
//! a device). A Unix tells apart what Windows does not (a folder in capitals is another folder there), so what is said of the spellings that only Windows takes for one place is said under
//! `cfg!(windows)`. Only folders of a test's own are looked at, and the root of a drive: no path of a share, a device or another computer is given to the disk here (`os_fs::is_far`: to ask the
//! disk about one is to go to the network).

use super::*;
use crate::testkit::scratch::Scratch;

/// A name with blanks, Cyrillic letters, a dash, an accent and Japanese letters: what a project of a person may be called.
const APP: &str = "Мой проект \u{2014} app é 日本";

/// A disk of this test's own: the folder that the Threads of no project are made under, with two Threads in it, and a project that has a name beyond ASCII and a file in it.
struct Disk {
    _own: Scratch,
    root: PathBuf,
    threads: PathBuf,
    thread: PathBuf,
    beside: PathBuf,
    app: PathBuf,
}

fn disk(name: &str) -> Disk {
    let own = Scratch::new(name);
    let root = crate::os_fs::canonical(own.create()).expect("the folder of the test is there");
    let threads = root.join("threads");
    let thread = threads.join("2026-12-15-0455-a1b2c3");
    let beside = threads.join("2026-12-15-0456-d4e5f6");
    let app = root.join(APP);
    for folder in [&thread, &beside, &app.join("notes")] {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    std::fs::write(app.join("notes").join("plan.txt"), "ALPHA plan").expect("a file");
    Disk { _own: own, root, threads, thread, beside, app }
}

/// What the look makes of `picked` for the Thread of `disk`.
fn look(disk: &Disk, picked: &Path) -> Looked {
    look_at_target(picked, &disk.thread, &disk.threads)
}

/// The ways that a person, a program or a list can write the place of `dir`, a folder that is there: the first is as the disk has it.
fn spellings(dir: &Path) -> Vec<(&'static str, PathBuf)> {
    let text = dir.to_string_lossy().into_owned();
    let name = dir.file_name().expect("a folder with a name").to_owned();
    let parent = dir.parent().expect("a folder with a parent");
    let mut all = vec![
        ("as the disk has it", dir.to_path_buf()),
        ("with a separator at its end", PathBuf::from(format!("{text}{}", std::path::MAIN_SEPARATOR))),
        ("with a dot in it", parent.join(".").join(&name)),
        ("with a step back in it", parent.join("..").join(parent.file_name().expect("a parent with a name")).join(&name)),
    ];
    if cfg!(windows) {
        let drive_small = format!("{}{}", text[..1].to_lowercase(), &text[1..]);
        all.extend([
            ("with slashes", PathBuf::from(text.replace('\\', "/"))),
            ("in capitals", PathBuf::from(text.to_uppercase())),
            ("in small letters", PathBuf::from(text.to_lowercase())),
            ("with the drive in the other case", PathBuf::from(drive_small)),
            ("in the long spelling", PathBuf::from(format!(r"\\?\{text}"))),
        ]);
    }
    all
}

/// What is in a folder and below it, by name from it, with the words of each file: the disk as it stands, to say that a look left it as it was.
fn listing(dir: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, base: &Path, into: &mut Vec<(String, String)>) {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir).expect("a folder").map(|entry| entry.expect("an entry").path()).collect();
        found.sort();
        for path in found {
            let name = path.strip_prefix(base).expect("below the base").to_string_lossy().into_owned();
            if path.is_dir() {
                into.push((format!("{name}/"), String::new()));
                walk(&path, base, into);
            } else {
                into.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    let mut all = Vec::new();
    walk(dir, dir, &mut all);
    all
}

#[test]
fn a_folder_is_found_by_the_spelling_the_disk_has_for_it_whichever_way_the_pick_was_written() {
    let d = disk("attach-spellings");
    let wanted = Looked::Folder { place: d.app.clone(), same: false, scratch: false };
    for (how, picked) in spellings(&d.app) {
        assert_eq!(look(&d, &picked), wanted, "{how}: {picked:?}");
        assert_eq!(target_of(look(&d, &picked)), Ok(d.app.clone()), "{how}: {picked:?}");
    }
}

#[test]
fn the_folder_the_thread_works_in_and_the_folders_of_the_other_threads_of_no_project_are_known_by_every_spelling_and_the_folders_beside_them_are_not_taken_for_them() {
    let d = disk("attach-own-folders");
    for (how, picked) in spellings(&d.thread) {
        assert_eq!(target_of(look(&d, &picked)), Err(Refusal::SameFolder), "{how}: {picked:?}");
    }
    for (how, picked) in spellings(&d.beside) {
        assert_eq!(target_of(look(&d, &picked)), Err(Refusal::ScratchTarget), "{how}: {picked:?}");
    }
    assert_eq!(target_of(look(&d, &d.threads)), Err(Refusal::ScratchTarget), "the folder that holds them all is no place for a Thread of a project either");
    // A folder that only begins as the name of the folder of the Threads does, and a folder inside a project, are folders to go on in.
    let lookalike = d.root.join("threads-and-more");
    std::fs::create_dir_all(&lookalike).expect("a folder");
    let inside = d.app.join("notes");
    for folder in [&lookalike, &inside] {
        assert_eq!(target_of(look(&d, folder)), Ok(folder.clone()), "{folder:?}");
    }
}

#[test]
fn the_root_of_a_drive_is_a_folder_like_another_in_every_spelling_it_has() {
    let here = crate::os_fs::canonical(std::env::current_dir().expect("the folder of the test")).expect("it is there");
    let top = here.ancestors().last().expect("a path has a root").to_path_buf();
    let d = disk("attach-drive-root");
    let mut spelt = vec![top.clone()];
    if cfg!(windows) {
        let text = top.to_string_lossy().into_owned();
        spelt.extend([PathBuf::from(text.to_lowercase()), PathBuf::from(text.replace('\\', "/")), PathBuf::from(format!(r"\\?\{text}"))]);
    }
    let wanted = Looked::Folder { place: top.clone(), same: false, scratch: false };
    for picked in spelt {
        assert_eq!(look(&d, &picked), wanted, "{picked:?}");
    }
}

#[test]
fn a_folder_that_is_gone_a_file_and_a_path_through_a_file_are_refused_and_the_disk_is_left_as_it_was() {
    let d = disk("attach-no-folder");
    let file = d.app.join("notes").join("plan.txt");
    let gone = d.root.join("was-here");
    std::fs::create_dir_all(&gone).expect("a folder");
    std::fs::remove_dir_all(&gone).expect("taken away again");
    let before = listing(&d.root);
    let cases = [
        ("a folder that is gone", gone, Refusal::TargetGone),
        ("a file", file.clone(), Refusal::NotAFolder),
        ("a path that runs through a file", file.join("inside"), Refusal::TargetGone),
    ];
    for (what, picked, why) in cases {
        assert_eq!(target_of(look(&d, &picked)), Err(why), "{what}: {picked:?}");
    }
    assert_eq!(listing(&d.root), before, "the look made, moved and changed nothing");
}

/// What the system makes of a path that is no whole path, asked through the call that the look begins with (`os_fs::canonical`): a place of the program that asks, which no one chose. The look
/// turns such a pick away before the disk is asked.
#[test]
fn a_pick_that_is_no_whole_path_is_a_place_of_the_program_for_the_system_and_the_look_turns_it_away() {
    let here = crate::os_fs::canonical(std::env::current_dir().expect("the folder of the test")).expect("it is there");
    assert_eq!(crate::os_fs::canonical(".").ok(), Some(here.clone()), "a dot is the folder that this program is in, by what the system says of it");
    let d = disk("attach-not-whole");
    let mut not_whole: Vec<(&str, PathBuf)> = vec![("a dot", PathBuf::from(".")), ("a step back", PathBuf::from("..")), ("no word at all", PathBuf::new()), ("a name that is in the folder of the program", PathBuf::from("src"))];
    if cfg!(windows) {
        let drive = here.components().next().expect("a path of Windows begins with its drive").as_os_str().to_string_lossy().into_owned();
        // The system keeps a current folder for each drive, and a letter with a colon is that folder; a backslash alone is the root of the drive that the program is on.
        assert_eq!(crate::os_fs::canonical(&drive).ok(), Some(here.clone()), "{drive} is the folder that the program has on its drive");
        assert_eq!(crate::os_fs::canonical(r"\").ok(), Some(PathBuf::from(format!(r"{drive}\"))), "a backslash is the root of the drive of the program");
        not_whole.extend([
            ("a drive with a colon", PathBuf::from(&drive)),
            ("a name on a drive with no root", PathBuf::from(format!("{drive}src"))),
            ("the root of the drive of the program", PathBuf::from(r"\")),
            ("a folder from the root of the drive of the program", PathBuf::from(r"\Windows")),
            ("a name that Windows keeps for a device", PathBuf::from("NUL")),
        ]);
    }
    for (what, picked) in not_whole {
        assert_eq!(look(&d, &picked), Looked::NotAFolder, "{what}: {picked:?}");
        assert_eq!(target_of(look(&d, &picked)), Err(Refusal::NotAFolder), "{what}");
    }
}

#[test]
fn a_folder_that_the_program_tells_with_a_tilde_is_turned_back_into_the_folder_by_the_home_the_window_has_and_by_nothing_else() {
    let home = if cfg!(windows) { PathBuf::from(r"C:\Users\Иван Петров") } else { PathBuf::from("/home/Иван Петров") };
    let place = home.join("Мой проект").join("app");
    let said = |told: &str| untidied(told, Some(&home));
    // The engine writes the home as `~` and what is under it with `/` (`tidy_home_in`), on every system.
    assert_eq!(Path::new(&said("~")), home.as_path());
    assert_eq!(Path::new(&said("~/Мой проект/app")), place.as_path());
    assert_eq!(Path::new(&said("~/Мой проект/app/")), place.as_path(), "a slash at its end is no other folder");
    if cfg!(windows) {
        assert_eq!(Path::new(&said(r"~\Мой проект\app")), place.as_path(), "a person writes the parts with backslashes");
    }
    // What is not under the home as a whole name is left as it was told, and so is any whole path; no home known, no change.
    assert_eq!(said("~2/Мой проект"), "~2/Мой проект");
    assert_eq!(said("~someone/x"), "~someone/x");
    let whole = place.to_string_lossy().into_owned();
    assert_eq!(said(&whole), whole);
    assert_eq!(untidied("~/x", None), "~/x");

    let told = |folder: &str| Told { ready: true, session: Some("sess-1".into()), folder: Some(said(folder)), users: 3, ..Told::default() };
    for folder in ["~/Мой проект/app", "~/Мой проект/app/"] {
        assert_eq!(proof("sess-1", &place, 3, &told(folder), None, Duration::ZERO), Proof::Done, "{folder}");
    }
    // Another folder under the home is another folder: the disk is asked, and the Thread stays where the disk says that it is not the one that was chosen.
    let other = told("~/Мой проект/other");
    let Proof::Look(asked) = proof("sess-1", &place, 3, &other, None, Duration::ZERO) else { panic!("a folder that is spelt otherwise is asked of the disk") };
    assert_eq!(Path::new(&asked), home.join("Мой проект").join("other"));
    assert_eq!(proof("sess-1", &place, 3, &other, Some(false), Duration::ZERO), Proof::Refuse(Refusal::OtherFolder));
    assert_eq!(proof("sess-1", &place, 3, &other, Some(true), Duration::ZERO), Proof::Done, "and where the disk says that it is one, it is");
}

/// What the program says of its folder is a path of unknown provenance: where it is a share or a device that was not chosen, the disk is not asked about it, for to read it is to go to the network.
/// The proof is made of words alone here (`proof` reads no disk), so no path of a share or a device is given to the system by this test.
#[test]
fn a_folder_that_the_program_says_on_a_share_or_a_device_is_refused_by_its_words_and_never_asked_of_the_disk() {
    let place = if cfg!(windows) { PathBuf::from(r"C:\Users\Иван Петров\Мой проект") } else { PathBuf::from("/home/ivan/app") };
    let told = |folder: &str| Told { ready: true, session: Some("sess-1".into()), folder: Some(folder.into()), users: 3, ..Told::default() };
    let ask = |folder: &str, same: Option<bool>| proof("sess-1", &place, 3, &told(folder), same, Duration::ZERO);
    if cfg!(windows) {
        let far = [
            r"\\server\share\Мой проект",
            r"\\SERVER\share$\x",
            r"//server/share/x",
            r"\\?\UNC\server\share\x",
            r"\\.\COM1",
            r"\\.\C:\Users\Иван Петров\Мой проект",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\x",
        ];
        for folder in far {
            assert_eq!(ask(folder, None), Proof::Refuse(Refusal::OtherFolder), "{folder}: no look at the disk is asked for");
            assert_eq!(ask(folder, Some(true)), Proof::Refuse(Refusal::OtherFolder), "{folder}: and an answer of the disk that said it is the same is not waited for");
        }
        // What is of the drives of this computer is asked of the disk as it was, once, where its spelling is another one.
        for near in [r"c:\users\иван петров\мой проект", r"\\?\C:\Users\Иван Петров\Мой проект", r"C:\Users\Иван Петров\Мой проект\..\Мой проект"] {
            assert_eq!(ask(near, None), Proof::Look(near.to_string()), "{near}");
        }
        // A project that was chosen on a share is a place of that share: its own spelling is it, and another spelling of it is asked of the disk like any other.
        let on_share = Path::new(r"\\server\share\app");
        let at = |folder: &str, same: Option<bool>| proof("sess-1", on_share, 3, &told(folder), same, Duration::ZERO);
        assert_eq!(at(r"\\server\share\app", None), Proof::Done);
        assert_eq!(at(r"\\SERVER\share\app", None), Proof::Look(r"\\SERVER\share\app".to_string()));
        assert_eq!(at(r"\\server\other\app", None), Proof::Refuse(Refusal::OtherFolder), "another share is none that was chosen");
    } else {
        // A Unix has no such path: every folder that a program names is a folder of this computer, and a spelling that is not the one that was chosen is asked of the disk.
        assert_eq!(ask("//server/share/x", None), Proof::Look("//server/share/x".to_string()));
    }
}

#[test]
fn a_folder_that_the_program_says_in_another_spelling_is_asked_of_the_disk_and_is_the_folder_where_the_disk_says_so() {
    let d = disk("attach-told");
    let told = |folder: String| Told { ready: true, session: Some("sess-1".into()), folder: Some(folder), users: 3, ..Told::default() };
    for (how, spelt) in spellings(&d.app) {
        let said = spelt.to_string_lossy().into_owned();
        // `proof` decides by the words where it can (the same parts of a path) and asks for the answer of the disk, once, where it cannot.
        let decided = match proof("sess-1", &d.app, 3, &told(said.clone()), None, Duration::ZERO) {
            Proof::Done => true,
            Proof::Look(asked) => {
                assert_eq!(asked, said, "{how}");
                same_place(&asked, &d.app)
            }
            other => panic!("{how}: {said}: {other:?}"),
        };
        assert!(decided, "{how}: {said}");
        assert_eq!(proof("sess-1", &d.app, 3, &told(said.clone()), Some(true), Duration::ZERO), Proof::Done, "{how}");
    }
    let beside = d.root.join(format!("{APP}-2"));
    std::fs::create_dir_all(&beside).expect("a folder");
    assert!(!same_place(&beside.to_string_lossy(), &d.app), "a folder that is called nearly the same is another folder");
    assert!(!same_place(&d.root.join("never-made").to_string_lossy(), &d.app), "and a folder that is not there is none");
}
