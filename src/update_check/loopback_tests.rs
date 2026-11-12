//! The download as the program runs it, against a server of the test's own on this computer's address (build238, item 1): the REAL `curl` of the system (`curl.exe`
//! of Windows 10 and later, `/usr/bin/curl` of a Mac) asks `http://127.0.0.1:PORT` for the file of the release and its `.sha256`, the sum is made by the program (no
//! `shasum`, which a PC has none of), and the file lands in `updates/TAG/` of a folder of the test's own. The other tests of the download (`download_tests`) run a
//! script that stands in for `curl`, and so cannot say that the real one takes the words it is given; nothing here leaves this computer.

use super::download::{Failure, Outcome, Tools, asset_name, fetch, file_url, updates_dir};
use crate::testkit::release_server::ReleaseServer;
use std::path::{Path, PathBuf};

const REPO: &str = "cursio-dev/cursio";
const VERSION: &str = "9.9.9";
const TAG: &str = "v9.9.9";

/// The `curl` that the system carries, by its own place and not by a name that a folder of the PATH could answer.
fn system_curl() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("curl.exe")
    } else {
        PathBuf::from("/usr/bin/curl")
    }
}

/// A file of many pieces (the sum is made 64 KiB at a time) that is not one byte repeated, so that a sum of the wrong bytes cannot be the right one.
fn bytes_of(length: u32) -> Vec<u8> {
    (0..length).map(|at| (at.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

/// A server that has the file of `VERSION` and a `.sha256` that says `sum` of it.
fn release(body: &[u8], sum: &str) -> ReleaseServer {
    let name = asset_name(VERSION);
    let place = |file: &str| file_url("", REPO, TAG, file);
    ReleaseServer::start(vec![(place(&name), body.to_vec()), (place(&format!("{name}.sha256")), format!("{sum}  {name}\n").into_bytes())])
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[test]
fn the_file_comes_through_the_systems_curl_with_a_sum_made_here_and_a_sum_that_does_not_match_removes_it_and_says_so() {
    let curl = system_curl();
    assert!(curl.is_file(), "{} is not there: the program asks for the file through the curl of the system", curl.display());
    let body = bytes_of(300_000);
    let name = asset_name(VERSION);

    // The sum is the one of the release: the file comes whole into the folder of Cursio's own, with its `.sha256` beside it, and no half file stays.
    let server = release(&body, &crate::sha256::hex(&body));
    let (origin, root) = (server.origin(), crate::testkit::scratch::fresh("loopback-whole"));
    let tools = Tools::stand_in(curl.as_os_str(), &origin);
    let folder = updates_dir(&root).join(TAG);
    assert_eq!(fetch(&tools, REPO, VERSION, &root), Outcome::Whole(folder.join(&name)));
    assert_eq!(std::fs::read(folder.join(&name)).unwrap(), body, "the bytes of the file are the bytes that were served");
    assert_eq!(names(&folder), [name.clone(), format!("{name}.sha256")], "the file and its sum, and no `.part`");
    let sum_get = format!("GET {}", file_url("", REPO, TAG, &format!("{name}.sha256")));
    let file_get = format!("GET {}", file_url("", REPO, TAG, &name));
    let asked = server.asked();
    assert!(asked.contains(&sum_get) && asked.contains(&file_get), "the sum and the file were asked for: {asked:?}");

    // Asked again, the file that is there is looked at again and nothing is asked of the server.
    let before = server.asked().len();
    assert_eq!(fetch(&tools, REPO, VERSION, &root), Outcome::Had(folder.join(&name)));
    assert_eq!(server.asked().len(), before, "a file that is whole is not fetched again");

    // A sum that is not the file's: the file is removed, no half of it stays, and the sentence says so.
    let wrong = release(&body, &crate::sha256::hex(b"not the file"));
    let (origin, root) = (wrong.origin(), crate::testkit::scratch::fresh("loopback-wrong"));
    let outcome = fetch(&Tools::stand_in(curl.as_os_str(), &origin), REPO, VERSION, &root);
    assert_eq!(outcome, Outcome::Failed(Failure::Sum));
    assert_eq!(Failure::Sum.words(), "Bad checksum, so the file was removed");
    assert_eq!(names(&updates_dir(&root).join(TAG)), Vec::<String>::new(), "neither the file nor its `.part` nor the sum is kept");
}
