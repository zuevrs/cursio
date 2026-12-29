//! The zip of an update in a profile whose folders have letters that the ANSI page of the computer has not (a name in Russian letters on a computer of Western Europe, a name with a picture in it on any). The
//! system's `tar` is given its words in that page, so a place with such a letter cannot be named to it: the zip was not found, `tar` could not go into the folder, or, where the page has a plain letter that is
//! near the one that is not, the words named another folder and `tar` wrote into it. The places are given to `tar` another way (`run` with a `Given`). These tests run the real `tar` of the system on zips of text that
//! nothing runs, in folders of their own: the update opens, a zip that is refused leaves the whole profile as it was, and a try that `tar` cannot be started for writes nothing anywhere.

#![cfg(windows)]

use super::{check_names, extract, names_of, told_as_it_is};
use crate::testkit::scratch::fresh;
use crate::win_install::swap_failure_tests::{computer, names};
use crate::win_install::zip_tests::{release, write_zip};
use crate::win_install::{EXE, Install, STAGE};
use std::io;
use std::path::{Path, PathBuf};

/// The name of the folder of a person in `C:\Users` that no ANSI page holds: Russian letters, a space, an accent that the page of a Russian computer has not, a picture that no page has, and brackets.
const ODD: &str = "\u{41f}\u{43e}\u{43b}\u{44c}\u{437}\u{43e}\u{432}\u{430}\u{442}\u{435}\u{43b}\u{44c} T\u{ed}m \u{1f4c1} (\u{442}\u{435}\u{441}\u{442})";

/// A name whose letters are in some pages and not in others, with accents on plain letters: a page that has not them reads it as the plain name of another folder.
const ACCENTED: &str = "\u{dc}nal A\u{11f}a";

/// The program of a build in the zips of these tests: text that stands for one, which nothing runs.
const PROGRAM: &[u8] = b"text that stands for a program, which no test runs";

/// The ANSI page of this computer, as a number such as 1251 for Russian, 1252 for Western Europe, 65001 where the system speaks UTF-8.
fn ansi_page() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetACP() -> u32;
    }
    // SAFETY: the call takes nothing and says the number of a setting of the system.
    unsafe { GetACP() }
}

/// What the ANSI page makes of `text` on its way to a program that is given it as a word of its command line (a letter that the page has not is turned into the nearest that it has, or into `?`), read back as text.
fn as_the_page_reads_it(text: &str) -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WideCharToMultiByte(page: u32, flags: u32, from: *const u16, from_len: i32, to: *mut u8, to_len: i32, default: *const u8, used_default: *mut i32) -> i32;
    }
    let letters: Vec<u16> = text.encode_utf16().collect();
    let mut bytes = vec![0u8; letters.len() * 4];
    let (from_len, room) = (i32::try_from(letters.len()).unwrap(), i32::try_from(bytes.len()).unwrap());
    // SAFETY: the call reads `from_len` letters of `letters` and writes at most `room` bytes into `bytes`, which is the room that it has; the two places that it may set are left out.
    let made = unsafe { WideCharToMultiByte(0, 0, letters.as_ptr(), from_len, bytes.as_mut_ptr(), room, std::ptr::null(), std::ptr::null_mut()) };
    super::in_ansi_page(&bytes[..usize::try_from(made).unwrap()]).expect("the page reads its own bytes")
}

/// Every file and folder under `dir`, by its place below `dir`, with what a file holds: what a refused zip must leave as it was.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(base: &Path, dir: &Path, found: &mut Vec<(String, Option<Vec<u8>>)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let place = path.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                found.push((place, None));
                walk(base, &path, found);
            } else {
                found.push((place, Some(std::fs::read(&path).unwrap())));
            }
        }
    }
    let mut found = Vec::new();
    walk(dir, dir, &mut found);
    found
}

/// `tree` of `world` without what is at or below `skip`, which is the build that an update was to add.
fn tree_without(world: &Path, skip: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let skip = skip.strip_prefix(world).unwrap().to_string_lossy().into_owned();
    tree(world).into_iter().filter(|(at, _)| *at != skip && !at.starts_with(&format!("{skip}\\"))).collect()
}

/// The places of a profile as Windows lays them out, with the folder of the person called `name`: the install of Cursio (builds `v1` and `v2`, `v2` current), a second install beside it that is no part of
/// an update of the first, and the folder that the zips of an update come to.
struct Profile {
    world: PathBuf,
    install: Install,
    other: PathBuf,
    updates: PathBuf,
}

fn profile(label: &str, name: &str) -> Profile {
    let world = fresh(label);
    let local = world.join("Users").join(name).join("AppData").join("Local");
    let install = computer(&local.join("Programs").join("Cursio"), &["v1", "v2"], Some("v2"), Some("v1"));
    let other = local.join("Programs").join("Cursio Dev");
    computer(&other, &["v1", "v2", "v3"], Some("v3"), Some("v2"));
    let updates = local.join("Cursio").join("updates");
    std::fs::create_dir_all(&updates).unwrap();
    Profile { world, install, other, updates }
}

/// What `stage_zip` says of `zip` as the build `version`, which must be a refusal that leaves the whole of the profile as it was, the zip and the other install included.
fn refused(profile: &Profile, version: &str, zip: &Path) -> io::Error {
    let before = tree(&profile.world);
    let refusal = profile.install.stage_zip(version, zip).expect_err("the zip is refused");
    assert_eq!(tree(&profile.world), before, "a refused zip leaves nothing behind, in the folder of the builds or beside it: {refusal}");
    refusal
}

#[test]
fn a_place_is_named_to_tar_only_where_the_page_of_the_computer_holds_it() {
    assert!(told_as_it_is(Path::new(r"C:\Users\Plain User\AppData\Local\Programs\Cursio")), "a plain path is told as it is, in every page");
    assert!(told_as_it_is(Path::new("")));
    assert!(!told_as_it_is(Path::new("C:\\Users\\T\u{ed}m \u{1f4c1}\\cursio.zip")), "a picture is in no page, and a place with one is given to tar another way");
    assert!(!told_as_it_is(&Path::new("C:\\Users").join(ODD)));
    // A Russian name is in the page of a Russian computer: it is told as it was before, so that what `tar` says of it has its letters.
    if ansi_page() == 1251 {
        assert!(told_as_it_is(Path::new("C:\\Users\\\u{418}\u{432}\u{430}\u{43d} \u{41f}\u{435}\u{442}\u{440}\u{43e}\u{432}")));
        assert!(!told_as_it_is(Path::new("C:\\Users\\\u{dc}nal")), "an accent that the page has not is no letter of it, whatever its best fit would make of it");
    }
}

#[test]
fn a_release_zip_in_a_profile_outside_the_page_opens_beside_the_builds_and_touches_nothing_else() {
    let profile = profile("win-unzip-outside-page", ODD);
    let root = profile.install.root().to_path_buf();
    let zip = write_zip(&profile.updates, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", PROGRAM));
    assert!(!told_as_it_is(&zip) && !told_as_it_is(&root), "both places are outside the page, so `tar` is not given them by a word: {zip:?}");
    let (before, other_before) = (tree(&profile.world), tree(&profile.other));

    let exe = profile.install.stage_zip("9.9.9", &zip).expect("a release zip opens in such a profile");
    assert_eq!(exe, root.join("9.9.9").join(EXE));
    assert_eq!(std::fs::read(&exe).unwrap(), PROGRAM, "the program is the bytes of the zip");
    assert_eq!(names(&root.join("9.9.9")), [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "cursio.exe"]);
    assert_eq!(names(&root), ["9.9.9", "current", "cursio-launch.exe", "previous", "v1", "v2"], "the folder of the try is gone and nothing of the zip's root is written beside the builds");
    assert_eq!(tree_without(&profile.world, &root.join("9.9.9")), before, "the old builds and their pointers, the zip and the other install are as they were");
    assert_eq!(tree(&profile.other), other_before);
    assert_eq!(profile.install.current().as_deref(), Some("v2"), "an update that is only put beside the others makes nothing current");

    // A build that is there is never written over: the same zip again is refused as there already, and the profile is as the first try left it.
    let again = refused(&profile, "9.9.9", &zip);
    assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "{again}");
}

#[test]
fn a_name_that_the_zip_holds_twice_is_written_once_from_its_first_entry_in_a_profile_outside_the_page() {
    let profile = profile("win-unzip-twice-outside-page", ODD);
    let mut entries = release("9.9.5", PROGRAM);
    entries.push(("9.9.5/cursio.exe".to_string(), b"a second entry of the same name".to_vec()));
    let zip = write_zip(&profile.updates, "twice.zip", &entries);

    // `tar` is asked to keep what is there (`-k`): the second entry does not write over the first, as it does not where the places are named by words.
    let exe = profile.install.stage_zip("9.9.5", &zip).expect("a zip with a name twice opens as it does anywhere");
    assert_eq!(std::fs::read(&exe).unwrap(), PROGRAM, "the first entry is the program");
    assert_eq!(names(&profile.install.root().join("9.9.5")), [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "cursio.exe"]);
}

#[test]
fn the_zip_and_the_folder_of_the_builds_are_each_given_to_tar_whichever_of_them_is_outside_the_page() {
    let world = fresh("win-unzip-one-place-each");
    let (plain, odd) = (world.join("plain"), world.join("Users").join(ODD).join("updates"));
    for dir in [&plain, &odd] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let entries = release("9.9.9", PROGRAM);
    let (plain_zip, odd_zip) = (write_zip(&plain, "release.zip", &entries), write_zip(&odd, "release.zip", &entries));
    assert!(told_as_it_is(&plain_zip) && !told_as_it_is(&odd_zip));

    // The list of the names is the same, read from the zip in either place.
    let listed = names_of(&plain_zip).unwrap();
    assert_eq!(listed.len(), entries.len());
    assert_eq!(names_of(&odd_zip).unwrap(), listed);
    check_names("9.9.9", &listed).unwrap();

    // The files that come out are the same, whichever of the two places the zip and the folder it is opened into are in.
    let mut opened = Vec::new();
    for (zip, folder) in [(&plain_zip, plain.join("into")), (&odd_zip, plain.join("into-odd-zip")), (&plain_zip, odd.join("into")), (&odd_zip, odd.join("into-odd-zip"))] {
        std::fs::create_dir_all(&folder).unwrap();
        extract(zip, &folder).unwrap_or_else(|said| panic!("{zip:?} into {folder:?}: {said}"));
        opened.push(tree(&folder));
    }
    assert!(opened.iter().all(|files| *files == opened[0]), "the same zip gives the same files in each place");
    assert!(opened[0].iter().any(|(at, files)| at == "9.9.9\\cursio.exe" && files.as_deref() == Some(PROGRAM)), "{:?}", opened[0].iter().map(|(at, _)| at).collect::<Vec<_>>());
}

#[test]
fn a_folder_that_the_page_would_read_as_another_folder_is_never_written_in_its_stead() {
    let world = fresh("win-unzip-neighbour");
    // The zip is in a place of plain letters, and the install is in a profile whose name has accents: only the folder that `tar` writes into is a word that the page spoils.
    let zip = write_zip(&world, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", PROGRAM));
    let local = world.join("Users").join(ACCENTED).join("AppData").join("Local").join("Programs");
    let install = computer(&local.join("Cursio"), &["v1", "v2"], Some("v2"), Some("v1"));
    let read_as = as_the_page_reads_it(ACCENTED);
    if read_as == ACCENTED || read_as.contains('?') {
        println!("SKIPPED: the ANSI page of this computer ({}) reads {ACCENTED:?} as {read_as:?}, which is no other folder that this test can make", ansi_page());
        return;
    }
    assert!(!told_as_it_is(install.root()), "a name that the page spoils is not told as it is");
    // The folder that the name is read as is another person's, and a try of the same build is going in their install: its folder of the try is there, and what `tar` writes into it is theirs.
    let neighbour = world.join("Users").join(&read_as).join("AppData").join("Local").join("Programs").join("Cursio");
    std::fs::create_dir_all(neighbour.join(format!("{STAGE}9.9.9"))).unwrap();
    let before = tree(&neighbour);

    install.stage_zip("9.9.9", &zip).expect("the zip opens in the folder that is named, and not in the one that the name is read as");
    assert_eq!(tree(&neighbour), before, "nothing is written in the folder of another person that the page reads the name as");
    assert_eq!(std::fs::read(install.root().join("9.9.9").join(EXE)).unwrap(), PROGRAM);
}

#[test]
fn a_zip_that_is_refused_in_a_profile_outside_the_page_leaves_the_whole_profile_as_it_was() {
    let profile = profile("win-unzip-refused-outside-page", ODD);

    // A path that leaves the folder, an absolute one, a drive, a stream, a back slash, another folder, a device, a name that ends in a dot and a letter outside ASCII: each refuses the WHOLE zip before anything is written.
    for (at, hostile) in ["../escaped.txt", "9.9.8/../../escaped.txt", "/escaped.txt", "C:/escaped.txt", "9.9.8/cursio.exe:stream", "9.9.8\\..\\..\\escaped.txt", "other/cursio.exe", "9.9.8/NUL", "9.9.8/ends.", "9.9.8/\u{e9}.txt"].iter().enumerate() {
        let mut entries = release("9.9.8", PROGRAM);
        entries.push((hostile.to_string(), b"hostile".to_vec()));
        let zip = write_zip(&profile.updates, &format!("hostile-{at}.zip"), &entries);
        let refusal = refused(&profile, "9.9.8", &zip);
        assert!(refusal.to_string().contains("zip"), "{hostile:?}: {refusal}");
    }

    // A zip that names no program, and one that names the wrong build.
    let no_program: Vec<(String, Vec<u8>)> = release("9.9.8", PROGRAM).into_iter().filter(|(name, _)| !name.ends_with(EXE)).collect();
    refused(&profile, "9.9.8", &write_zip(&profile.updates, "no-program.zip", &no_program));
    refused(&profile, "9.9.8", &write_zip(&profile.updates, "wrong-build.zip", &release("9.9.7", PROGRAM)));

    // Plain names that cannot be opened to the end (a file, and then a path through that file): the system's `tar` writes the first two and stops, and what it wrote goes with the folder of the try.
    let half = write_zip(&profile.updates, "half.zip", &[("9.9.7/cursio.exe".to_string(), PROGRAM.to_vec()), ("9.9.7/a".to_string(), b"a file".to_vec()), ("9.9.7/a/b".to_string(), b"under a file".to_vec())]);
    let broken = refused(&profile, "9.9.7", &half).to_string();
    assert!(broken.starts_with("tar could not unpack the zip"), "it was the writing and not the reading that failed: {broken}");

    // A zip that is cut short, a file that is no zip, an empty one and one that is not there.
    let whole = std::fs::read(write_zip(&profile.updates, "whole.zip", &release("9.9.6", PROGRAM))).unwrap();
    let cut = profile.updates.join("cut.zip");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    let cut_short = refused(&profile, "9.9.6", &cut).to_string();
    assert!(cut_short.starts_with("tar could not read the zip") || cut_short.starts_with("tar could not unpack the zip"), "{cut_short}");
    let text = profile.updates.join("not-a-zip.zip");
    std::fs::write(&text, b"this is text and no zip").unwrap();
    let not_a_zip = refused(&profile, "9.9.6", &text).to_string();
    assert!(not_a_zip.starts_with("tar could not read the zip"), "{not_a_zip}");
    let empty = profile.updates.join("empty.zip");
    std::fs::write(&empty, b"").unwrap();
    let nothing = refused(&profile, "9.9.6", &empty).to_string();
    assert!(nothing.contains("zip"), "{nothing}");
    let gone = refused(&profile, "9.9.6", &profile.updates.join("gone.zip")).to_string();
    assert!(gone.starts_with("tar could not read the zip: ") && !gone.contains('\u{fffd}'), "no letter of the folder is lost in what is said: {gone}");

    assert_eq!(names(profile.install.root()), ["current", "cursio-launch.exe", "previous", "v1", "v2"], "no folder of a build and no folder of a try is left");
    assert_eq!(profile.install.versions(), ["v2", "v1"]);
}

#[test]
fn a_try_that_was_cut_in_a_profile_outside_the_page_leaves_the_next_try_a_clean_start_and_the_old_builds_whole() {
    let profile = profile("win-unzip-cut-outside-page", ODD);
    let root = profile.install.root().to_path_buf();
    let zip = write_zip(&profile.updates, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", PROGRAM));
    let (before, other_before) = (tree(&profile.world), tree(&profile.other));

    // What a kill leaves: the folder of the try with a build in it that is whole and was not moved, and a half of a program, and the folder of the build itself with no program.
    let stage = root.join(format!("{STAGE}9.9.9"));
    std::fs::create_dir_all(stage.join("9.9.9")).unwrap();
    std::fs::write(stage.join("9.9.9").join(EXE), b"the program of a try that was cut").unwrap();
    std::fs::write(stage.join("9.9.9").join("cursio.exe.part"), b"half a program").unwrap();
    std::fs::create_dir_all(root.join("9.9.9")).unwrap();
    std::fs::write(root.join("9.9.9").join("LICENSE"), b"left by a cut").unwrap();

    profile.install.stage_zip("9.9.9", &zip).expect("the next try opens the zip again");
    assert_eq!(std::fs::read(root.join("9.9.9").join(EXE)).unwrap(), PROGRAM, "the build is the one in the zip, and nothing that a cut left is in it");
    assert_eq!(std::fs::read(root.join("9.9.9").join("LICENSE")).unwrap(), b"licence LICENSE");
    assert_eq!(names(&root.join("9.9.9")), [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "cursio.exe"]);
    assert!(!stage.exists(), "the folder of the try is gone");
    assert_eq!(tree_without(&profile.world, &root.join("9.9.9")), before, "the old builds and their pointers, the zip and the other install are as they were");
    assert_eq!(tree(&profile.other), other_before);
}

#[test]
fn a_folder_that_tar_cannot_be_started_in_is_a_refusal_that_writes_nothing_anywhere() {
    let profile = profile("win-unzip-no-folder", ODD);
    let zip = write_zip(&profile.updates, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", PROGRAM));
    let stage = profile.install.root().join(format!("{STAGE}9.9.9"));
    let before = tree(&profile.world);

    // A folder that is not there: `tar` is not started, and the name is not read as another.
    let said = extract(&zip, &stage).unwrap_err();
    assert!(said.starts_with("tar did not start"), "{said}");
    assert_eq!(tree(&profile.world), before);

    // A file in its place.
    std::fs::write(&stage, b"a file").unwrap();
    let said = extract(&zip, &stage).unwrap_err();
    assert!(said.starts_with("tar did not start"), "{said}");
    std::fs::remove_file(&stage).unwrap();
    assert_eq!(tree(&profile.world), before);

    // A folder whose path is longer than Windows starts a program in (it is there): `tar` is not started, and nothing is written in it or anywhere else.
    let mut deep = stage.clone();
    while deep.as_os_str().len() < 300 {
        deep.push("d".repeat(50));
    }
    std::fs::create_dir_all(&deep).unwrap();
    if let Err(said) = extract(&zip, &deep) {
        assert!(said.starts_with("tar did not start"), "{said}");
        assert!(tree(&deep).is_empty(), "a folder that tar cannot be started in is no place to write");
    }
    std::fs::remove_dir_all(&stage).unwrap();
    assert_eq!(tree(&profile.world), before, "nothing is written beside the folder that was named");

    // A zip that is not there, with the folder that is: the zip is what cannot be read, and the folder stays empty.
    std::fs::create_dir_all(&stage).unwrap();
    let said = extract(&profile.updates.join("gone.zip"), &stage).unwrap_err();
    assert!(said.starts_with("tar could not read the zip: "), "{said}");
    assert!(tree(&stage).is_empty());
}

#[test]
fn tar_is_started_in_one_place_only_which_is_where_a_place_that_a_word_cannot_say_is_given_another_way() {
    let source = crate::testkit::tree::read("core/src/win_install/unzip.rs");
    assert_eq!(source.matches("os_exec::command(").count(), 1, "start `tar` with `run`, which tells a place by a word only where the page of the computer holds it");
}
