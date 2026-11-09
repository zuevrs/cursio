//! `keep_copy`: the copy of a person's file that is kept before the file is replaced or taken away has the bytes that it was given and the
//! mode that the file has (whatever the mask of the process), is whole or not at all, is on the disk when it is told, and is made as
//! `write` makes a file: a link at its place stays a link. The three places that keep one (`install`, `library_mcp`, `vendors::dsh`) call
//! it, and their own tests pin what each of them keeps and when. Every file is in a folder of the test's own.

use super::kit::{folder, synced_here};
#[cfg(unix)]
use super::kit::links_stay_links;
use super::*;
#[cfg(unix)]
use crate::os_fs::symlink;

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[cfg(unix)]
#[test]
fn the_copy_has_the_bytes_it_was_given_and_the_mode_of_the_file_whatever_the_mask_and_is_on_the_disk_when_it_is_told() {
    let dir = folder("copy-whole");
    // 0o666 is what a mask of 0o022 would make 0o644 of, and 0o400 is a file that cannot be written: the copy has the file's own bits.
    for mode in [0o600, 0o640, 0o666, 0o400] {
        let file = dir.join(format!("{mode:o}.json"));
        let copy = dir.join(format!("{mode:o}.json.cursio-backup"));
        std::fs::write(&file, "the file as it is now\n").unwrap();
        std::fs::set_permissions(&file, Permissions::from_mode(mode)).unwrap();
        let before = synced_here();
        // What the caller read is what is kept, and not what the file says by the time of the copy.
        keep_copy(&file, &copy, b"the file as it was read\n").unwrap();
        assert_eq!(text(&copy), "the file as it was read\n", "mode {mode:o}");
        assert_eq!(mode_of(&copy), mode, "the copy has the mode that the file has");
        assert_eq!(synced_here() - before, 1, "the copy is on the disk when it is told (mode {mode:o})");
    }
    let names = names_in(&dir);
    assert_eq!(names.len(), 8, "a file and its copy for each mode, and no piece of a copy: {names:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_is_there_from_an_earlier_change_is_replaced_by_the_whole_new_one() {
    let dir = folder("copy-again");
    let (file, copy) = (dir.join("settings.json"), dir.join("settings.json.cursio-backup"));
    std::fs::write(&file, "{}\n").unwrap();
    std::fs::write(&copy, "an earlier copy, which is much longer than the one that comes now\n").unwrap();
    keep_copy(&file, &copy, b"now\n").unwrap();
    assert_eq!(text(&copy), "now\n", "nothing of the longer copy is left in it");
    assert_eq!(names_in(&dir), ["settings.json", "settings.json.cursio-backup"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_at_the_file_gives_the_mode_of_what_it_points_at_and_a_link_at_the_copy_stays_a_link() {
    let dir = folder("copy-links");
    // The file is a link into the person's dotfiles: the copy has the mode of the file that the link points at, not of the link.
    let real = dir.join("dotfiles").join("settings.json");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "{}\n").unwrap();
    std::fs::set_permissions(&real, Permissions::from_mode(0o640)).unwrap();
    let link = dir.join("settings.json");
    symlink(&real, &link).unwrap();
    let copy = dir.join("settings.json.cursio-backup");
    keep_copy(&link, &copy, b"{}\n").unwrap();
    assert_eq!(mode_of(&copy), 0o640);
    assert_eq!(names_in(&dir), ["dotfiles", "settings.json", "settings.json.cursio-backup"]);

    // The copy's own place is a link, as `write` finds it for a person who keeps their copies there too: to a file that is there, to
    // one that is not, and to a folder (an error, and nothing is made in the folder). The link stays a link in each.
    let place = dir.join("places").join("settings.json.cursio-backup");
    links_stay_links(&place, b"an earlier copy", || {
        let _ = keep_copy(&link, &place, b"{\"saved\": true}\n");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_cannot_be_made_leaves_no_half_file_waits_for_nothing_and_leaves_the_copy_that_was_there_as_it_was() {
    let dir = folder("copy-fails");
    let copy = dir.join("gone.json.cursio-backup");
    std::fs::write(&copy, "the copy of an earlier change\n").unwrap();
    // The file is not there: it has no mode to give, so nothing is made, and the copy that was there is not touched.
    let before = synced_here();
    let error = keep_copy(&dir.join("gone.json"), &copy, b"x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::NotFound, "{error}");
    assert_eq!(text(&copy), "the copy of an earlier change\n");
    assert_eq!(names_in(&dir), ["gone.json.cursio-backup"], "no piece of a copy is left");

    // A folder where the copy should be: nothing can be made there, and the folder is as it was.
    let file = dir.join("file.json");
    std::fs::write(&file, "{}\n").unwrap();
    let a_folder = dir.join("file.json.cursio-backup");
    std::fs::create_dir_all(&a_folder).unwrap();
    std::fs::write(a_folder.join("theirs"), "kept").unwrap();
    let error = keep_copy(&file, &a_folder, b"x").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::IsADirectory, "{error}");
    assert_eq!(crate::io_words::why(&error), "it is a folder, not a file");
    assert_eq!(names_in(&a_folder), ["theirs"]);
    assert_eq!(names_in(&dir), ["file.json", "file.json.cursio-backup", "gone.json.cursio-backup"], "no piece of a copy is left");
    assert_eq!(synced_here() - before, 0, "a copy that could not be made waited for nothing");
    let _ = std::fs::remove_dir_all(&dir);
}
