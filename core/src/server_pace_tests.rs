//! How often the watch of the panes looks at the programs in front of them (`server_pace`): at every tick while a pane is not quiet, one in thirty while every pane is.

use super::pace::{Fronts, QUIET_FOR, QUIET_TICKS, Sign, TICK_MS};
use std::cell::Cell;
use std::time::Duration;

/// What one tick of the watch found of the programs in front of the panes of `world` (a pane and its program), and how many looks it made to find it.
fn tick(fronts: &mut Fronts<&'static str>, quiet: bool, world: &[(u32, &'static str)]) -> (Vec<&'static str>, usize) {
    fronts.tick(quiet, |id| world.iter().any(|(pane, _)| *pane == id));
    let looks = Cell::new(0);
    let seen = world
        .iter()
        .map(|(id, program)| {
            fronts
                .of(*id, || {
                    looks.set(looks.get() + 1);
                    Some(*program)
                })
                .expect("a pane that is there has a program in front")
        })
        .collect();
    (seen, looks.get())
}

/// The ticks, counted from one, at which a watch over `world` with every pane quiet looked at the panes, for `ticks` ticks.
fn ticks_that_looked(ticks: u32) -> Vec<u32> {
    let mut fronts = Fronts::new();
    let world = [(1, "zsh"), (2, "zsh"), (3, "claude")];
    (1..=ticks).filter(|_| tick(&mut fronts, true, &world).1 > 0).collect()
}

#[test]
fn the_watch_of_quiet_panes_looks_at_the_programs_on_one_tick_of_thirty_and_not_on_the_twenty_nine_between() {
    assert_eq!(QUIET_TICKS, 30);
    // The first tick has nothing kept and looks at every pane; then the thirtieth tick of quiet, and every thirtieth after it.
    assert_eq!(ticks_that_looked(100), [1, 30, 60, 90]);
    let mut fronts = Fronts::new();
    let world = [(1, "zsh"), (2, "zsh"), (3, "claude")];
    assert_eq!(tick(&mut fronts, true, &world), (vec!["zsh", "zsh", "claude"], 3), "a look at each pane");
    for _ in 2..30 {
        assert_eq!(tick(&mut fronts, true, &world), (vec!["zsh", "zsh", "claude"], 0), "the programs are what the last look found");
    }
    assert_eq!(tick(&mut fronts, true, &world).1, 3, "and the thirtieth tick looks at each pane again");
}

#[test]
fn a_program_that_starts_in_a_quiet_pane_is_seen_up_to_twenty_one_seconds_later_and_not_before_the_next_look() {
    assert_eq!(u64::from(QUIET_TICKS) * TICK_MS, 21_000, "thirty ticks of seven tenths of a second");
    let mut slowest = 0;
    for starts in 1..=90_u32 {
        let mut fronts = Fronts::new();
        let mut seen_at = None;
        for tick_no in 1..=(starts + QUIET_TICKS) {
            let program = if tick_no >= starts { "cargo" } else { "zsh" };
            let world = [(1, program), (2, "zsh")];
            if tick(&mut fronts, true, &world).0[0] == "cargo" {
                seen_at = Some(tick_no);
                break;
            }
        }
        let later = seen_at.expect("it is seen") - starts;
        assert!(later < QUIET_TICKS, "started at tick {starts}, seen {later} ticks later");
        slowest = slowest.max(later);
    }
    assert_eq!(slowest, QUIET_TICKS - 1, "a program that starts just after a look waits for the next one");
    assert!(u64::from(slowest) * TICK_MS <= 21_000);
}

#[test]
fn a_pane_that_is_not_quiet_has_every_pane_looked_at_on_each_tick_and_the_count_of_quiet_begins_anew() {
    let mut fronts = Fronts::new();
    let mut world = [(1, "zsh"), (2, "zsh")];
    tick(&mut fronts, true, &world);
    for _ in 0..10 {
        assert_eq!(tick(&mut fronts, true, &world).1, 0);
    }
    // A pane prints, and the program that it started is seen on that very tick.
    world[1].1 = "vim";
    assert_eq!(tick(&mut fronts, false, &world), (vec!["zsh", "vim"], 2));
    assert_eq!(tick(&mut fronts, false, &world).1, 2, "and while it prints, on every tick");
    // The twenty-nine ticks of quiet that follow look at nothing, and the thirtieth looks.
    for tick_no in 1..=QUIET_TICKS {
        let looks = tick(&mut fronts, true, &world).1;
        assert_eq!(looks > 0, tick_no == QUIET_TICKS, "tick {tick_no} of quiet after the last that was not");
    }
}

#[test]
fn a_pane_that_was_never_looked_at_is_looked_at_on_a_tick_that_does_not_look_and_one_that_ended_is_let_go_of() {
    let mut fronts = Fronts::new();
    let mut world = vec![(1, "zsh")];
    tick(&mut fronts, true, &world);
    assert_eq!(tick(&mut fronts, true, &world).1, 0);
    world.push((2, "claude"));
    assert_eq!(tick(&mut fronts, true, &world), (vec!["zsh", "claude"], 1), "only the new pane is looked at");
    assert_eq!(tick(&mut fronts, true, &world).1, 0);
    // Pane 2 ends and a pane that has its number begins: nothing that was kept for the first is told of the second.
    world.pop();
    tick(&mut fronts, true, &world);
    world.push((2, "node"));
    assert_eq!(tick(&mut fronts, true, &world), (vec!["zsh", "node"], 1));
    // A look that finds nothing keeps nothing, and the pane is looked at again at the next tick, however quiet.
    let mut fronts = Fronts::<&'static str>::new();
    fronts.tick(true, |_| true);
    assert_eq!(fronts.of(7, || None), None);
    fronts.tick(true, |_| true);
    assert_eq!(fronts.of(7, || Some("sh")), Some("sh"));
    fronts.tick(true, |_| true);
    assert_eq!(fronts.of(7, || panic!("kept, and not looked at")), Some("sh"));
}

#[test]
fn a_pane_is_quiet_when_it_prints_nothing_and_its_agent_is_not_at_work_and_a_threads_beat_is_no_print() {
    let quiet = |secs: u64, is_thread: bool, at_work: bool| Sign { silence: Duration::from_secs(secs), is_thread, at_work }.is_quiet();
    let limit = QUIET_FOR.as_secs();
    assert!(!quiet(0, false, false), "a pane that prints");
    assert!(!quiet(limit - 1, false, false), "a moment short of the limit");
    assert!(quiet(limit, false, false));
    assert!(quiet(3600, false, false));
    assert!(!quiet(3600, false, true), "an agent at work is looked at as it always was, however silent");
    assert!(quiet(0, true, false), "the beat of a Thread that waits or sleeps is no sign of a program that starts");
    assert!(!quiet(0, true, true), "a Thread at work is not quiet");
}

#[test]
fn a_thread_that_said_it_is_over_is_a_pane_like_any_other_so_the_prompt_after_its_program_ends_the_quiet() {
    let sign = |secs: u64, chat: bool, over: bool| Sign::of(Duration::from_secs(secs), chat, over, false);
    assert!(sign(0, true, false).is_quiet(), "a live Thread's beat is no print");
    // The agent failed to start and its program ended: the shell prints its prompt, and the next tick looks at the program in front, so the window learns that the shell is back
    // at once and the band's Resume Thread is not refused for a program that is gone.
    assert!(!sign(0, true, true).is_quiet(), "the prompt of the shell after a Thread's program is a print");
    assert!(sign(QUIET_FOR.as_secs(), true, true).is_quiet(), "and the pane is quiet again once it prints nothing for the limit, as any pane is");
    assert!(!sign(0, false, false).is_quiet(), "a pane that is no Thread is as it was");
}
