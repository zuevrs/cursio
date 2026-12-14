//! A `file:` address that an agent writes for a file of Windows by putting `file:///` in front of the path as it has it, with its backslashes (`file:///C:\Users\me\a.rs`, or `%5C` for each of them). The
//! drive is the first part of the path of an address and the rest is the folder, with slashes or with backslashes. With backslashes the path was left as it was written (`/C:\Users\me\a.rs`, which is no
//! whole path), so that a press on the link found no file where the file was, and said that it was not there.

#![cfg(windows)]

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn a_file_address_with_backslashes_behind_its_drive_names_the_file_that_the_path_says() {
    let scratch = Scratch::new("file address backslashes");
    let file = scratch.create().join("a b.rs");
    std::fs::write(&file, "x").unwrap();
    let plain = file.display().to_string();
    let addresses = [
        format!("file:///{plain}"),
        format!("file:///{}", plain.replace(' ', "%20")),
        format!("file:///{}", plain.replace('\\', "%5C").replace(' ', "%20")),
        format!("file:///{}", plain.replace('\\', "/")),
        format!("file://localhost/{plain}"),
        format!("file:///{plain}#L3"),
    ];
    for address in addresses {
        assert_eq!(local_file(&address), Some(file.clone()), "{address}");
        assert!(click_opens(&address), "a press on {address} does something");
    }
    let gone = format!("file:///{}", scratch.join("nothing.rs").display());
    assert_eq!(local_file(&gone), None, "a file that is not there is not found: {gone}");
}
