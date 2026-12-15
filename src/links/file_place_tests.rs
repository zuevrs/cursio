//! A `file:` address with a place in it (`#L12`, `#L12-L20`, `#L12C5`: how GitHub and the agents that write Markdown links name a line) is the file, and the place is no part of its name.
//! A press on such a link in a Thread used to do nothing, because the file `main.rs#L12` is not there.

#[cfg(unix)]
use super::local_file;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

#[cfg(unix)]
#[test]
fn a_file_address_with_a_place_in_it_is_the_file() {
    let scratch = Scratch::new("link-file-place");
    let folder = crate::os_fs::canonical(scratch.create()).unwrap();
    let file = folder.join("main.rs");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    for place in ["", "#L12", "#L12-L20", "#L12C5", "#L12C5-L14C8"] {
        let address = format!("file://{}{place}", file.display());
        assert_eq!(local_file(&address), Some(file.clone()), "{address}");
    }
    // A file that is not there is not found for its place either.
    assert_eq!(local_file(&format!("file://{}#L12", folder.join("gone.rs").display())), None);
}

#[cfg(unix)]
#[test]
fn a_hash_in_the_name_of_a_file_is_still_part_of_it() {
    let scratch = Scratch::new("link-file-hash");
    let folder = crate::os_fs::canonical(scratch.create()).unwrap();
    let file = folder.join("a#b.rs");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    // Written as it is, and written as the system writes it (`%23`).
    assert_eq!(local_file(&format!("file://{}", file.display())), Some(file.clone()));
    assert_eq!(local_file(&format!("file://{}/a%23b.rs", folder.display())), Some(file.clone()));
    assert_eq!(local_file(&format!("file://{}/a%23b.rs#L3", folder.display())), Some(file));
}
