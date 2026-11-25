//! The group `Running` of the Sessions panel (design41, build272): where it stands, what its rows say, what a press does, that a session which a pane of
//! this window holds is no row of it, when it reads, and the six cases of what an agent's reader says (nothing, one, many, an error, slow, not there).
//! The window is the real one (`panel`), at the three widths of the panel: 180 points (the least a person makes it), 244 (where it opens) and 420. What the sources say is `sessions::running_tests` and `persistent_tests`; here the
//! reading is planted (`Found`), made from the files of a home that the test made (`homes_for_test`), or said by a stand-in reader that answers after a time
//! of the test's own clock (`stand`): never the files of whoever runs the test, and never a real agent or program.

use super::super::running_group::stand::{self, Stand};
use super::super::running_group::{COMMAND_EVERY, Found, RUNNING_FOR, since_words, unreadable_words};
use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::sessions::{Doing, Homes, Known, Product, Reading, Running};
use crate::workspace::popover_kit::{drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The widths the group is looked at in: the least the panel is made (`FILES_LEAST`), the width it opens at (`SESSIONS_WIDTH`) and a wide one. The chip of what
/// an agent does stands only where the title keeps its room, which is from about 300 points; below, the dot at the tile and the tip say it.
const WIDTHS: [f32; 3] = [180.0, 244.0, 420.0];

/// A session of `product` that runs in `folder` and began `began` seconds ago, as the pid file of an agent says.
fn running(product: Product, id: &str, title: &str, folder: &str, began: u64) -> Running {
    let now = sessions::wall_now();
    Running {
        product,
        id: id.into(),
        folder: PathBuf::from(folder),
        title: title.into(),
        since: Some(now - Duration::from_secs(began)),
        at: now,
        known: Known::Pid,
        file: None,
        doing: None,
    }
}

/// The same session with what its agent's own list says it is doing.
fn doing(mut running: Running, doing: Doing) -> Running {
    running.doing = Some(doing);
    running
}

/// What the sources are said to have found for the project of the panel, believed for the next `RUNNING_FOR`.
fn plant(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<Running>) {
    plant_aged(cx, view, list, Duration::ZERO);
}

/// The same, as it was read `age` ago (so that the next frame reads again when `age` is `RUNNING_FOR` or more).
fn plant_aged(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<Running>, age: Duration) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let at = Instant::now().checked_sub(age).unwrap_or_else(Instant::now);
            let now = sessions::wall_now();
            let words = list.iter().map(|one| since_words(now, one.since)).collect();
            ws.files.card.running.found = Some(Found { root: PathBuf::from(ROOT), all: false, list, words, at });
            cx.notify();
        })
    });
}

/// What the harness tells of the group (`running_describe`): nothing when it is not there.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).running_describe(Path::new(ROOT), &mut out, cx);
        out
    })
}

/// Whether a question to a reader is out, and since when the last list was put together (None until one was).
fn reading(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (bool, Option<Duration>) {
    cx.update(|cx| {
        let group = &view.read(cx).files.card.running;
        (group.out(), group.found.as_ref().map(|found| found.at.elapsed()))
    })
}

/// The ids of what the group lists, in the order of its rows.
fn ids(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).running_ids(Path::new(ROOT), cx))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-running-group-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- the words ----------------------------------------------------------------------------------------------------------------

#[test]
fn since_is_said_a_minute_at_a_time_and_never_more_than_the_clock_allows() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let ago = |secs: u64| Some(now - Duration::from_secs(secs));
    assert_eq!(since_words(now, ago(0)), "since <1m");
    assert_eq!(since_words(now, ago(59)), "since <1m");
    assert_eq!(since_words(now, ago(60)), "since 1m");
    assert_eq!(since_words(now, ago(12 * 60 + 30)), "since 12m");
    assert_eq!(since_words(now, ago(3 * 3600 + 5)), "since 3h");
    // A session that began after the clock says it is now (the files of another machine, a clock that was set back) is not given a negative time.
    assert_eq!(since_words(now, Some(now + Duration::from_secs(500))), "since <1m");
    assert_eq!(since_words(now, None), "since <1m");
}

// ---- the place ----------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_panel_with_nothing_running_has_no_group_no_word_over_the_earlier_ones_and_no_zero(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let (_guard, handle, view) = panel(cx, width, vec![past("run-none-1", "Fix the loader", 60)]);
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-").is_empty(), "no group at {width}: {:?}", drawn(cx, handle, "sessions-running-"));
        assert!(drawn(cx, handle, "sessions-earlier-head").is_empty(), "the earlier ones have no word over them while no group stands over it");
        assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the list is what it was");
        assert_eq!(says(cx, &view), "", "nothing is said of a group that is not there");
        // A reading that found nothing is no group either: there is never a `Running 0`.
        plant(cx, &view, Vec::new());
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-").is_empty(), "a reading with nothing in it draws nothing at {width}");
        assert_eq!(says(cx, &view), "");
    }
}

// ---- what a pane holds --------------------------------------------------------------------------------------------------------

// ---- the press ----------------------------------------------------------------------------------------------------------------

// ---- the reading --------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_group_is_read_again_every_five_seconds_while_the_panel_is_open_and_not_at_all_while_it_is_closed(cx: &mut TestAppContext) {
    let dir = folder("rhythm");
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let _homes = sessions::homes_for_test(homes);
    let (_guard, handle, view) = panel(cx, 420.0, Vec::new());
    // The reading that the opening of the panel asks for is made and over before anything is put in its place (one that is out would end over it).
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
    let (out, age) = reading(cx, &view);
    assert!(!out && age.is_some(), "the first reading was made and none is out: {out} {age:?}");
    assert!(cx.update(|cx| view.read(cx).files.card.running.watching.is_some()), "the loop that reads every five seconds runs while the panel is open");
    let follow = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |ws, cx| ws.card_follow(cx)));
    let stale = RUNNING_FOR + Duration::from_secs(1);
    // Open, and what was read is a moment old: a frame (which follows the folder) makes no new reading and what was read is believed.
    plant(cx, &view, vec![running(Product::Claude, "run-gone", "Was running", ROOT, 60)]);
    follow(cx);
    let (out, _) = reading(cx, &view);
    assert!(!out, "what was read a moment ago is not read again by a frame");
    assert_eq!(ids(cx, &view), ["run-gone"], "a reading that is not five seconds old is believed");
    // The loop's tick asks although what was read is only a moment old (the clock of the test's executor is the one that moves five seconds): it
    // reads, finds nothing running, and the group is gone with no word of it left.
    cx.executor().advance_clock(stale);
    cx.run_until_parked();
    assert!(ids(cx, &view).is_empty(), "the tick made a reading, and it found nothing running");
    let (out, age) = reading(cx, &view);
    assert!(!out && age.is_some_and(|age| age < RUNNING_FOR), "a new reading was made and none is out: {out} {age:?}");
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-").is_empty());
    // Open, and what was read is older than five seconds: the next frame reads again, whatever the loop does.
    plant_aged(cx, &view, vec![running(Product::Claude, "run-gone", "Was running", ROOT, 60)], stale);
    follow(cx);
    let (out, _) = reading(cx, &view);
    assert!(out, "a frame after more than five seconds starts a reading");
    cx.run_until_parked();
    assert!(ids(cx, &view).is_empty(), "the reading that was due found nothing running");
    // What was read is not believed for ever: a reading older than the time that three readings take is no word of what runs.
    plant_aged(cx, &view, vec![running(Product::Claude, "run-old", "Long ago", ROOT, 60)], stale * 3);
    assert!(ids(cx, &view).is_empty(), "a reading of more than fifteen seconds ago says nothing of what runs now");
    // The frame that the planting asked for found that reading old and started a new one: let it end before the panel is shut, or it would end over
    // what is put in the place of the old one below (a reading that is out when the panel is shut is allowed to end; no new one is made).
    cx.run_until_parked();
    let (out, _) = reading(cx, &view);
    assert!(!out, "the reading that an old one called for is over");
    // Closed: nothing is read, however many frames are drawn and however old the last reading is, the group says nothing (and so the earlier ones are what
    // they were), and the loop ends at its next tick.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.sessions.open = false;
            cx.notify();
        })
    });
    plant_aged(cx, &view, vec![running(Product::Claude, "run-kept", "Kept as it was", ROOT, 60)], stale * 3);
    for _ in 0..3 {
        follow(cx);
        cx.executor().advance_clock(stale);
        cx.run_until_parked();
    }
    let (out, age) = reading(cx, &view);
    assert!(!out && age.is_some_and(|age| age >= stale * 3), "a panel that is shut reads nothing: {out} {age:?}");
    assert!(ids(cx, &view).is_empty(), "and tells nothing of what it read when it was open");
    assert!(cx.update(|cx| view.read(cx).files.card.running.watching.is_none()), "and its loop has ended with the panel");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the words that were added in build272 -------------------------------------------------------------------------------------

#[test]
fn the_one_line_for_the_lists_that_could_not_be_read_names_each_agent_once() {
    assert_eq!(unreadable_words(&["Cursor Agent"]), "What runs in Cursor Agent could not be read.");
    assert_eq!(unreadable_words(&["Codex", "Cursor Agent"]), "What runs in Codex and Cursor Agent could not be read.");
    assert_eq!(unreadable_words(&["Claude Code", "Codex", "omp"]), "What runs in Claude Code, Codex and omp could not be read.");
}

// ---- the six cases of a reader ------------------------------------------------------------------------------------------------
//
// Each reader of an agent is a stand-in here (`stand`): it says what the test tells it, after the time the test tells it of the clock of the test's own
// executor, and counts the questions it was put. Nothing of the machine that runs the test is read, and no agent or program is started.

/// The panel has opened, the questions that it put were answered (they are put out of the way of the window, so a frame only puts them) and what they
/// said is drawn.
fn heard(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
}

/// A stand-in that says `answer` at once.
fn quick(answer: Reading) -> Stand {
    Stand::new(Duration::ZERO, answer)
}

fn said(list: Vec<Running>) -> Reading {
    Reading::Said(list)
}

fn follow(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.card_follow(cx)));
}

#[gpui_kit::test]
fn case_empty_every_reader_says_nothing_runs_and_the_panel_has_no_group_no_word_and_no_zero(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let (claude, codex, cursor) = (quick(said(Vec::new())), quick(said(Vec::new())), quick(said(Vec::new())));
        let _readers = stand::install(vec![
            (Product::Claude, sessions::Way::Files, claude.clone()),
            (Product::Codex, sessions::Way::Files, codex.clone()),
            (Product::Cursor, sessions::Way::Command, cursor.clone()),
        ]);
        let (_guard, handle, view) = panel(cx, width, vec![past("run-empty-1", "Fix the loader", 60)]);
        heard(cx, handle);
        // The readers of files are asked at the opening and again at each tick of the loop, and the program that lists is asked once and then at most once a
        // minute (the exact counts of a window's questions are `a_program_that_only_lists_is_asked_once_a_minute_while_the_files_are_read_every_tick`'s).
        assert!(claude.questions() >= 1 && codex.questions() >= 1, "the readers of files were asked when the panel opened ({width})");
        assert_eq!(cursor.questions(), 1, "the program that lists was asked once when the panel opened ({width})");
        assert!(drawn(cx, handle, "sessions-running-").is_empty(), "no group at {width}: {:?}", drawn(cx, handle, "sessions-running-"));
        assert!(drawn(cx, handle, "sessions-earlier-head").is_empty(), "the earlier ones have no word over them while no group stands over it");
        assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the list is what it was");
        assert_eq!(says(cx, &view), "");
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn a_program_that_only_lists_is_asked_once_a_minute_while_the_files_are_read_every_tick(cx: &mut TestAppContext) {
    let (claude, cursor) = (quick(said(Vec::new())), quick(said(Vec::new())));
    let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, claude.clone()), (Product::Cursor, sessions::Way::Command, cursor.clone())]);
    let (_guard, handle, view) = panel(cx, 420.0, Vec::new());
    heard(cx, handle);
    assert_eq!((claude.questions(), cursor.questions()), (1, 1));
    // Three ticks of the loop: the files are read at each, the program is left alone.
    for tick in 1..=3 {
        cx.executor().advance_clock(RUNNING_FOR);
        cx.run_until_parked();
        assert_eq!((claude.questions(), cursor.questions()), (1 + tick, 1), "tick {tick}");
    }
    // A minute after it answered, it is asked at the next tick, and no more often.
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            let listed = ws.files.card.running.lists.by.get_mut(&Product::Cursor).expect("it was asked");
            let (at, _, _) = listed.said.as_mut().expect("it said");
            *at = Instant::now().checked_sub(COMMAND_EVERY + Duration::from_secs(1)).expect("the machine has been up for a minute");
        })
    });
    cx.executor().advance_clock(RUNNING_FOR);
    cx.run_until_parked();
    assert_eq!(cursor.questions(), 2, "a minute later it is asked again");
    cx.executor().advance_clock(RUNNING_FOR);
    cx.run_until_parked();
    assert_eq!(cursor.questions(), 2, "and not at the very next tick");
}
