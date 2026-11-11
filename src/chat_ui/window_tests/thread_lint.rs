//! What the lints of the Thread's gaps and edges (`thread_gaps_lint`, `thread_edges_lint`) share: how an offender is told, and how a lint is held to
//! the list of those that are known and not mended yet. A lint prints every number that is outside its set (`tests/thread_set.rs`) with the state, the
//! width and the two things, and is red while there is one that the list does not name; a row of the list that nothing matches any more is red too, so
//! the list only shrinks.

use crate::chat_ui::tests::thread_set::TOLERANCE;

/// A gap or an edge that is outside the set of its level.
#[derive(Clone, Debug)]
pub(super) struct Offender {
    pub scene: &'static str,
    pub width: f32,
    /// What was measured: `row`, `block`, `item`, `dock`, `width` (a gap that moves with the width), `left`, `right`.
    pub level: &'static str,
    /// The thing over a gap, or the thing whose edge it is.
    pub above: String,
    /// The thing under a gap, and none for an edge.
    pub below: String,
    /// The number that was measured.
    pub pt: f32,
    /// The set it was held to, as words.
    pub allowed: String,
}

impl Offender {
    pub(super) fn words(&self) -> String {
        let between = if self.below.is_empty() { self.above.clone() } else { format!("{} and {}", self.above, self.below) };
        let at = if self.width == 0.0 { "every width".to_string() } else { self.width.to_string() };
        format!("{} @ {at}: {} {:.2} at {between}; the set: {}", self.scene, self.level, self.pt, self.allowed)
    }
}

/// An offender that is known and stays until it is mended, with the reason that it was not mended. It is known at the number that it was seen at: one
/// that moves to another number is a new offender.
pub(super) struct Known {
    /// The state it is in, or `*` for every state.
    pub scene: &'static str,
    /// The width it is at, or 0 for every width.
    pub width: f32,
    pub level: &'static str,
    pub above: &'static str,
    pub below: &'static str,
    pub pt: f32,
    pub why: &'static str,
}

impl Known {
    fn is(&self, one: &Offender) -> bool {
        (self.scene == "*" || self.scene == one.scene)
            && (self.width == 0.0 || self.width == one.width)
            && self.level == one.level
            && self.above == one.above
            && self.below == one.below
            && (self.pt - one.pt).abs() <= TOLERANCE
    }

    fn words(&self) -> String {
        format!("{} @ {}: {} {:.2} at {} and {} ({})", self.scene, self.width, self.level, self.pt, self.above, self.below, self.why)
    }
}

/// Holds what was found to what is known. Every offender is printed; the lint is red for one that is not known and for a known one that is not there.
pub(super) fn hold(what: &str, found: &[Offender], known: &[Known]) {
    let new: Vec<String> = found.iter().filter(|one| !known.iter().any(|row| row.is(one))).map(Offender::words).collect();
    let known_found = found.len() - new.len();
    let mended: Vec<String> = known.iter().filter(|row| !found.iter().any(|one| row.is(one))).map(Known::words).collect();
    for line in &new {
        eprintln!("{what}: outside the set: {line}");
    }
    eprintln!("{what}: {} outside the set, {known_found} of them known", found.len());
    assert!(new.is_empty(), "{what}: {} outside the set and not known:\n{}", new.len(), new.join("\n"));
    assert!(mended.is_empty(), "{what}: known and not there any more, take the row out of the list of what is known:\n{}", mended.join("\n"));
}
