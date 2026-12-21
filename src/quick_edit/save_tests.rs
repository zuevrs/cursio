//! What a save does to a person's file: it is written in the format it had, with the mode it had, and only when it is still the file that was read.

use super::*;
use crate::testkit::scratch::{fresh, names_in};

fn project(files: &[(&str, &[u8])]) -> PathBuf {
    let root = fresh("quick-save");
    for (name, bytes) in files {
        std::fs::write(root.join(name), bytes).unwrap();
    }
    root
}

fn on_disk(root: &Path, name: &str) -> Vec<u8> {
    std::fs::read(root.join(name)).unwrap()
}

fn written(saved: Saved) -> Base {
    match saved {
        Saved::Written(base) => base,
        other => panic!("a save that should have gone through came to {other:?}"),
    }
}

#[test]
fn a_save_writes_the_text_in_the_format_the_file_had() {
    for (name, bytes) in [
        ("crlf.txt", b"a\r\nb\r\n".to_vec()),
        ("mark.txt", with_mark("caf\u{e9}\n")),
        ("utf16.txt", utf16("caf\u{e9}\r\nend", false)),
        ("plain.txt", b"a\nb".to_vec()),
    ] {
        let root = project(&[(name, &bytes)]);
        let base = read(&root, name).unwrap();
        let edited = format!("{}\nnew line \u{e9}", base.text);
        let after = written(save(&root.join(name), &base, &edited));
        assert_eq!(on_disk(&root, name), encode(&edited, base.format), "{name}");
        assert_eq!(after.text, edited, "{name}");
        assert_eq!(names_in(&root), vec![name.to_string()], "no piece of the write is left beside it ({name})");
    }
}

fn utf16(text: &str, big: bool) -> Vec<u8> {
    let mark: [u8; 2] = if big { [0xFE, 0xFF] } else { [0xFF, 0xFE] };
    mark.into_iter().chain(text.encode_utf16().flat_map(|unit| if big { unit.to_be_bytes() } else { unit.to_le_bytes() })).collect()
}

fn with_mark(text: &str) -> Vec<u8> {
    [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat()
}

#[test]
fn a_change_of_one_line_is_a_change_of_one_line_in_the_bytes() {
    let original = b"one\r\ntwo\r\nthree\r\n".to_vec();
    let root = project(&[("f.txt", &original)]);
    let base = read(&root, "f.txt").unwrap();
    written(save(&root.join("f.txt"), &base, "one\nTWO\nthree\n"));
    assert_eq!(on_disk(&root, "f.txt"), b"one\r\nTWO\r\nthree\r\n");
    // Back to the first text: the bytes are the first bytes.
    let again = read(&root, "f.txt").unwrap();
    written(save(&root.join("f.txt"), &again, "one\ntwo\nthree\n"));
    assert_eq!(on_disk(&root, "f.txt"), original);
}

#[cfg(unix)]
#[test]
fn the_mode_of_the_file_is_the_mode_of_the_new_one() {
    use std::os::unix::fs::PermissionsExt as _;
    for mode in [0o600, 0o640, 0o664, 0o755, 0o700] {
        let root = project(&[("f.sh", b"#!/bin/sh\n")]);
        std::fs::set_permissions(root.join("f.sh"), std::fs::Permissions::from_mode(mode)).unwrap();
        let base = read(&root, "f.sh").unwrap();
        assert_eq!(base.mode, mode);
        written(save(&root.join("f.sh"), &base, "#!/bin/sh\necho hi\n"));
        let now = std::fs::metadata(root.join("f.sh")).unwrap();
        assert_eq!(now.permissions().mode() & 0o7777, mode, "{mode:o}");
        assert!(now.is_file());
    }
}

#[test]
fn what_a_save_gives_back_is_what_the_next_save_is_checked_against() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    let first = written(save(&root.join("f.txt"), &base, "a\nb\n"));
    // It is what a fresh read says of the file as it is.
    assert_eq!(read(&root, "f.txt").unwrap(), first);
    let second = written(save(&root.join("f.txt"), &first, "a\nb\nc\n"));
    assert_eq!(on_disk(&root, "f.txt"), b"a\nb\nc\n");
    assert_eq!(look(&root.join("f.txt"), &second.revision), Look::Same(second.revision));
}

#[test]
fn a_text_that_is_what_the_file_holds_writes_nothing() {
    let root = project(&[("f.txt", b"a\r\nb\r\n")]);
    let base = read(&root, "f.txt").unwrap();
    let before = std::fs::metadata(root.join("f.txt")).unwrap();
    assert_eq!(save(&root.join("f.txt"), &base, "a\nb\n"), Saved::Nothing);
    let after = std::fs::metadata(root.join("f.txt")).unwrap();
    assert_eq!(identity_of(&before, &root.join("f.txt")), identity_of(&after, &root.join("f.txt")));
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
}

#[test]
fn a_file_that_another_program_changed_is_not_written_over_and_comes_back_with_what_it_holds() {
    let root = project(&[("f.txt", b"one\ntwo\nthree\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::write(root.join("f.txt"), b"one\nTWO by an agent\nthree\n").unwrap();
    let Saved::Conflict(theirs) = save(&root.join("f.txt"), &base, "ONE\ntwo\nthree\n") else { panic!("the file changed") };
    assert_eq!(on_disk(&root, "f.txt"), b"one\nTWO by an agent\nthree\n", "the file is as the other program left it");
    assert_eq!(theirs.now.as_ref().unwrap().text, "one\nTWO by an agent\nthree\n");
    assert_eq!(Base::of(&theirs).unwrap().revision.hash, hash_of(b"one\nTWO by an agent\nthree\n"));
    assert_eq!(names_in(&root), vec!["f.txt".to_string()]);
}

#[test]
fn other_bytes_with_the_same_size_and_the_same_time_are_still_another_file() {
    let root = project(&[("f.txt", b"aaaa\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::write(root.join("f.txt"), b"bbbb\n").unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(root.join("f.txt")).unwrap();
    file.set_modified(base.revision.modified.unwrap()).unwrap();
    drop(file);
    assert!(matches!(save(&root.join("f.txt"), &base, "cccc\n"), Saved::Conflict(_)));
    assert_eq!(on_disk(&root, "f.txt"), b"bbbb\n");
}

#[test]
fn a_file_that_is_touched_or_replaced_by_a_copy_of_itself_is_still_the_file() {
    let root = project(&[("f.txt", b"keep\n")]);
    let base = read(&root, "f.txt").unwrap();
    // Touched: the same bytes with a new time.
    let file = std::fs::OpenOptions::new().write(true).open(root.join("f.txt")).unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_005)).unwrap();
    drop(file);
    let Look::Same(touched) = look(&root.join("f.txt"), &base.revision) else { panic!("only the time changed") };
    assert_ne!(touched.modified, base.revision.modified);
    // Replaced by a new file with the same bytes (what an editor that writes aside does).
    std::fs::write(root.join("new.tmp"), b"keep\n").unwrap();
    std::fs::rename(root.join("new.tmp"), root.join("f.txt")).unwrap();
    let after = written(save(&root.join("f.txt"), &base, "keep\nmore\n"));
    assert_eq!(on_disk(&root, "f.txt"), b"keep\nmore\n");
    assert_eq!(after.text, "keep\nmore\n");
}

#[test]
fn a_file_that_is_replaced_by_another_with_other_bytes_is_a_conflict() {
    let root = project(&[("f.txt", b"mine\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::write(root.join("other.tmp"), b"theirs\n").unwrap();
    std::fs::rename(root.join("other.tmp"), root.join("f.txt")).unwrap();
    assert!(matches!(save(&root.join("f.txt"), &base, "mine\nmore\n"), Saved::Conflict(_)));
    assert_eq!(on_disk(&root, "f.txt"), b"theirs\n");
}

#[test]
fn a_file_that_is_not_text_any_more_comes_back_with_the_reason() {
    let root = project(&[("f.txt", b"words\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::write(root.join("f.txt"), [0x89, b'P', b'N', b'G', 0, 0]).unwrap();
    let Saved::Conflict(now) = save(&root.join("f.txt"), &base, "words\nmore\n") else { panic!("it is another file now") };
    assert_eq!(now.now, Err(Refusal::NotText));
    assert!(Base::of(&now).is_none());
}

#[test]
fn a_file_that_was_deleted_is_not_made_again_by_a_save_and_is_by_the_person_s_word() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::remove_file(root.join("f.txt")).unwrap();
    assert_eq!(save(&root.join("f.txt"), &base, "a\nb\n"), Saved::Gone(Gone::Missing));
    assert!(names_in(&root).is_empty(), "nothing is made");
    assert_eq!(look(&root.join("f.txt"), &base.revision), Look::Gone(Gone::Missing));
    let again = written(write_again(&root.join("f.txt"), &base, "a\nb\n"));
    assert_eq!(on_disk(&root, "f.txt"), b"a\nb\n");
    assert_eq!(again.text, "a\nb\n");
}

#[test]
fn a_file_that_is_made_again_never_takes_the_place_of_one_that_came_in_the_meantime() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::remove_file(root.join("f.txt")).unwrap();
    std::fs::write(root.join("f.txt"), b"somebody else's\n").unwrap();
    assert_eq!(write_again(&root.join("f.txt"), &base, "a\nb\n"), Saved::Raced);
    assert_eq!(on_disk(&root, "f.txt"), b"somebody else's\n");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()]);
}

#[test]
fn a_file_is_not_made_again_in_a_folder_that_is_gone() {
    let root = project(&[]);
    std::fs::create_dir(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/f.txt"), b"a\n").unwrap();
    let base = read(&root, "sub/f.txt").unwrap();
    std::fs::remove_dir_all(root.join("sub")).unwrap();
    assert!(matches!(write_again(&root.join("sub/f.txt"), &base, "a\nb\n"), Saved::Failed(_)));
    assert!(!root.join("sub").exists(), "the folder is not made");
}

#[test]
fn a_file_that_has_another_name_now_is_gone_where_it_was_and_nothing_is_written() {
    let root = project(&[("old.txt", b"a\n")]);
    let base = read(&root, "old.txt").unwrap();
    std::fs::rename(root.join("old.txt"), root.join("new.txt")).unwrap();
    assert_eq!(save(&root.join("old.txt"), &base, "a\nb\n"), Saved::Gone(Gone::Missing));
    assert!(!root.join("old.txt").exists(), "the old name is not made again by a save");
    assert_eq!(std::fs::read(root.join("new.txt")).unwrap(), b"a\n", "the file under its new name is left as it is");
}

#[test]
fn a_folder_where_the_file_was_is_not_a_file_to_write() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    std::fs::remove_file(root.join("f.txt")).unwrap();
    std::fs::create_dir(root.join("f.txt")).unwrap();
    assert_eq!(save(&root.join("f.txt"), &base, "b\n"), Saved::Gone(Gone::NotAFile));
}

#[test]
fn a_text_that_is_too_big_to_be_read_again_is_not_written() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    let big = "x\n".repeat(MOST_BYTES as usize / 2 + 1);
    assert_eq!(save(&root.join("f.txt"), &base, &big), Saved::Refused(Refusal::TooBig));
    assert_eq!(on_disk(&root, "f.txt"), b"a\n");
    // A file that grew past it outside is not read whole either.
    std::fs::write(root.join("f.txt"), vec![b'x'; MOST_BYTES as usize + 1]).unwrap();
    assert_eq!(save(&root.join("f.txt"), &base, "b\n"), Saved::Refused(Refusal::TooBig));
}

#[test]
fn a_file_that_changes_between_the_look_and_the_rename_is_not_written_over() {
    // The size changes in the instants after the last look: the write that was made ready is thrown away.
    let root = project(&[("f.txt", b"one\n")]);
    let base = read(&root, "f.txt").unwrap();
    let path = root.join("f.txt");
    let writer = path.clone();
    save::MEANWHILE.with(|slot| *slot.borrow_mut() = Some(Box::new(move || std::fs::write(&writer, b"one\nand an agent's line\n").unwrap())));
    assert_eq!(save(&path, &base, "ONE\n"), Saved::Raced);
    assert_eq!(on_disk(&root, "f.txt"), b"one\nand an agent's line\n");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()], "the piece that was made is taken away");
    // The next look says what happened, and a save from that is checked again.
    let Look::Changed(theirs) = look(&path, &base.revision) else { panic!("the file differs") };
    assert_eq!(theirs.now.unwrap().text, "one\nand an agent's line\n");
}

#[cfg(unix)]
#[test]
fn a_file_that_is_replaced_between_the_look_and_the_rename_is_not_written_over() {
    let root = project(&[("f.txt", b"one\n")]);
    let base = read(&root, "f.txt").unwrap();
    let path = root.join("f.txt");
    let (aside, target) = (root.join("aside.tmp"), path.clone());
    save::MEANWHILE.with(|slot| {
        *slot.borrow_mut() = Some(Box::new(move || {
            // Same bytes, same size, another file: a program that writes a file aside and renames it.
            std::fs::write(&aside, b"one\n").unwrap();
            std::fs::rename(&aside, &target).unwrap();
        }))
    });
    assert_eq!(save(&path, &base, "ONE\n"), Saved::Raced);
    assert_eq!(on_disk(&root, "f.txt"), b"one\n");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()]);
}

#[cfg(unix)]
#[test]
fn a_write_that_the_system_refuses_leaves_the_file_and_nothing_beside_it_and_the_save_can_be_asked_again() {
    let root = project(&[("f.txt", b"one\n")]);
    let base = read(&root, "f.txt").unwrap();
    let path = root.join("f.txt");
    crate::testkit::atomic_file::kit::fail_next_rename(libc::EXDEV);
    let Saved::Failed(why) = save(&path, &base, "two\n") else { panic!("the last step was refused") };
    assert!(!why.is_empty());
    assert_eq!(on_disk(&root, "f.txt"), b"one\n");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()]);
    // The person's text is still theirs and the base is still true: the same save, asked again, goes through.
    let after = written(save(&path, &base, "two\n"));
    assert_eq!(on_disk(&root, "f.txt"), b"two\n");
    assert_eq!(after.text, "two\n");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_project_is_written_through_and_stays_a_link() {
    let root = project(&[("real.txt", b"a\n")]);
    std::os::unix::fs::symlink("real.txt", root.join("link.txt")).unwrap();
    let base = read(&root, "link.txt").unwrap();
    written(save(&root.join("link.txt"), &base, "a\nb\n"));
    assert!(std::fs::symlink_metadata(root.join("link.txt")).unwrap().file_type().is_symlink());
    assert_eq!(on_disk(&root, "real.txt"), b"a\nb\n");
    assert_eq!(names_in(&root), vec!["link.txt".to_string(), "real.txt".to_string()]);
}

#[test]
fn a_file_that_cannot_be_written_any_more_is_refused_by_the_save() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if crate::testkit::atomic_file::kit::is_root() {
            return;
        }
        std::fs::set_permissions(root.join("f.txt"), std::fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(save(&root.join("f.txt"), &base, "b\n"), Saved::Refused(Refusal::ReadOnly));
        assert_eq!(on_disk(&root, "f.txt"), b"a\n");
    }
    #[cfg(windows)]
    {
        let mut rights = std::fs::metadata(root.join("f.txt")).unwrap().permissions();
        rights.set_readonly(true);
        std::fs::set_permissions(root.join("f.txt"), rights).unwrap();
        assert_eq!(save(&root.join("f.txt"), &base, "b\n"), Saved::Refused(Refusal::ReadOnly));
    }
}

#[test]
fn a_look_tells_a_file_that_is_the_same_from_one_that_is_not() {
    let root = project(&[("f.txt", b"a\n")]);
    let base = read(&root, "f.txt").unwrap();
    assert_eq!(look(&root.join("f.txt"), &base.revision), Look::Same(base.revision));
    std::fs::write(root.join("f.txt"), b"b\n").unwrap();
    assert!(matches!(look(&root.join("f.txt"), &base.revision), Look::Changed(_)));
    std::fs::remove_file(root.join("f.txt")).unwrap();
    assert_eq!(look(&root.join("f.txt"), &base.revision), Look::Gone(Gone::Missing));
}

/// Another program renames a file with `bytes` over `name`, dated as the file that is there is dated: what is at the name has its size and its time, and only which file it is, and what it holds, differ.
fn put_over(root: &Path, name: &str, bytes: &[u8], time: std::time::SystemTime) {
    let aside = root.join("aside.tmp");
    std::fs::write(&aside, bytes).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&aside).unwrap();
    file.set_modified(time).unwrap();
    drop(file);
    std::fs::rename(&aside, root.join(name)).unwrap();
}

#[test]
fn a_file_of_the_same_size_and_time_that_took_the_place_after_the_last_look_is_not_written_over() {
    let root = project(&[("f.txt", b"aaaa\n")]);
    let path = root.join("f.txt");
    let base = read(&root, "f.txt").unwrap();
    let (place, time) = (root.clone(), base.revision.modified.expect("the disk says when the file was written"));
    save::MEANWHILE.with(|slot| *slot.borrow_mut() = Some(Box::new(move || put_over(&place, "f.txt", b"bbbb\n", time))));
    assert_eq!(save(&path, &base, "cccc\n"), Saved::Raced, "only which file it is tells it from the one that was read");
    assert_eq!(on_disk(&root, "f.txt"), b"bbbb\n", "the file that took the place is as it came");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()], "the piece that was made is taken away");
}

#[test]
fn a_file_of_the_same_size_and_time_that_took_the_place_while_the_bytes_were_read_is_not_written_over() {
    let root = project(&[("f.txt", b"aaaa\n")]);
    let path = root.join("f.txt");
    let base = read(&root, "f.txt").unwrap();
    let (place, time) = (root.clone(), base.revision.modified.expect("the disk says when the file was written"));
    save::AFTER_READ.with(|slot| *slot.borrow_mut() = Some(Box::new(move || put_over(&place, "f.txt", b"bbbb\n", time))));
    // The bytes that were read are the first file's, and the number that goes with them is the first file's too: not that of what the name leads to when the read is over.
    assert_eq!(save(&path, &base, "cccc\n"), Saved::Raced, "the file at the name is not the one that was read");
    assert_eq!(on_disk(&root, "f.txt"), b"bbbb\n", "the file that took the place is as it came");
    assert_eq!(names_in(&root), vec!["f.txt".to_string()], "the piece that was made is taken away");
    // What the next look says is what the disk holds, and a save that is made from that is checked against it.
    let Look::Changed(theirs) = look(&path, &base.revision) else { panic!("the file at the name is another one now") };
    assert_eq!(theirs.now.unwrap().text, "bbbb\n");
}
