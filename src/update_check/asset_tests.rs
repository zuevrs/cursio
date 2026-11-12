//! A release that carries a file for each system (build183, t3): what GitHub says of the latest one, and which of its files is this system's. The release has the dmg that
//! `release.yml` makes and the zip that `release/windows/package.ps1` makes, each with its `.sha256`; the program takes the file whose NAME is its system's, and a PC only
//! tells (its notice opens the page of the release). No program is started and no network is reached: the head is the text that GitHub sends.

use super::download::{Failure, System, asset_name, dmg_name, file_url, read_sum, tag_for, zip_name};
use super::{Answer, latest_url, read_head, release_url};

const REPO: &str = "cursio-dev/cursio";

/// What `https://github.com/cursio-dev/cursio/releases/latest` answers: a redirect to the page of the newest full release, and no body.
const LATEST: &str = "HTTP/2 302 \r\nserver: GitHub.com\r\nlocation: https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.3\r\ncontent-length: 0\r\n\r\n";

/// The files of that release as its page lists them: the Mac's, the Windows ones, and those that are for every system.
const ASSETS: &[&str] = &[
    "Cursio-0.1.0-alpha.3-arm64.dmg",
    "Cursio-0.1.0-alpha.3-arm64.dmg.sha256",
    "SHA256SUMS",
    "THIRD-PARTY-LICENSES.txt",
    "INSTALL.md",
    "cursio-0.1.0-alpha.3-windows-x64.zip",
    "cursio-0.1.0-alpha.3-windows-x64.zip.sha256",
];

/// The SHA-256 of `abc`, a number that everybody knows, so that no sum in here is made by the code under test.
const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_release_that_has_both_files_gives_each_system_the_one_that_is_named_for_it() {
    let Answer::Newest(version) = read_head(LATEST, REPO) else { panic!("{LATEST:?} names no version") };
    assert_eq!(version, "0.1.0-alpha.3");
    let tag = tag_for(&version).expect("the version of a release has a tag");
    for (system, name) in [(System::Mac, "Cursio-0.1.0-alpha.3-arm64.dmg"), (System::Windows, "cursio-0.1.0-alpha.3-windows-x64.zip")] {
        assert_eq!(system.file_name(&version), name);
        assert!(ASSETS.contains(&name), "the release does not list {name}");
        let sum = format!("{name}.sha256");
        assert!(ASSETS.contains(&sum.as_str()), "the release does not list {sum}");
        // The file of one system is never taken for the other's.
        let other = if system == System::Mac { System::Windows } else { System::Mac };
        assert_ne!(other.file_name(&version), name);
    }
    assert_eq!(
        file_url("https://github.com", REPO, &tag, &System::Windows.file_name(&version)),
        "https://github.com/cursio-dev/cursio/releases/download/v0.1.0-alpha.3/cursio-0.1.0-alpha.3-windows-x64.zip"
    );
    // The page that a notice opens is the page of the latest release, which lists every file: a PC does not need to know which of them is its own to open it.
    assert_eq!(latest_url(REPO), "https://github.com/cursio-dev/cursio/releases/latest");
    assert_eq!(release_url(REPO, &version), "https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.3");
}

#[test]
fn a_release_with_the_dmg_only_has_no_file_for_a_pc_and_the_other_way_round() {
    let mac_only: Vec<&str> = ASSETS.iter().copied().filter(|name| !name.contains("windows")).collect();
    let pc_only: Vec<&str> = ASSETS.iter().copied().filter(|name| !name.contains("arm64")).collect();
    let version = "0.1.0-alpha.3";
    assert!(mac_only.contains(&System::Mac.file_name(version).as_str()) && !mac_only.contains(&System::Windows.file_name(version).as_str()));
    assert!(pc_only.contains(&System::Windows.file_name(version).as_str()) && !pc_only.contains(&System::Mac.file_name(version).as_str()));
}

#[test]
fn the_system_that_runs_the_program_is_the_one_it_was_built_for_and_the_name_follows_it() {
    let here = if cfg!(all(windows, target_arch = "x86_64")) {
        Some(System::Windows)
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(System::Mac)
    } else {
        None
    };
    assert_eq!(System::this(), here);
    // Where none is known (a Linux build is never asked) the name is the one it always was.
    assert_eq!(asset_name("1.2.3"), if cfg!(windows) { zip_name("1.2.3") } else { dmg_name("1.2.3") });
    assert_eq!(zip_name("1.2.3"), "cursio-1.2.3-windows-x64.zip");
    assert_eq!(dmg_name("1.2.3"), "Cursio-1.2.3-arm64.dmg");
}

#[test]
fn a_pc_is_told_there_is_no_file_for_it_in_the_words_of_a_pc() {
    assert_eq!(System::Mac.computer(), "Mac");
    assert_eq!(System::Windows.computer(), "PC");
    let words = Failure::Gone.words();
    // MENDED to the new fact (b904): the sentence of a missing file is the short one, `No download for this Mac`, so that it takes one line of the About page;
    // the name of the computer still ends it, which is what this test is for.
    assert!(words.starts_with("No download for this "), "{words}");
    assert!(words.ends_with(if cfg!(windows) { "this PC" } else { "this Mac" }), "{words}");
}

#[test]
fn the_checksum_line_of_the_zip_is_read_as_the_checksum_line_of_the_dmg_is() {
    // `package.ps1` writes `HEX`, two spaces, the name of the zip and a line feed: the line that `shasum -a 256` writes, which `read_sum` takes.
    let name = zip_name("0.1.0-alpha.3");
    assert_eq!(read_sum(&format!("{SUM}  {name}\n"), &name).as_deref(), Some(SUM));
    assert_eq!(read_sum(&format!("{SUM}  {}\n", dmg_name("0.1.0-alpha.3")), &name), None, "the sum of the dmg is not the sum of the zip");
}
