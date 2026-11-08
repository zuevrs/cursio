//! Which of the files that were copied are pictures that go along with the message, and which words are the path of one (`paste_files`, `fix205_thread_paste_picture`).
//! What the field does with them is `window_tests/paste_picture_file.rs`.

use super::*;
use crate::testkit::scratch::fresh;

/// A file called `name` in `dir`.
fn file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"x").unwrap();
    path
}

fn words(text: &str) -> ClipboardItem {
    ClipboardItem::new_string(text.to_string())
}

#[cfg(unix)]
#[test]
fn a_picture_is_a_plain_file_with_a_picture_ending_and_nothing_else_is() {
    let dir = fresh("paste-files-plain");
    for name in ["a.png", "b.JPG", "c.jpeg", "d.gif", "e.webp"] {
        assert!(paste_files::is_plain_picture(&file(&dir, name)), "{name}");
    }
    assert!(!paste_files::is_plain_picture(&file(&dir, "notes.txt")), "a text file");
    assert!(!paste_files::is_plain_picture(&dir.join("gone.png")), "a picture that is not there");
    std::fs::create_dir(dir.join("folder.png")).unwrap();
    assert!(!paste_files::is_plain_picture(&dir.join("folder.png")), "a folder that is called like a picture");
    let link = dir.join("link.png");
    std::os::unix::fs::symlink(dir.join("a.png"), &link).unwrap();
    assert!(!paste_files::is_plain_picture(&link), "a link is not followed to see what is at its end");
    // A pipe with the name of a picture would stop whoever opened it: it is looked at and never opened.
    let pipe = dir.join("pipe.png");
    let name = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(pipe.as_os_str())).unwrap();
    // SAFETY: `name` is a NUL-terminated path that lives through the call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(!paste_files::is_plain_picture(&pipe), "a pipe");
}

#[test]
fn copied_files_are_told_into_the_pictures_that_go_along_and_the_paths_that_are_words_each_in_its_order() {
    let dir = fresh("paste-files-sort");
    let (first, notes, second) = (file(&dir, "1.png"), file(&dir, "n.txt"), file(&dir, "2.webp"));
    let (folder, missing) = (dir.join("folder"), dir.join("missing.png"));
    std::fs::create_dir(&folder).unwrap();
    let (pictures, others) = paste_files::sort(vec![notes.clone(), first.clone(), folder.clone(), second.clone(), missing.clone()]);
    assert_eq!(pictures, [first, second]);
    assert_eq!(others, [notes, folder, missing], "the file that is no picture, the folder and the picture that is not there stay words");
}

#[test]
fn words_that_are_only_the_path_of_a_picture_name_it_and_no_other_words_do() {
    let dir = fresh("paste-files-words");
    let shot = file(&dir, "Screenshot 2026-11-05 at 13.48.01.png");
    let plain = shot.to_string_lossy().into_owned();
    // A Windows path is told in an address with `/` and a slash before the drive (`file:///C:/Users/me/a.png`).
    let escaped = if cfg!(windows) { format!("/{}", plain.replace('\\', "/").replace(' ', "%20")) } else { plain.replace(' ', "%20") };
    // The path as it is; with the end of a line that a copy from a terminal leaves, or blanks; in the quotes that `path_words` puts round a path with a space in it;
    // and as the address of the file, with this Mac's name for the host or none.
    let named = [
        plain.clone(),
        format!("{plain}\n"),
        format!("  {plain} "),
        format!("\"{plain}\""),
        format!("file://{escaped}"),
        format!("file://localhost{escaped}"),
        format!("FILE://{escaped}"),
    ];
    for said in named {
        assert_eq!(paste_files::picture_in(&words(&said)).as_deref(), Some(shot.as_path()), "{said:?}");
    }
    let (notes, folder) = (file(&dir, "notes.txt"), dir.join("folder.png"));
    std::fs::create_dir(&folder).unwrap();
    let not_named = [
        (format!("look at {plain}"), "words with it"),
        (format!("{plain} please"), "words after it"),
        (format!("{plain}\n{plain}"), "two lines are not one path"),
        (format!("{plain}\n{}", notes.display()), "two paths"),
        (notes.to_string_lossy().into_owned(), "a text file"),
        (folder.to_string_lossy().into_owned(), "a folder with the name of a picture"),
        (dir.join("gone.png").to_string_lossy().into_owned(), "a picture that is not there"),
        ("screenshot.png".to_string(), "no folder is the folder of this window"),
        ("~/screenshot.png".to_string(), "a tilde is the shell's"),
        (format!("file://other-computer.example{escaped}"), "an address of another computer"),
        (format!("file://{escaped}%0A"), "an escape for a line end"),
        ("file:/tmp/x.png".to_string(), "not an address with two slashes"),
        (format!("'{plain}"), "one quote only"),
        (String::new(), "nothing"),
        ("  \n".to_string(), "blanks"),
        (format!("{plain}{}", "x".repeat(5_000)), "a paste of five thousand bytes is not looked at"),
    ];
    for (said, why) in not_named {
        assert_eq!(paste_files::picture_in(&words(&said)), None, "{why}: {said:?}");
    }
}

#[test]
fn the_picture_that_is_beside_the_words_of_its_path_changes_nothing_and_a_picture_alone_is_not_a_path() {
    let dir = fresh("paste-files-beside");
    let shot = file(&dir, "beside.png");
    let plain = shot.to_string_lossy().into_owned();
    let bytes = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3]);
    let both = ClipboardItem { entries: vec![ClipboardEntry::from(plain.clone()), ClipboardEntry::Image(bytes.clone())] };
    assert_eq!(paste_files::picture_in(&both).as_deref(), Some(shot.as_path()), "the file that the words name is the picture");
    assert_eq!(paste_files::picture_in(&ClipboardItem::new_image(&bytes)), None, "bytes and no words: the paste of a screenshot, which names no file");
    let two = ClipboardItem { entries: vec![ClipboardEntry::from(plain.clone()), ClipboardEntry::from(plain)] };
    assert_eq!(paste_files::picture_in(&two), None, "two texts are not one path");
    assert_eq!(paste_files::picture_in(&ClipboardItem { entries: Vec::new() }), None, "an empty clipboard");
}
