//! The words of the three buttons of a shell command's permission: what will happen, not what is allowed. `Run` lets the one command go, `Always run` is the quiet button that keeps
//! such commands going (`always_words`), and `Skip` lets this one pass. Every other ask (an edit, a network call, any other tool) keeps `Allow`, `Reject` and `Always allow`,
//! and the agent's own words stay wherever it gave them (a card that is a list of its own offers, the question of an extension, a plan).

/// The primary button of a shell command's ask.
pub(super) const RUN: &str = tr_const!("Run");
/// The button that lets a shell command pass.
pub(super) const SKIP: &str = tr_const!("Skip");
/// The quiet button where nothing is said of what it covers (`always_words::words_as`).
pub(super) const ALWAYS_RUN: &str = tr_const!("Always run");

/// Whether the call that asks is a shell command: the kind that the permission's call has (`execute`, as `permission_question` reads it).
pub(super) fn is_shell(kind: &str) -> bool {
    kind == "execute"
}
