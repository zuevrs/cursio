//! Choosing a Computer for new work that a Manager hands out, when the person allowed more than one place for it.
//!
//! A Manager starts a worker with `cursio agent start`, on this Computer or, with `--machine NAME`, on one it names. That stays what it was. With `--anywhere` the Manager says only that
//! it does not mind where, and Cursio looks at this Computer and at each Computer that the person listed under `[[orchestration.computer]]` (and no other), and sends the work to the first
//! that fits. Nothing is copied to it, no login is carried to it and no right is given to it: the work goes where the same project, at the same commit, is already, under an account that
//! is already signed in there, and a Computer that cannot show all of that is not chosen.
//!
//! The parts, each of which answers one question and knows nothing of the others:
//! - `facts`: what a Computer says of itself, and what the work asks of it. A thing that a Computer did not say is not said: it is never read as room.
//! - `judge`: whether the work fits one Computer, as a reason when it does not. Pure: the same facts give the same word.
//! - `ledger`: the assignments on the disk, each with a stable id that is also the key of the start (`--idem`), moved from one state to the next by one program at a time, so that two
//!   requests never take the same place, one start is made for one assignment, and a restart finds every assignment where it was.
//! - `drive`: the steps of a placement (look, reserve, look again, send, write down the answer), over what a Computer can do (`Computers`).
//! - `real`: the world as it is (the settings file, this Computer's disk and server, another Computer's far end) and the start as a command of Cursio's own.
//! - `words`: the reasons as a person or an agent reads them.
//! - `relay`: what a Manager is told of a worker that began on another Computer (what it asks, how it ends): the Computer that handed the work out looks at the worker's pane over the link that
//!   placed it, and only over a link that says which run of the far session server answered, so that the Manager need not look for the pane and never starts the work again.
//! - `shown`: the few rows that a window's roster shows of the assignments that are not panes yet, and the beat of the timer that keeps them (`workspace::dispatch_rows`).
//!
//! The older work stays where it is: a start that was sent is never moved to another Computer, a Thread that is working is never touched, and a start whose answer was lost is held for the
//! person (`State::Unknown`) and never sent again by Cursio. The Computer may have made it, and a Computer forgets a key once its worker has ended, so asking again could make a second one:
//! the person looks there, and lets the assignment go (`cursio agent dispatch cancel`) or starts the work again by hand. A start that was held only because its answer was slow is the one exception, and
//! only for a refusal that comes after the hold: the Computer said that nothing began, so the assignment ends as refused and its place is free.

pub mod drive;
pub mod facts;
pub mod judge;
pub mod ledger;
pub mod real;
pub mod relay;
pub mod shown;
pub mod words;

#[cfg(test)]
pub(crate) mod tests;

/// How many assignments a ledger keeps, those that are over included. Past it the oldest that are over go first.
pub const KEPT: usize = 200;

/// How long an assignment that is over stays in the ledger, in seconds, so that the Manager that asked can still be told how it ended.
pub const OVER_KEPT: u64 = 24 * 3600;

/// How long an assignment waits for a Computer that fits, in seconds, before it is let go of: a Manager that is gone must not hold a claim for ever.
pub const WAIT_MOST: u64 = 12 * 3600;

/// How long a place that was reserved is held while its start is made ready, in seconds. A program that dies between the reservation and the send leaves the place held for this long,
/// and then it is free again: nothing was sent, because the send is written down before it is made.
pub const LEASE: u64 = 60;

/// How long a start may be written down as sent with no answer written after it before it is held for the person, in seconds. It is more than a start is given (`real::SEND_WITHIN`), so
/// that the program that made it has had its answer, or its end, by then: what is left is a program that died between the two.
pub const ACK_WAIT: u64 = 120;

/// How long a worker that began on a Computer is counted among that Computer's Threads at work while the Computer has not shown a place for it, in seconds from the answer to its start. The
/// program of a Thread takes its place a while after its pane began, and nothing tells how long that is: a few seconds where the Computer is quick, more where it is slow. So this is a bound and
/// not a measure of anything. Inside it, new work is not given the place of a worker that is on its way; past it, a place that never shows (a program that did not start) is no longer kept
/// back for it.
pub const SHOWS_WITHIN: u64 = 60;
