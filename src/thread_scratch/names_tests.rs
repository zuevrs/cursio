//! The two words that stand for the folder of a Thread where its name would be shown (`display_name`): the same folder is always the same two, two folders are almost never alike, and a path that is no
//! folder of a Thread has none, so a folder of a person's own under the same root keeps the name they gave it. And the date that the folder's own name holds, which the tip says (`made_words`).
//! Logic only: the root and the home are given, and the ids of the thousand folders come from a fixed sequence, so that no count here is a matter of luck.

use super::*;
use crate::testkit::scratch::Scratch;
use std::collections::HashSet;

fn utc() -> Zone {
    Zone::posix("UTC0").unwrap()
}

const ROOT: &str = "/data/scratch";

fn thread_folder(id: &str) -> PathBuf {
    Path::new(ROOT).join(format!("2026-11-26-1922-{id}"))
}

fn name(dir: &Path) -> Option<String> {
    display_name_in(Path::new(ROOT), dir)
}

#[test]
fn the_same_folder_is_the_same_two_words_every_time_and_each_is_a_word_of_its_list() {
    let dir = thread_folder("38f27d");
    let first = name(&dir).expect("a folder of a Thread has a name");
    assert_eq!(name(&dir), Some(first.clone()), "asked again, the same folder is the same two words");
    let (adjective, noun) = first.split_once('-').expect("two words with a hyphen between");
    assert!(ADJECTIVES.contains(&adjective) && NOUNS.contains(&noun), "{first}: the first word is of the first list and the second of the second");
    // The words come from the six digits of the id and nothing else: the date and the minute make no difference.
    let other_minute = Path::new(ROOT).join("2025-01-02-0304-38f27d");
    assert_eq!(name(&other_minute), Some(first), "the same id is the same words, whenever the folder was made");
    // And the folder that was made at the same minute with another id is another name.
    assert_ne!(name(&thread_folder("38f27e")), name(&dir));
}

#[test]
fn the_two_lists_are_256_words_each_of_plain_lower_case_letters_and_no_word_is_in_both() {
    for (list, which) in [(&ADJECTIVES, "adjectives"), (&NOUNS, "nouns")] {
        assert_eq!(list.len(), 256, "{which}: the id has a byte for each");
        let distinct: HashSet<&&str> = list.iter().collect();
        assert_eq!(distinct.len(), 256, "{which}: no word twice, or two ids would share a word for nothing");
        assert!(list.iter().all(|word| (3..=9).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_lowercase())), "{which}: plain lower case words that a chip can hold");
    }
    assert!(ADJECTIVES.iter().all(|word| !NOUNS.contains(word)), "no word is in both lists, so `olive-olive` is no name");
}

/// A thousand ids from a fixed sequence (the high bits of a linear congruential generator, which no one guesses and which never repeats in a thousand), so that what the mapping makes of them is a fact.
fn a_thousand_ids() -> Vec<u32> {
    let mut state: u64 = 0x2026_1127;
    (0..1000)
        .map(|_| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((state >> 40) & 0xff_ffff) as u32
        })
        .collect()
}

#[test]
fn a_thousand_folders_have_nearly_a_thousand_different_names() {
    let ids = a_thousand_ids();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 1000, "the thousand ids of the sequence are all different");
    let names: HashSet<String> = ids.iter().map(|id| name(&thread_folder(&format!("{id:06x}"))).unwrap()).collect();
    // The id has 24 bits and a name 16 (256 words of each kind), so a few of the thousand must meet: among a thousand ids drawn at random the middle is 992 names, and the fewest in 2,000 draws was 980.
    // This sequence makes 995; that is the bound, and it is not to be loosened.
    assert!(names.len() >= 995, "a thousand folders made {} different names", names.len());
}

#[test]
fn two_ids_that_differ_in_one_byte_alone_never_have_the_same_two_words() {
    let base: u32 = 0x38_f2_7d;
    for shift in [0, 8, 16] {
        let names: HashSet<String> = (0..256u32).map(|byte| words_of((base & !(0xff << shift)) | (byte << shift))).collect();
        assert_eq!(names.len(), 256, "the byte at {shift} takes 256 values, and each is its own name");
    }
}

#[test]
fn a_path_that_is_no_folder_of_a_thread_has_no_name_and_a_folder_of_a_persons_own_keeps_it() {
    let id = "38f27d";
    assert_eq!(name(Path::new(ROOT)), None, "the root itself is no folder of a Thread");
    assert_eq!(name(&Path::new("/data/other").join(format!("2026-11-26-1922-{id}"))), None, "a folder with the name, elsewhere");
    assert_eq!(name(&thread_folder(id).join("src")), None, "a folder inside the Thread's own is shown by its own name: the last part of it is what the person sees");
    assert_eq!(name(&Path::new(ROOT).join("inner").join(format!("2026-11-26-1922-{id}"))), None, "only a folder straight under the root");
    assert_eq!(name(Path::new("")), None);
    assert_eq!(name(Path::new("/")), None);
    // What a person made under the root, or what nothing here made, keeps its own name: a name that `folder_name` does not write.
    for own in [
        "my-notes",
        "2026-11-26",
        "2026-11-26-1922",
        "2026-11-26-1922-38f27",
        "2026-11-26-1922-38f27de",
        "2026-11-26-1922-38F27D",
        "2026-11-26-1922-38f27g",
        "2026-11-26-1922_38f27d",
        "26-11-2026-1922-38f27d",
        "2026-11-26-1922-38f27d.old",
        "2026-13-01-0000-38f27d",
        "2026-00-10-0000-38f27d",
        "2026-02-30-0000-38f27d",
        "2026-11-31-0000-38f27d",
        "2026-11-26-2400-38f27d",
        "2026-11-26-1960-38f27d",
        "\u{663}\u{662}\u{660}\u{666}-11-26-1922-38f27d",
    ] {
        assert_eq!(name(&Path::new(ROOT).join(own)), None, "{own}");
    }
    // A day that is real in a leap year, and the first and the last minute of a day, are names.
    for made in ["2028-02-29-0000-000000", "2026-12-31-2359-ffffff", "2026-01-01-0000-a1b2c3"] {
        assert!(name(&Path::new(ROOT).join(made)).is_some(), "{made}");
    }
    assert_eq!(name(&Path::new(ROOT).join("2027-02-29-0000-000000")), None, "no 29 February in a year that is not a leap year");
    // A path that ends in a separator is the same folder.
    assert_eq!(name(Path::new(&format!("{ROOT}/2026-11-26-1922-{id}/"))), name(&thread_folder(id)));
}

#[test]
fn the_name_a_folder_is_made_with_is_read_back_to_its_date_and_id() {
    // 2026-11-26 19:22:40 UTC.
    let at = crate::zone::days_from_civil(2026, 11, 26) * crate::zone::DAY + 19 * 3600 + 22 * 60 + 40;
    let written = folder_name(&utc(), at, "38f27d");
    assert_eq!(written, "2026-11-26-1922-38f27d");
    let made = made_of(&written).expect("the name that `folder_name` writes is read back");
    assert_eq!((made.year, made.month, made.day, made.hour, made.minute, made.id), (2026, 11, 26, 19, 22, 0x38f27d));
    // Whatever minute and id a folder is made with is read back: the writer and the reader are one format.
    for (zone_at, id) in [(at - 5 * crate::zone::DAY, "000000"), (at + 400 * crate::zone::DAY, "ffffff"), (0, "0a0b0c")] {
        let name = folder_name(&utc(), zone_at, id);
        let made = made_of(&name).unwrap_or_else(|| panic!("{name} is read back"));
        assert_eq!(format!("{:06x}", made.id), id);
        let civil = utc().civil(zone_at);
        assert_eq!((made.year, made.month, made.day, made.hour, made.minute), (civil.year, civil.month, civil.day, civil.hour, civil.minute), "{name}");
    }
}

#[test]
fn the_tip_says_when_the_folder_was_made_in_the_words_of_the_example_and_the_year_only_when_it_is_not_this_one() {
    let made = made_of("2026-11-26-1922-38f27d").unwrap();
    assert_eq!(made_words(&made, 2026), "26 November, 19:22");
    assert_eq!(made_words(&made, 2027), "26 November 2026, 19:22", "a folder of another year says its year");
    let early = made_of("2026-01-02-0305-000000").unwrap();
    assert_eq!(made_words(&early, 2026), "2 January, 03:05", "the day has no zero before it and the time has");
    let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    for (month, said) in months.iter().enumerate() {
        let made = made_of(&format!("2026-{:02}-15-1200-000000", month + 1)).unwrap();
        assert_eq!(made_words(&made, 2026), format!("15 {said}, 12:00"));
    }
}

#[test]
fn a_path_said_with_the_home_as_a_tilde_is_read_as_the_folder_it_stands_for() {
    let (home, root) = (Path::new("/Users/me"), Path::new("/Users/me/.cursio/scratch"));
    let dir = "2026-11-26-1922-38f27d";
    let words = words_of(0x38f27d);
    let said = |shown: &str| made_in_shown(root, Some(home), shown).map(|made| words_of(made.id));
    assert_eq!(said(&format!("~/.cursio/scratch/{dir}")), Some(words.clone()), "the head says the home as a tilde");
    assert_eq!(said(&format!("/Users/me/.cursio/scratch/{dir}")), Some(words.clone()), "and a whole path is the same folder");
    assert_eq!(said(&format!("~/.cursio/scratch/{dir}/")), Some(words), "with a separator at its end");
    assert_eq!(said("~"), None);
    assert_eq!(said("~/.cursio/scratch"), None, "the root has no name of a Thread's");
    assert_eq!(said(&format!("~/work/{dir}")), None, "the name is not enough: the folder is straight under the root");
    assert_eq!(said(&format!("~/.cursio/scratch/{dir}/src")), None);
    assert_eq!(said(""), None);
    assert_eq!(made_in_shown(root, None, &format!("~/.cursio/scratch/{dir}")), None, "with no home to read the tilde by, there is no folder to say");
}

#[test]
fn a_folder_that_was_made_is_called_by_its_words_and_so_is_the_same_folder_spelled_through_a_link() {
    let base = Scratch::new("thread-scratch-words");
    let root = base.path().join("scratch");
    let dir = make(&root, &utc(), 1_795_398_000).unwrap();
    let words = display_name_in(&root, &dir).expect("a folder that `make` made has two words");
    assert_eq!(words.matches('-').count(), 1, "{words}");
    // The folder keeps the name it was made with on the disk: the agents keep their sessions by it.
    assert!(dir.file_name().unwrap().to_str().unwrap().starts_with("2026-"), "{dir:?}");
    #[cfg(unix)]
    {
        let link = base.path().join("link");
        std::os::unix::fs::symlink(base.path(), &link).unwrap();
        assert_eq!(display_name_in(&link.join("scratch"), &dir), Some(words.clone()), "the root said through a link is the same root");
        assert_eq!(display_name_in(&root, &link.join("scratch").join(dir.file_name().unwrap())), Some(words), "and so is the folder");
    }
}
