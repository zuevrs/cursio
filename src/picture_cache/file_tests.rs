//! Which files a picture is drawn from (`is_drawn_from`): GPUI reads the file of a picture whole, so a file that has no end (a pipe, a link to a device) or that is far too big is not handed to it.

use super::*;

fn drawn(path: &Path) -> bool {
    is_drawn_from(&std::fs::metadata(path).unwrap())
}

#[test]
fn a_plain_file_is_drawn_from_up_to_the_most_and_a_folder_is_not() {
    let dir = crate::testkit::scratch::fresh("picture-file-bound");
    let file = std::fs::File::create(dir.join("a.png")).unwrap();
    assert!(drawn(&dir.join("a.png")), "an empty file is a file; the picture says that it cannot be read");
    file.set_len(MOST_FILE_BYTES).unwrap();
    assert!(drawn(&dir.join("a.png")), "the most that is drawn");
    file.set_len(MOST_FILE_BYTES + 1).unwrap();
    assert!(!drawn(&dir.join("a.png")), "one byte more is a file to open in its own program");
    std::fs::create_dir(dir.join("b.png")).unwrap();
    assert!(!drawn(&dir.join("b.png")), "a folder is no picture");
}

#[cfg(unix)]
#[test]
fn a_pipe_and_a_link_to_a_device_are_no_file_that_a_picture_is_drawn_from() {
    let dir = crate::testkit::scratch::fresh("picture-file-pipe");
    let at = std::ffi::CString::new(dir.join("pipe.png").to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0);
    std::os::unix::fs::symlink("/dev/zero", dir.join("zero.png")).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    let look = dir.clone();
    std::thread::spawn(move || {
        let _ = tell.send((std::fs::metadata(look.join("pipe.png")).map(|meta| is_drawn_from(&meta)), std::fs::metadata(look.join("zero.png")).map(|meta| is_drawn_from(&meta))));
    });
    let (pipe, zero) = told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("what the disk says of a pipe comes back and does not wait for a writer");
    assert_eq!((pipe.ok(), zero.ok()), (Some(false), Some(false)));
}
