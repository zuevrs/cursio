//! The check of the program that runs as the window starts it (`update_official.rs`; what it asks and decides is `update_check/official.rs`): it is asked when the version that runs is the newest
//! one that a look found, once for the program file, never for an older version, never with the look off and never while an agent of the window is at work. The windows are GPUI's test
//! platform; `curl` is a stand-in for GitHub (a script of the test's own that writes a line to `calls` each time it starts) that serves the signed list of the fixtures, whose key is given to
//! the window for the test, so nothing here reads the environment, reaches a network or touches the person's data folder. The program that is checked is the test's own binary, whose checksum
//! is not the one that the list gives the program, so what a list that names the program comes to is `different`; what is decided for each kind of list is told in `official_tests`.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::update_notice::Notice;
#[cfg(unix)]
use super::update_now_window_tests::{INSTALLED, REPO, after, at_work, folder, runs, start, start_downloading};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::testkit::update_check::signed::fixtures::*;
#[cfg(unix)]
use crate::testkit::update_check::signed::use_key_in_this_test;
#[cfg(unix)]
use crate::update_check::{self, Record, download};
#[cfg(unix)]
use gpui_kit::TestAppContext;

/// GitHub as one `curl` that has the list and its signature of every release and nothing else: the head of a file is a redirect to the asset host (or a 404 where a file `gone-sig` or `gone-list`
/// says the release has none), a file is what `list.bin` and `sig.bin` hold (or ends in the code that `exit-sig` or `exit-list` says), and any other address has a 404 for its head. Each start
/// writes a line of its arguments to `calls`.
#[cfg(unix)]
fn world(dir: &Path, list: &str, signature: &str) {
    std::fs::write(dir.join("list.bin"), list).unwrap();
    std::fs::write(dir.join("sig.bin"), signature).unwrap();
    let here = dir.display();
    stage::executable(
        &dir.join("curl"),
        format!(
            r#"#!/bin/sh
here='{here}'
printf '%s\n' "$*" >> "$here/calls"
head=no; out=; url=
while [ $# -gt 0 ]; do
  case "$1" in
    --head) head=yes ;;
    -o) shift; out="$1" ;;
    --) shift; url="$1"; break ;;
  esac
  shift
done
case "$url" in
  *SHA256SUMS.sig*) kind=sig ;;
  *SHA256SUMS*) kind=list ;;
  *) printf 'HTTP/2 404 \r\n\r\n'; exit 0 ;;
esac
if [ "$head" = yes ]; then
  if [ -f "$here/gone-$kind" ]; then printf 'HTTP/2 404 \r\n\r\n'; exit 0; fi
  printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "${{url##*/}}"
  exit 0
fi
if [ -f "$here/exit-$kind" ]; then exit "$(cat "$here/exit-$kind")"; fi
cat "$here/$kind.bin" > "$out" || exit 23
"#
        ),
    );
}

/// The names of the files that the stand-in was asked for, one for each start, as the address ends.
#[cfg(unix)]
fn asked(dir: &Path) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    calls.lines().map(|line| line.rsplit('/').next().unwrap_or_default().to_string()).collect()
}

/// A Mac or a PC that has a program of its own to be checked at all.
#[cfg(unix)]
fn may() -> bool {
    download::System::this().is_some()
}

/// What the file of the check holds of the program's verdict.
#[cfg(unix)]
fn kept(dir: &Path) -> Record {
    Record::load(&dir.join("update.json"))
}

/// A record of a look that has just found `newest` the newest version (and the agents' part has its day too), for a window that starts with it.
#[cfg(unix)]
fn knows(dir: &Path, newest: &str) {
    let now = update_check::now();
    Record { answered: now, agents_answered: now, newest: newest.to_string(), ..Record::default() }.save(&dir.join("update.json"));
}

#[cfg(unix)]
#[test]
fn a_record_that_comes_back_from_a_look_does_not_take_the_verdict_of_the_program_back() {
    let mut notice = Notice::default();
    notice.learn(Record { official: "verified".to_string(), official_for: "0.1.0-alpha.3 100 5".to_string(), official_at: 50, ..Record::default() });
    // A look that cloned the record before the verdict was made comes back with none.
    notice.learn(Record { answered: 60, newest: "0.1.0-alpha.3".to_string(), ..Record::default() });
    assert_eq!((notice.record.official.as_str(), notice.record.official_for.as_str(), notice.record.official_at), ("verified", "0.1.0-alpha.3 100 5", 50));
    // A verdict that is later than the one the window holds is the one that stands.
    notice.learn(Record { official: "different".to_string(), official_for: "0.1.0-alpha.3 100 5".to_string(), official_at: 70, ..Record::default() });
    assert_eq!((notice.record.official.as_str(), notice.record.official_at), ("different", 70));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_program_is_checked_once_when_the_version_that_runs_is_the_newest_and_the_verdict_is_kept_for_its_file(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-once");
    world(&dir, DL_LIST, DL_LIST_SIG);
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    // The signature and the list, a head and a get for each, and nothing of the release's files: the one that runs is not downloaded to find out.
    assert_eq!(asked(&dir), ["SHA256SUMS.sig", "SHA256SUMS.sig", "SHA256SUMS", "SHA256SUMS"], "{:?}", asked(&dir));
    let record = kept(&dir);
    assert_eq!(record.official, "different", "the list names the program with the checksum of `abc`, and the program that runs is another file");
    assert!(record.official_for.starts_with(&format!("{INSTALLED} ")), "the verdict is for this version's program file: {:?}", record.official_for);
    assert!(record.official_at > 0 && !dir.join("official").exists(), "the time is kept and the folder of the check is let go of");
    // The next look, or a start of the same build, asks nothing: the verdict is for this very file.
    let before = runs(&dir);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_download_start(cx)));
    cx.run_until_parked();
    assert_eq!(runs(&dir), before, "a verdict that stands for the file is not asked for again");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_release_with_no_signature_is_told_unsigned_after_one_ask_and_nothing_more_is_asked(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-unsigned");
    world(&dir, DL_LIST, DL_LIST_SIG);
    // The release has no signature at all: the head of its signature is the 404 that GitHub sends.
    std::fs::write(dir.join("gone-sig"), "").unwrap();
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(asked(&dir), ["SHA256SUMS.sig"], "one request: the head of the signature, which is a 404");
    assert_eq!(kept(&dir).official, "unsigned");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_road_that_failed_leaves_no_verdict_and_the_next_try_waits_for_the_next_day(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-road");
    world(&dir, DL_LIST, DL_LIST_SIG);
    std::fs::write(dir.join("exit-sig"), "28").unwrap();
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    let tried = runs(&dir);
    assert!(tried >= 1, "the check was asked");
    let record = kept(&dir);
    assert_eq!(record.official, "", "a road that failed says nothing of the program");
    assert!(record.official_at > 0 && !record.official_for.is_empty(), "but it is written down that, and for which file, it was tried");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_download_start(cx)));
    cx.run_until_parked();
    assert_eq!(runs(&dir), tried, "the next look the same day asks nothing");
    // A day later the same look tries again.
    std::fs::remove_file(dir.join("exit-sig")).unwrap();
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.update.record.official_at = ws.update.record.official_at.saturating_sub(update_check::DAY + 1);
        })
    });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_download_start(cx)));
    cx.run_until_parked();
    assert!(runs(&dir) > tried, "a day later it asks again");
    assert_eq!(kept(&dir).official, "different");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_older_version_that_runs_is_not_checked_and_github_is_told_nothing_of_it(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-older");
    world(&dir, DL_LIST, DL_LIST_SIG);
    knows(&dir, "0.1.0-alpha.9");
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0, "a newer version is out: nothing is asked of the one that runs");
    assert_eq!(kept(&dir).official, "");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_build_that_holds_no_key_asks_nothing_of_the_program(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    // No key is given to this thread: the build holds none, as no test's does unless it gives one.
    let dir = folder("official-nokey");
    world(&dir, DL_LIST, DL_LIST_SIG);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0, "no key, no ask");
    assert_eq!(kept(&dir).official, "");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_with_the_look_off_asks_nothing_of_the_program(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-off");
    world(&dir, DL_LIST, DL_LIST_SIG);
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.check_updates = Some(false)));
    start_downloading(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0, "the look is off: nothing is asked");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_keeps_the_check_waiting_and_it_goes_at_the_look_after_the_work_ends(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("official-waiting");
    world(&dir, DL_LIST, DL_LIST_SIG);
    let _key = use_key_in_this_test(DL_KEY);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(at_work()));
        ws
    });
    start(cx, &workspace, &dir, Some(REPO));
    cx.run_until_parked();
    assert_eq!(runs(&dir), 0, "an agent is at work: nothing is asked");
    for _ in 0..3 {
        after(cx, update_check::WAIT);
        assert_eq!(runs(&dir), 0, "and none a minute later");
    }
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
    assert_eq!(runs(&dir), 0, "the work ends between two looks: nothing is asked in between");
    after(cx, update_check::WAIT);
    assert_eq!(asked(&dir), ["SHA256SUMS.sig", "SHA256SUMS.sig", "SHA256SUMS", "SHA256SUMS"], "at the next look it is asked");
    assert_eq!(kept(&dir).official, "different");
}
