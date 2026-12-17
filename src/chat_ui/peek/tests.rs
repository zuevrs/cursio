//! What may be looked at before a picture is drawn in the card of a chip (`peek::vet`): a plain picture file below the Thread's folder, by what the disk says and not by what the words of the
//! answer say, that is not too long and whose header is not more than is decoded. Each refusal is its own answer, and the ones that are decided by the words are decided before the disk is asked.

use super::*;
use crate::testkit::{picture_heads, scratch};

/// A folder of a Thread with a picture of 32 by 20 in it at `shots/a.png`: the folder, and the file.
fn project() -> (PathBuf, PathBuf) {
    let root = scratch::fresh("peek-project");
    std::fs::create_dir_all(root.join("shots")).expect("make a folder");
    let file = root.join("shots/a.png");
    std::fs::write(&file, picture_heads::png(32, 20)).expect("write a picture");
    (root, file)
}

#[test]
fn a_picture_below_the_folder_is_told_by_its_size_and_what_it_weighs() {
    let (root, file) = project();
    let info = vet(&root, &file).expect("a picture of the project is looked at");
    assert_eq!(info.pixels, Some((32, 20)));
    assert_eq!(info.bytes, std::fs::metadata(&file).expect("the file").len());
    assert_eq!(info.path, std::fs::canonicalize(&file).expect("the real file"), "the file that is read is the real one");
    let said = facts_words(&info);
    assert!(said.starts_with("32 \u{d7} 20 \u{b7} "), "{said}");
    assert!(said.ends_with(&crate::figures::size_words(info.bytes)), "{said}");
}

#[test]
fn a_picture_that_the_disks_own_thread_looks_at_is_told_by_its_size_too() {
    // The window asks through `look_at`, which is the question that the thread is asked: reading the head through a second question of the same place was told none, and the card said only what the file weighs.
    let (root, file) = project();
    let info = look_at(&root, &file).expect("the disk answered").expect("a picture");
    assert_eq!(info.pixels, Some((32, 20)));
    assert!(facts_words(&info).starts_with("32 \u{d7} 20 \u{b7} "));
}

#[test]
fn where_the_size_of_the_picture_is_not_known_only_its_weight_is_said() {
    let (root, file) = project();
    let mut info = vet(&root, &file).expect("a picture");
    info.pixels = None;
    assert_eq!(facts_words(&info), crate::figures::size_words(info.bytes));
}

#[test]
fn a_file_that_is_not_below_the_folder_is_outside_whatever_it_is() {
    let (root, _) = project();
    let (_, elsewhere) = project();
    assert_eq!(vet(&root, &elsewhere).unwrap_err(), Why::Outside);
}

#[test]
fn words_that_go_up_and_stay_out_are_outside_and_words_that_come_back_are_the_place_they_come_to() {
    let outer = scratch::fresh("peek-outer");
    let root = outer.join("project");
    std::fs::create_dir_all(root.join("shots")).expect("make a folder");
    std::fs::write(outer.join("secret.png"), picture_heads::png(8, 8)).expect("write a picture outside");
    std::fs::write(root.join("shots/a.png"), picture_heads::png(8, 8)).expect("write a picture inside");
    // By its words the path is below the folder, by what the disk says it is not.
    assert_eq!(vet(&root, &root.join("shots/../../secret.png")).unwrap_err(), Why::Outside);
    let back = vet(&root, &root.join("shots/../shots/a.png")).expect("a path that comes back is the place it comes to");
    assert_eq!(back.path, std::fs::canonicalize(root.join("shots/a.png")).expect("the real file"));
}

#[cfg(unix)]
#[test]
fn a_link_below_the_folder_that_leads_out_of_it_is_not_followed() {
    let (root, _) = project();
    let (other, elsewhere) = project();
    let link = root.join("shots/out.png");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("make a link");
    assert_eq!(vet(&root, &link).unwrap_err(), Why::Outside);
    // A link to a folder that leads out is the same for the picture that is in it.
    let door = root.join("door");
    std::os::unix::fs::symlink(&other, &door).expect("make a link to a folder");
    assert_eq!(vet(&root, &door.join("shots/a.png")).unwrap_err(), Why::Outside);
}

#[cfg(unix)]
#[test]
fn a_link_that_stays_in_the_folder_shows_the_file_it_leads_to() {
    let (root, file) = project();
    let link = root.join("latest.png");
    std::os::unix::fs::symlink(&file, &link).expect("make a link");
    let info = vet(&root, &link).expect("a link inside the folder is followed");
    assert_eq!(info.path, std::fs::canonicalize(&file).expect("the real file"));
}

#[test]
fn a_share_or_a_device_is_never_asked_about_whatever_system_it_is_asked_on() {
    let (root, _) = project();
    for far in [r"\\host\share\a.png", "//host/share/a.png", r"\\.\pipe\x.png", r"\\?\GLOBALROOT\x.png"] {
        assert_eq!(vet(&root, Path::new(far)).unwrap_err(), Why::Far, "{far}");
    }
    assert_eq!(vet(Path::new(r"\\host\share\work"), &root.join("shots/a.png")).unwrap_err(), Why::Far, "a folder on a share");
    // The long spelling of a path with a drive is a path of this computer, and is judged by where it is.
    assert_ne!(vet(&root, Path::new(r"\\?\C:\work\a.png")).unwrap_err(), Why::Far);
}

#[test]
fn a_file_that_is_not_there_is_gone_and_a_name_that_is_no_picture_is_not_asked_about() {
    let (root, _) = project();
    assert_eq!(vet(&root, &root.join("shots/none.png")).unwrap_err(), Why::Gone);
    std::fs::write(root.join("notes.txt"), "words").expect("write");
    assert_eq!(vet(&root, &root.join("notes.txt")).unwrap_err(), Why::NotAPicture);
    assert_eq!(vet(&root, &root.join("no-such-file.rs")).unwrap_err(), Why::NotAPicture, "the words are judged before the disk is asked");
}

#[test]
fn a_folder_or_a_page_under_the_name_of_a_picture_is_no_picture() {
    let (root, _) = project();
    std::fs::create_dir_all(root.join("dir.png")).expect("make a folder");
    assert_eq!(vet(&root, &root.join("dir.png")).unwrap_err(), Why::NotAPicture);
    std::fs::write(root.join("page.png"), "<html><body>Not Found</body></html>").expect("write a page");
    assert_eq!(vet(&root, &root.join("page.png")).unwrap_err(), Why::NotAPicture);
    std::fs::write(root.join("pointer.png"), "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 12\n").expect("write a pointer");
    assert_eq!(vet(&root, &root.join("pointer.png")).unwrap_err(), Why::NotAPicture);
}

#[test]
fn a_file_longer_than_a_picture_is_read_from_is_too_big() {
    let (root, _) = project();
    let big = root.join("big.png");
    let file = std::fs::File::create(&big).expect("make the file");
    file.set_len(crate::picture_cache::MOST_FILE_BYTES + 1).expect("make it long");
    assert_eq!(vet(&root, &big).unwrap_err(), Why::TooBig);
}

#[test]
fn a_header_that_says_more_than_is_decoded_is_too_large() {
    let (root, _) = project();
    let wide = root.join("wide.png");
    std::fs::write(&wide, picture_heads::png(crate::picture_cache::MOST_HEADER_SIDE + 1, 8)).expect("write");
    assert_eq!(vet(&root, &wide).unwrap_err(), Why::TooLarge);
    let tall = root.join("tall.jpg");
    std::fs::write(&tall, picture_heads::jpeg(u16::MAX, u16::MAX, false)).expect("write");
    assert_eq!(vet(&root, &tall).unwrap_err(), Why::TooLarge);
    // The most that is decoded is still looked at.
    let most = root.join("most.png");
    std::fs::write(&most, picture_heads::png(crate::picture_cache::MOST_HEADER_SIDE, 1)).expect("write");
    assert!(vet(&root, &most).is_ok());
}

#[test]
fn a_picture_that_was_written_since_it_was_looked_at_is_known_by_its_stamp() {
    let (root, file) = project();
    let before = vet(&root, &file).expect("a picture").stamp;
    assert_eq!(vet(&root, &file).expect("a picture").stamp, before, "the same file is the same stamp");
    let mut longer = picture_heads::png(64, 40);
    longer.extend([0_u8; 16]);
    std::fs::write(&file, longer).expect("write a longer picture");
    let after = vet(&root, &file).expect("a picture");
    assert_ne!(after.stamp, before);
    assert_eq!(after.pixels, Some((64, 40)));
}

#[test]
fn a_chip_names_a_picture_by_its_ending_and_no_other_file() {
    for yes in ["a.png", "a.PNG", "dir/a.jpg", "a.jpeg", "a.jfif", "a.gif", "a.webp"] {
        assert!(is_worth_a_look(Path::new(yes)), "{yes}");
    }
    for no in ["a.rs", "a.txt", "a.pdf", "a.svg", "png", "dir/", "a.png.txt"] {
        assert!(!is_worth_a_look(Path::new(no)), "{no}");
    }
}

#[test]
fn what_a_card_says_of_where_the_picture_is_is_its_path_below_the_folder() {
    let root = Arc::new(PathBuf::from("/work/app"));
    let target = Target::new(Path::new("/work/app/docs/a.png"), &root);
    assert_eq!(target.place, "docs/a.png");
    assert_eq!(Target::new(Path::new("/elsewhere/a.png"), &root).place, "/elsewhere/a.png");
}
