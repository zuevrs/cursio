//! What a file viewer is given of the file that the person chose (`viewer_grant`): one file, its head, as text, and no path; and what is refused before anything is read. These run on real files in a folder of
//! the test's own, as the window reads them, and a viewer's code is not run here (that is `luau_window` and the example of the guide).

use super::viewer_grant::{Granted, MAX_BYTES, Refusal, STATE_BYTES, STATE_FIELDS, keep, read, read_up_to};
use crate::testkit::scratch::Scratch;
use std::collections::BTreeMap;

/// A project folder of the test's own.
fn project(name: &str) -> Scratch {
    let root = Scratch::new(name);
    root.create();
    root
}

fn given(root: &Scratch, name: &str, bytes: &[u8], most: usize) -> Result<Granted, Refusal> {
    std::fs::write(root.join(name), bytes).unwrap();
    read_up_to(root, &root.join(name), most)
}

#[test]
fn a_small_text_file_is_given_whole_with_its_name_and_ending_and_nothing_that_says_where_it_is() {
    let root = project("grant-small");
    let granted = given(&root, "Data.CSV", b"a,b\n1,2\n", MAX_BYTES).expect("a file of the project");
    assert_eq!((granted.name.as_str(), granted.ending.as_str(), granted.size, granted.cut), ("Data.CSV", "csv", 8, false));
    assert_eq!(granted.text, "a,b\n1,2\n");

    let mut typed = BTreeMap::new();
    typed.insert("filter".to_string(), "ann".to_string());
    let argument = granted.argument("table", &typed);
    let mut top: Vec<&String> = argument.as_object().unwrap().keys().collect();
    top.sort();
    assert_eq!(top, ["file", "state", "viewer"], "the argument holds the file, what was typed and which viewer: nothing else");
    let mut file: Vec<&String> = argument["file"].as_object().unwrap().keys().collect();
    file.sort();
    assert_eq!(file, ["cut", "ending", "name", "size", "text"], "no path, no folder, no handle");
    assert!(!argument.to_string().contains(root.to_string_lossy().as_ref()), "the plugin is never told where the file is");
    assert_eq!(argument["state"]["filter"], "ann");
}

#[test]
fn a_file_that_is_bigger_than_the_bound_is_given_by_its_head_and_says_so() {
    let root = project("grant-big");
    let cut = given(&root, "big.csv", "x".repeat(100).as_bytes(), 40).expect("the head of it");
    assert!(cut.cut, "the viewer is told that it has a head");
    assert_eq!((cut.size, cut.text.len()), (100, 40), "the whole size is said, and the head is what the bound allows");

    // At the bound exactly the file is whole, and one byte over it is cut.
    let whole = read_up_to(&root, &root.join("big.csv"), 100).unwrap();
    assert!(!whole.cut && whole.text.len() == 100, "a file that is as big as the bound is not cut");
    let over = read_up_to(&root, &root.join("big.csv"), 99).unwrap();
    assert!(over.cut && over.text.len() == 99, "one byte more than the bound is");
}

#[test]
fn a_cut_that_falls_inside_a_letter_drops_the_letter_and_a_file_of_other_bytes_is_no_text() {
    let root = project("grant-letters");
    // `a` is one byte and `\u{e9}` two: a bound of 2 ends in the middle of the letter, which is left out of the head.
    let inside = given(&root, "letters.txt", "a\u{e9}a\u{e9}".as_bytes(), 2).expect("the head, to the letter before");
    assert_eq!((inside.text.as_str(), inside.cut), ("a", true));
    let after = read_up_to(&root, &root.join("letters.txt"), 3).unwrap();
    assert_eq!(after.text, "a\u{e9}", "a bound that falls between two letters keeps both");

    assert_eq!(given(&root, "binary.dat", b"abc\0def", MAX_BYTES), Err(Refusal::NotText), "a NUL is not text");
    assert_eq!(given(&root, "latin.txt", &[b'f', 0xff, b'g'], MAX_BYTES), Err(Refusal::NotText), "bytes that are not UTF-8 are not text");
    assert_eq!(given(&root, "wrong.txt", &[b'f', 0xff, b'g'], 2), Err(Refusal::NotText), "a cut does not make a wrong byte a letter that was cut");
}

#[test]
fn the_words_of_any_language_and_the_mark_of_a_text_file_are_given_as_the_words() {
    let root = project("grant-unicode");
    let words = "\u{418}\u{43c}\u{44f},\u{413}\u{43e}\u{440}\u{43e}\u{434}\n\u{417}\u{43e}\u{44f},\u{41c}\u{43e}\u{441}\u{43a}\u{432}\u{430}\n\u{1f600},\u{6771}\u{4eac}\n";
    let plain = given(&root, "words.csv", words.as_bytes(), MAX_BYTES).unwrap();
    assert_eq!(plain.text, words);

    let mut marked = vec![0xef, 0xbb, 0xbf];
    marked.extend_from_slice(b"a,b\n");
    assert_eq!(given(&root, "marked.csv", &marked, MAX_BYTES).unwrap().text, "a,b\n", "the byte order mark is no part of the first cell");
    let empty = given(&root, "empty.csv", b"", MAX_BYTES).unwrap();
    assert_eq!((empty.text.as_str(), empty.size, empty.cut), ("", 0, false), "an empty file is given empty");
}

#[test]
fn a_file_that_is_not_there_a_folder_and_a_file_outside_the_project_are_refused_with_their_own_reasons() {
    let root = project("grant-refused");
    std::fs::create_dir(root.join("sub")).unwrap();
    assert_eq!(read(&root, &root.join("missing.csv")), Err(Refusal::Gone), "a file that is not there");
    assert_eq!(read(&root.join("no-such-project"), &root.join("missing.csv")), Err(Refusal::Gone), "a project that is not there");
    assert_eq!(read(&root, &root.join("sub")), Err(Refusal::NotAFile), "a folder");
    assert_eq!(read(&root, &root), Err(Refusal::NotAFile), "the project itself");

    let other = project("grant-other");
    std::fs::write(other.join("secret.csv"), "a,b\n").unwrap();
    assert_eq!(read(&root, &other.join("secret.csv")), Err(Refusal::Outside), "a file of another folder");
    std::fs::write(root.join("sub").join("in.csv"), "a,b\n").unwrap();
    let up = root.join("sub").join("..").join("..").join(other.file_name().unwrap()).join("secret.csv");
    assert_eq!(read(&root, &up), Err(Refusal::Outside), "a way that climbs out of the project by `..`");
    assert!(read(&root, &root.join("sub").join("in.csv")).is_ok(), "a file in a folder of the project");
}

/// A link is followed to the file it names before the file is judged: a link that leaves the project is refused whatever its own name says, and one that stays is the file it names.
#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_project_is_refused_and_one_that_stays_in_it_is_the_file_it_names() {
    let root = project("grant-links");
    let other = project("grant-links-other");
    std::fs::write(other.join("secret.csv"), "a,b\n").unwrap();
    std::fs::write(root.join("real.csv"), "c,d\n").unwrap();
    std::os::unix::fs::symlink(other.join("secret.csv"), root.join("leaving.csv")).unwrap();
    std::os::unix::fs::symlink(root.join("real.csv"), root.join("staying.csv")).unwrap();

    assert_eq!(read(&root, &root.join("leaving.csv")), Err(Refusal::Outside), "its name lies in the project and the file does not");
    let staying = read(&root, &root.join("staying.csv")).expect("a link inside the project");
    assert_eq!((staying.name.as_str(), staying.text.as_str()), ("real.csv", "c,d\n"), "the viewer is told the file that it is given");
}

/// A pipe put where a file was is not a file, and is not waited for.
#[cfg(unix)]
#[test]
fn a_pipe_in_the_place_of_a_file_is_refused_and_is_not_waited_for() {
    let root = project("grant-pipe");
    let path = std::ffi::CString::new(root.join("pipe.csv").to_str().unwrap()).unwrap();
    // SAFETY: `path` is a valid C string that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0, "the test makes a pipe");
    assert_eq!(read(&root, &root.join("pipe.csv")), Err(Refusal::NotAFile));
}

#[cfg(unix)]
fn mode(path: &std::path::Path, bits: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
}

/// A program that runs as the superuser reads what the mode of a file forbids, so there is nothing for the grant to refuse.
#[cfg(unix)]
fn superuser() -> bool {
    // SAFETY: `geteuid` takes nothing and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// A file or a folder that the disk will not open is a refusal with its reason, which is not "not there", and the same file is given again once it may be read.
#[cfg(unix)]
#[test]
fn a_file_or_a_folder_that_the_disk_will_not_open_is_refused_with_its_reason_and_given_again_when_it_can_be_read() {
    if superuser() {
        return;
    }
    let root = project("grant-rights");
    let path = root.join("locked.csv");
    std::fs::write(&path, "a,b\n1,2\n").unwrap();
    mode(&path, 0o000);
    let refused = read(&root, &path);
    assert!(matches!(&refused, Err(Refusal::Unreadable(words)) if !words.is_empty()), "a file that may not be read says why: {refused:?}");
    mode(&path, 0o644);
    assert_eq!(read(&root, &path).expect("readable again").text, "a,b\n1,2\n", "the same file is given once the right is back");

    // A folder that may not be entered: the way to the file cannot be followed, which is a refusal of its own and not a file that is not there.
    std::fs::create_dir(root.join("shut")).unwrap();
    std::fs::write(root.join("shut").join("in.csv"), "x\n").unwrap();
    mode(&root.join("shut"), 0o000);
    let shut = read(&root, &root.join("shut").join("in.csv"));
    mode(&root.join("shut"), 0o755);
    assert!(matches!(shut, Err(Refusal::Unreadable(_))), "a folder that may not be entered: {shut:?}");
    assert!(read(&root, &root.join("shut").join("in.csv")).is_ok(), "and the file is given when it may");
}

/// The grant is read-only: a file that may only be read is given, and neither its bytes, its mode nor its time written change.
#[cfg(unix)]
#[test]
fn a_file_that_may_only_be_read_is_given_and_is_left_exactly_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let root = project("grant-readonly");
    let path = root.join("ro.csv");
    std::fs::write(&path, "a,b\n1,2\n").unwrap();
    mode(&path, 0o444);
    let before = std::fs::metadata(&path).unwrap();
    assert_eq!(read(&root, &path).expect("a read-only file is read").text, "a,b\n1,2\n");
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!(
        (before.len(), before.modified().unwrap(), before.permissions().mode()),
        (after.len(), after.modified().unwrap(), after.permissions().mode()),
        "nothing about the file changed"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"a,b\n1,2\n");
}

/// What is given is the file as the disk has it now: one that went away, was put in the way of a folder or came back is told as it is each time.
#[test]
fn a_file_is_judged_as_the_disk_has_it_now_so_one_that_went_away_or_came_back_is_told_as_it_is() {
    let root = project("grant-goes");
    let path = root.join("moving.csv");
    std::fs::write(&path, "a\n1\n").unwrap();
    assert!(read(&root, &path).is_ok());
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read(&root, &path), Err(Refusal::Gone), "taken away after a menu listed it");
    std::fs::create_dir(&path).unwrap();
    assert_eq!(read(&root, &path), Err(Refusal::NotAFile), "a folder put in its place");
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, "b\n2\n").unwrap();
    assert_eq!(read(&root, &path).unwrap().text, "b\n2\n", "put back with other words: what is given is what is there now");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("nowhere.csv"), root.join("dangling.csv")).unwrap();
        assert_eq!(read(&root, &root.join("dangling.csv")), Err(Refusal::Gone), "a link to a file that is not there");
    }
    std::fs::remove_dir_all(&*root).unwrap();
    assert_eq!(read(&root, &path), Err(Refusal::Gone), "the project itself taken away");
}

/// The bound that the window really uses (the others here are made small so that a test need not write a quarter of a megabyte).
#[test]
fn a_file_bigger_than_the_real_bound_is_given_by_its_head_at_the_end_of_a_whole_letter() {
    let root = project("grant-bound");
    let path = root.join("huge.csv");
    std::fs::write(&path, "x".repeat(MAX_BYTES + 5000)).unwrap();
    let head = read(&root, &path).expect("the head of it");
    assert!((head.cut, head.text.len(), head.size) == (true, MAX_BYTES, (MAX_BYTES + 5000) as u64), "the head is the bound and the size is the whole");

    // An odd number of bytes before two-byte letters puts the bound in the middle of one: the head stops before it.
    let mut text = String::from("a");
    text.push_str(&"\u{e9}".repeat(MAX_BYTES));
    std::fs::write(&path, &text).unwrap();
    let head = read(&root, &path).expect("the head, to the letter before");
    assert!(head.cut && head.text.len() == MAX_BYTES - 1 && head.text.ends_with('\u{e9}'), "{} bytes", head.text.len());
}

#[test]
fn what_the_person_types_is_kept_in_a_few_short_fields_and_never_more() {
    let mut state = BTreeMap::new();
    keep(&mut state, "filter", "ann");
    keep(&mut state, "filter", "anna");
    assert_eq!(state["filter"], "anna", "a field that is typed in again is the new words");

    for at in 0..20 {
        keep(&mut state, &format!("field{at}"), "x");
    }
    assert_eq!(state.len(), STATE_FIELDS, "no more fields than the bound, however many a document makes");
    assert!(state.contains_key("filter"), "the fields that were kept stay");
    keep(&mut state, "filter", "bob");
    assert_eq!(state["filter"], "bob", "a field that is kept is still the person's to change when the bound is full");

    let mut long = BTreeMap::new();
    keep(&mut long, "filter", &"\u{e9}".repeat(STATE_BYTES));
    let kept = &long["filter"];
    assert!(kept.len() <= STATE_BYTES && kept.chars().all(|letter| letter == '\u{e9}'), "cut to the bound at the end of a whole letter, not in one");
    assert_eq!(kept.len(), STATE_BYTES, "and as much as the bound allows");
}
