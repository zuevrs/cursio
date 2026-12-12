//! The download of a newer Cursio (`download.rs`, `build135_updates_download` t2 and t6): each rule with a test. What runs is a stand-in for `curl` that
//! stands for GitHub and its asset host (a script of the test's own, staged by `testkit::stage`, that writes down how it was asked in `calls`); the sum is made
//! by the program itself since a PC has no `shasum` (build238, item 1), and no test in this file starts the real `curl`, reaches a network or reads the
//! environment (`loopback_tests` starts the real one, against a server of its own on this computer's address). The file is the three bytes `abc`, whose
//! SHA-256 is a number that everybody knows, so no sum in here is made by the code under test.

use super::download::{self, Failure, Outcome, allowed, dmg_name, file_url, intel_dmg_name, read_sum, tag_for, updates_dir, whole_file};
// `System` is named by `Net::fetch_as`, which the tests of the two processors of a Mac and the test of a PC's own file call.
use super::download::{MOST_BYTES, System, Tools, fetch, fetch_for};
use super::*;
#[cfg(unix)]
use crate::testkit::{slack_for, stage};
#[cfg(windows)]
use crate::testkit::{slack_for, stage_windows};

const REPO: &str = "cursio-dev/cursio";
const VERSION: &str = "9.9.9";
const TAG: &str = "v9.9.9";
#[cfg(unix)]
const NAME: &str = "Cursio-9.9.9-arm64.dmg";
/// The file that a release carries for a PC (`download::zip_name`): what `fetch` asks for there.
#[cfg(windows)]
const NAME: &str = "cursio-9.9.9-windows-x64.zip";
const BODY: &[u8] = b"abc";
/// The SHA-256 of `abc`.
const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const NOW: u64 = 1_800_000_000;

/// A `curl` that stands for GitHub: its first answer (`--head`) is a redirect to the asset host, or what a file `head-sum` or `head-dmg` of the test's own says;
/// the file is `sum.bin` or `dmg.bin`, appended to a `.part` that is there when it is told to resume (`-C`), and what `exit-sum`, `exit-dmg` say it ends with
/// and `sleep-dmg` says it waits first. A file `only` that lists names (a line for each) says the release has those and no others: a head of any other name is the 404
/// that GitHub sends. Each start is written down: the arguments, a line for each, then `--end`.
#[cfg(unix)]
fn stand_in(dir: &Path) -> PathBuf {
    let here = dir.display();
    stage::executable(
        &dir.join("curl"),
        format!(
            r#"#!/bin/sh
here='{here}'
printf '%s\n' "$@" >> "$here/calls"
printf -- '--end\n' >> "$here/calls"
head=no; out=; resume=no; url=
while [ $# -gt 0 ]; do
  case "$1" in
    --head) head=yes ;;
    -o) shift; out="$1" ;;
    -C) shift; resume=yes ;;
    --) shift; url="$1"; break ;;
  esac
  shift
done
case "$url" in
  *.sha256*) kind=sum ;;
  *) kind=dmg ;;
esac
if [ "$head" = yes ]; then
  if [ -f "$here/only" ] && ! grep -qxF "${{url##*/}}" "$here/only"; then printf 'HTTP/2 404 \r\n\r\n'; exit 0; fi
  if [ -f "$here/head-$kind" ]; then cat "$here/head-$kind"; else
    printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "${{url##*/}}"
  fi
  exit 0
fi
if [ -f "$here/sleep-$kind" ]; then sleep "$(cat "$here/sleep-$kind")"; fi
if [ -f "$here/exit-$kind" ]; then exit "$(cat "$here/exit-$kind")"; fi
if [ "$resume" = yes ] && [ -f "$out" ]; then
  have=$(wc -c < "$out" | tr -d ' ')
  tail -c +$((have + 1)) "$here/$kind.bin" >> "$out" || exit 23
else
  cat "$here/$kind.bin" > "$out" || exit 23
fi
if [ -f "$here/unreadable-$kind" ]; then chmod 000 "$out"; fi
exit 0
"#
        ),
    )
}

/// The same `curl` for Windows: a program of the test's own, since a batch file would not be given the words of the real one whole (`=https` is a delimiter to it), built by the
/// compiler that builds the tests (`stage_windows::built`) from the text below and copied into the folder of the test, where it writes down its `calls` and reads what it serves, as
/// the script does. It does nothing for a file `unreadable-dmg`: a Windows file has no right to read that could be taken from it (`a_file_that_could_not_be_read_for_its_sum_...`).
#[cfg(windows)]
fn stand_in(dir: &Path) -> PathBuf {
    stage_windows::built(dir, "curl.exe", "update-download-curl", CURL_SOURCE).expect("a compiler to build the stand-in with")
}

/// What `stand_in` is built from: the script's own rules, in the language of the tests.
#[cfg(windows)]
const CURL_SOURCE: &str = r#"
use std::io::Write as _;
use std::path::Path;

fn main() {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = String::new();
    for word in &args {
        text.push_str(word);
        text.push('\n');
    }
    text.push_str("--end\n");
    let mut calls = std::fs::OpenOptions::new().create(true).append(true).open(here.join("calls")).unwrap();
    calls.write_all(text.as_bytes()).unwrap();
    drop(calls);
    let (mut head, mut out, mut resume, mut url) = (false, String::new(), false, String::new());
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--head" => head = true,
            "-o" => out = words.next().cloned().unwrap_or_default(),
            "-C" => {
                words.next();
                resume = true;
            }
            "--" => {
                url = words.next().cloned().unwrap_or_default();
                break;
            }
            _ => {}
        }
    }
    let name = url.rsplit('/').next().unwrap_or("").to_string();
    let kind = if url.contains(".sha256") { "sum" } else { "dmg" };
    let read = |file: String| std::fs::read_to_string(here.join(file)).ok();
    if head {
        if let Some(only) = read("only".to_string()) {
            if !only.lines().any(|line| line == name) {
                print!("HTTP/2 404 \r\n\r\n");
                return;
            }
        }
        match read(format!("head-{kind}")) {
            Some(answer) => print!("{answer}"),
            None => print!("HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/{name}\r\n\r\n"),
        }
        return;
    }
    if let Some(seconds) = read(format!("sleep-{kind}")) {
        std::thread::sleep(std::time::Duration::from_secs(seconds.trim().parse().unwrap_or(0)));
    }
    if let Some(code) = read(format!("exit-{kind}")) {
        std::process::exit(code.trim().parse().unwrap_or(1));
    }
    let served = std::fs::read(here.join(format!("{kind}.bin"))).unwrap_or_else(|_| std::process::exit(23));
    if resume && Path::new(&out).exists() {
        let have = std::fs::metadata(&out).map(|meta| meta.len() as usize).unwrap_or(0);
        let rest = served.get(have..).unwrap_or(&[]);
        let done = std::fs::OpenOptions::new().append(true).open(&out).and_then(|mut file| file.write_all(rest));
        if done.is_err() {
            std::process::exit(23);
        }
    } else if std::fs::write(&out, &served).is_err() {
        std::process::exit(23);
    }
}
"#;

/// The world of one test: a folder with the stand-in and what it serves, and the folder of Cursio's data.
struct Net {
    dir: PathBuf,
    root: PathBuf,
    curl: PathBuf,
}

impl Net {
    fn new(name: &str) -> Net {
        let dir = crate::testkit::scratch::fresh(&format!("update-download-{name}"));
        #[cfg(unix)]
        assert!(!dir.to_string_lossy().contains('\''), "the script quotes the folder in single quotes");
        let root = dir.join("data");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(dir.join("dmg.bin"), BODY).unwrap();
        std::fs::write(dir.join("sum.bin"), format!("{SUM}  {NAME}\n")).unwrap();
        let curl = stand_in(&dir);
        Net { dir, root, curl }
    }

    fn put(&self, file: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.dir.join(file), text).unwrap();
    }

    fn fetch_with(&self, most_bytes: u64) -> Outcome {
        fetch(&Tools { most_bytes, ..Tools::new(self.curl.as_os_str()) }, REPO, VERSION, &self.root)
    }

    fn fetch(&self) -> Outcome {
        self.fetch_with(MOST_BYTES)
    }

    /// The fetch of a Mac with an Intel processor or of one with Apple silicon, whichever machine the test runs on.
    fn fetch_as(&self, system: System) -> Outcome {
        fetch_for(system, &Tools::new(self.curl.as_os_str()), REPO, VERSION, &self.root)
    }

    fn tag_dir(&self) -> PathBuf {
        updates_dir(&self.root).join(TAG)
    }

    /// Each start of the stand-in, as the list of its arguments.
    fn calls(&self) -> Vec<Vec<String>> {
        let text = std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default();
        let mut runs = vec![Vec::new()];
        for line in text.lines() {
            if line == "--end" {
                runs.push(Vec::new());
            } else {
                runs.last_mut().unwrap().push(line.to_string());
            }
        }
        runs.pop();
        runs
    }

    /// The starts that asked for a file (they have `-o`) and the ones that asked for a head.
    fn gets(&self) -> Vec<Vec<String>> {
        self.calls().into_iter().filter(|run| run.iter().any(|word| word == "-o")).collect()
    }

    fn heads(&self) -> Vec<Vec<String>> {
        self.calls().into_iter().filter(|run| run.iter().any(|word| word == "--head")).collect()
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

fn last_word(run: &[String]) -> &str {
    run.last().map(String::as_str).unwrap_or("")
}

// ---- what is decided with no program ----------------------------------------------------------------------------------------------------

#[test]
fn a_version_has_a_tag_only_when_it_reads_back_as_exactly_itself() {
    assert_eq!(tag_for("0.1.0-alpha.4").as_deref(), Some("v0.1.0-alpha.4"));
    assert_eq!(tag_for("1.2.3").as_deref(), Some("v1.2.3"));
    assert_eq!(tag_for("1.2.3+build.7").as_deref(), Some("v1.2.3+build.7"));
    let long = format!("1.{}", "0".repeat(2000));
    for hostile in ["", " ", "v1.2.3", "V1.2.3", "1.2.3/../../x", "../1.2.3", "1.2.3\n", "1.2.3\nx", "1.2.3 ", " 1.2.3", "1..2", "latest", "1.2.3/x", "1.2.3?x=1", "1.2.3#x", "1.2.3\\x", long.as_str()] {
        assert_eq!(tag_for(hostile), None, "{hostile:?} is no version to put in an address and a folder");
    }
}

#[test]
fn the_names_of_the_file_and_its_places_are_the_releases_own() {
    assert_eq!(dmg_name("0.1.0-alpha.4"), "Cursio-0.1.0-alpha.4-arm64.dmg", "release.yml names it Cursio-$VERSION-arm64.dmg");
    assert_eq!(intel_dmg_name("0.1.0-alpha.4"), "Cursio-0.1.0-alpha.4-x86_64.dmg", "release.yml names it Cursio-$VERSION-x86_64.dmg when Run workflow asks for arch x86_64");
    assert_eq!(
        file_url("https://github.com", REPO, "v0.1.0-alpha.4", "Cursio-0.1.0-alpha.4-arm64.dmg"),
        "https://github.com/cursio-dev/cursio/releases/download/v0.1.0-alpha.4/Cursio-0.1.0-alpha.4-arm64.dmg"
    );
    assert_eq!(updates_dir(Path::new("/data")), Path::new("/data/updates"));
}

#[test]
fn a_redirect_is_followed_only_to_the_hosts_of_github_and_never_to_a_user_a_port_or_another_name() {
    let asset = "https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sp=r&sig=abc%2F";
    assert_eq!(allowed(asset).as_deref(), Some(asset));
    assert_eq!(allowed("https://objects.githubusercontent.com/x/y").as_deref(), Some("https://objects.githubusercontent.com/x/y"));
    assert_eq!(allowed("https://github.com/a/b/releases/download/v1/x").as_deref(), Some("https://github.com/a/b/releases/download/v1/x"));
    assert_eq!(allowed("HTTPS://GitHub.com/a/b").as_deref(), Some("https://github.com/a/b"), "a host is read in lower case");
    assert_eq!(allowed("/a/b/x").as_deref(), Some("https://github.com/a/b/x"), "a path alone is a path on github.com");
    for foreign in [
        "https://evil.example.org/x",
        "https://github.com.evil.example.org/x",
        "https://evilgithub.com/x",
        "https://github.com@evil.example.org/x",
        "https://evil.example.org/@github.com/x",
        "https://evil.example.org\\@github.com/x",
        "https://user:pass@github.com/x",
        "https://github.com:8443/x",
        "https://github.com",
        "https://github.com?x=/y",
        "http://github.com/x",
        "ftp://github.com/x",
        "//evil.example.org/x",
        "//github.com/x",
        "github.com/x",
        "https://github.com/a b",
        "https://github.com/a\nb",
        "https://github.com/a\0b",
        "",
        "   ",
    ] {
        assert_eq!(allowed(foreign), None, "{foreign:?} is not a place to take a file from");
    }
    assert_eq!(allowed(&format!("https://github.com/{}", "a".repeat(5000))), None, "an address of thousands of characters is none");
    // The signed address of GitHub's file host is a thousand and some hundred characters (a token and a signature in its query): it is a place.
    let signed = format!("https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sp=r&jwt={}", "e".repeat(1800));
    assert_eq!(allowed(&signed).as_deref(), Some(signed.as_str()), "a real address of the file host is long, and is taken as it is");
}

#[test]
fn the_sum_is_the_first_line_of_the_release_checksum_for_this_file_and_nothing_else() {
    assert_eq!(read_sum(&format!("{SUM}  {NAME}\n"), NAME).as_deref(), Some(SUM));
    assert_eq!(read_sum(&format!("{}  {NAME}\n", SUM.to_ascii_uppercase()), NAME).as_deref(), Some(SUM), "given in lower case");
    assert_eq!(read_sum(&format!("{SUM} *{NAME}\n"), NAME).as_deref(), Some(SUM), "shasum's binary mode puts a star before the name");
    assert_eq!(read_sum(&format!("{SUM}\n"), NAME).as_deref(), Some(SUM), "a line with a sum alone is the sum of the file asked for");
    assert_eq!(read_sum(&format!("{SUM}  Other-arm64.dmg\n"), NAME), None, "the sum of another file is not this file's");
    assert_eq!(read_sum(&format!("{SUM}  {NAME} and more\n"), NAME), None);
    assert_eq!(read_sum(&format!("{}  {NAME}\n", &SUM[..63]), NAME), None, "63 digits");
    assert_eq!(read_sum(&format!("{}0  {NAME}\n", SUM), NAME), None, "65 digits");
    assert_eq!(read_sum(&format!("{}g  {NAME}\n", &SUM[..63]), NAME), None, "a letter that is no hex digit");
    for none in ["", "\n", "   \n", "<html>404</html>", "Not Found"] {
        assert_eq!(read_sum(none, NAME), None, "{none:?}");
    }
}

#[test]
fn the_sentences_that_cursio_words_itself_fit_one_line_of_the_about_page() {
    // b904: the row of the newer version has about 40 letters of room beside its buttons at 700 points (42 in the font of the window tests, which
    // draws every letter 0.6 em wide), and `golden_update_failed_700` drew the sentence of a bad checksum on two lines, `... and was` and `removed`
    // alone under it. The three that carry the system's own words are as long as those are, and are not counted.
    for failure in [Failure::Refused, Failure::Gone, Failure::Foreign, Failure::BadSum, Failure::Sum, Failure::TooBig, Failure::Short] {
        let words = failure.words();
        assert!(words.chars().count() <= 38, "{words:?} is {} letters, and the row has room for about 40", words.chars().count());
    }
}

#[test]
fn each_failure_is_one_sentence_with_no_full_stop_and_the_checksum_one_says_it_was_removed() {
    // MENDED to the new fact (b904): the sentences that Cursio words itself were up to 75 letters, and the row of the About page has room for about
    // 40, so a failed download made the row two lines (`the_sentences_that_cursio_words_itself_fit_one_line_of_the_about_page`).
    assert_eq!(Failure::Sum.words(), "Bad checksum, so the file was removed");
    assert_eq!(Failure::Gone.words(), format!("No download for this {}", if cfg!(windows) { "PC" } else { "Mac" }));
    assert_eq!(Failure::Net("the connection was lost".into()).words(), "The download did not finish: the connection was lost");
    assert_eq!(Failure::Disk("the disk is full".into()).words(), "The download could not be saved: the disk is full");
    for failure in [
        Failure::Refused,
        Failure::Gone,
        Failure::Foreign,
        Failure::BadSum,
        Failure::Sum,
        Failure::TooBig,
        Failure::Short,
        Failure::Net("no answer in time (direct)".into()),
        Failure::Disk("permission was denied".into()),
        Failure::Unchecked("the file could not be read".into()),
        Failure::Signature,
        Failure::NotListed,
        Failure::NotTheSigned,
        Failure::NoSignature,
    ] {
        let words = failure.words();
        assert!(words.chars().next().is_some_and(char::is_uppercase), "{words:?} begins a sentence");
        assert!(!words.ends_with('.') && !words.contains("os error") && !words.contains('\n'), "{words:?}");
    }
}

#[test]
fn a_version_is_due_when_it_is_newer_not_whole_and_not_tried_badly_today() {
    let root = crate::testkit::scratch::fresh("update-download-due");
    let record = Record { answered: NOW, newest: VERSION.into(), ..Record::default() };
    assert_eq!(download::due(&record, "0.1.0-alpha.3", &root, NOW).as_deref(), Some(VERSION), "newer, nothing downloaded");
    assert_eq!(download::due(&record, VERSION, &root, NOW), None, "the version that runs is not downloaded");
    assert_eq!(download::due(&record, "10.0.0", &root, NOW), None, "an older one is not either");
    assert_eq!(download::due(&Record::default(), "0.1.0-alpha.3", &root, NOW), None, "nothing is known");
    // Whole: the record says so and the file is there.
    let whole = Record { downloaded: TAG.into(), ..record.clone() };
    assert_eq!(download::due(&whole, "0.1.0-alpha.3", &root, NOW).as_deref(), Some(VERSION), "the record says it is whole and the file is gone: it is due again");
    let dir = updates_dir(&root).join(TAG);
    std::fs::create_dir_all(&dir).unwrap();
    // The file of this system: the dmg of a Mac, the zip of a PC.
    let file = download::asset_name(VERSION);
    std::fs::write(dir.join(&file), BODY).unwrap();
    assert_eq!(download::due(&whole, "0.1.0-alpha.3", &root, NOW), None);
    assert_eq!(whole_file(&root, VERSION), Some(dir.join(file)));
    // A try that ended badly: not again before the next day, for that tag only.
    let failed = |tag: &str, at: u64| Record { download_failed: tag.into(), download_failed_at: at, ..record.clone() };
    assert_eq!(download::due(&failed(TAG, NOW - 100), "0.1.0-alpha.3", &crate::testkit::scratch::fresh("update-download-due2"), NOW), None, "tried badly a moment ago");
    assert_eq!(download::due(&failed(TAG, NOW - DAY + 1), "0.1.0-alpha.3", &root, NOW), None, "a second short of the day");
    assert_eq!(download::due(&failed(TAG, NOW - DAY), "0.1.0-alpha.3", &crate::testkit::scratch::fresh("update-download-due3"), NOW).as_deref(), Some(VERSION), "the next day asks again");
    assert_eq!(download::due(&failed("v9.9.8", NOW - 100), "0.1.0-alpha.3", &crate::testkit::scratch::fresh("update-download-due4"), NOW).as_deref(), Some(VERSION), "another tag's failure is not this one's");
    assert_eq!(download::due(&failed(TAG, NOW + 5000), "0.1.0-alpha.3", &crate::testkit::scratch::fresh("update-download-due5"), NOW).as_deref(), Some(VERSION), "a clock that was put back holds nothing");
}

#[test]
fn what_a_download_leaves_in_the_record_is_the_tag_the_time_and_the_words_and_no_path() {
    let record = Record { answered: NOW, newest: VERSION.into(), download_failed: TAG.into(), download_failed_at: NOW - 5, download_words: "x".into(), ..Record::default() };
    let whole = download::learn(record.clone(), TAG, &Outcome::Whole(PathBuf::from("/Users/someone/Library/Application Support/Cursio/updates/v9.9.9/x.dmg")), NOW);
    assert_eq!((whole.downloaded.as_str(), whole.download_failed.as_str(), whole.download_failed_at, whole.download_words.as_str()), (TAG, "", 0, ""));
    let json = serde_json::to_string(&whole).unwrap();
    assert!(!json.contains("someone") && !json.contains("/Users"), "no path of the person's is in the file: {json}");
    let had = download::learn(record.clone(), TAG, &Outcome::Had(PathBuf::from("/p")), NOW);
    assert_eq!(had.downloaded, TAG);
    let bad = download::learn(Record::default(), TAG, &Outcome::Failed(Failure::Sum), NOW);
    assert_eq!((bad.downloaded.as_str(), bad.download_failed.as_str(), bad.download_failed_at, bad.download_words.as_str()), ("", TAG, NOW, "Bad checksum, so the file was removed"));
    assert_eq!(download::learn(record.clone(), TAG, &Outcome::Busy, NOW), record, "another window is at it: nothing changes");
}

#[test]
fn the_words_of_a_failed_download_are_read_back_as_one_clean_line() {
    let dir = crate::testkit::scratch::fresh("update-download-record");
    let path = dir.join("update.json");
    let dirty = format!("The download\n did \u{7} not{}", "x".repeat(500));
    Record { download_words: dirty, ..Record::default() }.save(&path);
    let back = Record::load(&path);
    assert!(!back.download_words.chars().any(char::is_control), "no control character is drawn");
    assert!(back.download_words.chars().count() <= 200, "and the line is cut: {}", back.download_words.chars().count());
}

// ---- what is run, on a stand-in for curl ------------------------------------------------------------------------------------------------

#[test]
fn a_download_comes_whole_under_its_name_with_its_sum_and_the_folder_keeps_it_alone() {
    let net = Net::new("happy");
    // What an earlier download and a stray file left in the folder: the newest download is the only one kept.
    let old = updates_dir(&net.root).join("v9.9.8");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("Cursio-9.9.8-arm64.dmg"), b"old").unwrap();
    std::fs::write(updates_dir(&net.root).join("stray.txt"), b"x").unwrap();
    let outcome = net.fetch();
    let dmg = net.tag_dir().join(NAME);
    assert_eq!(outcome, Outcome::Whole(dmg.clone()));
    assert_eq!(std::fs::read(&dmg).unwrap(), BODY);
    assert_eq!(std::fs::read_to_string(net.tag_dir().join(format!("{NAME}.sha256"))).unwrap(), format!("{SUM}  {NAME}\n"), "its sum is kept beside it");
    assert_eq!(names(&net.tag_dir()), [NAME.to_string(), format!("{NAME}.sha256")], "no `.part` is left");
    assert_eq!(names(&updates_dir(&net.root)), [TAG.to_string()], "the older download, the stray file and the lock are gone");
    assert_eq!(whole_file(&net.root, VERSION), Some(dmg));
    // The sum, then the file: each is a head and then a get.
    let calls = net.calls();
    assert_eq!((calls.len(), net.heads().len(), net.gets().len()), (4, 2, 2), "two heads and two gets, and nothing else is started");
    let urls: Vec<&str> = calls.iter().map(|run| last_word(run)).collect();
    assert_eq!(
        urls,
        [
            format!("https://github.com/cursio-dev/cursio/releases/download/{TAG}/{NAME}.sha256").as_str(),
            format!("https://release-assets.githubusercontent.com/asset/{NAME}.sha256").as_str(),
            format!("https://github.com/cursio-dev/cursio/releases/download/{TAG}/{NAME}").as_str(),
            format!("https://release-assets.githubusercontent.com/asset/{NAME}").as_str(),
        ]
    );
}

#[test]
fn curl_is_told_https_only_nothing_followed_the_size_capped_and_nothing_about_us() {
    let net = Net::new("words");
    assert!(matches!(net.fetch(), Outcome::Whole(_)));
    let part = net.tag_dir().join(format!("{NAME}.part")).display().to_string();
    let sum_part = net.tag_dir().join(format!("{NAME}.sha256.part")).display().to_string();
    // MENDED to the new fact: the words of every request of the updater (`transport::words`): fifteen seconds to connect for each (the head had ten and the gets twenty), forty-five in all for a head and a sum, and for
    // the big file no time of its own but a stall (less than a kilobyte a second for thirty seconds) in place of the thirty minutes it had.
    let head = |url: String| -> Vec<String> {
        ["-q", "--silent", "--head", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "0", "--connect-timeout", "15", "--max-time", "45", "--user-agent", "Cursio", "--"]
            .into_iter()
            .map(String::from)
            .chain([url])
            .collect()
    };
    let get = |timing: &[&str], cap: &str, to: &str, url: String| -> Vec<String> {
        let mut words: Vec<String> = ["-q", "--silent", "--fail", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "0", "--connect-timeout", "15"].into_iter().map(String::from).collect();
        words.extend(timing.iter().map(|word| word.to_string()));
        words.extend(["--max-filesize", cap, "--user-agent", "Cursio", "-o", to, "--"].into_iter().map(String::from));
        words.push(url);
        words
    };
    assert_eq!(
        net.calls(),
        [
            head(format!("https://github.com/cursio-dev/cursio/releases/download/{TAG}/{NAME}.sha256")),
            get(&["--max-time", "45"], "4096", &sum_part, format!("https://release-assets.githubusercontent.com/asset/{NAME}.sha256")),
            head(format!("https://github.com/cursio-dev/cursio/releases/download/{TAG}/{NAME}")),
            get(&["--speed-limit", "1024", "--speed-time", "30"], "400000000", &part, format!("https://release-assets.githubusercontent.com/asset/{NAME}")),
        ],
        "word for word; the cap is 400 MB and nothing is resumed when there is nothing to go on from"
    );
    let every_word: Vec<String> = net.calls().concat();
    for run in net.calls() {
        assert_eq!(run.first().map(String::as_str), Some("-q"), "the person's .curlrc is turned off by the first word");
    }
    for forbidden in ["-L", "--location", "-b", "--cookie", "-c", "--cookie-jar", "-H", "--header", "-u", "--user", "-e", "--referer", "-A", "--netrc", "-K", "--config"] {
        assert!(!every_word.iter().any(|word| word == forbidden), "no {forbidden} is told to curl");
    }
    assert!(!every_word.concat().contains(env!("CARGO_PKG_VERSION")), "no version of this app is in a request");
}

#[test]
fn a_file_whose_sum_is_not_the_checksums_is_removed_with_its_half_made_files_and_says_so() {
    let net = Net::new("wrong-sum");
    net.put("dmg.bin", b"abd");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Sum));
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "no file of the download is left, whole or half");
    assert_eq!(whole_file(&net.root, VERSION), None);
    // The next day asks again, and now the file is right.
    net.put("dmg.bin", BODY);
    assert!(matches!(net.fetch(), Outcome::Whole(_)));
}

#[test]
fn a_file_that_came_to_nothing_or_is_short_ends_in_one_state_with_words() {
    let net = Net::new("short");
    net.put("dmg.bin", b"");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Short), "nothing came");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
    net.put("dmg.bin", b"ab");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Sum), "two bytes of three: its sum is not the checksum's");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
}

#[test]
fn a_file_over_the_cap_is_refused_by_curl_and_again_by_its_size() {
    let net = Net::new("cap");
    net.put("exit-dmg", "63");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::TooBig), "curl says the file is bigger than it was told");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
    std::fs::remove_file(net.dir.join("exit-dmg")).unwrap();
    // curl that lets it through (a size it was not told): the three bytes against a cap of two.
    assert_eq!(net.fetch_with(2), Outcome::Failed(Failure::TooBig), "what came is looked at again");
    assert!(net.gets().last().unwrap().windows(2).any(|pair| pair == ["--max-filesize", "2"]), "the cap is the one that was given");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
}

#[test]
fn a_release_with_no_file_is_gone_and_a_missing_checksum_asks_nothing_of_the_big_file() {
    let net = Net::new("gone");
    net.put("head-sum", "HTTP/2 404 \r\nserver: GitHub.com\r\n\r\n");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Gone));
    assert_eq!(net.calls().len(), 1, "one head, and nothing else: the dmg was not asked for");
    std::fs::remove_file(net.dir.join("head-sum")).unwrap();
    net.put("head-dmg", "HTTP/2 404 \r\n\r\n");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Gone), "a checksum and no file");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "the checksum that came is not kept");
}

// Stays on Unix: the names of the two files that a release carries for the two processors of a Mac (a PC has the one zip, and its own test follows).
#[cfg(unix)]
#[test]
fn each_mac_asks_for_its_own_dmg_alone_and_keeps_it_under_its_own_name() {
    let intel = intel_dmg_name(VERSION);
    for (system, name, other) in [(System::Mac, NAME.to_string(), intel.clone()), (System::MacIntel, intel.clone(), NAME.to_string())] {
        let net = Net::new(&format!("cpu-{}", name.rsplit('-').next().unwrap()));
        net.put("sum.bin", format!("{SUM}  {name}\n"));
        let dmg = net.tag_dir().join(&name);
        assert_eq!(net.fetch_as(system), Outcome::Whole(dmg.clone()), "{system:?}");
        assert_eq!(std::fs::read(&dmg).unwrap(), BODY);
        assert_eq!(names(&net.tag_dir()), [name.clone(), format!("{name}.sha256")], "{system:?} keeps its own file and its sum and nothing of the other CPU's");
        // The sum, then the file, each a head and a get: every address names this Mac's file or its sum, and none names the other's.
        let urls: Vec<String> = net.calls().iter().map(|run| last_word(run).to_string()).collect();
        assert_eq!(urls.len(), 4, "{system:?}: {urls:?}");
        for url in &urls {
            let file = url.rsplit('/').next().unwrap();
            assert!(file == name || file == format!("{name}.sha256"), "{system:?} asked for {url}");
            assert!(!url.contains(&other), "{system:?} asked for a file of the other CPU: {url}");
        }
    }
}

/// A PC asks for its own zip and the sum of it and for no other file, and keeps the zip under its own name: what a Mac is held to in `each_mac_asks_for_its_own_dmg_alone_...`,
/// for the one file that a release carries for Windows.
#[cfg(windows)]
#[test]
fn a_pc_asks_for_its_own_zip_alone_and_keeps_it_under_its_own_name() {
    let zip = download::zip_name(VERSION);
    assert_eq!(zip, NAME, "the file of a PC is the one that the other tests of this file serve");
    let net = Net::new("pc-zip");
    let file = net.tag_dir().join(&zip);
    assert_eq!(net.fetch_as(System::Windows), Outcome::Whole(file.clone()));
    assert_eq!(std::fs::read(&file).unwrap(), BODY);
    assert_eq!(names(&net.tag_dir()), [zip.clone(), format!("{zip}.sha256")], "a PC keeps its own file and its sum and nothing of a Mac's");
    // The sum, then the file, each a head and a get: every address names the zip or its sum, and none names a dmg.
    let urls: Vec<String> = net.calls().iter().map(|run| last_word(run).to_string()).collect();
    assert_eq!(urls.len(), 4, "{urls:?}");
    for url in &urls {
        let asked = url.rsplit('/').next().unwrap();
        assert!(asked == zip || asked == format!("{zip}.sha256"), "a PC asked for {url}");
        assert!(!url.contains(".dmg"), "a PC asked for the file of a Mac: {url}");
    }
}

// Stays on Unix: the dmg of the other processor of a Mac, which a PC has none of.
#[cfg(unix)]
#[test]
fn the_dmg_of_the_other_cpu_that_the_folder_holds_is_never_taken_for_this_macs_own() {
    // A whole dmg with its sum that the folder of the other kind of Mac left (the person's home folder moved to a new Mac): it is the other's file, so this Mac asks for its own.
    let intel = intel_dmg_name(VERSION);
    for (system, own, other) in [(System::MacIntel, intel.clone(), NAME.to_string()), (System::Mac, NAME.to_string(), intel.clone())] {
        let net = Net::new(&format!("left-{}", own.rsplit('-').next().unwrap()));
        std::fs::create_dir_all(net.tag_dir()).unwrap();
        std::fs::write(net.tag_dir().join(&other), BODY).unwrap();
        std::fs::write(net.tag_dir().join(format!("{other}.sha256")), format!("{SUM}  {other}\n")).unwrap();
        net.put("sum.bin", format!("{SUM}  {own}\n"));
        let got = net.fetch_as(system);
        assert_eq!(got, Outcome::Whole(net.tag_dir().join(&own)), "{system:?} must take its own file and not the one that it found: {got:?}");
        assert_eq!(net.gets().len(), 2, "{system:?} asked the network for its sum and its file");
    }
}

// Stays on Unix: the Intel dmg that a release may not carry, which is the other processor of a Mac and no file of a PC.
#[cfg(unix)]
#[test]
fn a_release_with_no_intel_dmg_gives_a_mac_with_an_intel_processor_nothing_and_says_so_as_it_does_for_any_missing_file() {
    let net = Net::new("no-intel");
    let intel = intel_dmg_name(VERSION);
    // The release of every alpha so far: the arm64 dmg and its sum, and for any other name GitHub says 404.
    net.put("only", format!("{NAME}\n{NAME}.sha256\n"));
    assert_eq!(net.fetch_as(System::MacIntel), Outcome::Failed(Failure::Gone));
    let calls = net.calls();
    assert_eq!(calls.len(), 1, "one head, for the sum of the Intel file: the arm64 file is not asked for in its place");
    assert_eq!(last_word(&calls[0]), format!("https://github.com/cursio-dev/cursio/releases/download/{TAG}/{intel}.sha256"));
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "nothing is kept");
    // The words are those of a missing file for a Mac: no sentence is made for a CPU, and the one that there is fits the About page's row (38 letters).
    let words = download::learn(Record::default(), TAG, &Outcome::Failed(Failure::Gone), NOW).download_words;
    assert_eq!((words.as_str(), System::MacIntel.computer()), ("No download for this Mac", "Mac"));
    // The same release gives a Mac with Apple silicon its own file.
    net.put("sum.bin", format!("{SUM}  {NAME}\n"));
    assert_eq!(net.fetch_as(System::Mac), Outcome::Whole(net.tag_dir().join(NAME)));
    // A release that has the Intel file alone has nothing for a Mac with Apple silicon, which says the same.
    let net = Net::new("no-arm64");
    net.put("only", format!("{intel}\n{intel}.sha256\n"));
    assert_eq!(net.fetch_as(System::Mac), Outcome::Failed(Failure::Gone));
    assert_eq!(net.calls().len(), 1);
    assert!(last_word(&net.calls()[0]).ends_with(&format!("/{NAME}.sha256")), "only the sum of its own file was asked for");
}

#[test]
fn a_checksum_that_is_not_a_sum_of_this_file_stops_the_download_before_the_file() {
    let net = Net::new("bad-sum");
    let other = format!("{SUM}  Other-arm64.dmg\n");
    let junk = format!("{}\n", "z".repeat(64));
    for text in ["not a sum\n", "", other.as_str(), "<html>moved</html>", junk.as_str()] {
        let _ = std::fs::remove_file(net.dir.join("calls"));
        net.put("sum.bin", text);
        assert_eq!(net.fetch(), Outcome::Failed(Failure::BadSum), "{text:?}");
        assert_eq!(net.gets().len(), 1, "only the checksum was fetched");
        assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
    }
    let _ = std::fs::remove_file(net.dir.join("calls"));
    net.put("sum.bin", "x".repeat(10_000));
    assert_eq!(net.fetch(), Outcome::Failed(Failure::BadSum), "a checksum that is not the size of a line");
}

#[test]
fn a_redirect_to_a_host_that_is_not_github_is_not_followed_and_the_host_is_never_asked() {
    let net = Net::new("foreign");
    let foreign = "HTTP/2 302 \r\nlocation: https://evil.example.org/asset/x\r\n\r\n";
    net.put("head-sum", foreign);
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Foreign));
    assert_eq!(net.calls().len(), 1, "the head of GitHub's page and nothing else");
    assert!(!net.calls().concat().iter().any(|word| word.contains("evil")), "no request names the other host");
    std::fs::remove_file(net.dir.join("head-sum")).unwrap();
    let _ = std::fs::remove_file(net.dir.join("calls"));
    net.put("head-dmg", "HTTP/2 302 \r\nlocation: https://github.com.evil.example.org/asset/x\r\n\r\n");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Foreign), "the file's own redirect too");
    assert!(!net.calls().concat().iter().any(|word| word.contains("evil")));
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
}

#[test]
fn a_redirect_with_no_place_and_an_answer_that_is_neither_are_trouble_with_words() {
    let net = Net::new("trouble");
    net.put("head-sum", "HTTP/2 302 \r\n\r\n");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Net("GitHub sent it on without saying where".into())));
    net.put("head-sum", "HTTP/2 503 \r\n\r\n");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Net("GitHub answered 503".into())));
    net.put("head-sum", "");
    // MENDED to the new fact: a head that says nothing a head says is an answer that could not be read (the word was `GitHub did not answer`, which was not what had happened).
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Net("the answer from GitHub could not be read".into())));
    // A page that answers itself (no redirect) is taken from where it is.
    net.put("head-sum", "HTTP/2 200 \r\n\r\n");
    assert!(matches!(net.fetch(), Outcome::Whole(_)));
}

#[test]
fn a_link_that_drops_and_a_program_that_is_not_there_end_in_words_and_leave_no_part() {
    let net = Net::new("drops");
    net.put("exit-dmg", "56");
    // MENDED to the new fact: a failure of the road says which way the request went (`direct`: this test's own run reads no proxy), and the word for a time that ran out is `no answer in time`.
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Net("the connection was lost (direct)".into())));
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "the `.part` and the checksum are removed");
    net.put("exit-dmg", "28");
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Net("no answer in time (direct)".into())));
    std::fs::remove_file(net.dir.join("exit-dmg")).unwrap();
    // No curl at all.
    let missing = fetch(&Tools::new(std::ffi::OsStr::new("/nonexistent/curl")), REPO, VERSION, &net.root);
    assert_eq!(missing, Outcome::Failed(Failure::Net("curl was not found".into())));
}

#[test]
fn a_version_that_is_no_safe_name_is_refused_and_nothing_is_started() {
    let net = Net::new("refused");
    let long = format!("1.{}", "0".repeat(1000));
    for hostile in ["0.1.0/../../x", "0.1.0\nx", "0.1.0 x", "../x", "v0.1.0", "", long.as_str(), "1.2.3/x"] {
        let outcome = fetch(&Tools::new(net.curl.as_os_str()), REPO, hostile, &net.root);
        assert_eq!(outcome, Outcome::Failed(Failure::Refused), "{hostile:?}");
    }
    assert!(net.calls().is_empty(), "no program was started for any of them");
    assert!(!updates_dir(&net.root).exists(), "and no folder was made");
}

#[test]
fn a_disk_that_cannot_take_the_file_says_why_in_the_systems_words() {
    let net = Net::new("disk");
    // `updates` is a file: no folder can be made in it.
    std::fs::write(updates_dir(&net.root), b"in the way").unwrap();
    let Outcome::Failed(Failure::Disk(why)) = net.fetch() else { panic!("a folder in a file") };
    assert!(!why.is_empty() && !why.contains("os error") && why.chars().next().is_some_and(char::is_lowercase), "{why:?}");
    assert!(net.calls().is_empty(), "nothing was asked of the network when there was nowhere to put it");
}

// Stays on Unix: the folder is made to take no file by its mode bits (0o500), and a Windows folder has none.
#[cfg(unix)]
#[test]
fn a_folder_that_takes_no_file_ends_in_the_disk_sentence_and_no_half_file() {
    use std::os::unix::fs::PermissionsExt as _;
    let net = Net::new("read-only");
    std::fs::create_dir_all(net.tag_dir()).unwrap();
    std::fs::set_permissions(net.tag_dir(), std::fs::Permissions::from_mode(0o500)).unwrap();
    let outcome = net.fetch();
    std::fs::set_permissions(net.tag_dir(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(outcome, Outcome::Failed(Failure::Disk("the file could not be written".into())));
    assert_eq!(outcome_words(&outcome), "The download could not be saved: the file could not be written");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new());
}

#[cfg(unix)]
fn outcome_words(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Failed(failure) => failure.words(),
        other => format!("{other:?}"),
    }
}

// Mended to the new fact (build238, item 1): the sum is made by the program, so there is no `shasum` that could be missing (this test said `a_missing_shasum_...`
// and pointed the fetch at `/nonexistent/shasum`). What stays true, and is said here: a file that could not be checked is not kept. The stand-in leaves the file
// it wrote with no permission to read it, which is what `sum_of` cannot work with.
// Stays on Unix: the stand-in takes the right to read away from the file it wrote (`chmod 000`), and a Windows file has no read bit to take.
#[cfg(unix)]
#[test]
fn a_file_that_could_not_be_read_for_its_sum_is_removed_and_says_it_was_not_checked() {
    let net = Net::new("unreadable");
    net.put("unreadable-dmg", "");
    let outcome = net.fetch();
    let Outcome::Failed(Failure::Unchecked(why)) = &outcome else { panic!("a file that cannot be read has no sum: {outcome:?}") };
    assert!(!why.is_empty() && !why.contains("os error"), "{why:?}");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "a file that was not checked is not kept");
}

#[test]
fn a_part_that_a_killed_download_left_is_resumed_once_and_checked_as_a_whole_file_is() {
    let net = Net::new("resume");
    std::fs::create_dir_all(net.tag_dir()).unwrap();
    std::fs::write(net.tag_dir().join(format!("{NAME}.part")), b"a").unwrap();
    assert!(matches!(net.fetch(), Outcome::Whole(_)));
    assert_eq!(std::fs::read(net.tag_dir().join(NAME)).unwrap(), BODY, "the rest was put after what was there, and the sum is the right one");
    let gets = net.gets();
    assert_eq!(gets.len(), 2, "the checksum and the file: no second try");
    assert!(!gets[0].windows(2).any(|pair| pair == ["-C", "-"]), "the checksum is never resumed");
    assert_eq!(gets[1].windows(2).filter(|pair| *pair == ["-C", "-"]).count(), 1, "the file goes on from where it stopped, once");
}

#[test]
fn a_part_that_is_not_what_the_release_serves_is_never_trusted_and_is_not_resumed_again() {
    let net = Net::new("garbage-part");
    std::fs::create_dir_all(net.tag_dir()).unwrap();
    std::fs::write(net.tag_dir().join(format!("{NAME}.part")), b"zzz").unwrap();
    assert_eq!(net.fetch(), Outcome::Failed(Failure::Sum), "three bytes that are not the file's: the sum is wrong");
    assert_eq!(names(&net.tag_dir()), Vec::<String>::new(), "the `.part` is removed");
    let _ = std::fs::remove_file(net.dir.join("calls"));
    assert!(matches!(net.fetch(), Outcome::Whole(_)), "the next try starts from nothing");
    assert!(net.gets().iter().all(|run| !run.windows(2).any(|pair| pair == ["-C", "-"])), "and goes on from nothing: there was no `.part` to resume");
}

#[test]
fn a_file_that_is_whole_already_asks_nothing_and_one_that_the_disk_changed_is_fetched_again() {
    let net = Net::new("had");
    assert!(matches!(net.fetch(), Outcome::Whole(_)));
    let _ = std::fs::remove_file(net.dir.join("calls"));
    let dmg = net.tag_dir().join(NAME);
    assert_eq!(net.fetch(), Outcome::Had(dmg.clone()), "its sum is still right");
    assert!(net.calls().is_empty(), "the network was not asked");
    std::fs::write(&dmg, b"changed").unwrap();
    assert_eq!(net.fetch(), Outcome::Whole(dmg.clone()), "the file is not the one that was checked: fetched again");
    assert_eq!(std::fs::read(&dmg).unwrap(), BODY);
    assert_eq!(net.gets().len(), 2);
}

#[test]
fn two_windows_at_once_make_one_download_and_the_second_is_told_busy() {
    let net = Net::new("two-windows");
    net.put("sleep-dmg", "3");
    let deadline = std::time::Instant::now() + slack_for(Duration::from_secs(30));
    let net_ref = &net;
    std::thread::scope(|scope| {
        let first = scope.spawn(move || net_ref.fetch());
        // The first has started the file (the stand-in writes its start down before it sleeps).
        while net.gets().len() < 2 {
            assert!(std::time::Instant::now() < deadline, "the first window never reached the file");
            std::thread::sleep(Duration::from_millis(20));
        }
        let before = net.calls().len();
        assert_eq!(net.fetch(), Outcome::Busy, "the lock is held by this very process, which is alive");
        assert_eq!(net.calls().len(), before, "the second window asked nothing");
        assert!(matches!(first.join().unwrap(), Outcome::Whole(_)));
    });
    assert_eq!(net.gets().len(), 2, "one checksum and one file for both windows");
    assert!(!updates_dir(&net.root).join(".lock").exists(), "the lock is let go");
    // And when it is over the next one is not told busy.
    assert!(matches!(net.fetch(), Outcome::Had(_)));
}

#[test]
fn a_lock_that_a_dead_process_or_an_old_day_left_is_let_go_of_and_a_lock_of_a_live_one_is_not() {
    let net = Net::new("lock");
    let updates = updates_dir(&net.root);
    std::fs::create_dir_all(&updates).unwrap();
    // A number that no process has (the largest a pid can be on this system is far below it).
    std::fs::write(updates.join(".lock"), "2147483000\n").unwrap();
    assert!(matches!(net.fetch(), Outcome::Whole(_)), "the process that made it is gone: the lock is a leftover");
    // A lock with no number that was just made is held; a lock that says nothing and is old is not (it is made old by the clock of the file).
    std::fs::write(updates.join(".lock"), "").unwrap();
    assert_eq!(net.fetch(), Outcome::Busy, "a window has just made it and not written it yet");
    std::fs::write(updates.join(".lock"), format!("{}\n", std::process::id())).unwrap();
    assert_eq!(net.fetch(), Outcome::Busy, "this process is alive and the file is new");
}
