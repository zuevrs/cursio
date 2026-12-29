//! A list that an agent says with nothing in it, where a whole one stands, is not believed the first time it is said.
//!
//! The commands of an agent (the `/` menu) and the options of its settings (the chips) are said whole, each time. A list with nothing in it over a list that had something is, far
//! oftener than not, an agent between two states (a reload, a sign-in, a read of its own files that failed) and not one that has lost everything: believed at once, the menu and the
//! chips go for as long as the next list takes, and a person who was typing `/` or reaching for a chip finds nothing there. The second empty list in a row is the agent's word, and a list
//! with something in it, said between, begins the doubt again; the context ring believes a second report of a count that fell the same way (`chat::readout::hold`), and an answer to
//! a change that lists no usable option already leaves the chips as they are (`names_options`).

/// What is done with a list that was just said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// It is the list.
    Take,
    /// It is not believed yet: what stands stays.
    Hold,
}

/// Whether the last list that the agent said of each kind had nothing in it and was not believed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Doubts {
    pub(super) commands: bool,
    pub(super) options: bool,
}

/// What to do with a list that was just said. `held` is whether a list with something in it stands, `said` whether the list that came has something in it, and `doubted` whether the
/// list before it was an empty one that was not believed. The second answer is the doubt that goes on to the next list.
pub(super) fn judge(held: bool, said: bool, doubted: bool) -> (Verdict, bool) {
    match (held, said, doubted) {
        // A list with something in it is the list, whatever stood.
        (_, true, _) => (Verdict::Take, false),
        // Nothing stands: there is nothing to lose, and nothing to tell.
        (false, false, _) => (Verdict::Take, false),
        (true, false, false) => (Verdict::Hold, true),
        (true, false, true) => (Verdict::Take, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each row is `(held, said, doubted)` and what comes of it, one row for every state a list can be said in.
    #[test]
    fn a_list_with_nothing_in_it_is_believed_when_it_is_said_the_second_time_in_a_row() {
        let table = [
            ((true, true, false), (Verdict::Take, false), "a list over a list"),
            ((true, true, true), (Verdict::Take, false), "a list after a doubted empty one ends the doubt"),
            ((false, true, false), (Verdict::Take, false), "the first list"),
            ((false, false, false), (Verdict::Take, false), "nothing over nothing"),
            ((false, false, true), (Verdict::Take, false), "nothing over nothing, whatever was doubted"),
            ((true, false, false), (Verdict::Hold, true), "the first empty list over a whole one"),
            ((true, false, true), (Verdict::Take, false), "the second empty list in a row"),
        ];
        for ((held, said, doubted), want, what) in table {
            assert_eq!(judge(held, said, doubted), want, "{what}");
        }
    }

    #[test]
    fn a_run_of_lists_is_believed_the_way_each_step_says() {
        // (said something, taken) for a list that stood at the start.
        let run = [(false, false), (false, true), (true, true), (false, false), (true, true), (false, false), (false, true), (false, true)];
        let (mut held, mut doubted) = (true, false);
        for (step, (said, taken)) in run.into_iter().enumerate() {
            let (verdict, next) = judge(held, said, doubted);
            assert_eq!(verdict == Verdict::Take, taken, "step {step}");
            doubted = next;
            if verdict == Verdict::Take {
                held = said;
            }
        }
    }
}
