//! The group `Running` of the Sessions panel (design41): where it stands, what its rows say, what a press does, that a session which a pane of this
//! window holds is no row of it, and when it reads. The window is the real one (`panel`), at 300 and at 420 points. What the sources say is
//! `sessions::running_tests`; here the reading is planted (`Found`), or made from the files of a home that the test made (`homes_for_test`), never
//! from the files of whoever runs the test.

use super::super::running_group::{Found, RUNNING_FOR, running_hint, since_words};
use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::sessions::{Homes, Known, Product, Running};
use crate::workspace::popover_kit::{click_at, drawn, spots};
use gpui_kit::{Entity, TestAppContext};

/// The widths the group is looked at in: the narrowest panel a person keeps open, and a wide one.
const WIDTHS: [f32; 2] = [300.0, 420.0];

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
    }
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

/// How many readings of the files are out, and since when the last one is (None until one was made).
fn reading(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (bool, Option<Duration>) {
    cx.update(|cx| {
        let group = &view.read(cx).files.card.running;
        (group.reading.is_some(), group.found.as_ref().map(|found| found.at.elapsed()))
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

#[test]
fn the_tip_of_a_row_names_where_a_press_goes() {
    let screen = running_hint("~/work/app", "Claude Code", true);
    assert_eq!(screen, "In ~/work/app. Press to open it in Claude Code\u{2019}s own screen.");
    let thread = running_hint("~/work/app", "dsh", false);
    assert_eq!(thread, "In ~/work/app. Press to open it as a Thread.");
    assert!(!screen.contains("stop") && !thread.contains("stop"), "a press never stops a session, and the tip does not promise it");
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

#[gpui_kit::test]
fn the_group_is_the_first_one_with_its_count_at_the_heading_and_a_row_for_each(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let (_guard, handle, view) = panel(cx, width, vec![past("run-two-old", "Fix the loader", 60)]);
        plant(
            cx,
            &view,
            vec![
                running(Product::Claude, "run-a", "Refactor the parser", ROOT, 12 * 60),
                running(Product::Codex, "run-b", "Add the cache", ROOT, 90),
            ],
        );
        settle(cx, handle);
        let held = spots(cx, handle, "session");
        for name in [
            "sessions-running-group",
            "sessions-running-head",
            "sessions-running-count",
            "sessions-running-row-0",
            "sessions-running-row-1",
            "sessions-earlier-head",
            "session-earlier-0",
        ] {
            assert!(held.contains_key(name), "{name} is drawn at {width}: {:?}", held.keys().collect::<Vec<_>>());
        }
        assert!(!held.contains_key("sessions-running-row-2"), "a row for each session and no more");
        // The first group: its heading is over its rows, which are over the word of the earlier ones, which is over the first earlier row.
        let top = |name: &str| held[name][1];
        assert!(top("sessions-running-group") <= top("sessions-running-head"), "the heading is the first thing of the group at {width}");
        assert!(top("sessions-running-head") < top("sessions-running-row-0"), "the rows are under the heading at {width}");
        assert!(top("sessions-running-row-0") < top("sessions-running-row-1"), "the rows stand one under the other at {width}");
        assert!(top("sessions-running-row-1") < top("sessions-earlier-head"), "the earlier sessions come after the group at {width}");
        assert!(top("sessions-earlier-head") < top("session-earlier-0"), "and have their word over them at {width}");
        // The count stands in the heading, at its end.
        let (head, count) = (held["sessions-running-head"], held["sessions-running-count"]);
        assert!(count[0] > head[0] && count[0] + count[2] <= head[0] + head[2] + 0.5, "the count is inside the heading at {width}: {count:?} in {head:?}");
        // The row kit of the panel: a running row is as tall and as wide as an earlier one, and none is wider than the panel.
        let (row, earlier) = (held["sessions-running-row-0"], held["session-earlier-0"]);
        assert!((row[3] - earlier[3]).abs() < 0.5, "a running row is as tall as an earlier one: {} and {}", row[3], earlier[3]);
        assert!((row[2] - earlier[2]).abs() < 0.5, "and as wide: {} and {}", row[2], earlier[2]);
        assert!(row[0] + row[2] <= earlier[0] + earlier[2] + 0.5, "a running row ends where an earlier one does, inside the panel at {width}: {row:?} and {earlier:?}");
        // What the harness tells: the one that began last is the first row, and each says its agent, title, folder, since when and how it is known.
        let said = says(cx, &view);
        assert!(said.starts_with("sessions running group: 2\n"), "{said}");
        let (first, second) = (said.lines().nth(1).unwrap_or_default(), said.lines().nth(2).unwrap_or_default());
        assert_eq!(first, "sessions running row 0: Codex \"Add the cache\" in sessions-archive-on-hover, since 1m (pid)");
        assert_eq!(second, "sessions running row 1: Claude Code \"Refactor the parser\" in sessions-archive-on-hover, since 12m (pid)");
    }
}

#[gpui_kit::test]
fn a_row_has_the_folder_as_a_chip_only_where_the_title_keeps_its_room(cx: &mut TestAppContext) {
    // A short folder fits at 300 points; one of 25 letters leaves the title less than it should have there, and is left out (its place is the tip),
    // and at 420 points both fit.
    for (width, folder, chip) in [(300.0, "/tmp/app", true), (300.0, ROOT, false), (420.0, "/tmp/app", true), (420.0, ROOT, true)] {
        let (_guard, handle, view) = panel(cx, width, Vec::new());
        plant(cx, &view, vec![running(Product::Omp, "run-chip", "Refactor the parser", folder, 125)]);
        settle(cx, handle);
        let held = spots(cx, handle, "sessions-running-");
        assert_eq!(held.contains_key("sessions-running-folder-0"), chip, "the chip of {folder} at {width}: {:?}", held.keys().collect::<Vec<_>>());
        let (row, title, since) = (held["sessions-running-row-0"], held["sessions-running-title-0"], held["sessions-running-since-0"]);
        assert!(title[2] >= 95.0, "the title has room at {width} with {folder}: {title:?}");
        assert!(since[0] + since[2] <= row[0] + row[2] + 0.5, "the end of the row is inside the row at {width}: {since:?} in {row:?}");
        assert!(title[0] + title[2] <= since[0] + 0.5, "the title ends before the end of the row begins at {width}: {title:?} {since:?}");
        if chip {
            let chip = held["sessions-running-folder-0"];
            assert!(title[0] + title[2] <= chip[0] + 0.5 && chip[0] + chip[2] <= since[0] + 0.5, "the chip stands between the title and the end at {width}");
            assert!(chip[2] <= 96.5, "the chip is no wider than {} at {width}: {chip:?}", 96.0);
        }
        let said = says(cx, &view);
        assert!(said.contains("since 2m (pid)"), "125 seconds are two minutes: {said}");
    }
}

#[gpui_kit::test]
fn a_session_that_is_told_by_the_running_group_is_not_told_again_among_the_earlier_ones(cx: &mut TestAppContext) {
    let list = vec![past("run-same", "Fix the loader", 1), past("run-other", "Tune the build", 60)];
    let (_guard, handle, view) = panel(cx, 420.0, list);
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"], "both are earlier ones while nothing runs");
    // The agent is now at work in the first: the list is made again at once (the key of its cache holds what the group lists).
    plant(cx, &view, vec![running(Product::Claude, "run-same", "Fix the loader", ROOT, 20)]);
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"]);
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "it is in the group and not among the earlier ones");
    // The session that no longer runs goes back among the earlier ones.
    plant(cx, &view, Vec::new());
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-").is_empty());
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0", "session-earlier-1"]);
}

// ---- what a pane holds --------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_session_that_a_pane_of_this_window_holds_is_no_row_of_the_group(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let (_guard, handle, view) = panel(cx, width, Vec::new());
        plant(
            cx,
            &view,
            vec![
                running(Product::Claude, "run-held", "Held by a pane", ROOT, 300),
                running(Product::Codex, "run-free", "Nobody holds it", ROOT, 100),
            ],
        );
        settle(cx, handle);
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0", "sessions-running-row-1"], "both are rows while no pane holds one");
        // A pane of this window goes back to the first (the way a press on an earlier row does it: the pane knows its session).
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                let pane = ws.tabs[ws.active].focused;
                ws.files.card.resumed.push(("run-held".to_string(), pane));
                cx.notify();
            })
        });
        settle(cx, handle);
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"], "the session a pane holds is its rail's and its tab's row, not one here ({width})");
        assert_eq!(ids(cx, &view), ["run-free"]);
        let said = says(cx, &view);
        assert!(said.starts_with("sessions running group: 1\n") && said.contains("Nobody holds it") && !said.contains("Held by a pane"), "{said}");
        // Nothing is left of the group when the pane holds the last one.
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                let pane = ws.tabs[ws.active].focused;
                ws.files.card.resumed.push(("run-free".to_string(), pane));
                cx.notify();
            })
        });
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-").is_empty(), "no group when every session of it is a pane's, and no zero");
        assert!(drawn(cx, handle, "sessions-earlier-head").is_empty());
    }
}

// ---- the press ----------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_a_row_goes_back_to_the_session_as_a_press_on_an_earlier_row_does(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let here = std::env::temp_dir();
        let (_guard, handle, view) = panel(cx, width, Vec::new());
        let id = format!("run-press-{}", width as u32);
        plant(cx, &view, vec![running(Product::Claude, &id, "Fix the loader", here.to_str().unwrap(), 200)]);
        settle(cx, handle);
        let before = view.read_with(cx, |ws, _| ws.tabs.len());
        let (x, y) = crate::probe::centre("sessions-running-row-0").expect("the row is drawn");
        click_at(cx, handle, x, y);
        cx.run_until_parked();
        let (tabs, typed) = view.read_with(cx, |ws, cx| {
            let pane = ws.tabs[ws.active].focused;
            (ws.tabs.len(), ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
        });
        assert_eq!(tabs, before + 1, "a tab was opened for the session at {width}");
        let wanted = format!("{}\r", Product::Claude.resume(&id).expect("Claude Code has a way back"));
        assert_eq!(typed, wanted, "the press goes back in the agent's own screen, as the row of an earlier session does");
        // Nothing was stopped or asked of the agent that runs the session, and the tab that was opened holds it now: the group no longer lists it.
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-").is_empty(), "the pane that went back holds the session, so it is no row of the group");
        handle
            .update(cx, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    let at = ws.active;
                    ws.close_tab_at(at, window, cx);
                })
            })
            .expect("the window is open");
    }
}

// ---- the reading --------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_group_is_read_from_the_files_of_the_agents_and_leaves_out_a_folder_that_is_not_the_project(cx: &mut TestAppContext) {
    let dir = folder("files");
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let _homes = sessions::homes_for_test(homes);
    let now = sessions::wall_now();
    let rollout = |id: &str, cwd: &str, ago: u64| {
        let path = dir.join(format!("codex/sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let lines = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"cwd\":\"{cwd}\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"user_message\",\"message\":\"Work on {id}\"}}}}\n"
        );
        std::fs::write(&path, lines).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(ago)).unwrap();
    };
    rollout("cx-here", ROOT, 3);
    rollout("cx-there", "/tmp/another-project-for-the-running-group", 3);
    rollout("cx-old", ROOT, 3_600);
    let (_guard, handle, view) = panel(cx, 420.0, Vec::new());
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(ids(cx, &view), ["cx-here"], "the session that was written to a moment ago in this project, and not the old one or the other folder's");
    assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"]);
    let said = says(cx, &view);
    assert!(said.contains("Codex \"Work on cx-here\"") && said.contains("(file)"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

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

#[gpui_kit::test]
fn a_computer_far_away_has_no_group_for_what_runs_there_is_its_own_cursios_to_say(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 420.0, Vec::new());
    plant(cx, &view, vec![running(Product::Claude, "run-near", "Here", ROOT, 60)]);
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"]);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-").is_empty(), "what this computer's files say is not said of another one's panes");
    assert_eq!(says(cx, &view), "");
}
