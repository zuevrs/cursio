//! The two stages of the preview on the clock of a start (build89, `s4`): when the rows read from the agent's file are first seen on the
//! screen, and when the replay took their place.

use super::*;
use crate::switch_timeline::{Record, Stage, Way};

fn started(way: Way) -> (HashMap<PaneId, Going>, Instant) {
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(7, Going { clock: Clock::press(way, "claude", 5_000), pressed, local: false, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() });
    (all, pressed)
}

fn look(all: &mut HashMap<PaneId, Going>, pressed: Instant, seen: Seen, ms: u64) -> Option<Record> {
    advance(all, 7, Some(seen), pressed + Duration::from_millis(ms))
}

fn order(record: &Record) -> Vec<(Stage, u64)> {
    record.marks.iter().map(|mark| (mark.stage, mark.ms)).collect()
}

#[test]
fn the_preview_is_marked_at_the_look_that_sees_its_rows_and_the_swap_at_the_one_that_sees_the_replay_in_their_place() {
    let (mut all, pressed) = started(Way::ToThread);
    assert!(look(&mut all, pressed, Seen::default(), 40).is_none());
    let rows = Seen { rows: true, preview: true, ..Seen::default() };
    assert!(look(&mut all, pressed, rows, 120).is_none());
    assert!(look(&mut all, pressed, rows, 900).is_none(), "a second look at the same rows says nothing new");
    let swapped = Seen { rows: true, swapped: true, ..Seen::default() };
    assert!(look(&mut all, pressed, swapped, 2_300).is_none(), "the replay is in, the agent is not ready yet");
    let record = look(&mut all, pressed, Seen { ready: true, ..swapped }, 2_400).expect("ready ends it");
    assert_eq!(
        order(&record),
        [
            (Stage::Press, 0),
            (Stage::PreviewShown, 120),
            (Stage::FirstRow, 120),
            (Stage::SwapDone, 2_300),
            (Stage::ComposerReady, 2_400),
        ],
        "what he sees first is the preview, and the first row is the same moment"
    );
    assert!(record.done);
}

#[test]
fn a_swap_that_came_between_two_looks_says_the_preview_stood_until_that_look_at_least() {
    let (mut all, pressed) = started(Way::NewThread);
    let swapped = Seen { rows: true, swapped: true, ready: true, ..Seen::default() };
    let record = look(&mut all, pressed, swapped, 700).expect("ready ends it");
    assert_eq!(record.ms_of(Stage::PreviewShown), Some(700));
    assert_eq!(record.ms_of(Stage::SwapDone), Some(700));
}

#[test]
fn a_start_with_no_preview_has_neither_stage() {
    let (mut all, pressed) = started(Way::ToThread);
    assert!(look(&mut all, pressed, Seen { rows: true, ..Seen::default() }, 300).is_none());
    let record = look(&mut all, pressed, Seen { rows: true, ready: true, ..Seen::default() }, 1_900).expect("ready ends it");
    assert_eq!(record.ms_of(Stage::PreviewShown), None);
    assert_eq!(record.ms_of(Stage::SwapDone), None);
}

#[test]
fn the_way_to_a_terminal_has_no_rows_to_preview() {
    let (mut all, pressed) = started(Way::ToTerminal);
    let record = look(&mut all, pressed, Seen { preview: true, swapped: true, screen_up: true, ..Seen::default() }, 600).expect("the screen is up");
    assert_eq!(record.ms_of(Stage::PreviewShown), None);
    assert_eq!(record.ms_of(Stage::SwapDone), None);
    assert_eq!(record.ms_of(Stage::TuiFirstScreen), Some(600));
}

#[test]
fn the_doctor_names_the_two_stages() {
    let mut clock = Clock::press(Way::ToThread, "claude", 5_000);
    clock.mark(Stage::PreviewShown, 130);
    clock.mark(Stage::SwapDone, 2_100);
    clock.mark(Stage::ComposerReady, 2_200);
    let text = crate::switch_timeline::table(&[clock.finish()]);
    assert!(text.contains("old rows shown"), "{text}");
    assert!(text.contains("replay took over"), "{text}");
    assert_eq!(Stage::PreviewShown.word(), "preview_shown");
    assert_eq!(Stage::SwapDone.word(), "swap_done");
}
