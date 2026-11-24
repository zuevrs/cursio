//! The group `Running` of the Sessions panel (design41, build272): where it stands, what its rows say, what a press does, that a session which a pane of
//! this window holds is no row of it, when it reads, and the six cases of what an agent's reader says (nothing, one, many, an error, slow, not there).
//! The window is the real one (`panel`), at the three widths of the panel: 180 points (the least a person makes it), 244 (where it opens) and 420. What the sources say is `sessions::running_tests` and `persistent_tests`; here the
//! reading is planted (`Found`), made from the files of a home that the test made (`homes_for_test`), or said by a stand-in reader that answers after a time
//! of the test's own clock (`stand`): never the files of whoever runs the test, and never a real agent or program.

use super::super::running_group::stand::{self, Stand};
use super::super::running_group::{COMMAND_EVERY, Found, RUNNING_FOR, SLOW, running_hint, running_tip, since_words, state_ring, unreadable_words};
use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::sessions::{Doing, Homes, Known, Product, Reading, Running};
use crate::workspace::popover_kit::{click_at, drawn, spots};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The widths the group is looked at in: the least the panel is made (`FILES_LEAST`), the width it opens at (`SESSIONS_WIDTH`) and a wide one. The chip of what
/// an agent does stands only where the title keeps its room, which is from about 300 points; below, the dot at the tile and the tip say it.
const WIDTHS: [f32; 3] = [180.0, 244.0, 420.0];

/// The wall clock of this test stands where it is now, until the test ends (b2852). A row began `began` seconds before the instant that `running` read, and the group says `since` at the instant
/// that `running_describe` reads, so every second that the test spent between the two (a window waits for the one that is open before it, and a machine that builds beside the run took half a
/// minute for that) went into what the row said: `since 2m` of a row that began 90 seconds before. With the clock held, the two read the same instant and a row says what its `began` says.
fn frozen() -> sessions::WallPin {
    sessions::pin_wall_in_test(sessions::wall_now())
}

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

/// The same session as a file of the agent's was seen to be written to.
fn by_file(mut running: Running) -> Running {
    running.known = Known::File;
    running
}

/// The same session as a program that lists says it is there.
fn by_list(mut running: Running) -> Running {
    running.known = Known::Listed;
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

#[test]
fn the_tip_of_a_row_names_where_a_press_goes() {
    let screen = running_hint("~/work/app", "Claude Code", true);
    assert_eq!(screen, "In ~/work/app. Press to open it in Claude Code\u{2019}s own screen.");
    let thread = running_hint("~/work/app", "dsh", false);
    assert_eq!(thread, "In ~/work/app. Press to open it as a Thread.");
    assert!(!screen.contains("stop") && !thread.contains("stop"), "a press never stops a session, and the tip does not promise it");
}

#[test]
fn only_a_session_that_works_or_asks_for_you_has_a_dot_at_its_tile() {
    for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
        let theme = crate::theme::Theme::new(appearance);
        assert_eq!(state_ring(Some(Doing::Working), &theme), Some(theme.working()), "{appearance:?}");
        assert_eq!(state_ring(Some(Doing::Waiting), &theme), Some(theme.waiting), "{appearance:?}");
        assert_ne!(theme.working(), theme.waiting, "the two dots are two colours in {appearance:?}");
        for quiet in [None, Some(Doing::Idle), Some(Doing::Command), Some(Doing::Background), Some(Doing::Open)] {
            assert_eq!(state_ring(quiet, &theme), None, "{quiet:?} has no dot in {appearance:?}");
        }
    }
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
    let _wall = frozen();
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
    // At the width the panel opens at (244) and below, no chip leaves the title its room, and its place is the tip. A short folder fits at 300 points; one of 25
    // letters leaves the title less than it should have there, and is left out, and at 420 points both fit.
    let _wall = frozen();
    for (width, folder, chip) in
        [(180.0, "/tmp/app", false), (244.0, "/tmp/app", false), (300.0, "/tmp/app", true), (300.0, ROOT, false), (420.0, "/tmp/app", true), (420.0, ROOT, true)]
    {
        let (_guard, handle, view) = panel(cx, width, Vec::new());
        plant(cx, &view, vec![running(Product::Omp, "run-chip", "Refactor the parser", folder, 125)]);
        settle(cx, handle);
        let held = spots(cx, handle, "sessions-running-");
        assert_eq!(held.contains_key("sessions-running-folder-0"), chip, "the chip of {folder} at {width}: {:?}", held.keys().collect::<Vec<_>>());
        let (row, title, since) = (held["sessions-running-row-0"], held["sessions-running-title-0"], held["sessions-running-since-0"]);
        // At 180 points the title has what is left of the panel when the tile and the end are taken: 54 with `since 12m`, which is 62 points wide.
        assert!(title[2] >= if width < 200.0 { 50.0 } else { 95.0 }, "the title has room at {width} with {folder}: {title:?}");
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
        // Mended to the new fact of fix419: a press on a session row opens the Thread, the row of an earlier session and this one alike, with the tools that the settings give a Thread
        // that the window starts (`--tools panes`, `agents::with_chat_tools`).
        let thread = Product::Claude.resume_as_chat(&id).expect("Claude Code has a way back as a Thread");
        let wanted = format!("{}\r", crate::agents::with_chat_tools(&thread, crate::config::ChatTools::Panes));
        assert_eq!(typed, wanted, "the press goes back as a Thread, as the row of an earlier session does");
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
    // A file written to less than 30 seconds ago is a session that goes on (`sessions::LIVE`): with the clock held, the one that was written to 3 seconds before this instant stays so for
    // as long as the test waits for the window (b2852: a machine that built beside the run made it wait for half a minute and the group was empty).
    let _wall = frozen();
    let dir = folder("files");
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let _homes = sessions::homes_for_test(homes);
    let now = sessions::wall_now();
    let rollout = |id: &str, cwd: &str, ago: u64| {
        let path = dir.join(format!("codex/sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // The folder is written inside a JSON string, where a `\` of a Windows path is `\\`.
        let cwd = cwd.replace('\\', "\\\\");
        let lines = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"cwd\":\"{cwd}\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"user_message\",\"message\":\"Work on {id}\"}}}}\n"
        );
        std::fs::write(&path, lines).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(ago)).unwrap();
    };
    rollout("cx-here", ROOT, 3);
    // The other project's folder is a whole path where the test runs too (`ROOT` is: see there), or the session would be left out for naming no folder and not for naming another.
    rollout("cx-there", if cfg!(windows) { r"C:\tmp\another-project-for-the-running-group" } else { "/tmp/another-project-for-the-running-group" }, 3);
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

// ---- the words that were added in build272 -------------------------------------------------------------------------------------

#[test]
fn the_tip_says_what_the_agent_does_before_where_the_session_is() {
    let hint = running_hint("~/work/app", "Claude Code", true);
    assert_eq!(running_tip(None, hint.clone()), hint, "an agent that says nothing leaves the tip as it was");
    assert_eq!(running_tip(Some(Doing::Working), hint.clone()), format!("Working. {hint}"));
    assert_eq!(running_tip(Some(Doing::Waiting), hint.clone()), format!("Needs you. {hint}"));
    assert_eq!(running_tip(Some(Doing::Background), hint.clone()), format!("Background. {hint}"));
}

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

/// What a script is told of the rows of the group, one line each, without the count line over them.
fn row_lines(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    says(cx, view).lines().filter(|line| line.starts_with("sessions running row ")).map(str::to_string).collect()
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
fn case_one_a_single_session_is_a_group_of_one_with_the_one_fact_its_agent_says(cx: &mut TestAppContext) {
    let _wall = frozen();
    for width in WIDTHS {
        let claude = quick(said(vec![doing(running(Product::Claude, "run-one", "Refactor the parser", ROOT, 12 * 60), Doing::Working)]));
        let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, claude)]);
        let (_guard, handle, view) = panel(cx, width, vec![past("run-one-old", "Fix the loader", 60)]);
        heard(cx, handle);
        let held = spots(cx, handle, "sessions-running-");
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"], "a row for the one session at {width}");
        assert!(held.contains_key("sessions-running-head") && held.contains_key("sessions-running-count"), "{:?}", held.keys().collect::<Vec<_>>());
        let (row, title) = (held["sessions-running-row-0"], held["sessions-running-title-0"]);
        // The word of what it does is the chip where the title keeps its room, and the dot of the tile and the tip where it does not (180 and 244 points).
        let roomy = width >= 300.0;
        assert_eq!(held.contains_key("sessions-running-folder-0"), roomy, "the chip of what it does stands only where the title keeps its room, at {width}");
        assert!(title[2] >= if width < 200.0 { 50.0 } else { 95.0 }, "the title has its room at {width}: {title:?}");
        if roomy {
            let chip = held["sessions-running-folder-0"];
            assert!(chip[2] <= 96.5 && chip[0] + chip[2] <= row[0] + row[2] + 0.5, "the chip of what it does is drawn inside the row beside the title at {width}: {chip:?}");
        }
        assert!(!held.contains_key("sessions-running-unreadable") && !held.keys().any(|name| name.starts_with("sessions-running-reading-")));
        assert_eq!(
            says(cx, &view),
            "sessions running group: 1\nsessions running row 0: Claude Code \"Refactor the parser\" in sessions-archive-on-hover, working, since 12m (pid)\n"
        );
        assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the earlier ones stand under the group");
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn case_many_each_agent_says_its_own_the_newest_is_first_and_the_head_puts_the_rows_away(cx: &mut TestAppContext) {
    let _wall = frozen();
    for width in WIDTHS {
        let claude = quick(said(vec![
            doing(running(Product::Claude, "run-a", "Refactor the parser", ROOT, 12 * 60), Doing::Working),
            doing(running(Product::Claude, "run-w", "Needs a decision", ROOT, 40 * 60), Doing::Waiting),
        ]));
        let codex = quick(said(vec![by_file(running(Product::Codex, "run-c", "Add the cache", ROOT, 90))]));
        let cursor = quick(said(vec![doing(by_list(running(Product::Cursor, "c-bg", "Port the cache", ROOT, 180)), Doing::Background)]));
        let _readers = stand::install(vec![
            (Product::Claude, sessions::Way::Files, claude),
            (Product::Codex, sessions::Way::Files, codex),
            (Product::Cursor, sessions::Way::Command, cursor),
        ]);
        let (_guard, handle, view) = panel(cx, width, vec![past("run-many-old", "Fix the loader", 60)]);
        heard(cx, handle);
        assert_eq!(drawn(cx, handle, "sessions-running-row-").len(), 4, "a row for each session of the three agents at {width}");
        // The one that began last first, whichever agent says it, and each says its own fact: none for Codex's file (the folder stands there).
        assert_eq!(
            row_lines(cx, &view),
            [
                "sessions running row 0: Codex \"Add the cache\" in sessions-archive-on-hover, since 1m (file)",
                "sessions running row 1: Cursor Agent \"Port the cache\" in sessions-archive-on-hover, background, since 3m (list)",
                "sessions running row 2: Claude Code \"Refactor the parser\" in sessions-archive-on-hover, working, since 12m (pid)",
                "sessions running row 3: Claude Code \"Needs a decision\" in sessions-archive-on-hover, needs you, since 40m (pid)",
            ]
        );
        assert!(says(cx, &view).starts_with("sessions running group: 4\n"));
        // A press on the head puts the rows away and keeps the head and its count; the earlier sessions stay where they were.
        let (x, y) = crate::probe::centre("sessions-running-head").expect("the head is drawn");
        click_at(cx, handle, x, y);
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-row-").is_empty(), "the rows are put away at {width}");
        assert_eq!(drawn(cx, handle, "sessions-running-count"), ["sessions-running-count"], "the head still says how many there are");
        assert!(says(cx, &view).starts_with("sessions running group: 4 (folded)\n"), "{}", says(cx, &view));
        assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"]);
        // A reading that comes while it is put away leaves it so, and a second press brings the rows back.
        cx.executor().advance_clock(RUNNING_FOR);
        cx.run_until_parked();
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-row-").is_empty(), "the tick's reading does not unfold it");
        click_at(cx, handle, x, y);
        settle(cx, handle);
        assert_eq!(drawn(cx, handle, "sessions-running-row-").len(), 4, "the rows are back at {width}");
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn case_an_error_is_one_quiet_line_whatever_the_number_of_agents_and_the_rows_that_are_there_stand(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let claude = quick(said(vec![doing(running(Product::Claude, "run-err", "Still read", ROOT, 300), Doing::Idle)]));
        let codex = quick(Reading::Unreadable("permission denied".to_string()));
        let cursor = quick(Reading::Unreadable("it did not answer in time".to_string()));
        let _readers = stand::install(vec![
            (Product::Claude, sessions::Way::Files, claude),
            (Product::Codex, sessions::Way::Files, codex),
            (Product::Cursor, sessions::Way::Command, cursor),
        ]);
        let (_guard, handle, view) = panel(cx, width, vec![past("run-err-old", "Fix the loader", 60)]);
        heard(cx, handle);
        let held = spots(cx, handle, "sessions-running-");
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"], "the list that could be read is drawn at {width}");
        let lines: Vec<&String> = held.keys().filter(|name| name.starts_with("sessions-running-unreadable")).collect();
        assert_eq!(lines, ["sessions-running-unreadable"], "ONE line for the two lists that could not be read at {width}");
        let (row, line) = (held["sessions-running-row-0"], held["sessions-running-unreadable"]);
        let earlier = spots(cx, handle, "sessions-earlier-head")["sessions-earlier-head"];
        assert!(row[1] + row[3] <= line[1] + 0.5 && line[1] + line[3] <= earlier[1] + 0.5, "the line is under the rows and over the earlier ones at {width}");
        assert!(line[0] + line[2] <= row[0] + row[2] + 0.5, "and inside the panel: {line:?} {row:?}");
        // The words, once, for both (in the order of their names), and what each said, for a script.
        assert_eq!(unreadable_words(&["Codex", "Cursor Agent"]), "What runs in Codex and Cursor Agent could not be read.");
        let said = says(cx, &view);
        assert!(
            said.contains("sessions running unreadable: Codex (permission denied)\nsessions running unreadable: Cursor Agent (it did not answer in time)\n"),
            "{said}"
        );
        assert!(!drawn(cx, handle, "sessions-running-").iter().any(|name| name.starts_with("sessions-running-reading-")));
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn case_an_error_with_nothing_else_to_say_is_the_head_and_the_line_and_no_count(cx: &mut TestAppContext) {
    let claude = quick(Reading::Unreadable("not a folder".to_string()));
    let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, claude)]);
    let (_guard, handle, view) = panel(cx, 420.0, vec![past("run-err-only", "Fix the loader", 60)]);
    heard(cx, handle);
    let drawn_now = drawn(cx, handle, "sessions-running-");
    assert_eq!(drawn_now, ["sessions-running-group", "sessions-running-head", "sessions-running-unreadable"], "no row and no zero: {drawn_now:?}");
    assert_eq!(says(cx, &view), "sessions running group: 0\nsessions running unreadable: Claude Code (not a folder)\n");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the earlier ones are what they were");
    // The reader is well again at the next tick: the line goes, and with it the group.
    drop(_readers);
    let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, quick(said(Vec::new())))]);
    cx.executor().advance_clock(RUNNING_FOR);
    cx.run_until_parked();
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-").is_empty(), "{:?}", drawn(cx, handle, "sessions-running-"));
    assert_eq!(says(cx, &view), "");
}

#[gpui_kit::test]
fn an_error_is_not_believed_for_ever(cx: &mut TestAppContext) {
    let claude = quick(Reading::Unreadable("shut".to_string()));
    let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, claude)]);
    let (_guard, handle, view) = panel(cx, 420.0, Vec::new());
    heard(cx, handle);
    assert!(says(cx, &view).contains("unreadable: Claude Code (shut)"));
    // What it said more than fifteen seconds ago is no word of now (a Mac that slept, a loop that did not run): nothing is said until it answers again.
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            let listed = ws.files.card.running.lists.by.get_mut(&Product::Claude).expect("it was asked");
            let (at, _, _) = listed.said.as_mut().expect("it said");
            *at = Instant::now().checked_sub(Duration::from_secs(20)).expect("the machine has been up for a while");
        })
    });
    assert_eq!(says(cx, &view), "", "an error that is old is not told");
}

#[gpui_kit::test]
fn case_slow_a_reader_that_takes_long_says_reading_until_it_answers_and_is_never_asked_twice_at_once(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let claude = quick(said(vec![doing(running(Product::Claude, "run-fast", "Quick one", ROOT, 60), Doing::Working)]));
        let cursor = Stand::new(Duration::from_secs(4), said(vec![doing(by_list(running(Product::Cursor, "c-slow", "Port the cache", ROOT, 240)), Doing::Background)]));
        let _readers = stand::install(vec![(Product::Claude, sessions::Way::Files, claude), (Product::Cursor, sessions::Way::Command, cursor.clone())]);
        let (_guard, handle, view) = panel(cx, width, Vec::new());
        // The frames put the questions and do not wait for any: the quick reader's row is drawn, the slow one's question is out, and while it has been out
        // for less than `SLOW` it has no row.
        heard(cx, handle);
        assert!(reading(cx, &view).0, "the slow reader's question is out at {width}");
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"], "the quick reader's row is drawn without waiting for the slow one");
        assert!(drawn(cx, handle, "sessions-running-reading-").is_empty(), "less than {SLOW:?} is no wait");
        // After `SLOW` the slow reader has a row of its own that waits (`running_bar_tests` has the bar in it).
        cx.executor().advance_clock(SLOW + Duration::from_millis(10));
        cx.run_until_parked();
        settle(cx, handle);
        assert_eq!(drawn(cx, handle, "sessions-running-reading-"), ["sessions-running-reading-0"], "it has a row that waits at {width}");
        assert!(says(cx, &view).contains("sessions running reading: Cursor Agent\n"), "{}", says(cx, &view));
        let held = spots(cx, handle, "sessions-running-");
        let (reading_row, first) = (held["sessions-running-reading-0"], held["sessions-running-row-0"]);
        // Mended to the new fact (b3719): a row of a session is its pitch less the point of room under it, and the word `Reading…` has the whole pitch.
        assert!((reading_row[3] - first[3] - calm::ROW_SPACE).abs() < 0.5 && first[1] + first[3] <= reading_row[1] + 0.5, "the same row, under the rows that are there at {width}");
        // Frames and the panel's own asking do not put a second question while the first is out.
        follow(cx, &view);
        follow(cx, &view);
        // It answers: the row of the session takes the place of the row that waited, and the question was put once.
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        settle(cx, handle);
        assert!(drawn(cx, handle, "sessions-running-reading-").is_empty(), "no row that waits when it has answered");
        assert_eq!(drawn(cx, handle, "sessions-running-row-").len(), 2, "its session is a row now at {width}");
        assert_eq!(cursor.questions(), 1, "one question, however many frames were drawn while it was out");
        // Asked again (a minute later), it is read again with the list it gave kept in its place: no row that waits over rows that are there.
        cx.update(|cx| {
            view.update(cx, |ws, _| {
                let listed = ws.files.card.running.lists.by.get_mut(&Product::Cursor).expect("it was asked");
                let (at, _, _) = listed.said.as_mut().expect("it said");
                *at = Instant::now().checked_sub(COMMAND_EVERY + Duration::from_secs(1)).expect("the machine has been up for a minute");
            })
        });
        follow(cx, &view);
        cx.executor().advance_clock(SLOW + Duration::from_millis(10));
        cx.run_until_parked();
        settle(cx, handle);
        assert!(reading(cx, &view).0, "the second question is out");
        assert!(drawn(cx, handle, "sessions-running-reading-").is_empty(), "a list that is being read again stays as it was");
        assert_eq!(drawn(cx, handle, "sessions-running-row-").len(), 2);
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        assert_eq!(cursor.questions(), 2);
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
}

#[gpui_kit::test]
fn case_not_installed_an_agent_that_is_not_here_has_no_row_no_word_and_no_grey(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let claude = quick(said(vec![doing(running(Product::Claude, "run-here", "The one that is here", ROOT, 200), Doing::Working)]));
        let _readers = stand::install(vec![
            (Product::Claude, sessions::Way::Files, claude),
            (Product::Codex, sessions::Way::Files, quick(Reading::Absent)),
            (Product::Cursor, sessions::Way::Command, quick(Reading::Absent)),
        ]);
        let (_guard, handle, view) = panel(cx, width, vec![past("run-absent-old", "Fix the loader", 60)]);
        heard(cx, handle);
        let names = drawn(cx, handle, "sessions-running-");
        assert!(names.iter().all(|name| !name.starts_with("sessions-running-reading-") && !name.starts_with("sessions-running-unreadable")), "{names:?}");
        assert_eq!(drawn(cx, handle, "sessions-running-row-"), ["sessions-running-row-0"], "only the agent that is here has a row at {width}");
        let said = says(cx, &view);
        assert!(!said.contains("Codex") && !said.contains("Cursor"), "nothing is said of agents that are not here: {said}");
        // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    // Nobody is here: no group at all, no head and no line, as for a computer where no agent has ever run.
    let _readers = stand::install(vec![
        (Product::Claude, sessions::Way::Files, quick(Reading::Absent)),
        (Product::Codex, sessions::Way::Files, quick(Reading::Absent)),
        (Product::Cursor, sessions::Way::Command, quick(Reading::Absent)),
    ]);
    let (_guard, handle, view) = panel(cx, 420.0, vec![past("run-absent-all", "Fix the loader", 60)]);
    heard(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-").is_empty());
    assert_eq!(says(cx, &view), "");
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

#[gpui_kit::test]
fn the_group_is_the_same_in_both_schemes_and_at_every_width_the_panel_can_have(cx: &mut TestAppContext) {
    // The three widths of the panel (its least, the one it opens at and a wide one) in the two schemes: nothing is wider than the panel, a row is as tall as an
    // earlier one, the chip of what the agent does and the title never overlap, and the state lines stand where the rows end.
    for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
        for width in WIDTHS {
            let claude = quick(said(vec![
                doing(running(Product::Claude, "run-look-a", "Refactor the parser of the settings file", ROOT, 7 * 60), Doing::Working),
                doing(running(Product::Claude, "run-look-w", "Needs a decision before it goes on", ROOT, 33 * 60), Doing::Waiting),
            ]));
            let cursor = quick(said(vec![doing(by_list(running(Product::Cursor, "c-look", "Port the cache", ROOT, 3 * 3600)), Doing::Open)]));
            let codex = quick(Reading::Unreadable("permission denied".to_string()));
            let _readers = stand::install(vec![
                (Product::Claude, sessions::Way::Files, claude),
                (Product::Codex, sessions::Way::Files, codex),
                (Product::Cursor, sessions::Way::Command, cursor),
            ]);
            let (_guard, handle, view) = panel(cx, width, vec![past("run-look-old", "Fix the loader", 60)]);
            cx.update(|cx| {
                view.update(cx, |ws, cx| {
                    ws.theme = crate::theme::Theme::new(appearance);
                    cx.notify();
                })
            });
            heard(cx, handle);
            let held = spots(cx, handle, "session");
            let earlier = held["session-earlier-0"];
            for ix in 0..3 {
                let (row, title, since) = (held[&format!("sessions-running-row-{ix}")], held[&format!("sessions-running-title-{ix}")], held[&format!("sessions-running-since-{ix}")]);
                assert!((row[3] - earlier[3]).abs() < 0.5 && (row[2] - earlier[2]).abs() < 0.5, "row {ix} is an earlier row's size ({appearance:?}, {width}): {row:?} {earlier:?}");
                let room = if width < 200.0 { 50.0 } else { 95.0 };
                assert!(title[2] >= room && title[0] + title[2] <= since[0] + 0.5 && since[0] + since[2] <= row[0] + row[2] + 0.5, "row {ix}: {title:?} {since:?} in {row:?}");
                if let Some(chip) = held.get(&format!("sessions-running-folder-{ix}")) {
                    assert!(title[0] + title[2] <= chip[0] + 0.5 && chip[0] + chip[2] <= since[0] + 0.5, "row {ix}: the chip stands between the title and the end ({appearance:?}, {width})");
                }
            }
            let line = held["sessions-running-unreadable"];
            assert!(line[0] >= earlier[0] - 0.5 && line[0] + line[2] <= earlier[0] + earlier[2] + 0.5, "the line is inside the panel ({appearance:?}, {width}): {line:?}");
            // The window is closed before the next width opens one: one that stayed would go on asking the stand-ins that the next width installs.
            cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        }
    }
}
