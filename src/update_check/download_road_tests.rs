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
