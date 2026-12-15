//! When a request of an agent to change the mode it works in is answered for the person (the switch `Plan mode without asking`, `agents_may_switch_mode`).
//!
//! An agent that asks to go into Plan mode puts the same card to the person as one that asks to leave it, and the first is a question that only ever takes something away from the agent:
//! a mode that plans, or that asks about everything, lets it do no more than it did. With the switch on the Thread answers that one itself, once, and says so in the Thread (`Switched to Plan mode`) in
//! the place where the card would have stood. Everything that could give the agent more is still the person's: leaving planning (the plan is to be read first and the mode that comes next is
//! chosen on the card), a mode that its card cannot name, and a mode that may change files or run commands unless the mode the agent is in already may and the Thread was given tools to act with.
//!
//! This file is the whole rule, a plain function of what is asked and what stands now, so that it can be held to a table; the engine only calls it (`engine/mode_asks.rs`), and the engine is one
//! program that the window and the session server of a computer both run, so the rule is the same in both. Off, which is how the switch starts, nothing is answered and the card is the one it
//! always was.

use crate::config::ChatTools;
use crate::vendors::power::Level;

/// What a request to change mode asks for, as far as what the agent's card says can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    /// To leave planning and go on, which is also what any request is taken for that the card cannot tell from it: its plan is for the person to read, and the mode that comes next, which may write
    /// files and run commands, is chosen on the card. Never answered.
    LeavePlan,
    /// To go into a mode whose power the card says: `Safe` (it plans, or asks about everything), `Edits` or `Full`, and `Unknown` where the card names no row for the mode.
    Enter(Level),
}

/// What is done with a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    /// The card goes to the person, as it did before the switch.
    Ask,
    /// The person is answered for, with yes once, and the Thread says so.
    Answer,
}

/// Whether the person is asked or answered for. `switch_on` is the person's word, `request` what the agent asks for, `current` the power of the mode that the agent is in now (`Unknown` where
/// its card does not say) and `tools` the level of the Tools setting that this Thread was given (`What agents may do`).
///
/// The answer never gives the agent more than it has: a mode that only plans or asks about everything is the floor of the ladder and is answered whatever stands now; a mode above it is answered only
/// where the mode the agent is in is known and is at least as high, and then only for a Thread that was given the tools to act (`Panes` and `All`), since a level that does not let an agent act is the
/// person's word that nothing is done for the agent either. The level holds back and never lets through: it says what Cursio's own tools may do and nothing of what a mode of the agent's own may.
pub(super) fn decide(switch_on: bool, request: Request, current: Level, tools: ChatTools) -> Decision {
    if !switch_on {
        return Decision::Ask;
    }
    let target = match request {
        Request::LeavePlan => return Decision::Ask,
        Request::Enter(target) => target,
    };
    match target {
        Level::Unknown => Decision::Ask,
        Level::Safe => Decision::Answer,
        Level::Edits | Level::Full => {
            let may_act = matches!(tools, ChatTools::Panes | ChatTools::All);
            if may_act && current != Level::Unknown && !target.above(current) { Decision::Answer } else { Decision::Ask }
        }
    }
}

/// The person's word for this computer, as it is now: the config's switch (`agents_may_switch_mode`, off unless the file says `true`). The engine asks at each request, so a switch of the settings
/// reaches a Thread that is open at the next request it makes.
pub(super) fn by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    config.agents_may_switch_mode
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: [Level; 4] = [Level::Unknown, Level::Safe, Level::Edits, Level::Full];
    const TOOLS: [ChatTools; 4] = [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All];
    const REQUESTS: [Request; 5] =
        [Request::LeavePlan, Request::Enter(Level::Unknown), Request::Enter(Level::Safe), Request::Enter(Level::Edits), Request::Enter(Level::Full)];

    /// Every state that a request can find the Thread in: the mode it is in and the level of its tools.
    fn states() -> Vec<(Level, ChatTools)> {
        LEVELS.iter().flat_map(|current| TOOLS.iter().map(move |tools| (*current, *tools))).collect()
    }

    #[test]
    fn with_the_switch_off_every_request_in_every_state_is_asked_as_it_was_before_the_switch() {
        for request in REQUESTS {
            for (current, tools) in states() {
                assert_eq!(decide(false, request, current, tools), Decision::Ask, "{request:?} in {current:?} with {tools:?}");
            }
        }
    }

    #[test]
    fn leaving_planning_and_a_mode_that_the_card_cannot_name_are_never_answered() {
        for request in [Request::LeavePlan, Request::Enter(Level::Unknown)] {
            for (current, tools) in states() {
                assert_eq!(decide(true, request, current, tools), Decision::Ask, "{request:?} in {current:?} with {tools:?}");
            }
        }
    }

    #[test]
    fn a_mode_that_only_plans_or_asks_about_everything_is_answered_in_every_state() {
        for (current, tools) in states() {
            assert_eq!(decide(true, Request::Enter(Level::Safe), current, tools), Decision::Answer, "in {current:?} with {tools:?}");
        }
    }

    /// The whole of what a mode that acts is answered in, written out: the mode asked for, the mode the agent is in, the level of the tools. Every other state of the two modes is asked.
    #[test]
    fn a_mode_that_acts_is_answered_only_from_a_mode_that_already_may_and_with_tools_to_act() {
        const ANSWERED: [(Level, Level, ChatTools); 6] = [
            (Level::Edits, Level::Edits, ChatTools::Panes),
            (Level::Edits, Level::Edits, ChatTools::All),
            (Level::Edits, Level::Full, ChatTools::Panes),
            (Level::Edits, Level::Full, ChatTools::All),
            (Level::Full, Level::Full, ChatTools::Panes),
            (Level::Full, Level::Full, ChatTools::All),
        ];
        for target in [Level::Edits, Level::Full] {
            for (current, tools) in states() {
                let want = if ANSWERED.contains(&(target, current, tools)) { Decision::Answer } else { Decision::Ask };
                assert_eq!(decide(true, Request::Enter(target), current, tools), want, "{target:?} from {current:?} with {tools:?}");
            }
        }
    }

    /// The rule that the rest of the table is a case of: what is answered never lets the agent do more than the mode it is in does, unless that mode is the floor, which asks about all of it.
    #[test]
    fn nothing_that_is_answered_gives_the_agent_more_than_it_has() {
        for on in [false, true] {
            for request in REQUESTS {
                for (current, tools) in states() {
                    if decide(on, request, current, tools) != Decision::Answer {
                        continue;
                    }
                    let Request::Enter(target) = request else { panic!("leaving planning is answered from {current:?} with {tools:?}") };
                    assert!(on, "the switch is off and {request:?} is answered");
                    assert!(target == Level::Safe || (current != Level::Unknown && !target.above(current)), "{target:?} is answered from {current:?}");
                    assert!(target == Level::Safe || matches!(tools, ChatTools::Panes | ChatTools::All), "{target:?} is answered with {tools:?}");
                }
            }
        }
    }
}
