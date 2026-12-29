//! The layout file (`state.json`) against a writer that is KILLED while it saves, as `install::other_process_tests` kills a writer of the settings file. The layout is saved at every change of the tabs, so a window that is
//! closed by the system or loses its power most likely meets a save in the middle of one. The writer is this test binary started again for one test; the file is a synthetic layout of fifteen hundred tabs in a folder of the
//! test's own. The asks: after the kill the file is a whole layout (every tab of one save, never the tabs of two), the first start after it reads the layout whole and saves, the pieces that the writer left are taken away
//! by the first save of that start, the second start has nothing to take away, and nothing was set aside as damaged.

use super::*;
use crate::atomic_file::kit;
use crate::install::other_process_tests::{CHILD, FILE, NUMBER, PARENT, finish, start};
use crate::testkit::scratch::names_in;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// The test below by the whole path that a run prints, which is what the child is asked to run.
const KILLED: &str = "config::killed_layout_tests::a_layout_writer_that_is_killed_while_it_saves_leaves_a_whole_layout_and_two_starts_after_it_leave_nothing";

/// How many tabs a layout has here: with the long names below it is a file that takes a moment to write.
const TABS: usize = 1_500;

fn tab(name: &str, pane: u32) -> TabState {
    TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
        name: Some(name.to_string()),
        kept_with: None,
        pinned: false,
        marks: Default::default(),
        zoomed: None,
        managers: Vec::new(),
        agents: Default::default(),
        floats: Vec::new(),
        panel: None,
    }
}

/// The layout of save number `n`: every tab's name begins with `n`, so that a file with the tabs of two saves in it can be told.
fn layout(n: u64) -> State {
    let padding = "я".repeat(300);
    State { server_id: n, tabs: (0..TABS).map(|i| tab(&format!("{n}-{i}-{padding}"), i as u32 + 1)).collect(), ..State::default() }
}

/// The number of the save that `bytes` are the layout of, if they are a whole layout: all of its tabs, and each of them of that one save.
fn whole_layout(bytes: &[u8]) -> Result<u64, String> {
    let state: State = serde_json::from_slice(bytes).map_err(|error| format!("it is not a layout: {error}"))?;
    if state.tabs.len() != TABS {
        return Err(format!("it has {} tabs and a save has {TABS}", state.tabs.len()));
    }
    let own = format!("{}-", state.server_id);
    match state.tabs.iter().position(|tab| !tab.name.as_deref().is_some_and(|name| name.starts_with(&own))) {
        None => Ok(state.server_id),
        Some(at) => Err(format!("tab {at} is not of the save {} that the file says it is", state.server_id)),
    }
}

/// What the child does, by the word in `CHILD`.
fn as_a_writer(role: &str) {
    let file = PathBuf::from(std::env::var_os(FILE).expect("the child is told its file"));
    let number: u64 = std::env::var(NUMBER).ok().and_then(|text| text.parse().ok()).expect("the child is told its number");
    match role {
        // One save after another until it is killed, or its parent is gone, or two minutes have gone.
        "loop" => {
            let parent: u32 = std::env::var(PARENT).ok().and_then(|text| text.parse().ok()).expect("the child is told its parent");
            let until = Instant::now() + Duration::from_secs(120);
            let mut n = number;
            while Instant::now() < until && crate::atomic_file::is_running(parent) {
                let _ = layout(n).save_to(&file);
                n += 1;
            }
        }
        // A start of the window: the layout is read as the window reads it, and saved with a change.
        "once" => {
            let read = State::load_from(&file);
            assert_eq!(read.tabs.len(), TABS, "the layout that the kill left was not read back whole");
            layout(number).save_to(&file).expect("a start saves the layout");
        }
        other => panic!("a child is asked to do `{other}`"),
    }
}

/// The pieces that a writer of the layout (`.tmp`) or of a file beside it (`.part`) made and did not put in place.
fn pieces_in(dir: &Path) -> Vec<String> {
    names_in(dir).into_iter().filter(|name| name.ends_with(".tmp") || name.ends_with(".part")).collect()
}

/// What a start that came after the kill must have made of the folder: the layout whole and the one that this start saved, nothing set aside as damaged, and no piece beside it that could be taken away (a piece that
/// cannot be is held by a program, a virus scanner, which no writer can take away either). Gives how many were held.
fn after_a_start(round: usize, dir: &Path, number: u64, a_number_came_round: bool) -> usize {
    let now = whole_layout(&std::fs::read(dir.join("state.json")).unwrap()).unwrap_or_else(|why| panic!("round {round}: the layout is not whole after a start: {why}"));
    assert_eq!(now, number, "round {round}: the layout is not the one that the start saved");
    let mut held = 0;
    for name in pieces_in(dir) {
        if std::fs::remove_file(dir.join(&name)).is_ok() {
            assert!(a_number_came_round, "round {round}: {name} was left by a writer that is gone, and the start after it did not take it away");
        } else {
            held += 1;
        }
    }
    let rest: Vec<String> = names_in(dir).into_iter().filter(|name| !name.ends_with(".tmp") && !name.ends_with(".part")).collect();
    assert_eq!(rest, ["state.json"], "round {round}: a layout was set aside as damaged, or something else is beside it");
    held
}

#[test]
fn a_layout_writer_that_is_killed_while_it_saves_leaves_a_whole_layout_and_two_starts_after_it_leave_nothing() {
    if let Some(role) = std::env::var_os(CHILD) {
        as_a_writer(&role.to_string_lossy());
        return;
    }
    // The moments of the kill, in milliseconds after the first piece of the writer is beside the layout.
    const AFTER_THE_PIECE: [u64; 5] = [0, 3, 8, 15, 30];
    let home = kit::folder("killed-layout-home");
    let top = kit::folder("killed-layout");
    let (mut met_a_piece, mut held) = (0, 0);
    for (round, wait) in AFTER_THE_PIECE.into_iter().enumerate() {
        let dir = top.join(format!("round-{round}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("state.json");
        layout(1).save_to(&file).unwrap();

        let writer = start(KILLED, "loop", &file, &home, 2, Stdio::null());
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while pieces_in(&dir).is_empty() {
            assert!(Instant::now() < until, "round {round}: the writer made no piece beside the layout in time");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(wait));
        let killed = writer.kill();

        let pieces = pieces_in(&dir);
        let number = whole_layout(&std::fs::read(&file).unwrap()).unwrap_or_else(|why| panic!("round {round}: the layout is not whole after the kill: {why}"));
        let strange: Vec<String> = names_in(&dir).into_iter().filter(|name| name != "state.json" && !name.ends_with(".tmp") && !name.ends_with(".part")).collect();
        assert!(strange.is_empty(), "round {round}: the kill left {strange:?}");
        eprintln!("round {round}: killed {wait} ms after the first piece; {} piece(s) left beside the layout, the layout is the save {number}", pieces.len());
        met_a_piece += usize::from(!pieces.is_empty());

        let first = start(KILLED, "once", &file, &home, 1_000 + round as i64, Stdio::piped());
        let reused = first.0.id() == killed;
        let (well, said) = finish(first, crate::testkit::slack_for(Duration::from_secs(60)));
        assert!(well, "round {round}: the first start after the kill failed:\n{said}");
        held += after_a_start(round, &dir, 1_000 + round as u64, reused);

        let second = start(KILLED, "once", &file, &home, 2_000 + round as i64, Stdio::piped());
        let reused_again = second.0.id() == killed;
        let (well, said) = finish(second, crate::testkit::slack_for(Duration::from_secs(60)));
        assert!(well, "round {round}: the second start after the kill failed:\n{said}");
        held += after_a_start(round, &dir, 2_000 + round as u64, reused_again);
    }
    eprintln!("{} kills, {met_a_piece} of them with a piece beside the layout; {held} piece(s) held by a program after a start", AFTER_THE_PIECE.len());
    assert!(met_a_piece > 0, "no kill came while a piece was beside the layout, so the test showed nothing");
    let _ = std::fs::remove_dir_all(&top);
    let _ = std::fs::remove_dir_all(&home);
}
