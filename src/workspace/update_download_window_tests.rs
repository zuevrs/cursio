//! The download of a newer Cursio as the window runs it (`update_download.rs`, `build135_updates_download` t2, t3 and t6): it starts when a look has found a newer
//! version and `download_updates` is on, waits as the check does while an agent is at work, ends in a file that is whole and checked or in ONE quiet state with
//! words, never touches the rows of the notice (the card does not come again), and says each step to the shell. The windows are GPUI's test platform; `curl` is a
//! stand-in for GitHub and its asset host (a script of the test's own that writes a line to `calls` each time it starts), the sum is made by the program itself, the
//! repository and the files are given to the window, so nothing here reads the environment, reaches a network or touches the person's data folder.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::update_now_window_tests::{REPO, at_work, cursio_row, folder, press, rows, runs, start, start_downloading};
#[cfg(unix)]
use super::update_notice::{Action, Newer};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::update_check::download::Standing;
#[cfg(unix)]
use crate::update_check::{self, Record};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::cell::RefCell;
#[cfg(unix)]
use std::rc::Rc;

#[cfg(unix)]
pub(super) const NEWEST: &str = "0.1.0-alpha.4";
#[cfg(unix)]
pub(super) const TAG: &str = "v0.1.0-alpha.4";
#[cfg(unix)]
pub(super) const NAME: &str = "Cursio-0.1.0-alpha.4-arm64.dmg";
#[cfg(unix)]
pub(super) const BODY: &[u8] = b"abc";
/// The SHA-256 of `abc`: nothing in here is made by the code under test.
#[cfg(unix)]
const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// GitHub and its asset host, as one `curl`: the head of `releases/latest` names the tag; the head of a file is a redirect to the asset host; a file is `abc` or its
/// sum (`sum.bin`, `dmg.bin`), or ends in the code that `exit-sum` or `exit-dmg` says. Each start writes a line of its arguments to `calls`.
#[cfg(unix)]
pub(super) fn world(dir: &Path) -> PathBuf {
    std::fs::write(dir.join("dmg.bin"), BODY).unwrap();
    std::fs::write(dir.join("sum.bin"), format!("{SUM}  {NAME}\n")).unwrap();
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
  */releases/latest) printf 'HTTP/2 302 \r\nlocation: https://github.com/{REPO}/releases/tag/{TAG}\r\n\r\n'; exit 0 ;;
  *.sha256) kind=sum ;;
  *) kind=dmg ;;
esac
if [ "$head" = yes ]; then
  printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "${{url##*/}}"
  exit 0
fi
if [ -f "$here/exit-$kind" ]; then exit "$(cat "$here/exit-$kind")"; fi
cat "$here/$kind.bin" > "$out" || exit 23
"#
        ),
    )
}

/// The starts of the stand-in that asked for a file (they have `-o`).
#[cfg(unix)]
pub(super) fn gets(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls")).map_or(0, |calls| calls.lines().filter(|line| line.contains(" -o ")).count())
}

#[cfg(unix)]
pub(super) fn the_file(dir: &Path) -> PathBuf {
    dir.join("updates").join(TAG).join(NAME)
}

/// A Mac that can take the file at all: the dmg is the build for Apple silicon.
#[cfg(unix)]
pub(super) fn may() -> bool {
    super::update_download::MAY_DOWNLOAD
}

#[cfg(unix)]
pub(super) fn standing(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Standing {
    cx.update(|cx| workspace.read(cx).update_standing())
}

/// The stands that the window told its shell, in order.
#[cfg(unix)]
pub(super) fn heard(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Standing>>> {
    let log: Rc<RefCell<Vec<Standing>>> = Rc::default();
    let said = log.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::UpdateStanding(standing) = event {
                said.borrow_mut().push(standing.clone());
            }
        })
        .detach();
    });
    log
}

/// A record that names the newer version as the last look's answer (a fresh one, so the start asks nothing), for a window that starts with it.
#[cfg(unix)]
fn knows_the_newer(dir: &Path) {
    let now = update_check::now();
    // The agents' part has its day too: with it fresh as well nothing is due, and the window only has the file to take.
    Record { answered: now, agents_answered: now, newest: NEWEST.to_string(), ..Record::default() }.save(&dir.join("update.json"));
}

/// A minute passes and what waited for it looks again.
#[cfg(unix)]
fn a_minute(cx: &mut TestAppContext) {
    super::update_now_window_tests::after(cx, update_check::WAIT);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_newer_version_that_a_press_finds_is_downloaded_checked_and_kept_and_each_step_is_told(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("whole");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let told = heard(cx, &workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0, "the day has its answer: the start asks nothing and fetches nothing");
    press(cx, &workspace);
    assert_eq!(rows(cx, &workspace), [cursio_row(NEWEST)], "the row of the notice is the one that a look without a download makes");
    assert_eq!(gets(&dir), 2, "the sum and the file, once each");
    assert_eq!(std::fs::read(the_file(&dir)).unwrap(), BODY, "the file stands under its own name");
    assert!(!dir.join("updates").join(TAG).join(format!("{NAME}.part")).exists(), "and no half of it is left");
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
    assert_eq!(*told.borrow(), [Standing::Waiting, Standing::Going, Standing::Whole(the_file(&dir))], "waiting, going, whole: each step said once, in order");
    assert_eq!(cx.update(|cx| workspace.read(cx).update_download_word()), Some("downloaded"), "the list and the card say this one word");
    let kept = Record::load(&dir.join("update.json"));
    assert_eq!((kept.downloaded.as_str(), kept.download_failed.as_str()), (TAG, ""), "the file is kept as a tag");
    let text = std::fs::read_to_string(dir.join("update.json")).unwrap();
    assert!(!text.contains(dir.to_str().unwrap()), "no path of the person's is in the file: {text}");
    // A look after the minute finds the file whole and asks the network for nothing more.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.update.pressed = ws.update.pressed.map(|at| at - 61)));
    press(cx, &workspace);
    assert_eq!(gets(&dir), 2, "the file is whole: it is not fetched again");
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_download_switch_off_a_newer_version_is_told_and_nothing_is_downloaded_until_it_is_turned_on(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("switch-off");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(rows(cx, &workspace).len(), 1, "the newer version is told");
    assert_eq!((runs(&dir), gets(&dir)), (1, 0), "the look asked once and no file was asked for");
    assert_eq!(standing(cx, &workspace), Standing::Nothing);
    assert_eq!(cx.update(|cx| workspace.read(cx).update_download_word()), None, "nothing is said on the row");
    // The switch is turned on in Settings: what is wanted starts now.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let on = Config { download_updates: Some(true), ..ws.config.clone() };
            ws.apply_config(&on, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(gets(&dir), 2);
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_look_off_nothing_is_asked_and_nothing_is_downloaded_and_what_was_downloaded_is_let_go(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("look-off");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
    let before = runs(&dir);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let off = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&off, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(standing(cx, &workspace), Standing::Nothing, "the row, the word and the file are gone with the look");
    assert!(!the_file(&dir).exists() && !dir.join("updates").join(TAG).exists(), "the folder is cleared: the look was turned off");
    assert_eq!(Record::load(&dir.join("update.json")), Record::default());
    press(cx, &workspace);
    assert_eq!(runs(&dir), before, "off asks nothing, the press too");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_keeps_the_download_waiting_and_it_goes_at_the_look_after_the_work_ends(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("waiting");
    world(&dir);
    knows_the_newer(&dir);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(at_work()));
        ws
    });
    start_downloading(cx, &workspace, &dir, Some(REPO));
    cx.run_until_parked();
    assert_eq!((runs(&dir), gets(&dir)), (0, 0), "an agent is at work: nothing is asked");
    assert_eq!(standing(cx, &workspace), Standing::Waiting);
    assert_eq!(cx.update(|cx| workspace.read(cx).update_download_word()), Some("waiting to download"));
    for _ in 0..3 {
        a_minute(cx);
        assert_eq!(gets(&dir), 0, "and none a minute later");
    }
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
    assert_eq!(gets(&dir), 0, "the work ends between two looks: nothing is asked in between");
    a_minute(cx);
    assert_eq!(gets(&dir), 2, "at the next look it is fetched");
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_work_for_ten_looks_leaves_the_download_to_the_next_start(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("giveup");
    world(&dir);
    knows_the_newer(&dir);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(at_work()));
        ws
    });
    start_downloading(cx, &workspace, &dir, Some(REPO));
    for _ in 0..update_check::MOST_WAITS + 1 {
        a_minute(cx);
    }
    assert_eq!(standing(cx, &workspace), Standing::Nothing, "it gave up and leaves no trace: no word, no failure");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None)
    });
    for _ in 0..3 {
        a_minute(cx);
    }
    assert_eq!(gets(&dir), 0);
    assert_eq!(Record::load(&dir.join("update.json")).download_failed, "", "a wait that ran out is no failure");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_download_that_did_not_match_says_so_once_in_words_and_the_next_day_asks_again(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("badsum");
    world(&dir);
    std::fs::write(dir.join("dmg.bin"), b"abd").unwrap();
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let told = heard(cx, &workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    // MENDED to the new fact (b904): the sentence of a bad checksum is short enough for one line of the About page (`Failure::words`).
    let words = "Bad checksum, so the file was removed";
    assert_eq!(standing(cx, &workspace), Standing::Failed(words.to_string()));
    assert_eq!(told.borrow().last(), Some(&Standing::Failed(words.to_string())));
    // The card says the failure as the page does under the row of Cursio: the one sentence of `Standing::said`, so that a person who looks at both reads one thing.
    let (said, card) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let rows = ws.update.rows.clone();
        (ws.update_standing().said(ws.update.download_trust(NEWEST), NEWEST), ws.update_card_detail(&rows))
    });
    let said = said.expect("a download that failed has its sentence");
    assert!(card.ends_with(&format!("{said}.")), "the card ends with what the page says: {card:?} / {said:?}");
    assert!(!card.contains(words), "and not with the record's own English: {card:?}");
    assert!(!the_file(&dir).exists() && !dir.join("updates").join(TAG).join(format!("{NAME}.part")).exists(), "nothing of it is left");
    assert_eq!(cx.update(|cx| workspace.read(cx).update_download_word()), Some("download failed"));
    let kept = Record::load(&dir.join("update.json"));
    assert_eq!((kept.download_failed.as_str(), kept.download_words.as_str()), (TAG, words));
    assert_eq!(gets(&dir), 2);
    // The same day asks nothing more of it: a look after the minute finds the failure and leaves it.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.update.pressed = ws.update.pressed.map(|at| at - 61)));
    press(cx, &workspace);
    assert_eq!(gets(&dir), 2, "a failed download is not tried again the same day");
    // A day later it is: the file is right this time.
    std::fs::write(dir.join("dmg.bin"), BODY).unwrap();
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.update.record.download_failed_at = update_check::now() - update_check::DAY - 5;
            ws.update.pressed = ws.update.pressed.map(|at| at - 61);
        })
    });
    press(cx, &workspace);
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)), "the next day asks again");
    let kept = Record::load(&dir.join("update.json"));
    assert_eq!((kept.downloaded.as_str(), kept.download_failed.as_str(), kept.download_words.as_str()), (TAG, "", ""), "and the failure is forgotten");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_card_is_not_brought_again_when_the_file_is_whole_and_the_rows_are_the_same(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("card");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    // The download is off at first: the look finds the version, the card comes, and `Later` puts it away.
    start(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    let before = rows(cx, &workspace);
    assert_eq!(before, [cursio_row(NEWEST)]);
    assert_eq!(cx.update(|cx| workspace.read(cx).update.card.len()), 1, "the card is there for a version that has not had it");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.update_later(cx)));
    assert!(cx.update(|cx| workspace.read(cx).update.card.is_empty()));
    // The download is turned on and ends: the card stays away, and the rows are the rows they were.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let on = Config { download_updates: Some(true), ..ws.config.clone() };
            ws.apply_config(&on, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)));
    assert_eq!(rows(cx, &workspace), before, "a download that ends changes no row");
    assert!(cx.update(|cx| workspace.read(cx).update.card.is_empty()), "the card does not come again when the file is whole");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_list_and_the_card_say_one_word_on_cursios_row_and_a_script_is_told_it(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("words");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    let line = cx.update(|cx| workspace.read(cx).describe_update(cx)).expect("a newer version has its line");
    assert!(line.contains("Cursio 0.1.0-alpha.3 -> 0.1.0-alpha.4 [downloaded]"), "{line}");
    let sentence = cx.update(|cx| {
        let ws = workspace.read(cx);
        let card = ws.update.rows.clone();
        (ws.update_versions_line(&card[0]), ws.update_card_detail(&card))
    });
    assert_eq!(sentence.0, "0.1.0-alpha.3 \u{2192} 0.1.0-alpha.4 \u{b7} downloaded");
    // MENDED to the new fact: after its own sentence the card says what the page says under the row of Cursio (`Standing::said`), not a lowercase fragment made into a sentence.
    assert_eq!(sentence.1, "Update opens the download page. Downloaded and checked.");
    // The file came by itself and stands whole: a card whose button runs the update in the window does not open with the sentence for a file that is still to come.
    let (whole, to_come) = cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.update.later = true;
            let row = Newer { action: Action::InWindow, ..ws.update.rows[0].clone() };
            (ws.update_card_detail(std::slice::from_ref(&row)), row.detail())
        })
    });
    assert!(!whole.starts_with(&to_come), "{whole:?} / {to_come:?}");
    assert!(whole.ends_with("Downloaded and checked."), "{whole:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_of_another_computer_downloads_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let dir = folder("computer");
    world(&dir);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("far".to_string());
        ws
    });
    start_downloading(cx, &workspace, &dir, Some(REPO));
    assert_eq!(runs(&dir), 0);
    assert_eq!(standing(cx, &workspace), Standing::Nothing);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_version_that_runs_being_the_newest_clears_what_an_earlier_look_downloaded(cx: &mut TestAppContext) {
    let dir = folder("clear");
    world(&dir);
    // An old download of a version that the person has installed since: the folder is of no use.
    let old = dir.join("updates").join("v0.1.0-alpha.2");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("Cursio-0.1.0-alpha.2-arm64.dmg"), b"x").unwrap();
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    assert!(!old.exists(), "the version that runs is the newest: nothing is kept of the older ones");
    assert_eq!(runs(&dir), 0);
}
