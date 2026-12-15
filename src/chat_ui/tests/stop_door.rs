//! The door of the line of a start, `Stop waiting` (`cards::offers_stop_waiting`): which facts make the line offer it. A Computer far away has no notes of this window's own (`Terminal::awaiting` is read
//! for the panes of this computer), so what says that the program is up is its own first word and not the notes alone (`Terminal::program_is_up`), and the line of such a start has the door too. No test
//! here pins a word, a size or a gap. The agent's own screen stands beside it (`cards::offers_terminal`), and the program need not be up for it.

use crate::chat_ui::cards::{STOP_WAITING_FROM, offers_stop_waiting, offers_terminal};
use std::time::Duration;

const MS: Duration = Duration::from_millis(1);
const HOUR: Duration = Duration::from_secs(3600);

#[test]
fn the_line_of_a_start_offers_its_door_from_the_door_second_where_the_program_is_up_and_no_fetch_has_the_stop() {
    // (how long the start has gone on, a card of a fetch has its own Stop, the program that the press is told to is up, the door stands)
    let table = [
        (Duration::ZERO, false, true, false),
        (STOP_WAITING_FROM - MS, false, true, false),
        (STOP_WAITING_FROM, false, true, true),
        (STOP_WAITING_FROM + 5 * MS, false, true, true),
        (HOUR, false, true, true),
        // The program is not up (the shell has not started it, or nothing says it did): a press would be typed into the shell, at any age.
        (STOP_WAITING_FROM, false, false, false),
        (HOUR, false, false, false),
        // The card of a fetch has a Stop of its own, so the line has none.
        (STOP_WAITING_FROM, true, true, false),
        (HOUR, true, true, false),
        (HOUR, true, false, false),
    ];
    for (waited, preparing, up, door) in table {
        assert_eq!(offers_stop_waiting(waited, preparing, up), door, "{waited:?}, fetching {preparing}, program up {up}");
    }
}

#[test]
fn the_agents_own_screen_stands_beside_the_door_from_the_same_second_with_the_program_up_or_not() {
    // (how long the start has gone on, a card of a fetch has its own Stop, the agent has a screen where it runs, the way stands)
    let table = [
        (Duration::ZERO, false, true, false),
        (STOP_WAITING_FROM - MS, false, true, false),
        (STOP_WAITING_FROM, false, true, true),
        (HOUR, false, true, true),
        // An agent with no screen where it runs has no way to it, at any age.
        (HOUR, false, false, false),
        // The card of a fetch has a Stop of its own and is not a wait for an agent that was started.
        (HOUR, true, true, false),
    ];
    for (waited, preparing, screen, way) in table {
        assert_eq!(offers_terminal(waited, preparing, screen), way, "{waited:?}, fetching {preparing}, screen {screen}");
    }
    // A shell that is slow keeps the program from being up, and the screen is the way to see why: the Stop is not there and the screen is.
    assert!(!offers_stop_waiting(STOP_WAITING_FROM, false, false) && offers_terminal(STOP_WAITING_FROM, false, true));
}

#[test]
fn the_line_of_a_start_and_the_ladder_open_the_door_at_one_second() {
    assert_eq!(STOP_WAITING_FROM, crate::wait_ladder::Wait::Starting.ways_at());
    assert_eq!(STOP_WAITING_FROM, crate::wait_ladder::Wait::Loading.ways_at());
}
