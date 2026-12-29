//! What the system's `tar` says of a zip that it cannot open names the place of that zip, and a person whose profile folder has a Russian name meets that name there: `tar` writes it in the ANSI page of
//! the computer, which is not UTF-8. This runs the real `tar`, so it is for Windows.

#![cfg(windows)]

use crate::testkit::scratch::fresh;

/// The ANSI page of this computer, in which the `tar` of Windows writes a path that is in what it says (a number such as 1251 for Russian, 1252 for Western Europe, 65001 where the system speaks UTF-8).
fn ansi_page() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetACP() -> u32;
    }
    // SAFETY: the call takes nothing and says the number of a setting of the system.
    unsafe { GetACP() }
}

/// A person whose profile folder has a Russian name (`C:\Users\` and a first name in Russian letters) meets that name in what the system's `tar` says of a zip that it cannot open: it names the path in the
/// ANSI page of the computer, and a name in the bytes of windows-1251 is no UTF-8, so it was read as a row of replacement marks where the name of the folder was, in the sentence of the card.
#[test]
fn what_tar_says_of_a_zip_it_cannot_open_keeps_the_russian_name_of_a_folder_of_the_profile() {
    let page = ansi_page();
    if page != 1251 {
        println!("SKIPPED: the ANSI page of this computer is {page}: only windows-1251 holds Russian letters in single bytes, and tar cannot write them in another");
        return;
    }
    let world = fresh("win-install-words-ansi");
    let name = "\u{418}\u{432}\u{430}\u{43d}";
    let folder = world.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let said = super::unzip::names_of(&folder.join("cursio-9.9.9-windows-x64.zip")).unwrap_err();
    assert!(said.starts_with("tar could not read the zip: "), "{said}");
    assert!(said.contains(name), "the name of the folder is in the sentence: {said}");
    assert!(!said.contains('\u{fffd}'), "and no letter of it is lost: {said}");
}

/// The zip as it is, with the flag of UTF-8 names (bit 11 of the flags of an entry, in its local header and in its central one) set on every entry: what a program that writes a name in letters sets,
/// and what `tar` needs to read the letters of the name and not its bytes.
fn with_utf8_names(mut zip: Vec<u8>) -> Vec<u8> {
    for at in 0..zip.len().saturating_sub(10) {
        match zip[at..at + 4] {
            [0x50, 0x4b, 0x03, 0x04] => zip[at + 7] |= 0x08,
            [0x50, 0x4b, 0x01, 0x02] => zip[at + 9] |= 0x08,
            _ => {}
        }
    }
    zip
}

/// The names that `tar` lists are in the ANSI page as well: a zip that holds a name in Russian letters is refused (no release has one), and the sentence that refuses it names the file in the letters that it
/// has, where the names were read as UTF-8 and the four letters of a first name came out as four replacement marks.
#[test]
fn a_name_in_russian_letters_in_a_refused_zip_is_told_in_its_letters_and_not_as_replacement_marks() {
    let page = ansi_page();
    if page != 1251 {
        println!("SKIPPED: the ANSI page of this computer is {page}: only windows-1251 holds Russian letters in single bytes, and tar cannot write them in another");
        return;
    }
    let world = fresh("win-install-words-ansi-names");
    let name = "\u{418}\u{432}\u{430}\u{43d}.txt";
    let entries = [("9.9.9/cursio.exe".to_string(), b"MZ".to_vec()), (name.to_string(), b"x".to_vec())];
    let zip = super::zip_tests::write_zip(&world, "a-name-in-letters.zip", &entries);
    std::fs::write(&zip, with_utf8_names(std::fs::read(&zip).unwrap())).unwrap();
    let listed = super::unzip::names_of(&zip).unwrap();
    assert!(listed.iter().any(|one| one == name), "tar lists the name in its letters: {listed:?}");
    let refused = super::unzip::check_names("9.9.9", &listed).unwrap_err();
    assert!(refused.contains(name) && !refused.contains('\u{fffd}'), "the sentence names the file as it is called: {refused}");
}

/// The guard of the class: what `tar` wrote becomes text in one place, `tar_text`, whose own last resort is the one `from_utf8_lossy` of the file. A second one (the list of the names was read so, and the
/// four letters of a first name came out as four marks) is a place that reads the ANSI page as UTF-8 again.
#[test]
fn what_tar_wrote_is_turned_into_text_in_one_place_only() {
    let source = crate::testkit::tree::read("core/src/win_install/unzip.rs");
    assert_eq!(source.matches("String::from_utf8_lossy(").count(), 1, "read what `tar` wrote with `tar_text`, which knows the ANSI page");
}
