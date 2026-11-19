//! What a `file:` address may name on Windows (the fourth pass of the hostile-agent audit): its host is this computer's, and the path it says is a place of this computer's disks.

use super::*;

/// `file:////host/share/a.png` is how an address says `\\host\share\a.png`: the host is left out, which is this computer's, and the path begins with two slashes, which Windows reads as a share
/// (and `//./pipe/a` as a device, `//?/C:/a` as a long path). The pictures in the words of a Thread and the links of a terminal ask whether the file is there (`links::local_file`), and to
/// ask about a share is to go to the network, with the name of the person and the hash of the password, for any address that an agent wrote or a program printed. A Unix has no share, and
/// the path of two slashes is a path there, as the address said it.
#[test]
fn a_file_address_with_no_host_and_a_path_of_two_slashes_is_no_place_of_this_computer_on_windows() {
    for uri in [
        &b"file:////evil.example/share/a.png"[..],
        b"file://localhost//evil.example/share/a.png",
        b"file://MINI//evil.example/share/a.png",
        b"file:///%5C%5Cevil.example%5Cshare%5Ca.png",
        b"file:///%2F%2Fevil.example/share/a.png",
        b"file:////./pipe/a",
        b"file:////?/C:/a.png",
        b"file:///%5C%5C%3F%5CUNC%5Cevil.example%5Cshare%5Ca.png",
    ] {
        let said = file_path_for(uri, "mini");
        if cfg!(windows) {
            assert_eq!(said, None, "{}", String::from_utf8_lossy(uri));
        } else {
            assert!(said.is_some(), "{}: a Unix takes the path as it is said", String::from_utf8_lossy(uri));
        }
    }
    // The places of this computer's own disks are still read, with a drive or with none.
    assert_eq!(file_path_for(b"file:///work/a.png", "mini").as_deref(), Some("/work/a.png"));
    assert_eq!(file_path_for(b"file://localhost/work/a%20b.png", "mini").as_deref(), Some("/work/a b.png"));
    let drive = if cfg!(windows) { r"C:\work\a.png" } else { "/C:/work/a.png" };
    assert_eq!(file_path_for(b"file:///C:/work/a.png", "mini").as_deref(), Some(drive));
    // The host that is another computer's is refused on both, as it was.
    assert_eq!(file_path_for(b"file://evil.example/share/a.png", "mini"), None);
}
