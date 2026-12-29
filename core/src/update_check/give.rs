//! What an update can be given to the copy of an agent that is on this computer: the ONE place that says it. Every place that draws an offer (the page of updates, the line of the bar's list,
//! the count, `Update all`, the mark on a tab, the card, the doctor) asks `can_give` through `agents::offer_of` and compares no two versions of its own.
//!
//! A feed says which version of an agent is the newest, and that is not what every copy can be given: a copy of Homebrew follows the formula or the cask, which trails the feed, a copy of npm follows
//! the package, the person's own channel may be behind the feed (Claude Code's `stable`), and a card has no line at all for some ways (nothing is run for a Homebrew copy of an agent whose card names no
//! `brew` way). Offering `Update` for such a copy is a promise that the press learns it cannot keep, and the row comes back. So the question is asked before the offer, from what is known of the
//! copy: how it came (`way`), the versions, and the newest that its way is known to bring (`reach`, none where nothing is known and the feed's newest stands).
//!
//! Nothing here is run or read from the disk; what it takes is given, so a table of cells tests it (`give_tests.rs`).

use super::way::{line_for, Came};
use crate::update_version::{is_newer, is_newer_major, is_version};
use crate::vendors::VendorSpec;

/// What the card of an agent says of a copy whose way has no line of the card: the words of the row that the Terminal's press stands under, and of the run that found it out (`Needs::Way`).
pub const NO_LINE: &str = tr_const!("Update does not know how this copy was installed");

/// What an update can be given to one copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Give {
    /// The line of the way runs in place from `Update`.
    Update,
    /// Nothing runs by itself: the button reads `Open in Terminal` from the start, and the agent's own line is typed there for the person.
    Terminal(Cause),
    /// Nothing is offered: nothing newer is out, or the way cannot bring it yet.
    Quiet(Reason),
}

/// Why an offer is the Terminal's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The card has no line for the way the copy came (`line_for` has none): a Homebrew copy of an agent whose card names no brew way, an npm copy of one that has no npm way.
    Way,
    /// The line was run in place and needed the person (a password, an answer, a place it may not write): the same press would end the same way (`Record::by_hand`).
    Tried,
}

/// Why nothing is offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Nothing newer than the copy is out.
    Nothing,
    /// A newer version is out and the way of the copy has not got it: what it brings (`have`) is not newer than what runs.
    Behind { source: Source, have: String, newest: String },
}

/// Whose newest version the way brings, as the row names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Homebrew,
    Npm,
    /// The release channel that the person follows, by the word the agent's file spells for it (`update_feed::Channel::word`).
    Channel(&'static str),
}

impl Give {
    /// Whether a row is drawn and counted for the copy: it has `Update` or `Open in Terminal`.
    pub fn is_offered(&self) -> bool {
        matches!(self, Give::Update | Give::Terminal(_))
    }

    /// Whether the offer's button is the Terminal's from the start.
    pub fn is_terminal(&self) -> bool {
        matches!(self, Give::Terminal(_))
    }

    /// The line that stands with the offer or with its absence, in the words of the window: why the button is the Terminal's where the card has no line for the way, and what the way has instead
    /// where it cannot bring the newest. None where there is nothing to say (an offer that runs, nothing newer, a line that was tried).
    pub fn words(&self) -> Option<String> {
        match self {
            Give::Update | Give::Terminal(Cause::Tried) | Give::Quiet(Reason::Nothing) => None,
            Give::Terminal(Cause::Way) => Some(tr!(NO_LINE).to_string()),
            Give::Quiet(Reason::Behind { source, have, newest }) => Some(match source {
                Source::Homebrew => tr_f!("Homebrew has {have}; {newest} is out", have = have, newest = newest),
                Source::Npm => tr_f!("npm has {have}; {newest} is out", have = have, newest = newest),
                Source::Channel(channel) => tr_f!("Its {channel} channel has {have}; {newest} is out", channel = channel, have = have, newest = newest),
            }),
        }
    }
}

/// Whose newest version a way brings, for the words of a row: Homebrew's formula or cask, npm's package, and for the agent's own installer the channel that its card says trails the feed. An own
/// installer of a card with no such channel has nothing to be named by, and a limit that cannot be named is not believed (see `can_give`).
fn source_of(spec: &VendorSpec, way: Came) -> Option<Source> {
    match way {
        Came::Homebrew => Some(Source::Homebrew),
        Came::Npm => Some(Source::Npm),
        Came::Own => spec.update_channel().map(|channel| Source::Channel(channel.word)),
    }
}

/// What the copy of the agent with this card, that came by `way` and runs `installed`, can be given when its feed names `newest` and the way is known to bring `reach` (none: nothing is known,
/// and what the feed names stands).
///
/// Nothing newer out is `Quiet(Nothing)`. A way that is known to bring no more than what runs, though a newer one is out, is `Quiet(Behind)` with the words that say so (`Homebrew has 1.2.3; 1.2.4 is
/// out`). Otherwise the card's line for the way decides: one that runs is `Update`, and a way that the card has no line for is the Terminal's from the start. A `reach` that is no version, or whose way
/// cannot be named in the words, is not believed: the feed's newest stands then, as it did before a way was known. A newer MAJOR line that the card has its own way across to (`jumps`) is that way's to
/// offer whatever the copy's way brings: the row is typed for the person, and nothing of the way's reach holds it back.
pub fn can_give(spec: &VendorSpec, way: Came, installed: &str, newest: &str, reach: Option<&str>) -> Give {
    if !is_newer(installed, newest) {
        return Give::Quiet(Reason::Nothing);
    }
    if !jumps(spec, installed, newest)
        && let Some(have) = reach.filter(|have| is_version(have))
        && let Some(source) = source_of(spec, way)
        && !is_newer(installed, have)
    {
        return Give::Quiet(Reason::Behind { source, have: have.to_string(), newest: newest.to_string() });
    }
    if line_for(spec, way).is_none() { Give::Terminal(Cause::Way) } else { Give::Update }
}

/// The version that an offer names for this copy: the feed's `newest`, or, where the way is known to bring a version that is newer than the one that runs and older than the feed's, that one, because it is
/// what the press gives (a person on Claude Code's `stable` channel is offered the version of `stable`, and not the one of `latest` that the line would leave out). A `reach` that is no version, or whose way
/// cannot be named in the words, is not believed, as `can_give` does not believe it.
pub fn offered_newest(spec: &VendorSpec, way: Came, installed: &str, newest: &str, reach: Option<&str>) -> String {
    match reach.filter(|have| is_version(have)) {
        Some(have) if !jumps(spec, installed, newest) && source_of(spec, way).is_some() && is_newer(installed, have) && is_newer(have, newest) => have.to_string(),
        _ => newest.to_string(),
    }
}

/// Whether `newest` is of a later major line than `installed` and the card has its own way across (`VendorSpec::update_major`: OpenCode 1 and a 2 that is out).
fn jumps(spec: &VendorSpec, installed: &str, newest: &str) -> bool {
    spec.update_major.is_some() && is_newer_major(installed, newest)
}
