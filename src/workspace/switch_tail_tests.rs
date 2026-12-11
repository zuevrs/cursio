//! The stage of the tail on the clock of a start (fix471, his A986b): the moment at which the rows that the agent's own record gave were put on the Thread, marked by the window
//! as it happens, once, and only for a pane that is on the clock.

use super::*;
use crate::switch_timeline::{Stage, Way};

fn on_the_clock(id: PaneId, ago: Duration) {
    let pressed = Instant::now() - ago;
    GOING.with(|all| {
        all.borrow_mut().insert(id, Going { clock: Clock::press(Way::ToThread, "opencode", 5_000), pressed, local: false, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() });
    });
}

fn marked(id: PaneId) -> Option<u64> {
    GOING.with(|all| all.borrow().get(&id).and_then(|going| going.clock.clone().finish().ms_of(Stage::TailShown)))
}

#[test]
fn the_tail_is_marked_when_the_rows_are_put_on_the_thread_as_late_as_the_press_is_old_and_once() {
    let id = 9_471;
    on_the_clock(id, Duration::from_millis(150));
    assert_eq!(marked(id), None, "nothing is marked before the rows are shown");
    Workspace::mark_start(id, Stage::TailShown);
    let first = marked(id).expect("the stage is on the clock");
    assert!((150..5_000).contains(&first), "it is the time since the press, in milliseconds: {first}");
    Workspace::mark_start(id, Stage::TailShown);
    assert_eq!(marked(id), Some(first), "the first time of a stage is its time, a second says nothing new");
    GOING.with(|all| all.borrow_mut().remove(&id));
}

#[test]
fn a_pane_that_is_not_on_the_clock_is_left_alone() {
    let id = 9_472;
    Workspace::mark_start(id, Stage::TailShown);
    assert_eq!(marked(id), None);
    assert!(!clock_has(id, Stage::TailShown), "no start was begun for it, and none is begun by a mark");
}

#[test]
fn the_tail_comes_after_the_stages_that_the_same_look_marks_when_they_are_at_the_same_millisecond() {
    // `Clock::mark` orders by the millisecond and then by the place of the stage: the preview and the first row that the next look sees are at or after the tail.
    let mut clock = Clock::press(Way::ToThread, "opencode", 5_000);
    clock.mark(Stage::TailShown, 90);
    clock.mark(Stage::PreviewShown, 90);
    clock.mark(Stage::FirstRow, 90);
    let order: Vec<Stage> = clock.finish().marks.iter().map(|mark| mark.stage).collect();
    assert_eq!(order, [Stage::Press, Stage::PreviewShown, Stage::FirstRow, Stage::TailShown]);
}
