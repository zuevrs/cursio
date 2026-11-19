//! A Kitty picture that a program names by shared memory (`t=s`), and the rules for every picture that is named and not sent (build102, t6).
//! The name comes from the program in the pane, so what matters is what is refused: a name that is no name, an object that may not be read, one
//! larger than the store keeps, pixels that are not the size that s and v say, a size that no store could hold (it costs no read at all), a pane
//! that nobody can see, a link to `/dev/zero`, a file that has gone. And that a program that sends a thousand pictures in a second is no trouble
//! to the store.
//!
//! The objects of shared memory are made by these tests with `shm_open`, each under a name of its own; where a computer or its sandbox lets none
//! be made, those tests say `SKIPPED` and pass, as the tests of shells do where there is no shell.

use super::*;
use crate::atomic_file::kit;
use std::path::Path;
#[cfg(unix)]
use std::sync::atomic::{AtomicUsize, Ordering};

fn png(width: u32, height: u32) -> Vec<u8> {
    encode_uncompressed_png(width, height, 6, &vec![255u8; (width * height * 4) as usize]).unwrap()
}

/// `header` and the base64 of `name` as one Kitty payload (what comes after `ESC _ G`).
fn naming(header: &str, name: &[u8]) -> Vec<u8> {
    format!("{header};{}", crate::mcp::base64(name)).into_bytes()
}

fn naming_path(header: &str, path: &Path) -> Vec<u8> {
    naming(header, path.to_string_lossy().as_bytes())
}

/// Bytes that are not all alike, so that a picture that was read from the wrong place is told from the right one.
fn pixels(count: usize) -> Vec<u8> {
    (0..count).map(|n| (n % 251) as u8).collect()
}

/// An object of shared memory of its own: `length` bytes long, holding `bytes` at its start, with the permissions `mode`. Its name, or none where
/// no object can be made here (a name is short, as macOS allows 31 bytes).
#[cfg(unix)]
fn make(bytes: &[u8], length: usize, mode: u32) -> Option<String> {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let name = format!("/cursio6-{}-{}", std::process::id(), CALLS.fetch_add(1, Ordering::Relaxed));
    let c_name = std::ffi::CString::new(name.clone()).unwrap();
    // SAFETY: a valid name for the call; `O_EXCL` makes an object that is new, which this test takes away again or hands to the code under test.
    let fd = unsafe { libc::shm_open(c_name.as_ptr(), libc::O_CREAT | libc::O_EXCL | libc::O_RDWR, mode as libc::c_uint) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` is the descriptor just opened, and the object is sized once (a system that lets it be sized once is the system this runs on).
    let sized = unsafe { libc::ftruncate(fd, length as libc::off_t) } == 0;
    let mut filled = sized;
    if sized && !bytes.is_empty() {
        // SAFETY: a shared mapping of the object for writing, `length` bytes of it, which holds `bytes.len()`; unmapped before the call ends.
        let at = unsafe { libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if at == libc::MAP_FAILED {
            filled = false;
        } else {
            // SAFETY: `at` is writable for `length` bytes and `bytes` is shorter; the two do not overlap.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len().min(length));
                libc::munmap(at, length);
            }
        }
    }
    // SAFETY: the descriptor that was opened above, closed once.
    unsafe { libc::close(fd) };
    if !filled {
        remove(&name);
        return None;
    }
    Some(name)
}

/// Takes the object away, if it is there: what a test that did not hand it over leaves behind.
#[cfg(unix)]
fn remove(name: &str) {
    let c_name = std::ffi::CString::new(name).unwrap();
    // SAFETY: a valid name; this only removes the name.
    unsafe { libc::shm_unlink(c_name.as_ptr()) };
}

/// Whether the object can still be opened.
#[cfg(unix)]
fn is_there(name: &str) -> bool {
    let c_name = std::ffi::CString::new(name).unwrap();
    // SAFETY: a valid name; the object is opened for reading, and closed at once.
    let fd = unsafe { libc::shm_open(c_name.as_ptr(), libc::O_RDONLY, 0) };
    if fd >= 0 {
        // SAFETY: the descriptor that was just opened.
        unsafe { libc::close(fd) };
    }
    fd >= 0
}

#[cfg(unix)]
macro_rules! object {
    ($bytes:expr, $length:expr, $mode:expr) => {
        match make($bytes, $length, $mode) {
            Some(name) => name,
            None => {
                eprintln!("SKIPPED: no shared memory can be made here");
                return;
            }
        }
    };
}

// ---- what is taken --------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_picture_in_shared_memory_is_taken_as_that_picture_and_the_object_is_taken_away() {
    let held = pixels(4 * 2 * 4);
    let name = object!(&held, 4 * 2 * 4, 0o600);
    let mut store = ImageStore::new();
    let said = store.handle_kitty(&naming("a=T,f=32,s=4,v=2,t=s,i=3", name.as_bytes()), 2, 1, 5);
    assert_eq!(said, Some(3), "{:?}", store.refusal());
    let image = store.get(3).expect("the picture is in the store");
    assert_eq!((image.width, image.height), (4, 2));
    assert_eq!(image.bytes, held, "what is stored is what the object held, and no more");
    assert_eq!(store.placements().len(), 1, "a=T places it where the cursor is");
    assert_eq!(store.refusal(), None);
    assert!(!is_there(&name), "the protocol gives the object to the terminal, which takes it away once it has read it");
}

#[cfg(unix)]
#[test]
fn an_object_that_a_system_rounds_up_to_whole_pages_gives_the_pixels_that_s_and_v_say() {
    // The object is longer than the picture (a whole page or more): what s and v ask for is taken, and nothing of the rest.
    let held = pixels(3 * 3 * 3);
    let name = object!(&held, 64 * 1024, 0o600);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=t,f=24,s=3,v=3,t=s,i=1", name.as_bytes()), 0, 0, 0), Some(1), "{:?}", store.refusal());
    assert_eq!(store.get(1).unwrap().bytes, held);
    // Mended to the NEW fact (b2687, then b2812): the pixels are charged with the PNG that the window draws from (both are held) and with the 3 by 3 pixels that it is painted as (4 bytes
    // each), and the rest of the object, which is not held, is not.
    let png_len = store.get(1).unwrap().png_bytes.len();
    assert_eq!(store.total_bytes(), held.len() + png_len + 3 * 3 * 4, "the pixels, the PNG made of them and the pixels that it is painted as are charged to the store, and the rest of the object is not");
}

#[cfg(unix)]
#[test]
fn the_part_of_an_object_that_o_and_s_name_is_the_picture_and_a_png_is_known_by_its_header() {
    let picture = png(2, 2);
    let held = [pixels(100), picture.clone(), pixels(40)].concat();
    let name = object!(&held, held.len(), 0o600);
    let mut store = ImageStore::new();
    let header = format!("a=t,f=100,t=s,i=1,O=100,S={}", picture.len());
    assert_eq!(store.handle_kitty(&naming(&header, name.as_bytes()), 0, 0, 0), Some(1), "{:?}", store.refusal());
    assert_eq!(store.get(1).unwrap().bytes, picture, "from the offset, for the size, and not a byte more");
    assert_eq!(store.get(1).map(|image| (image.width, image.height)), Some((2, 2)));
}

#[cfg(unix)]
#[test]
fn the_name_is_taken_with_or_without_the_slash_that_the_system_asks_for() {
    let held = pixels(2 * 2 * 4);
    let name = object!(&held, held.len(), 0o600);
    let bare = name.trim_start_matches('/').to_string();
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=2,v=2,t=s,i=1", bare.as_bytes()), 0, 0, 0), Some(1), "{:?}", store.refusal());
}

// ---- what is refused ------------------------------------------------------------------------

#[cfg_attr(windows, ignore = "a picture sent by shared memory is not available on Windows yet")]
#[test]
fn a_name_that_is_no_name_of_shared_memory_is_refused_before_anything_is_opened() {
    let long = format!("/{}", "a".repeat(300));
    let names: Vec<(Vec<u8>, &str)> = vec![
        (Vec::new(), "not a name"),
        (b"/".to_vec(), "not a name"),
        (b"//".to_vec(), "not a name"),
        (b"/a/b".to_vec(), "not a name"),
        (b"a/b".to_vec(), "not a name"),
        (b"../x".to_vec(), "not a name"),
        (b"/tmp/cursio6-a-file".to_vec(), "not a name"),
        (long.into_bytes(), "not a name"),
        (b"/with\0zero".to_vec(), "zero"),
        (vec![0xff, 0xfe, b'x'], "not text"),
    ];
    for (name, words) in names {
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=s,i=1", &name), 0, 0, 0), None, "{:?}", String::from_utf8_lossy(&name));
        let why = store.refusal().unwrap_or_else(|| panic!("{:?} says why", String::from_utf8_lossy(&name)));
        assert!(why.contains(words), "{:?}: {why}", String::from_utf8_lossy(&name));
        assert!(!why.contains('\n') && !why.ends_with('.') && !why.contains("os error"), "{why}");
        assert_eq!(store.len(), 0);
    }
}

#[cfg_attr(windows, ignore = "a picture sent by shared memory is not available on Windows yet")]
#[test]
fn an_object_that_is_not_there_is_refused_in_words() {
    let mut store = ImageStore::new();
    let name = format!("/cursio6-gone-{}", std::process::id());
    assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=s,i=1", name.as_bytes()), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("shared memory cannot be read") && why.contains("not there")), "{:?}", store.refusal());
}

#[cfg(unix)]
#[test]
fn shared_memory_is_opened_for_reading_only_so_an_object_that_may_not_be_read_is_not_read() {
    // Written to and never read, by its owner's own permission: the terminal asks to read it, and is told no.
    let name = object!(&pixels(16), 16, 0o200);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=2,v=2,t=s,i=1", name.as_bytes()), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("shared memory cannot be read")), "{:?}", store.refusal());
    // It could not be opened, so it was not the terminal's to take away: this test takes it away.
    remove(&name);
}

#[cfg(unix)]
#[test]
fn an_object_larger_than_the_store_keeps_is_refused_before_it_is_mapped_and_a_part_of_it_is_still_a_part() {
    let name = object!(&[], MAX_BYTES + 4 * 1024 * 1024, 0o600);
    let said = super::files::read_shared(name.as_bytes(), 0, None);
    assert!(said.as_ref().is_err_and(|why| why.contains("larger than a terminal keeps")), "{said:?}");
    assert!(!is_there(&name), "it was opened, so it is taken away, whatever was found in it");
    // An S that asks for a part of an object that is large is a part: what is mapped is that part, and no more.
    let big = object!(&pixels(512), MAX_BYTES + 4 * 1024 * 1024, 0o600);
    let part = super::files::read_shared(big.as_bytes(), 0, Some(512)).expect("a part of a large object");
    assert_eq!(part, pixels(512));
}

#[cfg(unix)]
#[test]
fn an_offset_past_the_end_or_a_size_of_nothing_holds_nothing() {
    let name = object!(&pixels(64), 64, 0o600);
    assert_eq!(super::files::read_shared(name.as_bytes(), u64::MAX, Some(10)), Ok(Vec::new()));
    let name = object!(&pixels(64), 64, 0o600);
    assert_eq!(super::files::read_shared(name.as_bytes(), 0, Some(0)), Ok(Vec::new()));
}

#[cfg(unix)]
#[test]
fn pixels_that_are_not_the_size_that_s_and_v_say_are_no_picture_for_a_file_or_for_shared_memory() {
    // Shared memory that holds fewer pixels than s and v say (200 by 200 is 160,000 bytes, and the object holds 64 or a page or two).
    let name = object!(&pixels(64), 64, 0o600);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=200,v=200,t=s,i=1", name.as_bytes()), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("shared memory does not hold the 160000 bytes")), "{:?}", store.refusal());
    // An S that is not the size that s and v say.
    let name = object!(&pixels(32), 32, 0o600);
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=4,v=2,t=s,i=2,S=33", name.as_bytes()), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("does not hold the 32 bytes")), "{:?}", store.refusal());
    let name = object!(&pixels(32), 32, 0o600);
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=4,v=2,t=s,i=3,S=32", name.as_bytes()), 0, 0, 0), Some(3), "{:?}", store.refusal());
    assert_eq!(store.refusal(), None, "a picture that was taken takes the old reason away");

    // A file is exactly the pixels that s and v say: one byte more or less is another picture, or none.
    let dir = kit::folder("t6-sizes");
    for (length, taken) in [(24usize, true), (25, false), (23, false), (0, false)] {
        let file = dir.join(format!("rgb-{length}.raw"));
        std::fs::write(&file, pixels(length)).unwrap();
        let mut fresh = ImageStore::new();
        let said = fresh.handle_kitty(&naming_path("a=t,f=24,s=4,v=2,t=f,i=1", &file), 0, 0, 0);
        assert_eq!(said.is_some(), taken, "a file of {length} bytes for 4 by 2 pixels of 3 bytes: {:?}", fresh.refusal());
        if !taken {
            assert!(fresh.refusal().is_some_and(|why| why.contains("file does not hold the 24 bytes")), "{length}: {:?}", fresh.refusal());
        }
    }
    // With S, the size that was said is what is read: 24 bytes of a file of 25 are the picture.
    let long = dir.join("rgb-25.raw");
    let mut fresh = ImageStore::new();
    assert_eq!(fresh.handle_kitty(&naming_path("a=t,f=24,s=4,v=2,t=f,i=1,S=24", &long), 0, 0, 0), Some(1), "{:?}", fresh.refusal());
    assert_eq!(fresh.get(1).unwrap().bytes, pixels(25)[..24].to_vec());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_or_an_object_that_holds_no_picture_is_refused_for_a_png_and_the_reason_is_kept() {
    // `f=100` says a PNG: a text file, an empty file or the half of a PNG is no picture whatever its name says, and none is kept as a sliver.
    let dir = kit::folder("t6-no-picture");
    let whole = png(2, 2);
    for (name, bytes, words) in [
        ("text.png", b"not a picture at all\n".to_vec(), Some("the file does not hold a picture")),
        ("cut.png", whole[..10].to_vec(), Some("the file does not hold a picture")),
        ("empty.png", Vec::new(), None),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, &bytes).unwrap();
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=f,i=1", &file), 0, 0, 0), None, "{name}");
        assert_eq!((store.len(), store.placements().len()), (0, 0), "{name}: nothing is stored or placed");
        let why = store.refusal().unwrap_or_else(|| panic!("{name} says why"));
        assert!(words.is_none_or(|words| why == words), "{name}: {why}");
    }
    // A picture that is one is taken as ever, and takes the old reason away.
    let mut store = ImageStore::new();
    let good = dir.join("good.png");
    std::fs::write(&good, &whole).unwrap();
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=f,i=2", &dir.join("text.png")), 0, 0, 0), None);
    assert!(store.refusal().is_some());
    assert_eq!(store.handle_kitty(&naming_path("a=t,f=100,t=f,i=3", &good), 0, 0, 0), Some(3), "{:?}", store.refusal());
    assert_eq!(store.refusal(), None);
    let _ = std::fs::remove_dir_all(&dir);
    // The same for an object of shared memory (last, as a computer that can make none ends the test here).
    let name = object!(b"not a picture at all", 64, 0o600);
    let mut store = ImageStore::new();
    assert_eq!(store.handle_kitty(&naming("a=T,f=100,t=s,i=4", name.as_bytes()), 0, 0, 0), None);
    assert_eq!(store.len(), 0);
    assert_eq!(store.refusal(), Some("the shared memory does not hold a picture"));
}

#[cfg(unix)]
#[test]
fn a_size_that_no_store_could_hold_costs_no_read_at_all() {
    // The file is named with the name that the protocol asks of a file that the terminal removes: it is not removed, because it is not read.
    let dir = kit::folder("t6-huge");
    let file = dir.join("tty-graphics-protocol-huge.raw");
    std::fs::write(&file, pixels(48)).unwrap();
    for header in [
        "a=t,f=32,s=100000,v=100000,t=t,i=1",
        "a=t,f=32,s=16385,v=1,t=t,i=1",
        "a=t,f=24,s=0,v=0,t=t,i=1",
        "a=t,f=32,s=4294967295,v=4294967295,t=t,i=1",
        "a=t,f=32,s=16384,v=16384,t=t,i=1",
    ] {
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&naming_path(header, &file), 0, 0, 0), None, "{header}");
        assert!(store.refusal().is_some_and(|why| why.contains("more than a terminal keeps")), "{header}: {:?}", store.refusal());
        assert!(file.exists(), "{header}: a file that was never read is not removed");
    }
    // Shared memory with the same sizes: the object is not opened, so it is still there.
    if let Some(name) = make(&pixels(16), 16, 0o600) {
        let mut store = ImageStore::new();
        assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=100000,v=100000,t=s,i=1", name.as_bytes()), 0, 0, 0), None);
        assert!(is_there(&name), "an object of a size that no store could hold is not even opened");
        remove(&name);
    } else {
        eprintln!("SKIPPED: no shared memory can be made here");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_to_dev_zero_and_a_file_that_has_gone_are_refused_at_once() {
    let dir = kit::folder("t6-zero");
    let link = dir.join("harmless.raw");
    std::os::unix::fs::symlink("/dev/zero", &link).unwrap();
    let began = std::time::Instant::now();
    let mut store = ImageStore::new();
    // A size that the store could hold (16 MiB), so that the name is what is looked at: a read of /dev/zero would give all of it, and it is refused for what it is.
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=32,s=2048,v=2048,t=f,i=1", &link), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("system folders")), "{:?}", store.refusal());
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=f,i=2", &link), 0, 0, 0), None);
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(10)), "{:?}", began.elapsed());
    // A file that was there when the program wrote its name and is gone when the window looks.
    let file = dir.join("tty-graphics-protocol-gone.png");
    std::fs::write(&file, png(2, 2)).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=t,i=3", &file), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("not there")), "{:?}", store.refusal());
    assert_eq!(store.len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_a_picture_with_a_pipe_put_in_its_place_is_not_waited_for() {
    // The name that was a picture a moment ago is a pipe now: the file is opened without waiting and looked at once it is open.
    let dir = kit::folder("t6-swap");
    let file = dir.join("picture.png");
    std::fs::write(&file, png(2, 2)).unwrap();
    std::fs::remove_file(&file).unwrap();
    let c_file = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(c_file.as_ptr(), 0o600) }, 0);
    let (tx, rx) = std::sync::mpsc::channel();
    let payload = naming_path("a=T,f=100,t=f,i=1", &file);
    std::thread::spawn(move || {
        let mut store = ImageStore::new();
        let _ = tx.send((store.handle_kitty(&payload, 0, 0, 0), store.len()));
    });
    assert_eq!(rx.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("the read came back"), (None, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- a pane that nobody can see -------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_pane_that_is_not_in_view_reads_nothing_and_a_picture_that_is_sent_is_taken_as_ever() {
    let dir = kit::folder("t6-unseen");
    let file = dir.join("tty-graphics-protocol-1.png");
    let picture = png(3, 3);
    std::fs::write(&file, &picture).unwrap();
    let held = pixels(2 * 2 * 4);
    let object = make(&held, held.len(), 0o600);

    let mut store = ImageStore::new();
    assert!(store.in_view(), "a store is one of a pane that is seen until the window says otherwise");
    store.set_seen(false);
    assert!(!store.in_view());
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=t,i=1", &file), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("not in view")), "{:?}", store.refusal());
    assert!(file.exists(), "nothing was read, so a file that the program gave away is not removed");
    if let Some(name) = &object {
        assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=2,v=2,t=s,i=2", name.as_bytes()), 0, 0, 0), None);
        assert!(is_there(name), "the object was not opened");
    }
    let sent = format!("a=T,f=100,i=3;{}", crate::mcp::base64(&picture));
    assert_eq!(store.handle_kitty(sent.as_bytes(), 0, 0, 0), Some(3), "what a program sends is taken, in view or not");

    // The tab comes to the front: the same names are read now.
    store.set_seen(true);
    assert_eq!(store.handle_kitty(&naming_path("a=T,f=100,t=t,i=1", &file), 0, 0, 0), Some(1), "{:?}", store.refusal());
    assert!(!file.exists(), "now it was read, and the program gave it away");
    if let Some(name) = &object {
        assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=2,v=2,t=s,i=2", name.as_bytes()), 0, 0, 0), Some(2), "{:?}", store.refusal());
        assert!(!is_there(name));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_pane_of_another_computer_opens_no_shared_memory_either() {
    let name = object!(&pixels(16), 16, 0o600);
    let mut store = ImageStore::new();
    store.set_files_elsewhere(true);
    assert_eq!(store.handle_kitty(&naming("a=t,f=32,s=2,v=2,t=s,i=1", name.as_bytes()), 0, 0, 0), None);
    assert!(store.refusal().is_some_and(|why| why.contains("another computer")), "{:?}", store.refusal());
    assert!(is_there(&name), "the object is of this computer, and the program is of another: it is not opened");
    remove(&name);
}

// ---- the answers and the flood --------------------------------------------------------------

#[test]
fn a_question_that_is_wrong_in_any_way_is_answered_in_the_protocols_words_or_not_at_all_and_never_crashes() {
    // What is promised is what is sent directly; a question about a file or shared memory is told why not, by name.
    for medium in ['f', 't', 's'] {
        let asked = format!("a=q,i=31,s=1,v=1,t={medium},f=24;AAAA");
        let answer = query_reply(asked.as_bytes()).expect("a question with an id is answered");
        assert!(answer.starts_with("\x1b_Gi=31;EINVAL:") && answer.ends_with("\x1b\\"), "{answer:?}");
    }
    assert_eq!(query_reply(b"a=q,i=31,s=1,v=1,t=d,f=24;AAAA"), Some("\x1b_Gi=31;OK\x1b\\".to_string()));
    let long = format!("a=q,i=1,s=1,v=1,t=s,{};{}", "x=1,".repeat(5000), "A".repeat(100_000));
    let hostile: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"a=q".to_vec(),
        b"a=q,i=".to_vec(),
        b"a=q,i=99999999999;".to_vec(),
        b"a=q,i=1,s=99999999999,v=99999999999,f=32;AAAA".to_vec(),
        b"a=q,i=1,t=,f=24;AAAA".to_vec(),
        b"a=q,i=1,t=s,f=;".to_vec(),
        b";;;;".to_vec(),
        b"=,=,=;=".to_vec(),
        vec![0xff, 0xfe, 0x00, b'=', b','],
        long.into_bytes(),
    ];
    for payload in hostile {
        let _ = query_reply(&payload);
    }
}

#[test]
fn a_program_that_sends_a_thousand_pictures_in_a_second_leaves_the_store_within_its_bounds() {
    let began = std::time::Instant::now();
    let mut store = ImageStore::new();
    let pixels = pixels(8 * 8 * 4);
    for n in 1..=1000_u32 {
        let sent = format!("a=T,f=32,s=8,v=8,i={n};{}", crate::mcp::base64(&pixels));
        store.handle_kitty(sent.as_bytes(), 0, 0, 0);
        assert!(store.len() <= MAX_IMAGES, "{n}: {}", store.len());
        assert!(store.total_bytes() <= MAX_BYTES);
        assert!(store.placement_count() <= MAX_PLACEMENTS);
    }
    assert_eq!(store.len(), MAX_IMAGES, "the oldest went, the newest are kept");
    assert!(store.get(1000).is_some() && store.get(1).is_none());
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(30)), "{:?}", began.elapsed());
}

#[test]
fn a_program_that_names_a_file_a_thousand_times_reads_it_a_thousand_times_and_no_more_is_kept() {
    let dir = kit::folder("t6-flood");
    let file = dir.join("picture.png");
    std::fs::write(&file, png(16, 16)).unwrap();
    let mut store = ImageStore::new();
    for n in 1..=1000_u32 {
        assert_eq!(store.handle_kitty(&naming_path(&format!("a=T,f=100,t=f,i={n}"), &file), 0, 0, 0), Some(n));
        assert!(store.len() <= MAX_IMAGES && store.total_bytes() <= MAX_BYTES && store.placement_count() <= MAX_PLACEMENTS);
    }
    assert_eq!(store.len(), MAX_IMAGES);
    assert!(file.exists(), "t=f is never the terminal's to remove");
    let _ = std::fs::remove_dir_all(&dir);
}
