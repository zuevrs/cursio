/// A launch is provisional until the destination can accept input. Once
/// accepted, even a subsequent disconnect belongs to the new conversation.
#[derive(Debug, PartialEq)]
pub(super) enum Outcome<T> {
    Wait,
    Commit,
    Restore(T),
    Gone,
}

pub(super) struct Launch<T>(Option<T>);

impl<T> Launch<T> {
    pub(super) fn new(original: T) -> Self {
        Self(Some(original))
    }

    pub(super) fn pending(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn hear(&mut self, current: bool, ready: bool, ended: bool) -> Outcome<T> {
        let Some(original) = self.0.take() else { return Outcome::Gone };
        if !current {
            return Outcome::Gone;
        }
        // A batched Hello and shutdown never exposed a live destination.
        if ended {
            return Outcome::Restore(original);
        }
        if ready {
            return Outcome::Commit;
        }
        self.0 = Some(original);
        Outcome::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnect_in_the_ready_batch_precedes_commit() {
        let mut launch = Launch::new("source");
        assert_eq!(launch.hear(true, true, true), Outcome::Restore("source"));
        assert_eq!(launch.hear(true, true, false), Outcome::Gone);
    }

    #[test]
    fn failed_launch_returns_ownership_once_and_retry_commits() {
        let mut first = Launch::new(String::from("source"));
        assert_eq!(first.hear(true, false, false), Outcome::Wait);
        let Outcome::Restore(original) = first.hear(true, false, true) else { panic!() };
        let mut retry = Launch::new(original);
        assert_eq!(first.hear(true, true, false), Outcome::Gone);
        assert_eq!(retry.hear(true, true, false), Outcome::Commit);
        assert!(!retry.pending());
        assert_eq!(retry.hear(true, false, true), Outcome::Gone);
    }

    #[test]
    fn a_replaced_destination_cannot_roll_back_a_later_choice() {
        let mut launch = Launch::new(());
        assert_eq!(launch.hear(false, false, true), Outcome::Gone);
        assert_eq!(launch.hear(true, false, true), Outcome::Gone);
    }
}
