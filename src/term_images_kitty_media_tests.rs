//! A Kitty graphics picture that a program names by a file instead of sending it (`t=f`, `t=t`), and that a program asks the terminal about
//! (`a=q`) before it sends anything (`fix150`, b461). `kitten icat`, `yazi` and the like send a one-pixel question and read the answer
//! before the device attributes; a program that is told nothing draws no picture at all. The question's answer is tested in
//! `osc/graphics_query_tests.rs` (it is given by the server), what the window takes is tested here.
//!
//! The name of the file comes from the program in the pane, so the tests that matter are the ones that refuse: a folder, a pipe that
//! nobody writes to, a device, a link to a device, a file too large, a name that is no whole path, a pane of another computer.

use super::*;
use crate::atomic_file::kit;
use std::path::Path;

fn sample_png(width: u32, height: u32) -> Vec<u8> {
    encode_uncompressed_png(width, height, 6, &vec![255u8; (width * height * 4) as usize]).unwrap()
}

/// `header` and the base64 of `path` as one Kitty payload (what comes after `ESC _ G`).
fn naming(header: &str, path: &Path) -> Vec<u8> {
    named_by_bytes(header, path.to_string_lossy().as_bytes())
}

fn named_by_bytes(header: &str, name: &[u8]) -> Vec<u8> {
    format!("{header};{}", crate::mcp::base64(name)).into_bytes()
}

#[test]
fn a_png_that_a_program_names_by_its_file_is_stored_as_that_picture() {
    let dir = kit::folder("kitty-file");
    let file = dir.join("picture.png");
    let png = sample_png(4, 2);
    std::fs::write(&file, &png).unwrap();
    let mut store = ImageStore::new();
    let id = store.handle_kitty(&naming("a=T,f=100,t=f,i=5", &file), 3, 5, 12);
    assert_eq!(id, Some(5));
    let image = store.get(5).expect("the picture is in the store");
    assert_eq!((image.width, image.height), (4, 2), "the size is the picture's, not that of a name");
    assert_eq!(image.bytes, png, "what is stored is what the file holds");
    assert_eq!(store.placements().len(), 1, "a=T places it where the cursor is");
    assert!(file.exists(), "a file that was named by t=f is the program's and stays");
    assert_eq!(store.refusal(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_whole_stream_of_a_program_that_names_a_file_ends_in_the_picture() {
    // As it comes from the program: `ESC _ G ... ESC \` in the middle of other output, through the parser that the window runs.
    let dir = kit::folder("kitty-stream");
    let file = dir.join("picture.png");
    std::fs::write(&file, sample_png(3, 3)).unwrap();
    let mut store = ImageStore::new();
    let stream = [b"before\x1b_G".to_vec(), naming("a=T,f=100,t=f,i=8", &file), b"\x1b\\after".to_vec()].concat();
    let events = ApcParser::default().feed(&stream, &mut store, 0, 0, 0);
    assert_eq!(events, vec![ApcEvent::KittyImage(8)]);
    assert_eq!(store.get(8).map(|image| (image.width, image.height)), Some((3, 3)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_part_of_a_file_that_o_and_s_name_is_the_picture() {
    let dir = kit::folder("kitty-part");
    let file = dir.join("album.bin");
    let png = sample_png(2, 2);
    let held = [b"01234567".to_vec(), png.clone(), b"trailing".to_vec()].concat();
    std::fs::write(&file, held).unwrap();
    let mut store = ImageStore::new();
    let header = format!("a=t,f=100,t=f,i=1,O=8,S={}", png.len());
    assert_eq!(store.handle_kitty(&naming(&header, &file), 0, 0, 0), Some(1));
    assert_eq!(store.get(1).unwrap().bytes, png, "from the offset, for the size, and not a byte more");
    // A size that goes past the end of the file is the end of it (a picture with bytes after it is still the picture); an offset that
    // is past the end holds nothing.
    let to_the_end = format!("a=t,f=100,t=f,i=2,O=8,S={}", png.len() + 1000);
    assert_eq!(store.handle_kitty(&naming(&to_the_end, &file), 0, 0, 0), Some(2));
    assert_eq!(store.get(2).unwrap().bytes.len(), png.len() + b"trailing".len(), "read to the end of the file, and no further");
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=f,i=3,O=99999", &file), 0, 0, 0), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_file_of_a_chunked_transmit_is_named_in_the_first_chunk_only() {
    let dir = kit::folder("kitty-chunks");
    let file = dir.join("picture.png");
    std::fs::write(&file, sample_png(5, 1)).unwrap();
    let name = crate::mcp::base64(file.to_string_lossy().as_bytes());
    let (first, second) = name.split_at(8);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(format!("a=T,f=100,t=f,i=4,m=1;{first}").as_bytes(), 0, 0, 0), None);
    assert_eq!(store.handle_kitty(format!("m=0;{second}").as_bytes(), 0, 0, 0), Some(4));
    assert_eq!(store.get(4).map(|image| image.width), Some(5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_the_program_made_for_the_terminal_is_removed_after_it_was_read_and_no_other_is() {
    let dir = kit::folder("kitty-temp");
    let png = sample_png(2, 1);
    let mut store = ImageStore::new();

    // `t=t` and the name the protocol asks for, in a folder of temporary files: the terminal removes it.
    let made = dir.join("tty-graphics-protocol-1.png");
    std::fs::write(&made, &png).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=t,i=1", &made), 0, 0, 0), Some(1));
    assert!(!made.exists(), "the program gave the file away");

    // `t=t` and a name that does not say it was made for the terminal: read, and kept. A program cannot have a file of the person's removed.
    let theirs = dir.join("holiday.png");
    std::fs::write(&theirs, &png).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=t,i=2", &theirs), 0, 0, 0), Some(2));
    assert!(theirs.exists());

    // `t=f` with the very name of a file made for the terminal: the program did not give it away.
    let kept = dir.join("tty-graphics-protocol-2.png");
    std::fs::write(&kept, &png).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=f,i=3", &kept), 0, 0, 0), Some(3));
    assert!(kept.exists());

    // `t=t` and the right name, but not in a folder of temporary files (the folder of this work, which is no temporary folder): kept.
    let outside = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("fix150-kitty-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let elsewhere = outside.join("tty-graphics-protocol-3.png");
    std::fs::write(&elsewhere, &png).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=t,i=4", &elsewhere), 0, 0, 0), Some(4));
    assert!(elsewhere.exists(), "only a file in a temporary folder is the terminal's to remove");
    let _ = std::fs::remove_dir_all(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each name that the store must not read, with a word that the reason holds: nothing is stored and the reason is kept.
#[cfg(unix)]
#[test]
fn what_a_program_names_that_is_not_a_regular_file_of_its_own_is_refused_and_the_reason_is_kept() {
    let dir = kit::folder("kitty-refused");
    let png = sample_png(2, 2);
    let link = dir.join("looks-harmless.png");
    std::os::unix::fs::symlink("/dev/null", &link).unwrap();
    let fifo = dir.join("pipe.png");
    let c_fifo = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o600) }, 0, "a pipe for the test");
    let big = dir.join("big.png");
    std::fs::File::create(&big).unwrap().set_len(MAX_BYTES as u64 + 1).unwrap();
    let not_a_picture_but_a_folder = dir.clone();
    let there_is_none = dir.join("not-there.png");
    std::fs::write(dir.join("fine.png"), &png).unwrap();

    let refused: Vec<(Vec<u8>, &str)> = vec![
        (not_a_picture_but_a_folder.to_string_lossy().into_owned().into_bytes(), "it is not a regular file"),
        (fifo.to_string_lossy().into_owned().into_bytes(), "it is not a regular file"),
        (b"/dev/null".to_vec(), "system folders"),
        (b"/dev/zero".to_vec(), "system folders"),
        (link.to_string_lossy().into_owned().into_bytes(), "system folders"),
        // Where there is a /proc it is a system folder, and where there is none the file is not there: not read, either way.
        (b"/proc/self/environ".to_vec(), "read"),
        (big.to_string_lossy().into_owned().into_bytes(), "larger than a terminal keeps"),
        (b"picture.png".to_vec(), "not a whole path"),
        (b"./fine.png".to_vec(), "not a whole path"),
        (Vec::new(), "not a whole path"),
        (vec![0xff, 0xfe, b'/'], "not text"),
        (there_is_none.to_string_lossy().into_owned().into_bytes(), "it is not there"),
    ];
    for (name, words) in refused {
        let mut store = ImageStore::new();
        let said = store.handle_kitty(&named_by_bytes("a=T,f=100,t=f,i=1", &name), 0, 0, 0);
        assert_eq!(said, None, "{:?} is not taken", String::from_utf8_lossy(&name));
        assert_eq!(store.len(), 0);
        let why = store.refusal().unwrap_or_else(|| panic!("{:?} says why", String::from_utf8_lossy(&name)));
        assert!(why.contains(words), "{:?}: {why}", String::from_utf8_lossy(&name));
        assert!(!why.contains('\n') && !why.ends_with('.') && !why.contains("os error"), "{why}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_pipe_that_nobody_writes_to_does_not_hold_the_reader() {
    // A name that is a pipe would hold an open for ever: the answer must come at once.
    let dir = kit::folder("kitty-pipe");
    let fifo = dir.join("pipe.png");
    let c_fifo = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o600) }, 0);
    let (tx, rx) = std::sync::mpsc::channel();
    let payload = naming("a=T,f=100,t=f,i=1", &fifo);
    std::thread::spawn(move || {
        let mut store = ImageStore::new();
        let _ = tx.send((store.handle_kitty(&payload, 0, 0, 0), store.len()));
    });
    let (said, kept) = rx.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("the read of a pipe came back");
    assert_eq!((said, kept), (None, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_to_a_picture_is_followed_and_a_name_through_dot_dot_is_the_file_it_leads_to() {
    let dir = kit::folder("kitty-links");
    std::fs::create_dir_all(dir.join("inner")).unwrap();
    let png = sample_png(2, 2);
    std::fs::write(dir.join("real.png"), &png).unwrap();
    crate::os_fs::symlink(dir.join("real.png"), dir.join("link.png")).unwrap();
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=f,i=1", &dir.join("link.png")), 0, 0, 0), Some(1));
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=f,i=2", &dir.join("inner/../real.png")), 0, 0, 0), Some(2));
    // Through `..` to a place that is no longer allowed, it is the place that is looked at, not the name.
    let to_dev = dir.join("inner").join("../../../../../../../../../../../dev/null");
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=f,i=3", &to_dev), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("system folders")), "{:?}", store.refusal());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_of_another_computer_reads_no_file_but_takes_a_picture_that_is_sent() {
    let dir = kit::folder("kitty-elsewhere");
    let file = dir.join("picture.png");
    let png = sample_png(4, 4);
    std::fs::write(&file, &png).unwrap();
    let mut store = ImageStore::new();
    store.set_files_elsewhere(true);
    assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=f,i=1", &file), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("another computer")), "{:?}", store.refusal());
    // The file is not touched: a program of another computer that names a file with t=t cannot have the window remove one of this one.
    let made = dir.join("tty-graphics-protocol-9.png");
    std::fs::write(&made, &png).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=t,f=100,t=t,i=2", &made), 0, 0, 0), None);
    assert!(made.exists());
    // What is sent in the payload is what it always was.
    let sent = format!("a=T,f=100,i=3;{}", crate::mcp::base64(&png));
    assert_eq!(store.handle_kitty(sent.as_bytes(), 0, 0, 0), Some(3));
    // And the same store, said to be of this computer, reads the file.
    store.set_files_elsewhere(false);
    assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=f,i=4", &file), 0, 0, 0), Some(4));
    assert_eq!(store.refusal(), None, "a picture that was taken takes the old reason away");
    let _ = std::fs::remove_dir_all(&dir);
}

// build102 t6: shared memory is taken now (`term_images_shared_tests.rs` holds what it takes and what it refuses). What this line pinned, that a
// name of shared memory is refused whole, is mended to the new fact: an object that is not there is refused as a file that is not there is, and
// the reason says that it is shared memory.
#[cfg_attr(windows, ignore = "a picture sent by shared memory is not available on Windows yet")]
#[test]
fn shared_memory_that_is_not_there_and_a_way_that_is_not_known_are_not_taken_and_say_so() {
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&named_by_bytes("a=T,f=100,t=s,i=1", b"/cursio-test-shm"), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("shared memory") && why.contains("not there")), "{:?}", store.refusal());
    assert_eq!(store.handle_kitty(&named_by_bytes("a=T,f=100,t=x,i=2", b"/tmp/x"), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("not known")), "{:?}", store.refusal());
    // The medium that is said to be direct is the same as none.
    let png = sample_png(2, 2);
    let direct = format!("a=T,f=100,t=d,i=3;{}", crate::mcp::base64(&png));
    assert_eq!(store.handle_kitty(direct.as_bytes(), 0, 0, 0), Some(3));
}

#[cfg_attr(windows, ignore = "a picture sent by shared memory is not available on Windows yet")]
#[test]
fn a_refusal_is_told_once_until_the_words_are_others_or_a_picture_was_taken() {
    let mut store = ImageStore::new();
    assert_eq!(store.untold_refusal(), None, "nothing was refused");
    store.handle_kitty(&named_by_bytes("a=T,f=100,t=f,i=1", b"relative.png"), 0, 0, 0);
    assert!(store.untold_refusal().is_some_and(|words| words.contains("not a whole path")));
    store.handle_kitty(&named_by_bytes("a=T,f=100,t=f,i=1", b"relative.png"), 0, 0, 0);
    assert_eq!(store.untold_refusal(), None, "the same words again are not said again");
    store.handle_kitty(&named_by_bytes("a=T,f=100,t=f,i=1", b"/no/such/file.png"), 0, 0, 0);
    assert!(store.untold_refusal().is_some_and(|words| words.contains("it is not there")), "other words are said");
    // A picture is taken: what is refused after it is said again.
    let dir = kit::folder("kitty-told");
    let file = dir.join("picture.png");
    std::fs::write(&file, sample_png(1, 1)).unwrap();
    assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=f,i=2", &file), 0, 0, 0), Some(2));
    store.handle_kitty(&named_by_bytes("a=T,f=100,t=f,i=1", b"/no/such/file.png"), 0, 0, 0);
    assert!(store.untold_refusal().is_some(), "after a picture that was taken, the words that were said are said again");
    let _ = std::fs::remove_dir_all(&dir);
}
