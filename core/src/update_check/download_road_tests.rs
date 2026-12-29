//! What the download does when the road fails under it (`download.rs`, `transport.rs`): a request that failed on the road is asked twice more, a file that stopped is gone on with from where
//! its `.part` ends and a failure that is the host's own is asked once. What runs is a stand-in for `curl` that is told, by a file of its own for each start, to fail with a code, to bring one
//! byte more of the file and fail, or to go on as it should; no test starts the real `curl` or reaches a network.

use super::download::{Failure, Outcome, Tools, fetch, updates_dir};
use super::now;
use super::route::Route;
use std::path::{Path, PathBuf};

const REPO: &str = "cursio-dev/cursio";
const VERSION: &str = "9.9.9";
const TAG: &str = "v9.9.9";
const NAME: &str = "Cursio-9.9.9-arm64.dmg";
/// The SHA-256 of `abc`.
const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// A `curl` that stands for GitHub and its file host. A file `plan-KIND` (KIND is `head-sum`, `get-sum`, `head-dmg` or `get-dmg`) says what each start of that kind does, a line for each:
/// `fail N` ends with code N and brings nothing, `grow N` puts one byte more of the file after what `-o` holds and ends with code N, anything else (and a start that has no line) goes on as it
/// should. Each start is written down: the arguments, a line for each, then `--end`.
const STAND_IN: &str = r#"#!/bin/sh
here='@HERE@'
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
if [ "$head" = yes ]; then mode="head-$kind"; else mode="get-$kind"; fi
echo x >> "$here/starts-$mode"
n=$(wc -l < "$here/starts-$mode" | tr -d ' ')
step=ok
if [ -f "$here/plan-$mode" ]; then step=$(sed -n "${n}p" "$here/plan-$mode"); fi
case "$step" in
  fail*) exit "${step#fail }" ;;
  block-rename) mkdir "${out%.part}" || exit 23 ;;
  grow*)
    have=0
    if [ -f "$out" ]; then have=$(wc -c < "$out" | tr -d ' '); fi
    tail -c +$((have + 1)) "$here/$kind.bin" | head -c 1 >> "$out"
    exit "${step#grow }" ;;
esac
if [ "$head" = yes ]; then
  printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "${url##*/}"
  exit 0
fi
if [ "$resume" = yes ] && [ -f "$out" ]; then
  have=$(wc -c < "$out" | tr -d ' ')
  tail -c +$((have + 1)) "$here/$kind.bin" >> "$out" || exit 23
else
  cat "$here/$kind.bin" > "$out" || exit 23
fi
exit 0
"#;

/// The world of one test: a folder with the stand-in and what it serves, and the folder of Cursio's data.
struct Road {
    dir: PathBuf,
    root: PathBuf,
    curl: PathBuf,
}

impl Road {
    /// A road that serves the three bytes `abc` and the sum of them.
    fn new(name: &str) -> Road {
        let dir = crate::testkit::scratch::fresh(&format!("update-road-{name}"));
        assert!(!dir.to_string_lossy().contains('\''), "the script quotes the folder in single quotes");
        let root = dir.join("data");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(dir.join("dmg.bin"), b"abc").unwrap();
        std::fs::write(dir.join("sum.bin"), format!("{SUM}  {NAME}\n")).unwrap();
        let curl = crate::testkit::stage::executable(&dir.join("curl"), STAND_IN.replace("@HERE@", &dir.display().to_string()));
        Road { dir, root, curl }
    }

    /// What each start of this kind does, a line for each.
    fn plan<S: AsRef<str>>(&self, kind: &str, lines: &[S]) {
        let lines: Vec<&str> = lines.iter().map(AsRef::as_ref).collect();
        std::fs::write(self.dir.join(format!("plan-{kind}")), lines.join("\n") + "\n").unwrap();
    }

    fn fetch(&self) -> Outcome {
        fetch(&Tools::new(self.curl.as_os_str()), REPO, VERSION, &self.root)
    }

    fn tag_dir(&self) -> PathBuf {
        updates_dir(&self.root).join(TAG)
    }

    /// How many times the stand-in was started for this kind.
    fn starts(&self, kind: &str) -> usize {
        std::fs::read_to_string(self.dir.join(format!("starts-{kind}"))).map_or(0, |text| text.lines().count())
    }

    /// The words that each start of `get-dmg` was given, a list for each.
    fn gets_of_the_file(&self) -> Vec<Vec<String>> {
        let text = std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default();
        let mut runs = vec![Vec::new()];
        for line in text.lines() {
            if line == "--end" {
                runs.push(Vec::new());
            } else {
                runs.last_mut().unwrap().push(line.to_string());
            }
        }
        runs.into_iter().filter(|run| run.iter().any(|word| word == "-o") && run.last().is_some_and(|url| url.ends_with(".dmg"))).collect()
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// What a download says when the road to GitHub failed with this code, with no proxy: the sentence of `now::trouble`.
fn net(code: i32) -> Outcome {
    Outcome::Failed(Failure::Net(now::trouble(Some(code), &Route::Direct)))
}

fn resumes(run: &[String]) -> bool {
    run.windows(2).any(|pair| pair == ["-C", "-"])
}

#[test]
fn a_file_whose_road_fails_every_time_is_asked_three_times_and_says_how_it_went_and_leaves_nothing() {
    for code in [6, 7, 16, 18, 28, 35, 52, 55, 56, 92] {
        let road = Road::new(&format!("every-{code}"));
        road.plan("get-dmg", &vec![format!("fail {code}"); 5]);
        assert_eq!(road.fetch(), net(code), "exit {code}");
        assert_eq!(road.starts("get-dmg"), 3, "exit {code}: the request and two more tries");
        assert_eq!(road.starts("head-dmg"), 3, "exit {code}: each try finds the place again");
        assert_eq!(road.starts("get-sum"), 1, "the sum had come and is not asked for again");
        assert_eq!(names(&road.tag_dir()), Vec::<String>::new(), "no file of the download is left");
    }
}

#[test]
fn a_request_that_failed_on_the_road_and_then_came_is_a_download_that_is_whole() {
    let road = Road::new("then-whole");
    road.plan("head-sum", &["fail 28"]);
    road.plan("get-sum", &["fail 7", "ok"]);
    road.plan("head-dmg", &["fail 6", "ok"]);
    road.plan("get-dmg", &["fail 56", "ok"]);
    let dmg = road.tag_dir().join(NAME);
    assert_eq!(road.fetch(), Outcome::Whole(dmg.clone()));
    assert_eq!(std::fs::read(&dmg).unwrap(), b"abc");
    // The head of the sum failed once, then the sum failed once; the head of the file failed once and then its get failed once: each was asked twice, and no more.
    assert_eq!((road.starts("head-sum"), road.starts("get-sum")), (3, 2));
    assert_eq!((road.starts("head-dmg"), road.starts("get-dmg")), (3, 2));
    assert_eq!(names(&road.tag_dir()), [NAME.to_string(), format!("{NAME}.sha256")]);
}

#[test]
fn what_the_host_answered_and_a_bad_certificate_and_a_file_too_big_are_asked_once() {
    for (code, want) in [(22, net(22)), (60, net(60)), (63, Outcome::Failed(Failure::TooBig))] {
        let road = Road::new(&format!("once-{code}"));
        road.plan("get-dmg", &vec![format!("fail {code}"); 3]);
        assert_eq!(road.fetch(), want, "exit {code}");
        assert_eq!(road.starts("get-dmg"), 1, "exit {code} is the same the next time");
    }
    let road = Road::new("once-sum");
    road.plan("get-sum", &["fail 22", "ok"]);
    assert_eq!(road.fetch(), net(22));
    assert_eq!((road.starts("get-sum"), road.starts("get-dmg")), (1, 0), "the checksum that the host refused is the end of it");
}

#[test]
fn a_file_that_stopped_after_it_brought_some_is_gone_on_with_from_its_part_and_comes_whole() {
    let road = Road::new("grew-then-whole");
    road.plan("get-dmg", &["grow 28", "ok"]);
    let dmg = road.tag_dir().join(NAME);
    assert_eq!(road.fetch(), Outcome::Whole(dmg.clone()));
    assert_eq!(std::fs::read(&dmg).unwrap(), b"abc", "the rest was put after what the first try brought, and the sum is the right one");
    let gets = road.gets_of_the_file();
    assert_eq!(gets.len(), 2);
    assert!(!resumes(&gets[0]), "the first try begins from nothing: there was no `.part`");
    assert!(resumes(&gets[1]), "the second goes on from where the first stopped");
    assert_eq!(road.starts("head-dmg"), 2);
}

#[test]
fn a_file_that_stops_each_time_after_it_grew_is_gone_on_with_three_times_and_then_it_ends() {
    let road = Road::new("grows-always");
    road.plan("get-dmg", &["grow 28"; 8]);
    std::fs::write(road.dir.join("dmg.bin"), b"abcdefghij").unwrap();
    assert_eq!(road.fetch(), net(28));
    let gets = road.gets_of_the_file();
    assert_eq!(gets.len(), 1 + 3, "the first try and three that go on from where the one before stopped");
    assert_eq!(gets.iter().map(|run| resumes(run)).collect::<Vec<_>>(), [false, true, true, true]);
    assert_eq!(names(&road.tag_dir()), Vec::<String>::new(), "a download that ended badly leaves no part of the file");
}

#[test]
fn a_try_that_brought_nothing_is_not_gone_on_with_and_only_the_two_new_tries_of_any_request_are_made() {
    let road = Road::new("grows-once");
    road.plan("get-dmg", &["grow 28", "fail 28", "fail 28", "fail 28", "ok"]);
    std::fs::write(road.dir.join("dmg.bin"), b"abcdefghij").unwrap();
    assert_eq!(road.fetch(), net(28));
    let gets = road.gets_of_the_file();
    // The first brought a byte, so the second went on at once; the second and the two after it brought nothing, and a request that brings nothing is asked twice more and no further.
    assert_eq!(gets.len(), 4, "{gets:?}");
    assert_eq!(gets.iter().map(|run| resumes(run)).collect::<Vec<_>>(), [false, true, true, true]);
}

#[test]
fn a_part_that_a_killed_download_left_is_where_the_first_try_goes_on_from() {
    let road = Road::new("killed");
    std::fs::create_dir_all(road.tag_dir()).unwrap();
    std::fs::write(road.tag_dir().join(format!("{NAME}.part")), b"a").unwrap();
    road.plan("get-dmg", &["fail 28", "ok"]);
    assert_eq!(road.fetch(), Outcome::Whole(road.tag_dir().join(NAME)));
    let gets = road.gets_of_the_file();
    assert_eq!(gets.len(), 2);
    assert!(resumes(&gets[0]) && resumes(&gets[1]), "both go on from what is there: the one that brought nothing did not take it away");
}

#[test]
fn a_program_that_is_not_there_is_not_asked_again() {
    let road = Road::new("no-curl");
    let outcome = fetch(&Tools::new(std::ffi::OsStr::new("/nonexistent/curl")), REPO, VERSION, &road.root);
    assert_eq!(outcome, Outcome::Failed(Failure::Net("curl was not found".to_string())));
}

#[test]
fn a_failed_recheck_keeps_the_cache_but_only_a_successful_retry_can_hand_it_off() {
    use super::download::{self, Standing};
    use super::{DAY, Record};

    let road = Road::new("recheck");
    let installed = "1.2.0";
    let record = Record { newest: VERSION.into(), ..Record::default() };
    let first = road.fetch();
    let ready = download::learn(record, TAG, &first, 10);
    let path = download::whole_file(&road.root, VERSION).unwrap();
    assert_eq!(download::standing(&ready, installed, &road.root), Standing::Whole(path.clone()));
    let failed = download::learn(ready, TAG, &net(28), 20);
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    assert!(matches!(download::standing(&failed, installed, &road.root), Standing::Failed(_)));
    assert_eq!(download::due(&failed, installed, &road.root, 21), None);
    assert_eq!(download::due(&failed, installed, &road.root, 20 + DAY).as_deref(), Some(VERSION));
    let old = Record { downloaded: TAG.into(), ..failed.clone() };
    assert!(matches!(download::standing(&old, installed, &road.root), Standing::Failed(_)));
    assert_eq!(download::due(&old, installed, &road.root, 20 + DAY).as_deref(), Some(VERSION));
    let retry = road.fetch();
    assert_eq!(retry, Outcome::Had(path.clone()));
    let recovered = download::learn(failed, TAG, &retry, 22);
    assert_eq!(download::standing(&recovered, installed, &road.root), Standing::Whole(path));
    assert_eq!(road.starts("get-dmg"), 1);
}

#[test]
fn a_write_failure_after_resuming_leaves_the_previous_release_and_allows_a_clean_retry() {
    let road = Road::new("write-cut");
    let previous = updates_dir(&road.root).join("v2.7.1");
    std::fs::create_dir_all(&previous).unwrap();
    let kept = previous.join("asset");
    std::fs::write(&kept, b"prior").unwrap();
    std::fs::create_dir_all(road.tag_dir()).unwrap();
    std::fs::write(road.tag_dir().join(format!("{NAME}.part")), b"a").unwrap();
    road.plan("get-dmg", &["grow 23", "ok"]);
    assert!(matches!(road.fetch(), Outcome::Failed(Failure::Disk(_))));
    assert_eq!(std::fs::read(&kept).unwrap(), b"prior");
    assert!(names(&road.tag_dir()).is_empty());
    assert!(resumes(&road.gets_of_the_file()[0]));
    assert!(matches!(road.fetch(), Outcome::Whole(_)));
    assert!(!resumes(&road.gets_of_the_file()[1]));
}

#[test]
fn a_leftover_cannot_redirect_a_resume_or_cleanup_outside_the_cache() {
    let road = Road::new("linked-part");
    let other = road.dir.join("outside");
    std::fs::write(&other, b"a").unwrap();
    std::fs::create_dir_all(road.tag_dir()).unwrap();
    let part = road.tag_dir().join(format!("{NAME}.part"));
    for link in [std::os::unix::fs::symlink::<&Path, &Path>, std::fs::hard_link::<&Path, &Path>] {
        link(&other, &part).unwrap();
        assert!(matches!(road.fetch(), Outcome::Failed(Failure::Disk(_))));
        assert_eq!(std::fs::read(&other).unwrap(), b"a");
        assert_eq!(road.starts("get-sum"), 0);
        std::fs::remove_file(&part).unwrap();
    }
    assert!(matches!(road.fetch(), Outcome::Whole(_)));
}

#[test]
fn the_cached_asset_must_still_fit_the_download_limit_and_have_content() {
    for (bytes, expected) in [(b"".as_slice(), Failure::Short), (b"larger", Failure::TooBig)] {
        let road = Road::new(&format!("cached-size-{}", bytes.len()));
        std::fs::create_dir_all(road.tag_dir()).unwrap();
        let file = road.tag_dir().join(NAME);
        std::fs::write(&file, bytes).unwrap();
        let hash = super::download::sum_of(&file).unwrap();
        std::fs::write(road.tag_dir().join(format!("{NAME}.sha256")), hash).unwrap();
        let tools = Tools { most_bytes: 4, ..Tools::new(road.curl.as_os_str()) };
        assert_eq!(fetch(&tools, REPO, VERSION, &road.root), Outcome::Failed(expected));
        assert!(!file.exists());
        assert_eq!(road.starts("get-dmg"), 0);
        assert!(matches!(road.fetch(), Outcome::Whole(_)));
    }
}

#[test]
fn a_blocked_final_rename_rolls_back_the_checksum_and_preserves_install_recovery() {
    use super::download::{INSTALL_DIR, clear, take, whole_file};

    let road = Road::new("publish-cut");
    let updates = updates_dir(&road.root);
    let install = updates.join(INSTALL_DIR);
    let stage = install.join("stage");
    let backup = install.join("previous");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(&backup, b"working").unwrap();
    road.plan("get-dmg", &["block-rename", "ok"]);
    assert!(matches!(road.fetch(), Outcome::Failed(Failure::Disk(_))));
    assert_eq!(whole_file(&road.root, VERSION), None);
    assert!(!road.tag_dir().join(format!("{NAME}.sha256")).exists());
    assert!(!road.tag_dir().join(format!("{NAME}.part")).exists());
    std::fs::remove_dir(road.tag_dir().join(NAME)).unwrap();
    assert!(matches!(road.fetch(), Outcome::Whole(_)));
    let held = take(&updates).unwrap().unwrap();
    clear(&road.root);
    assert!(stage.exists() && whole_file(&road.root, VERSION).is_some());
    drop(held);
    clear(&road.root);
    assert!(!stage.exists() && whole_file(&road.root, VERSION).is_none());
    assert_eq!(std::fs::read(backup).unwrap(), b"working");
}

#[test]
fn neither_fetch_nor_clear_follows_an_updates_folder_into_another_root() {
    use super::download::{clear, whole_file};

    let road = Road::new("linked-root");
    let other = road.dir.join("separate");
    let destination = updates_dir(&other).join(TAG);
    std::fs::create_dir_all(&destination).unwrap();
    let file = destination.join(NAME);
    std::fs::write(&file, b"untouched").unwrap();
    std::os::unix::fs::symlink(updates_dir(&other), updates_dir(&road.root)).unwrap();
    assert_eq!(whole_file(&road.root, VERSION), None);
    assert!(matches!(road.fetch(), Outcome::Failed(Failure::Disk(_))));
    clear(&road.root);
    assert_eq!(std::fs::read(file).unwrap(), b"untouched");
    assert_eq!(names(&updates_dir(&other)), [TAG]);
}

#[test]
fn a_corrupt_resume_cannot_be_handed_off_and_retry_checks_each_platform_asset() {
    use super::download::{System, fetch_for};

    for system in [System::Mac, System::MacIntel, System::Windows] {
        let road = Road::new(&format!("resume-{system:?}"));
        let name = system.file_name(VERSION);
        let body = b"staged payload";
        std::fs::write(road.dir.join("dmg.bin"), body).unwrap();
        let sum = super::download::sum_of(&road.dir.join("dmg.bin")).unwrap();
        std::fs::write(road.dir.join("sum.bin"), format!("{sum}  {name}\n")).unwrap();
        std::fs::create_dir_all(road.tag_dir()).unwrap();
        let part = road.tag_dir().join(format!("{name}.part"));
        std::fs::write(&part, b"wrong").unwrap();
        let tools = Tools::new(road.curl.as_os_str());
        let fetch_asset = || fetch_for(system, &tools, REPO, VERSION, &road.root);
        assert_eq!(fetch_asset(), Outcome::Failed(Failure::Sum));
        assert!(names(&road.tag_dir()).is_empty());
        let file = road.tag_dir().join(name);
        assert_eq!(fetch_asset(), Outcome::Whole(file.clone()));
        assert_eq!(std::fs::read(&file).unwrap(), body);
        assert_eq!(fetch_asset(), Outcome::Had(file));
        assert_eq!(road.starts("get-dmg"), 2);
    }
}
