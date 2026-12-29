//! The download of a newer Cursio: one file, fetched in the background, checked, and never installed here (`build135_updates_download`, t2; what the window does with it is `win_install` and `mac_install`).
//!
//! When the check (the daily one, or a press of `Check for Updates`) has found a version that is newer than the one that runs, and `download_updates`
//! is on, ONE file is fetched: the dmg that the release carries for this Mac's processor (`Cursio-VERSION-arm64.dmg`, or `Cursio-VERSION-x86_64.dmg` on a Mac with an Intel
//! processor) and its `.sha256`, from the same repository's release page, into `updates/TAG/` of Cursio's own folder. The dmg comes in under a name that ends in `.part` and takes its real name only when its SHA-256 is the
//! one in the `.sha256`; a file that is short, too big, damaged or from the wrong place is removed and says so in a sentence (`Failure::words`), and the
//! next day asks again. This file never opens, mounts, installs or replaces anything: the end of the line is a file in `updates/TAG/`. What a press of `Update` does with it is the window's:
//! on a Mac the dmg is opened and its app copied out (`mac_install`), and where the window cannot install (a build run from `target/`, a disk image, a folder that cannot be written) a button shows the file.
//!
//! On Windows the release's file is the zip that `release/windows/package.ps1` makes (`cursio-VERSION-windows-x64.zip`, and its `.sha256` in the same line as the
//! dmg's): it is picked by NAME (`System`, `asset_name`) and fetched and checked in the same way, by the `curl.exe` that Windows 10 and later carry (a PC has no
//! `shasum`, so the sum is made in the program, by `sum_of`, on both systems). This file ends where it always did, with a file that is whole; what a press of
//! `Update` does with the zip on a PC (opens it beside the build that runs, `win_install`) is the window's (`workspace/update_window.rs`).
//!
//! How curl is told (`transport::words`, pinned by a literal test): `curl` is the only client, `-q` first so that the person's `.curlrc` is not
//! read, https only, NO `-L`. GitHub answers a request for a release file with a redirect to its asset host (`release-assets.githubusercontent.com` or
//! `objects.githubusercontent.com`); curl cannot be told to follow a redirect only to some hosts, so Cursio reads the head of the first answer, follows it
//! ITSELF and only when the host is one of `HOSTS` exactly (an address with another host, a user in front of the host or a port is never asked at all),
//! and the second request takes no redirect (`--max-redirs 0`). The requests name `Cursio` and no version of ours, carry no account and no cookie. A file
//! bigger than `most_bytes` is refused by curl itself (`--max-filesize`) and again by the size of what came.
//!
//! Two windows at once make ONE download: `updates/.lock` is made with `create_new`, holds the number of the process that made it, and is let go when that
//! process is gone or after `STALE`; the second window is told `Busy` and asks nothing. A file that a killed download left (`NAME.part`) is gone on with from where it ends
//! (`-C -`) and checked as a whole file is, and so is one that a failure of the road cut short in this very download, as often as a try brought some of it (three times at the most:
//! `retry::taken_up`); a request that failed on the road and brought nothing is asked twice more, after two seconds and after six. When the check fails the file is removed, never
//! trusted and never gone on with again, and so is the `.part` of every other failure. The sum is read from the `.sha256` of the same release: it guards against a file that is damaged or cut short and nothing more, as whoever can replace a
//! file of a release can replace the `.sha256` beside it. So where the build holds the release key (`signed.rs`) the release's list of checksums, `SHA256SUMS`, and its
//! signature, `SHA256SUMS.sig`, are fetched first, and the file is taken only when the list is signed by that key and gives the file the checksum that the `.sha256` gives
//! (`vouch`). A release with no signature (every one that was made before signing began) is taken as it always was and told to the person as not signed, unless it is a
//! release that must be signed (`signed::required_from`): the lack of a signature is what a replaced release would show.
//!
//! What is decided is pure (`tag_for`, `allowed`, `read_sum`, `due`, `Failure::words`) and has literal tests; what is run is `fetch`, tested on a stand-in
//! `curl` that is a script of the test's own. No test reaches a network.

use super::now::{self, curl_words};
use super::route::Route;
use super::signed::{self, ReleaseKey, Sums, Trust};
use super::transport::{self, Ask, Request, Stop};
use super::{DAY, Record};
use crate::{io_words, os_process, update_version};
use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The most a download may be, in bytes: curl is told it (`--max-filesize`), and the size of what came is looked at again.
pub const MOST_BYTES: u64 = 400_000_000;

/// The most a `.sha256` may be: it is a line.
const MOST_SUM_BYTES: u64 = 4096;

/// The most a signature of OpenSSH may be (it is about 330 bytes) and the most a release's list of checksums may be (a line for each file of the release).
const MOST_SIGNATURE_BYTES: u64 = 4096;
const MOST_LIST_BYTES: u64 = 64 * 1024;

/// The names of the list and of its signature on a release's page, and as they are kept beside the file that they vouched for.
pub const LIST_NAME: &str = "SHA256SUMS";
pub const SIGNATURE_NAME: &str = "SHA256SUMS.sig";

/// A lock that is older than this is a leftover, whoever the number in it names.
const STALE: Duration = Duration::from_secs(40 * 60);

/// How long a lock with no readable number in it (a window that has just made it) is respected.
const JUST_MADE: Duration = Duration::from_secs(10);

/// What is read of the head of an answer, and the most characters of an address that is followed. The signed address that GitHub's file host gives is
/// about 1,500 characters today, so this is a good deal more than it needs, and still no text that a hostile page could fill.
const MOST_HEAD_BYTES: u64 = 64 * 1024;
const MOST_ADDRESS: usize = 4096;

/// The only places a download is taken from: GitHub's page of a release, and the two hosts that GitHub sends its release files from.
pub const HOSTS: [&str; 3] = ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];

/// Where the files of a release are asked for: GitHub's page of the release, always. Only a test asks another place (`Tools::stand_in`).
const ORIGIN: &str = "https://github.com";

/// What a download runs and where it asks: `curl` (the only program; the sum is made in the program), a cap that a test lowers, and the origin of the addresses.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub curl: &'a OsStr,
    pub most_bytes: u64,
    /// Where the files are asked for: `ORIGIN`, GitHub's, in every run of the program.
    pub origin: &'a str,
    /// The key that a release's list is checked against: the one this build holds, and none where it holds none (a build of the source before a key was put in the repository, and every
    /// test that does not give one): no signature is asked for then, and a file is taken on its `.sha256` alone.
    pub key: Option<&'a ReleaseKey>,
    /// The first version that must come with a signature (`signed::required_from`); none where the repository names none.
    pub required_from: Option<&'a str>,
}

impl<'a> Tools<'a> {
    pub fn new(curl: &'a OsStr) -> Tools<'a> {
        Tools { curl, most_bytes: MOST_BYTES, origin: ORIGIN, key: signed::this_build_key(), required_from: if cfg!(any(test, test_support)) { None } else { signed::required_from() } }
    }

    /// The tools of a test that has a server of its own: plain http to an address of this computer (`http://127.0.0.1:PORT`) and to no other.
    #[cfg(any(test, test_support))]
    pub fn stand_in(curl: &'a OsStr, origin: &'a str) -> Tools<'a> {
        assert!(origin.starts_with("http://127.0.0.1:"), "{origin} is not an address of this computer");
        Tools { curl, most_bytes: MOST_BYTES, origin, key: None, required_from: None }
    }
}

/// How a download ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The file came, its sum is the one in the `.sha256`, and it stands at this path.
    Whole(PathBuf),
    /// It was there from an earlier try, and its sum is still right: nothing was asked of the network.
    Had(PathBuf),
    /// Another window is fetching it now: nothing was asked.
    Busy,
    /// It did not come, or not whole: one quiet state, with words.
    Failed(Failure),
}

/// Why a download ended badly. Each has ONE sentence (`words`), which the About page shows where the version is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The version has no name that is safe to put in an address and a folder.
    Refused,
    /// GitHub has no such file (the release has no dmg for this Mac's processor, or no `.sha256`). A release that carries the arm64 dmg alone is this for a Mac with an Intel
    /// processor: it is told so, and the other CPU's file is never taken in its place.
    Gone,
    /// GitHub sent the file to a host that is not one of `HOSTS`: it was not asked.
    Foreign,
    /// The `.sha256` is not a sum of this file.
    BadSum,
    /// The file is not the file of the sum.
    Sum,
    /// The file is bigger than Cursio takes.
    TooBig,
    /// The file came to nothing.
    Short,
    /// The network: curl's own words.
    Net(String),
    /// The disk could not take it: the system's own words.
    Disk(String),
    /// The sum could not be made: the system's own words.
    Unchecked(String),
    /// The signature of the release's list does not hold: it is not the release key's, it was made for something else, or the list is not what was signed.
    Signature,
    /// The list is signed and does not name this file.
    NotListed,
    /// The list is signed and gives this file another checksum than the `.sha256` that came with it.
    NotTheSigned,
    /// The release is one that must be signed (`signed::required_from`) and has no signature.
    NoSignature,
}

impl Failure {
    /// The sentence: it says what happened and, where it matters, that the file was removed. No full stop, as the lines of the page have none.
    /// The ones that Cursio words itself are at most 38 letters (`b904`): the row of the newer version has about 40 letters of room beside its
    /// buttons at 700 points, and a sentence that took two lines made that row, and the page under it, a line taller than in every other state
    /// (`golden_update_failed_700`). The three that carry the system's own words (`Net`, `Disk`, `Unchecked`) are as long as those are, and are said whole.
    /// The four of the signature are in the same lengths.
    pub fn words(&self) -> String {
        match self {
            Failure::Refused => "This version cannot be downloaded".to_string(),
            Failure::Gone => format!("No download for this {}", System::this().unwrap_or(System::Mac).computer()),
            Failure::Foreign => "The download came from another place".to_string(),
            Failure::BadSum => "The checksum could not be read".to_string(),
            Failure::Sum => "Bad checksum, so the file was removed".to_string(),
            Failure::TooBig => "The file was too big and was removed".to_string(),
            Failure::Short => "The file was empty and was removed".to_string(),
            Failure::Net(why) => format!("{NET_WORDS}{why}"),
            Failure::Disk(why) => format!("{DISK_WORDS}{why}"),
            Failure::Unchecked(why) => format!("{UNCHECKED_WORDS}{why}"),
            Failure::Signature => "The release signature is not valid".to_string(),
            Failure::NotListed => "The file is not in the signed list".to_string(),
            Failure::NotTheSigned => "The checksum is not the signed one".to_string(),
            Failure::NoSignature => "The release is missing its signature".to_string(),
        }
    }

    /// Whether the page of the release is a second way for a person after this failure: the way to the file failed, and the browser has its own settings for the network (a proxy, a sign-in page, the system's
    /// certificates) and may get through where Cursio did not. Every other failure leaves nothing to get round: no file that is for this computer, a version that cannot be downloaded, a file that came
    /// and did not pass its check (taking it by hand would only skip the check), a disk that could not take it or a check that could not be made here. No arm is a wildcard, so that a new failure has to say.
    pub fn by_hand_helps(&self) -> bool {
        match self {
            Failure::Net(_) | Failure::Foreign | Failure::Short => true,
            Failure::Refused
            | Failure::Gone
            | Failure::BadSum
            | Failure::Sum
            | Failure::TooBig
            | Failure::Disk(_)
            | Failure::Unchecked(_)
            | Failure::Signature
            | Failure::NotListed
            | Failure::NotTheSigned
            | Failure::NoSignature => false,
        }
    }

    /// The sentence in the words of the window, for the places that show it (`words` is the record's, in English, and stays its key). Cursio's own say what happened in plain words; the three that carry the
    /// system's own words put them after ours, and the failure of the road says what went wrong and which way it went (`now::reason_shown`).
    pub fn shown(&self) -> String {
        match self {
            Failure::Refused => tr!("This version cannot be downloaded").to_string(),
            Failure::Gone => tr_f!("No download for this {computer}", computer = System::this().unwrap_or(System::Mac).computer()),
            Failure::Foreign => tr!("The download came from another place").to_string(),
            Failure::BadSum => tr!("The download could not be checked").to_string(),
            Failure::Sum => tr!("The download was damaged and removed").to_string(),
            Failure::TooBig => tr!("The file was too big and was removed").to_string(),
            Failure::Short => tr!("The file was empty and was removed").to_string(),
            Failure::Net(why) => tr_f!("The download did not finish: {why}", why = now::reason_shown(why)),
            Failure::Disk(why) => tr_f!("The download could not be saved: {why}", why = why),
            Failure::Unchecked(why) => tr_f!("The download could not be checked, so it was removed: {why}", why = why),
            Failure::Signature => tr!("The release could not be verified").to_string(),
            Failure::NotListed => tr!("The release does not list this file").to_string(),
            Failure::NotTheSigned => tr!("The file does not match the release").to_string(),
            Failure::NoSignature => tr!("The release is not signed").to_string(),
        }
    }

    /// The failure that `words` is the sentence of (`words`, in English, as the record keeps it): none for a sentence that is not one of these.
    pub fn of_words(words: &str) -> Option<Failure> {
        let fixed = [
            Failure::Refused,
            Failure::Gone,
            Failure::Foreign,
            Failure::BadSum,
            Failure::Sum,
            Failure::TooBig,
            Failure::Short,
            Failure::Signature,
            Failure::NotListed,
            Failure::NotTheSigned,
            Failure::NoSignature,
        ];
        if let Some(known) = fixed.into_iter().find(|known| known.words() == words) {
            return Some(known);
        }
        let with_why = |prefix: &str, make: fn(String) -> Failure| words.strip_prefix(prefix).map(|why| make(why.to_string()));
        with_why(NET_WORDS, Failure::Net).or_else(|| with_why(DISK_WORDS, Failure::Disk)).or_else(|| with_why(UNCHECKED_WORDS, Failure::Unchecked))
    }
}

/// Whether the failure that these words tell (`Failure::of_words`) is one that the page of the release is a way round (`Failure::by_hand_helps`). Words that are none of the failures are not.
pub fn words_by_hand_helps(words: &str) -> bool {
    Failure::of_words(words).is_some_and(|failure| failure.by_hand_helps())
}

/// The page of the release of `version` in `repo`, where a person takes the file by hand: only for a repository that reads as one and a version that a tag can be made of (`tag_for`), so that what
/// the network said never makes an address that is not the release's.
pub fn by_hand_page(repo: &str, version: &str) -> Option<String> {
    (super::valid_repo(repo) && tag_for(version).is_some()).then(|| super::release_url(repo, version))
}

/// How the sentence of a failure of the road begins (`Failure::Net`).
const NET_WORDS: &str = "The download did not finish: ";
/// How the sentence of a download that could not be saved begins (`Failure::Disk`), and of one that could not be checked (`Failure::Unchecked`).
const DISK_WORDS: &str = "The download could not be saved: ";
const UNCHECKED_WORDS: &str = "The download could not be checked, so it was removed: ";

/// The sentence of a failure (`Failure::words`, English as it is kept in the record) in the words of the window (`Failure::shown`); a sentence that is none of the failures is given back as it is.
pub fn words_shown(words: &str) -> String {
    Failure::of_words(words).map_or_else(|| words.to_string(), |failure| failure.shown())
}

/// The sentence of a failure to put after "The update stopped:", in the words of the window: the failure of the road leaves out its own "The download did not finish:", which the stop has said
/// already, and says only what went wrong and which way it went; every other sentence is given as `words_shown` gives it.
pub fn stopped_shown(words: &str) -> String {
    match words.strip_prefix(NET_WORDS) {
        Some(why) => now::reason_shown(why),
        None => words_shown(words),
    }
}

/// The tag that a version may be downloaded under: `v` and the version, and only when that tag reads back as exactly this version (a version that has a
/// `/`, a `..`, a space, a new line, a prefix of its own or thousands of characters is none). It is never made of what the network said without this look.
pub fn tag_for(version: &str) -> Option<String> {
    let tag = update_version::tag_of(version);
    let same = update_version::from_tag(&tag).is_some_and(|read| read == version);
    let plain = tag.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'));
    (same && plain && !version.contains("..")).then_some(tag)
}

/// The name of the dmg that a release of this version carries for Macs with Apple silicon (`release.yml`: `Cursio-$VERSION-$CURSIO_MAC_ARCH.dmg`, with `arm64`, which is what
/// every release and every tag has).
pub fn dmg_name(version: &str) -> String {
    format!("Cursio-{version}-arm64.dmg")
}

/// The name of the dmg for Macs with an Intel processor (`release.yml` run with its `arch` set to `x86_64`: `Cursio-$VERSION-x86_64.dmg`, which a person puts on the release
/// by hand, so a release has it only when someone did).
pub fn intel_dmg_name(version: &str) -> String {
    format!("Cursio-{version}-x86_64.dmg")
}

/// The name of the zip that a release of this version carries for Windows (`release/windows/package.ps1`: `cursio-$Version-windows-x64.zip`, which a person puts on the
/// release by hand: no workflow makes it).
pub fn zip_name(version: &str) -> String {
    format!("cursio-{version}-windows-x64.zip")
}

/// A system that a release carries a file for. The release has one file for each, and which is this program's is told by NAME, here and nowhere else: the names are the
/// ones that `release.yml` and `package.ps1` write, and a test holds each to the script that makes it. The installer of Windows (`cursio-VERSION-windows-x64-setup.exe`,
/// `release/windows/cursio.iss`) is the file of a PC when a release has it: it goes in front of the zip in `file_name`, and nothing else changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// A Mac with Apple silicon: the arm64 dmg.
    Mac,
    /// A Mac with an Intel processor: the x86_64 dmg. A release that has none gives this Mac nothing (`Failure::Gone`), and never the arm64 dmg in its place.
    MacIntel,
    /// Windows on x64: the zip.
    Windows,
}

impl System {
    /// The system that runs this program, when a release has a file for it: none on a Linux, which is never asked. It is the processor that the program was BUILT
    /// for, which is the one it runs on, but for an Intel build that runs under Rosetta on a Mac with Apple silicon: that one takes the Intel file, as the build that
    /// is running is the build that its file replaces.
    pub const fn this() -> Option<System> {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Some(System::Mac)
        } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
            Some(System::MacIntel)
        } else if cfg!(all(windows, target_arch = "x86_64")) {
            Some(System::Windows)
        } else {
            None
        }
    }

    /// The name of the file that a release of `version` carries for this system.
    pub fn file_name(self, version: &str) -> String {
        match self {
            System::Mac => dmg_name(version),
            System::MacIntel => intel_dmg_name(version),
            System::Windows => zip_name(version),
        }
    }

    /// What a person calls the computer, in the sentence that says there is no file for it.
    pub fn computer(self) -> &'static str {
        match self {
            System::Mac | System::MacIntel => "Mac",
            System::Windows => "PC",
        }
    }
}

/// The name of the file that a release of `version` carries for the system that runs this program. Where none is known (a Linux build is never asked) it is the
/// dmg, as it always was.
pub fn asset_name(version: &str) -> String {
    System::this().unwrap_or(System::Mac).file_name(version)
}

/// The address of a file of a release: the page that GitHub redirects to its asset host (`origin` is GitHub's, `ORIGIN`, but for a test's own server).
pub fn file_url(origin: &str, repo: &str, tag: &str, file: &str) -> String {
    format!("{origin}/{repo}/releases/download/{tag}/{file}")
}

/// Where downloads are kept, in the folder `root` (Cursio's own: `config::data_dir`).
pub fn updates_dir(root: &Path) -> PathBuf {
    root.join("updates")
}

/// Where the dmg of this version stands when it is whole, and nowhere else: the file is there. (Its sum was checked when it was made whole, and a press of `Update` has `fetch_trust` look at it
/// again before anything is opened.)
pub fn whole_file(root: &Path, version: &str) -> Option<PathBuf> {
    let tag = tag_for(version)?;
    let updates = updates_dir(root);
    let dir = updates.join(tag);
    let path = dir.join(asset_name(version));
    (plain_dir(&updates) && plain_dir(&dir) && usable(&path, MOST_BYTES)).then_some(path)
}

fn plain_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_dir() && !redirected(&meta))
}

fn redirected(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT, including junctions
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn regular(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(meta) != 1 {
        return false;
    }
    meta.is_file() && !redirected(meta)
}

fn check_asset(meta: &std::fs::Metadata, cap: u64) -> Result<(), Failure> {
    if !regular(meta) {
        return Err(Failure::Disk(io_words::why(&std::io::ErrorKind::InvalidData.into())));
    }
    if meta.len() == 0 {
        return Err(Failure::Short);
    }
    if meta.len() > cap {
        return Err(Failure::TooBig);
    }
    Ok(())
}

fn usable(path: &Path, cap: u64) -> bool {
    path.symlink_metadata().is_ok_and(|meta| check_asset(&meta, cap).is_ok())
}

/// Check the folder before opening any cached file or letting curl append to a leftover.
fn prepare(dir: &Path, files: &[&Path]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    if !plain_dir(dir) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    for path in files {
        match path.symlink_metadata() {
            Ok(meta) if regular(&meta) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
            _ => return Err(std::io::ErrorKind::InvalidData.into()),
        }
    }
    Ok(())
}

/// The address that a redirect names, when it is a place a download may be taken from: https, a host that is one of `HOSTS` exactly (no user in front of
/// it, no port, no other name that only begins with it), and a path. An address that goes on from the page of a release by a path alone (`/...`) is a
/// path on `github.com`. Anything else (another host, `http`, a space or a control character, thousands of characters) is none.
pub fn allowed(location: &str) -> Option<String> {
    let location = location.trim();
    if location.is_empty() || location.len() > MOST_ADDRESS || location.bytes().any(|byte| byte.is_ascii_control() || byte == b' ') {
        return None;
    }
    if location.starts_with('/') && !location.starts_with("//") {
        return Some(format!("https://github.com{location}"));
    }
    let scheme = location.get(..8)?;
    if !scheme.eq_ignore_ascii_case("https://") {
        return None;
    }
    let (host, path) = location[8..].split_once('/')?;
    HOSTS.contains(&host.to_ascii_lowercase().as_str()).then(|| format!("https://{}/{path}", host.to_ascii_lowercase()))
}

/// The sum in the `.sha256` of a release: its first line, `HEX  NAME` (`shasum -a 256`'s own, which `release.yml` writes), the sum 64 hex digits and the name,
/// when there is one, this file's. Anything else is none. The sum is given in lower case.
pub fn read_sum(text: &str, name: &str) -> Option<String> {
    let mut words = text.lines().next()?.split_whitespace();
    let sum = words.next()?;
    if sum.len() != 64 || !sum.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    if let Some(file) = words.next()
        && (file.trim_start_matches('*') != name || words.next().is_some())
    {
        return None;
    }
    Some(sum.to_ascii_lowercase())
}

/// What the first answer of GitHub says: its status and, for a redirect, where it goes.
fn status_and_location(head: &str) -> (u16, Option<&str>) {
    let mut lines = head.lines();
    let code = lines.next().and_then(|status| status.split_whitespace().nth(1)).and_then(|code| code.parse().ok()).unwrap_or(0);
    let location = lines
        .map_while(|line| (!line.trim().is_empty()).then_some(line))
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case("location")).map(|(_, value)| value.trim()));
    (code, location)
}

/// What the first request came to.
enum Reached {
    /// The address to take the file from.
    Place(String),
    /// GitHub has no such file.
    Gone,
    /// GitHub sent it to a place that is not one of `HOSTS`.
    Foreign,
    /// It could not be asked: in words.
    Trouble(String),
    /// curl ended badly: how, and by which road (a failure of the road is asked again).
    Stopped(Stop, Route),
}

/// Whether the requests of this download go to a server of a test's own, on this computer, and not to GitHub.
fn is_local(tools: &Tools) -> bool {
    tools.origin != ORIGIN
}

/// Asks for the head of `url` and reads where the file is: the redirect that GitHub gives, when its host is a host that a download may be taken from.
fn resolve(tools: &Tools, url: &str) -> Reached {
    let request = Request::new(url, Ask::Head, transport::DOWNLOAD).local(is_local(tools));
    let route = transport::route_for(&request);
    let head = match transport::read(tools.curl, &request, &route, MOST_HEAD_BYTES) {
        Ok(read) if read.cut => return Reached::Trouble(now::TOO_MUCH.to_string()),
        Ok(read) => read.bytes,
        Err(stop @ Stop::Exit(_)) => return Reached::Stopped(stop, route),
        Err(stop) => return Reached::Trouble(stop.words(&route)),
    };
    let head = String::from_utf8_lossy(&head);
    match status_and_location(&head) {
        (200, _) => Reached::Place(url.to_string()),
        (300..=399, Some(location)) => allowed(location).map_or(Reached::Foreign, Reached::Place),
        (300..=399, None) => Reached::Trouble("GitHub sent it on without saying where".to_string()),
        (404 | 410, _) => Reached::Gone,
        (0, _) => Reached::Trouble(now::NO_ANSWER.to_string()),
        (code, _) => Reached::Trouble(format!("GitHub answered {code}")),
    }
}

/// What a file is: a small one (a sum, a signature, a list: forty-five seconds at the most) or the big one (cut by a stall and not by the clock, and gone on with where it stopped).
#[derive(Clone, Copy)]
enum Piece {
    Small,
    File,
}

/// Why one try at a file gave none.
enum Miss {
    /// An answer that is a failure of its own.
    Failed(Failure),
    /// curl did not give it: how it ended, and by which road.
    Stopped(Stop, Route),
}

impl Miss {
    /// Whether another try may mend it: a failure of the road.
    fn worth_asking_again(&self) -> bool {
        matches!(self, Miss::Stopped(stop, _) if stop.worth_asking_again())
    }

    fn into_failure(self) -> Failure {
        match self {
            Miss::Failed(failure) => failure,
            Miss::Stopped(stop, route) => match stop.code() {
                Some(63) => Failure::TooBig,
                Some(23) => Failure::Disk(curl_words(Some(23))),
                _ => Failure::Net(stop.words(&route)),
            },
        }
    }
}

/// Never let curl truncate a stale target when removing it failed.
fn discard(path: &Path) -> Result<(), Failure> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Failure::Disk(io_words::why(&error))),
    }
}

/// Windows path metadata does not give the hard link count. Resume into an independent file
/// so an append never modifies another name of the old partial download.
fn detach_part(path: &Path, cap: u64) -> Result<(), Failure> {
    crate::atomic_file::write_quick_in_parts(path, crate::atomic_file::Mode::Usual, |to| {
        let mut from = std::fs::File::open(path)?.take(cap);
        std::io::copy(&mut from, to).map(drop)
    })
    .map_err(|error| Failure::Disk(io_words::why(&error)))
}

/// Fetches `url` into `to`: the place is found first (`resolve`), then ONE request that follows nothing. A failure of the road is asked again twice (`transport::asked`); the big file is gone on with
/// from what `to` holds, as often as it grew (`transport::taken_up`), and a file that is there from a run that was killed is where the first try begins.
fn get(tools: &Tools, url: &str, to: &Path, piece: Piece, cap: u64) -> Result<(), Failure> {
    if matches!(piece, Piece::Small) || !usable(to, cap) {
        discard(to)?;
    } else if cfg!(windows) {
        detach_part(to, cap)?;
    }
    let mut once = |resume: bool| -> Result<(), Miss> {
        let place = match resolve(tools, url) {
            Reached::Place(place) => place,
            Reached::Gone => return Err(Miss::Failed(Failure::Gone)),
            Reached::Foreign => return Err(Miss::Failed(Failure::Foreign)),
            Reached::Trouble(words) => return Err(Miss::Failed(Failure::Net(words))),
            Reached::Stopped(stop, route) => return Err(Miss::Stopped(stop, route)),
        };
        let ask = match piece {
            Piece::Small => Ask::Small { cap, to },
            Piece::File => Ask::Big { cap, to, resume },
        };
        let request = Request::new(&place, ask, transport::DOWNLOAD).local(is_local(tools));
        let route = transport::route_for(&request);
        transport::fetch(tools.curl, &request, &route).map_err(|stop| Miss::Stopped(stop, route))
    };
    let again = |miss: &Miss| miss.worth_asking_again();
    let done = match piece {
        Piece::Small => transport::asked(&again, &mut || once(false)),
        Piece::File => transport::taken_up(&mut || std::fs::metadata(to).map_or(0, |meta| meta.len()), &again, &mut once),
    };
    done.map_err(Miss::into_failure)
}

/// The lock that makes two windows one download: it is the file `updates/.lock`, made with `create_new` and let go when this value is dropped. The same lock, in the folder of an install, makes two
/// windows one stage (`mac_install::stage`).
pub struct Lock(PathBuf);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Whether the lock at `path` is held: its number is a process that is there and it is not older than `STALE`. A lock that has no number yet (a window
/// has just made it and not written it) is held for `JUST_MADE`, and after that it is a leftover. A lock that is not there is not held. One whose time is ahead of the clock (the clock was put back while
/// its window downloads) has no age to go by: the process that wrote its number says whether it is held, and a lock with no number is a leftover.
fn held(path: &Path) -> bool {
    let Ok(made) = std::fs::metadata(path).and_then(|meta| meta.modified()) else { return false };
    let age = made.elapsed();
    match std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse::<os_process::Pid>().ok()) {
        Some(pid) => age.map_or(true, |age| age < STALE) && os_process::exists(pid),
        None => age.is_ok_and(|age| age < JUST_MADE),
    }
}

/// Takes the lock in `updates` (or in another folder that holds a `.lock` of its own): none when another window holds it. A leftover (a process that is gone, a file that is too old) is let go of, once.
pub fn take(updates: &Path) -> std::io::Result<Option<Lock>> {
    use std::io::Write as _;
    std::fs::create_dir_all(updates)?;
    let path = updates.join(".lock");
    for _ in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let lock = Lock(path);
                writeln!(file, "{}", std::process::id())?;
                return Ok(Some(lock));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if held(&path) {
                    return Ok(None);
                }
                let _ = std::fs::remove_file(&path);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

/// The folder of `updates` that an install of the window keeps what it makes in (`mac_install`): the copy that is ready to be put in place, the app that was replaced (the way back), a marker and a note.
/// It is not a download, and `tidy` leaves it alone: it is emptied as soon as the build that runs is the newest, which is the moment after a good update, and the way back must outlive that.
pub const INSTALL_DIR: &str = "install";

/// Takes away everything in `updates` that is not the download of `keep` (and not the lock, and not the folder of an install, `INSTALL_DIR`): the folder keeps the newest download only. With `keep` none,
/// everything goes. Only what is inside `updates` is touched, and a link is taken away, never followed.
pub fn tidy(updates: &Path, keep: Option<&str>) {
    if !plain_dir(updates) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(updates) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name == ".lock" || name == INSTALL_DIR || keep.is_some_and(|keep| name == keep) {
            continue;
        }
        let path = entry.path();
        let _ = if entry.file_type().is_ok_and(|kind| kind.is_dir()) { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// The SHA-256 of the file at `path`, in lower case, as `shasum -a 256` writes it: made here, in the program (no `shasum` is started: a PC has none, and a Mac's is one
/// more program to find). The file is read in pieces, so that a file of any size takes the same room; in words when it cannot be read.
pub(super) fn sum_of(path: &Path) -> Result<String, String> {
    use sha2::{Digest as _, Sha256};
    let mut file = std::fs::File::open(path).map_err(|error| io_words::why(&error))?;
    let mut hash = Sha256::new();
    let mut piece = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut piece) {
            Ok(0) => break,
            Ok(count) => hash.update(&piece[..count]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(io_words::why(&error)),
        }
    }
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// What the file at `path` holds, when it is no bigger than `cap`.
fn small(path: &Path, cap: u64) -> Option<Vec<u8>> {
    let mut text = Vec::new();
    std::fs::File::open(path).ok()?.take(cap + 1).read_to_end(&mut text).ok()?;
    (text.len() as u64 <= cap).then_some(text)
}

/// What the `.sha256` at `path` says of the file called `name`, when it is a file of the size of a line.
fn sum_in(path: &Path, name: &str) -> Option<String> {
    read_sum(&String::from_utf8_lossy(&small(path, MOST_SUM_BYTES)?), name)
}

/// Whether a release of `version` must carry a signature when this build holds a key: it is the version that `release/signing/signed-from` names (`required_from`), or a newer one.
/// Without it a replaced release could be given with no signature at all, and an updater that took that as an old release would take it. A floor that is no version
/// requires nothing.
pub(super) fn must_be_signed(required_from: Option<&str>, version: &str) -> bool {
    required_from.is_some_and(|from| update_version::is_version(from) && update_version::is_version(version) && !update_version::is_newer(version, from))
}

/// What the signed list says of the file called `name`, whose sum the `.sha256` gave as `want`: signed when the list holds that sum for that name, and in words when it holds none
/// or holds another. The list is already known to be the key's.
fn judge(list: &[u8], name: &str, want: &str) -> Result<Trust, Failure> {
    let sums = Sums::parse(&String::from_utf8_lossy(list));
    if !sums.names(name) {
        return Err(Failure::NotListed);
    }
    if sums.vouches(name, want) { Ok(Trust::Signed) } else { Err(Failure::NotTheSigned) }
}

/// The list in `list`, when `signature` is a signature of it by `key`.
fn holds(key: &ReleaseKey, list: &Path, signature: &Path) -> Option<Vec<u8>> {
    let (list, signature) = (small(list, MOST_LIST_BYTES)?, small(signature, MOST_SIGNATURE_BYTES)?);
    signed::verify(key, &list, &String::from_utf8_lossy(&signature)).is_ok().then_some(list)
}

/// The signed list of the release `tag`, asked for into `list_part` and `signature_part` and left there when it holds: `Some(list)` for a list whose signature is the key's, `None` for a release
/// that has no signature at all (an alpha of before signing), `Failure::Signature` for a release that has one that does not hold or has no list under it, and the road's own failure when
/// GitHub was not reached or answered something that is neither. The signature is asked for first, so that a release that has none costs one request. A failure takes both files away.
pub(super) fn signed_list(tools: &Tools, key: &ReleaseKey, repo: &str, tag: &str, list_part: &Path, signature_part: &Path) -> Result<Option<Vec<u8>>, Failure> {
    let away = || {
        let _ = std::fs::remove_file(list_part);
        let _ = std::fs::remove_file(signature_part);
    };
    away();
    match get(tools, &file_url(tools.origin, repo, tag, SIGNATURE_NAME), signature_part, Piece::Small, MOST_SIGNATURE_BYTES) {
        Ok(()) => {}
        Err(Failure::Gone) => return Ok(None),
        Err(other) => {
            away();
            return Err(other);
        }
    }
    // A signature with no list to hold it to is not one that holds.
    let list = match get(tools, &file_url(tools.origin, repo, tag, LIST_NAME), list_part, Piece::Small, MOST_LIST_BYTES) {
        Ok(()) => holds(key, list_part, signature_part),
        Err(Failure::Gone) => None,
        Err(other) => {
            away();
            return Err(other);
        }
    };
    if list.is_none() {
        away();
    }
    list.map(Some).ok_or(Failure::Signature)
}

/// How far the file called `name` of the release `tag` (the version `version`) can be trusted, from the signed list of that release, or why not. `want` is its sum from the `.sha256`;
/// `dir` is where the file and its sums are kept. Where the build holds no key nothing is asked and the answer is `Unchecked`.
///
/// The pair of the list and its signature takes its name in `dir` only when it is known to be the key's and to name the file: a pair that stands there was therefore checked, and is checked again
/// from the disk (offline) before it is believed, since the disk may have changed it. A release with no signature is `Unsigned` (an alpha of before signing), and a failure when it is one
/// that must be signed (`must_be_signed`). A signature that does not hold, a list that does not name the file and a list that gives it another sum are each a failure in words, and none of them
/// is a release that is merely old.
fn vouch(tools: &Tools, repo: &str, version: &str, tag: &str, name: &str, want: &str, dir: &Path) -> Result<Trust, Failure> {
    let Some(key) = tools.key else { return Ok(Trust::Unchecked) };
    let (list_file, signature_file) = (dir.join(LIST_NAME), dir.join(SIGNATURE_NAME));
    let (list_part, signature_part) = (dir.join(format!("{LIST_NAME}.part")), dir.join(format!("{SIGNATURE_NAME}.part")));
    // A pair that is there and holds, and vouches for this very sum, settles it with no network. One that no longer vouches (the release was published again with other files) is not held against the release: it is asked for again.
    if let Some(list) = holds(key, &list_file, &signature_file)
        && let Ok(trust) = judge(&list, name, want)
    {
        return Ok(trust);
    }
    let _ = std::fs::remove_file(&list_file);
    let _ = std::fs::remove_file(&signature_file);
    let Some(list) = signed_list(tools, key, repo, tag, &list_part, &signature_part)? else {
        return if must_be_signed(tools.required_from, version) { Err(Failure::NoSignature) } else { Ok(Trust::Unsigned) };
    };
    let trust = judge(&list, name, want);
    if trust.is_ok() {
        let kept = crate::os_fs::rename_over(&list_part, &list_file).and_then(|()| crate::os_fs::rename_over(&signature_part, &signature_file));
        if let Err(error) = kept {
            return Err(Failure::Disk(io_words::why(&error)));
        }
    }
    let _ = std::fs::remove_file(&list_part);
    let _ = std::fs::remove_file(&signature_part);
    trust
}

/// Fetches the file of `version` of `repo` (the dmg of this Mac's processor, or on a PC the zip) into `updates/TAG/` of the folder `root`, checked against its `.sha256` and, where the build holds the release key, against the
/// release's signed list (`vouch`), and tells how it ended. It asks the network only when the file is not there whole already (and its signed list with it), and not at all when another window is fetching it. Nothing is opened,
/// mounted or installed. The window asks `fetch_trust`, which also says what the signature said; this is the same with the word of it left out, and only tests ask for it.
#[cfg(any(test, test_support))]
pub fn fetch(tools: &Tools, repo: &str, version: &str, root: &Path) -> Outcome {
    fetch_for(System::this().unwrap_or(System::Mac), tools, repo, version, root)
}

/// `fetch` for the file of `system`. The program asks for its own system's file, and only a test asks for another's, to see that a Mac with an Intel processor and
/// a Mac with Apple silicon are told apart in what they ask GitHub for, and in what they keep.
#[cfg(any(test, test_support))]
pub fn fetch_for(system: System, tools: &Tools, repo: &str, version: &str, root: &Path) -> Outcome {
    fetch_into(system, tools, repo, version, root, &mut Trust::Unchecked)
}

/// `fetch`, and what the release's signature said of the file (`Trust`): the window keeps that beside the file in the record (`learn_trust`). `Unchecked` is what a build with no key says, and
/// what a failure says.
pub fn fetch_trust(tools: &Tools, repo: &str, version: &str, root: &Path) -> (Outcome, Trust) {
    fetch_trust_for(System::this().unwrap_or(System::Mac), tools, repo, version, root)
}

/// `fetch_trust` for the file of `system` (`fetch_for` is the same without the word of the signature).
pub fn fetch_trust_for(system: System, tools: &Tools, repo: &str, version: &str, root: &Path) -> (Outcome, Trust) {
    let mut trust = Trust::Unchecked;
    let outcome = fetch_into(system, tools, repo, version, root, &mut trust);
    (outcome, trust)
}

fn fetch_into(system: System, tools: &Tools, repo: &str, version: &str, root: &Path, trust: &mut Trust) -> Outcome {
    let Some(tag) = tag_for(version) else { return Outcome::Failed(Failure::Refused) };
    let name = system.file_name(version);
    let updates = updates_dir(root);
    if let Err(error) = prepare(&updates, &[&updates.join(".lock")]) {
        return Outcome::Failed(Failure::Disk(io_words::why(&error)));
    }
    let lock = match take(&updates) {
        Ok(Some(lock)) => lock,
        Ok(None) => return Outcome::Busy,
        Err(error) => return Outcome::Failed(Failure::Disk(io_words::why(&error))),
    };
    let dir = updates.join(&tag);
    let (dmg, sum_file) = (dir.join(&name), dir.join(format!("{name}.sha256")));
    let (part, sum_part) = (dir.join(format!("{name}.part")), dir.join(format!("{name}.sha256.part")));
    let files = [
        dmg.as_path(),
        &sum_file,
        &part,
        &sum_part,
        &dir.join(LIST_NAME),
        &dir.join(SIGNATURE_NAME),
        &dir.join(format!("{LIST_NAME}.part")),
        &dir.join(format!("{SIGNATURE_NAME}.part")),
    ];
    if let Err(error) = prepare(&dir, &files) {
        return Outcome::Failed(Failure::Disk(io_words::why(&error)));
    }
    // A cut after the last byte, including between the two renames, can
    // leave a complete part. Only the cached signed pair can finish it offline.
    if dmg.symlink_metadata().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        && let Some(key) = tools.key
        && usable(&part, tools.most_bytes)
        && let Some(list) = holds(key, &dir.join(LIST_NAME), &dir.join(SIGNATURE_NAME))
        && let Ok(have) = sum_of(&part)
        && judge(&list, &name, &have).is_ok()
    {
        if sum_in(&sum_file, &name).as_ref() != Some(&have) {
            let line = format!("{have}  {name}\n");
            if let Err(error) = crate::atomic_file::write(&sum_file, line.as_bytes(), crate::atomic_file::Mode::Usual) {
                return Outcome::Failed(Failure::Disk(io_words::why(&error)));
            }
        }
        if let Err(error) = crate::os_fs::rename_over(&part, &dmg) {
            return Outcome::Failed(Failure::Disk(io_words::why(&error)));
        }
        let _ = std::fs::remove_file(&sum_part);
        *trust = Trust::Signed;
        tidy(&updates, Some(&tag));
        return Outcome::Whole(dmg);
    }
    // Whole already, by an earlier try: its sum is looked at again (the disk may have changed it), and nothing is asked of the network (but for the signed list of the release, when this build holds a key and the
    // folder does not hold the pair that vouched for the file).
    if let Ok(meta) = dmg.symlink_metadata() {
        if let Err(failure) = check_asset(&meta, tools.most_bytes) {
            let _ = std::fs::remove_file(&dmg);
            let _ = std::fs::remove_file(&sum_file);
            return Outcome::Failed(failure);
        }
        let right = sum_in(&sum_file, &name).zip(sum_of(&dmg).ok());
        if let Some((want, have)) = right
            && want == have
        {
            match vouch(tools, repo, version, &tag, &name, &want, &dir) {
                Ok(vouched) => {
                    *trust = vouched;
                    tidy(&updates, Some(&tag));
                    drop(lock);
                    return Outcome::Had(dmg);
                }
                // A file that the signed list does not stand behind is not kept, whatever its sum says. A failure of the road is: the file is as good as it was, and the next day asks again.
                Err(failure @ (Failure::Signature | Failure::NotListed | Failure::NotTheSigned | Failure::NoSignature)) => {
                    let _ = std::fs::remove_file(&dmg);
                    let _ = std::fs::remove_file(&sum_file);
                    return Outcome::Failed(failure);
                }
                Err(failure) => return Outcome::Failed(failure),
            }
        }
        let _ = std::fs::remove_file(&dmg);
        let _ = std::fs::remove_file(&sum_file);
    }
    // Whatever ends badly takes the half-made files away: a `.part` is trusted only by the check that makes it whole.
    let fail = |failure: Failure| {
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_file(&sum_part);
        Outcome::Failed(failure)
    };

    // The sum first: it is a line, and a release that has none is not worth the dmg. It is never resumed.
    if let Err(failure) = get(tools, &file_url(tools.origin, repo, &tag, &format!("{name}.sha256")), &sum_part, Piece::Small, MOST_SUM_BYTES) {
        return fail(failure);
    }
    let Some(want) = sum_in(&sum_part, &name) else { return fail(Failure::BadSum) };
    // The signed list second, for the same reason: a release whose list does not stand behind the sum is not worth the dmg either.
    let vouched = match vouch(tools, repo, version, &tag, &name, &want, &dir) {
        Ok(vouched) => vouched,
        Err(failure) => return fail(failure),
    };
    // The file, from where a killed download stopped when it left a `.part`, and from where a try that stopped on the road left it (`get`).
    if let Err(failure) = get(tools, &file_url(tools.origin, repo, &tag, &name), &part, Piece::File, tools.most_bytes) {
        return fail(failure);
    }
    let meta = match part.symlink_metadata() {
        Ok(meta) => meta,
        Err(error) => return fail(Failure::Disk(io_words::why(&error))),
    };
    if let Err(failure) = check_asset(&meta, tools.most_bytes) {
        return fail(failure);
    }
    match sum_of(&part) {
        Ok(have) if have == want => {}
        Ok(_) => return fail(Failure::Sum),
        Err(why) => return fail(Failure::Unchecked(why)),
    }
    // Whole: the sum takes its name first, then the file, so that a file with its real name always has the sum that it was checked against.
    if let Err(error) = crate::os_fs::rename_over(&sum_part, &sum_file) {
        return fail(Failure::Disk(io_words::why(&error)));
    }
    if let Err(error) = crate::os_fs::rename_over(&part, &dmg) {
        let _ = std::fs::remove_file(&sum_file);
        return fail(Failure::Disk(io_words::why(&error)));
    }
    *trust = vouched;
    tidy(&updates, Some(&tag));
    drop(lock);
    Outcome::Whole(dmg)
}

/// What a download that ended does to the record: a file that is whole is kept as the tag it is, and forgets an earlier failure; one that ended badly is kept
/// as the tag, the time and the words (no path: the person's folder is not in a file that is read back); a window that was told `Busy` changes nothing.
#[cfg(any(test, test_support))]
pub fn learn(record: Record, tag: &str, outcome: &Outcome, now: u64) -> Record {
    learn_trust(record, tag, outcome, Trust::Unchecked, now)
}

/// `learn`, with what the signature said of a file that is whole (`fetch_trust`): kept as a word beside its tag, so that the page says it without asking the network again. A file that is not whole has none.
pub fn learn_trust(mut record: Record, tag: &str, outcome: &Outcome, trust: Trust, now: u64) -> Record {
    match outcome {
        Outcome::Whole(_) | Outcome::Had(_) => {
            record.downloaded = tag.to_string();
            record.download_trust = trust.word().to_string();
            record.download_failed.clear();
            record.download_failed_at = 0;
            record.download_words.clear();
        }
        Outcome::Failed(failure) => {
            // Keep the bytes for rechecking, but revoke this tag's previous handoff.
            if record.downloaded == tag {
                record.downloaded.clear();
                record.download_trust.clear();
            }
            record.download_failed = tag.to_string();
            record.download_failed_at = now;
            record.download_words = failure.words();
        }
        Outcome::Busy => {}
    }
    record
}

/// The version to fetch now, when one is wanted: the newest that the record names and that is newer than the one that runs, not whole in `root` already, and not
/// a version whose last try ended badly less than a day ago (the next day asks again).
pub fn due(record: &Record, installed: &str, root: &Path, now: u64) -> Option<String> {
    let newest = record.newer_than(installed)?;
    let tag = tag_for(newest)?;
    if record.download_failed != tag && record.downloaded == tag && whole_file(root, newest).is_some() {
        return None;
    }
    let lately = now.checked_sub(record.download_failed_at).is_some_and(|age| age < DAY);
    if record.download_failed == tag && record.download_failed_at != 0 && lately {
        return None;
    }
    Some(newest.to_string())
}

/// What is said of the download of the newest version: one state at a time, in the words of the About page, the list and the card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    /// Nothing is said: none is wanted (the switch is off, nothing is newer) or none was made.
    #[default]
    Nothing,
    /// It is wanted and waits, because an agent of the window is at work.
    Waiting,
    /// `curl` is at it.
    Going,
    /// The file is whole and its sum is right: it stands at this path.
    Whole(PathBuf),
    /// It ended badly: the sentence (`Failure::words`).
    Failed(String),
}

impl Standing {
    /// The one word that the list and the card say on Cursio's row; none where nothing is to be said.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            Standing::Nothing => None,
            Standing::Waiting => Some(tr!("waiting to download")),
            Standing::Going => Some(tr!("downloading")),
            Standing::Whole(_) => Some(tr!("downloaded")),
            Standing::Failed(_) => Some(tr!("download failed")),
        }
    }

    /// What the row of Cursio on the Updates page says under its name, and the card says after its own sentence, of a download that goes, is whole or failed: ONE text for both, in the words of the window
    /// (`version` is the newest, `trust` what the signature said of a file that is whole). None where there is nothing to say, and for a download that waits (the page says that in its own place).
    pub fn said(&self, trust: Trust, version: &str) -> Option<String> {
        match self {
            Standing::Nothing | Standing::Waiting => None,
            Standing::Going => Some(tr_f!("Downloading {version}", version = version)),
            Standing::Whole(_) => self.sentence_with(trust),
            Standing::Failed(words) => Some(words_shown(words)),
        }
    }

    /// The line that the About row says under the versions; none where nothing is to be said. No full stop, as the lines of the page have none.
    pub fn sentence(&self) -> Option<String> {
        match self {
            Standing::Nothing => None,
            Standing::Waiting => Some(tr!("Waiting: an agent is at work").to_string()),
            Standing::Going => Some(tr!("Downloading").to_string()),
            Standing::Whole(_) => Some(tr!("Downloaded and checked").to_string()),
            Standing::Failed(words) => Some(words.clone()),
        }
    }

    /// `sentence`, with what the signature said of a file that is whole (`Record::download_trust`): the checks that held are all said, and a release with no signature says so in so many words.
    pub fn sentence_with(&self, trust: Trust) -> Option<String> {
        match (self, trust) {
            (Standing::Whole(_), Trust::Signed) => Some(tr!("Downloaded, checked and signed").to_string()),
            (Standing::Whole(_), Trust::Unsigned) => Some(tr!("Downloaded and checked, not signed").to_string()),
            _ => self.sentence(),
        }
    }

    /// The file, when it is whole.
    pub fn file(&self) -> Option<&Path> {
        match self {
            Standing::Whole(path) => Some(path),
            _ => None,
        }
    }
}

/// What the record and the folder `root` say of the newest version: whole when the record names its tag and the file is there, failed when the record names
/// its tag and the words of the failure, otherwise nothing (a download that is going or waits is the window's own to say).
pub fn standing(record: &Record, installed: &str, root: &Path) -> Standing {
    let Some(newest) = record.newer_than(installed) else { return Standing::Nothing };
    let Some(tag) = tag_for(newest) else { return Standing::Nothing };
    if record.download_failed != tag
        && record.downloaded == tag
        && let Some(path) = whole_file(root, newest)
    {
        return Standing::Whole(path);
    }
    if record.download_failed == tag && !record.download_words.is_empty() {
        return Standing::Failed(record.download_words.clone());
    }
    Standing::Nothing
}

/// Takes away everything that the downloads left in `root`'s `updates`, unless a window is fetching now (the lock is held by a process that is there): the
/// look was turned off, or the version that runs is the newest, so no file of it is of any use.
pub fn clear(root: &Path) {
    let updates = updates_dir(root);
    if !plain_dir(&updates) || prepare(&updates, &[&updates.join(".lock")]).is_err() {
        return;
    }
    let Ok(Some(_lock)) = take(&updates) else {
        return;
    };
    tidy(&updates, None);
    // The copy that was made ready to be put in place is of no use either, and the folders that an image was opened at are empty (a folder with an image still on it cannot be removed, and is left); what
    // the install keeps for a way back, and the note of a start that did not come up, stay.
    let install = updates.join(INSTALL_DIR);
    if !plain_dir(&install) {
        return;
    }
    let _ = std::fs::remove_dir_all(install.join("stage"));
    if let Ok(entries) = std::fs::read_dir(&install) {
        for entry in entries.flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with("mount-")) {
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}
