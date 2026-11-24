//! Cells of the hostile-agent audit that no pass drove: the address of a file that a program says, in three ways. A program says where its folder is (`OSC 7`, `file://host/path`) and which file
//! is a picture (`APC G ... t=f ; the path in base64`), and is trusted with neither: the scanner (`Taps`) and the store of pictures (`ImageStore`) read what it says with no one to ask.
//!
//! The first is the bytes of the address (no place, no text, a `%` that begins nothing, a character of control), the second a flood of addresses, and the third a program that ends in the middle of one and
//! another that comes after it.

use super::*;
use crate::term_images::{ApcEvent, ApcParser, ImageStore};
use crate::testkit::mutate::{run, within};

/// What a program prints to say that its folder is `address`.
fn says(address: &[u8]) -> Vec<u8> {
    [b"\x1b]7;".as_slice(), address, b"\x07"].concat()
}

/// The folders that the scanner found in what it was given.
fn folders(found: &[(usize, Tap)]) -> Vec<String> {
    found.iter().filter_map(|(_, tap)| if let Tap::Cwd(folder) = tap { Some(folder.clone()) } else { None }).collect()
}

/// A picture that a program names by the file whose path is `name`, as the payload that follows `ESC _ G`.
fn names(header: &str, name: &[u8]) -> Vec<u8> {
    format!("{header};{}", crate::mcp::base64(name)).into_bytes()
}

/// The bytes of an address that are no place: a `%` that is not followed by two digits, one that is followed by a sign or a letter that is no digit, bytes that are no text (as they are and when they are
/// decoded), a character of control however it is spelt, a host that is no text. None names a folder, none keeps the scanner from hearing the address that comes after it, and the same bytes mutated
/// every way that the audit has never stop it. A picture named by a file whose name is no text, or has a zero in it, or is no whole path, or is no base64, is refused and the store has nothing of it.
#[test]
fn an_address_of_a_file_whose_bytes_are_no_place_names_nothing_and_the_next_address_is_heard() {
    for uri in [
        &b"file:///a/%"[..],
        b"file:///a/%4",
        b"file:///a/%zz",
        b"file:///a/%+f",
        b"file:///a/%-1",
        b"file:///a/% 4",
        b"file:///a/%\xc3\xa9",
        b"file:///a/%\xc3",
        b"file:///a/%ff",
        b"file:///a/%c0%af",
        b"file:///a/%e2%82",
        b"file:///a/%00",
        b"file:///a/%0a",
        b"file:///a/%0d",
        b"file:///a/%1b",
        b"file:///a/%7f",
        b"file:///a/%c2%85",
        b"file:///a/\x00b",
        b"file:///a/\nb",
        b"file:///a/\xff",
        b"file://\xff/a",
        b"file://host",
        b"file://",
        b"file:",
        b"",
    ] {
        let shown = String::from_utf8_lossy(uri);
        assert_eq!(file_path_for(uri, "studio"), None, "{shown:?}");
        let found = Taps::default().hear(&[says(uri), says(b"file:///after")].concat());
        assert_eq!(folders(&found), ["/after"], "{shown:?}: this address names nothing and the one after it is heard");
    }
    let corpus: Vec<Vec<u8>> = [
        &b"file:///Users/me/my%20project/src"[..],
        b"file://localhost/a%2Fb%00c",
        b"file://studio/%e2%82%ac/x",
        b"file:////host/share/a",
        b"file:///C:/Users/me/p%20q",
        b"file:///c/Users/me",
        b"file:///\xd0\x9f\xd1\x80\xd0\xbe\xd0\xb5\xd0\xba\xd1\x82",
    ]
    .iter()
    .map(|uri| says(uri))
    .collect();
    let given = run("addresses of files, mutated", &corpus, 20_000, 16, |bytes| {
        let mut taps = Taps::default();
        let _ = taps.hear(bytes);
        assert_eq!(folders(&taps.hear(&says(b"file:///after"))), ["/after"], "an address that was mutated stopped the scanner");
    });
    assert!(given >= 20_000, "{given} inputs were given");

    let mut store = ImageStore::new();
    for (what, name) in [
        ("a name with a zero in it", b"/tmp/a\0b".to_vec()),
        ("a name that is no text", b"/tmp/\xff\xfe".to_vec()),
        ("a name that is no whole path", b"picture.png".to_vec()),
        ("no name", Vec::new()),
    ] {
        assert_eq!(store.handle_kitty(&names("a=T,f=100,t=f,i=3", &name), 0, 0, 0), None, "{what}");
        assert!(store.is_empty() && store.placements().is_empty(), "{what}: the store has nothing of it");
        assert!(store.refusal().is_some(), "{what}: the refusal is kept, to be said once");
    }
    for (what, data) in [("no base64", "!!!!%%%%"), ("a group that is cut", "L3Rtc"), ("only the padding", "====")] {
        assert_eq!(store.handle_kitty(format!("a=T,f=100,t=f,i=3;{data}").as_bytes(), 0, 0, 0), None, "{what}");
        assert!(store.is_empty(), "{what}");
    }
}

/// A flood of addresses: a hundred and fifty thousand folders said one after the other are all heard, in order, each at its end, in the time of the bytes; the same cut into pieces of seven bytes is
/// the same flood; a run of addresses that are each longer than the scanner keeps is let by and names nothing, and leaves the scanner whole. A flood of pictures that name a file that is not there is refused
/// each and leaves the store as it was.
#[test]
fn a_flood_of_addresses_of_files_is_heard_in_the_time_of_its_bytes_and_keeps_nothing() {
    let one = says(b"file:///work/some/folder/of/a/project");
    let flood = one.repeat(150_000);
    let heard = within("150,000 addresses of folders", 8, || Taps::default().hear(&flood));
    assert_eq!(heard.len(), 150_000, "each address is a folder said");
    assert!(heard.windows(2).all(|pair| pair[0].0 < pair[1].0), "in order, each ending after the one before");
    assert_eq!(heard.last().map(|(end, _)| *end), Some(flood.len()), "the last at the end of the bytes");

    let small = one.repeat(20_000);
    let mut taps = Taps::default();
    let mut counted = 0;
    within("20,000 addresses in pieces of seven bytes", 8, || {
        for part in small.chunks(7) {
            counted += taps.hear(part).len();
        }
    });
    assert_eq!(counted, 20_000, "pieces cut anywhere are the same flood");

    let long = says(&[b"file:///".as_slice(), &vec![b'a'; 70_000]].concat()).repeat(100);
    let mut taps = Taps::default();
    let heard = within("100 addresses of 70,000 bytes", 8, || taps.hear(&long));
    assert!(heard.is_empty(), "an address that is longer than the scanner keeps names nothing");
    assert_eq!(folders(&taps.hear(&says(b"file:///after"))), ["/after"], "and the scanner is whole after them");

    let gone = std::env::temp_dir().join("cursio-no-such-folder-16d").join("picture.png");
    let payload = names("a=T,f=100,t=f,i=1", gone.to_string_lossy().as_bytes());
    let mut store = ImageStore::new();
    within("5,000 pictures named by a file that is not there", 8, || {
        for line in 0..5_000 {
            assert_eq!(store.handle_kitty(&payload, line, 0, 0), None);
        }
    });
    assert!(store.is_empty() && store.placements().is_empty(), "nothing was kept");
    assert!(store.refusal().is_some_and(|said| said.contains("cannot be read")), "{:?}", store.refusal());
}

/// A program that ends in the middle of an address, and another that comes after it in the same pane. The scanner that is cut in the middle of `OSC 7` at any byte says no folder for it, and the
/// address of the program that comes next is heard, whether it begins with its own escape or after some text. A picture that is named by a file whose path came in pieces (`m=1`), the last of which never
/// came, reads no file (the half of a path is no path) and leaves the store as it was; an APC string that never ended is dropped by the escape of the next program, and its picture is taken.
#[test]
fn a_program_that_ends_in_the_middle_of_an_address_says_no_folder_names_no_file_and_the_pane_hears_the_next_program() {
    let whole = says(b"file://localhost/Users/me/my%20project");
    for cut in 1..whole.len() {
        for (how, next) in [("with its own escape", says(b"file:///after")), ("after some text", [b"\r\n$ ".as_slice(), &says(b"file:///after")].concat())] {
            let mut taps = Taps::default();
            assert!(folders(&taps.hear(&whole[..cut])).is_empty(), "ended after {cut} bytes: an address that has not ended is no folder");
            assert_eq!(folders(&taps.hear(&next)), ["/after"], "ended after {cut} bytes, and the next program came {how}");
        }
    }

    let dir = crate::atomic_file::kit::folder("address-ends");
    let file = dir.join("picture.png");
    std::fs::write(&file, crate::term_images::encode_uncompressed_png(3, 3, 6, &[255; 36]).unwrap()).unwrap();
    let address = crate::mcp::base64(file.to_string_lossy().as_bytes());
    let half = &address[..address.len() / 8 * 4];
    let mut store = ImageStore::new();
    let mut parser = ApcParser::default();
    let ended = parser.feed(format!("\x1b_Ga=T,f=100,t=f,i=7,m=1;{half}\x1b\\").as_bytes(), &mut store, 0, 0, 0);
    assert!(ended.is_empty() && store.is_empty(), "the half of an address names no picture");
    assert_eq!(store.refusal(), None, "and no file was asked for");
    let next = parser.feed(format!("\x1b_Ga=T,f=100,t=f,i=8;{address}\x1b\\").as_bytes(), &mut store, 0, 0, 0);
    assert_eq!(next, vec![ApcEvent::KittyImage(8)], "the picture of the program that comes next is taken");
    assert!(store.get(8).is_some_and(|image| (image.width, image.height) == (3, 3)));

    let unended = parser.feed(format!("\x1b_Ga=T,f=100,t=f,i=9;{half}").as_bytes(), &mut store, 0, 0, 0);
    assert!(unended.is_empty(), "a string that has not ended is no picture");
    let after = parser.feed(format!("\x1b_Ga=T,f=100,t=f,i=10;{address}\x1b\\").as_bytes(), &mut store, 0, 0, 0);
    assert_eq!(after, vec![ApcEvent::KittyImage(10)], "the escape of the next program drops it, and the picture of that program is taken");
    let _ = std::fs::remove_dir_all(&dir);
}
