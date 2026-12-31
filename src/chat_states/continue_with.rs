//! Where a Thread goes on when its agent has hit a limit and no other account of that agent is ready: with the next agent that is.
//!
//! The limit line of a failed turn offers `Switch account` where another account of the same agent is ready, and the retry where it is not,
//! which asks again while the limit holds. This is the choice behind a third button, `Continue with Codex`: which agent a Thread that is
//! stopped can go on with, as a pure function of five facts (`next_ready_agent`), and the words and the shape of what the window tells the
//! Thread for it (`Next`, `NextSource`). The press itself is the list of agents' own (`ChatEvent::PickAgent`, `Workspace::pick_agent`, which
//! goes on in the same pane with the old messages above `Continued with Codex`): nothing here starts an agent.
//!
//! The card that says an agent is not signed in has the same way on (his A916a, «А почему продолжить в Клауд коде. А если нет его. А если вообще больше ничего нет»):
//! `Continue with NAME` for the agent used last, a chevron that opens every agent that is ready where there are two or more (`ready_list`: the whole list, in the
//! order of the button), and one quiet line where none is (`Next::ready` is empty). The limit line reads the first of the list only.
//!
//! An agent is ready for this when its program is here, it is not said to be signed out (`welcome::plan::Dot::serves`: one that is here and has not
//! said it is signed out is served, as the first screen has it, though its mark says `Found` and not `Ready`), and the plan it told of has no full window (`limits::said_for`, which only
//! Claude Code and Codex fill in; every other agent counts as having room). It is never the agent that is limited. The order is the agent used
//! last first, then the order of the cards (`VendorId::ALL`).

use crate::catalogue::State;
use crate::limits::Said;
use crate::vendors::VendorId;
use std::rc::Rc;

/// What is known of one agent that a Thread could go on with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub agent: VendorId,
    /// Its program is on this computer.
    pub installed: bool,
    /// It is not known to be signed out.
    pub signed_in: bool,
    /// It told that a window of its plan is full and has not reset (`is_full`).
    pub full: bool,
}

impl Candidate {
    /// Whether the Thread can go on with this agent, as far as these facts say.
    pub fn ready(&self) -> bool {
        self.installed && self.signed_in && !self.full
    }
}

/// Every agent that a Thread that is limited with `limited` can go on with: the ones that are ready, never `limited` itself, each once, the one used last first
/// (`last_used` lists the agents, the latest first) and then the order of the cards. Empty where no agent is ready. `limited` is none for a Thread whose agent is
/// not one of the cards (one that the person wrote an entry for): any agent that is ready may then be listed.
pub fn ready_list(limited: Option<VendorId>, candidates: &[Candidate], last_used: &[VendorId]) -> Vec<VendorId> {
    let card = |agent: VendorId| VendorId::ALL.iter().position(|each| *each == agent).unwrap_or(usize::MAX);
    let used = |agent: VendorId| last_used.iter().position(|each| *each == agent).unwrap_or(usize::MAX);
    let mut ready: Vec<VendorId> = candidates.iter().filter(|candidate| Some(candidate.agent) != limited && candidate.ready()).map(|candidate| candidate.agent).collect();
    // The two keys tell every agent from every other, so an agent that was told twice stands twice in a row and is dropped by `dedup`.
    ready.sort_by_key(|agent| (used(*agent), card(*agent)));
    ready.dedup();
    ready
}

/// The agent that a Thread that is limited with `limited` goes on with: the first of `ready_list`. None where no agent is ready. Only the tests read it now: the window lists every
/// ready agent (`ready_list`), so in the app it is dead code (the gate's clippy said so when the sign-in card began to list them all).
#[cfg(test)]
pub fn next_ready_agent(limited: Option<VendorId>, candidates: &[Candidate], last_used: &[VendorId]) -> Option<VendorId> {
    ready_list(limited, candidates, last_used).first().copied()
}

/// How an agent that the catalogue has stands, as the two facts that `next_ready_agent` reads: whether it is installed and whether it is
/// signed in. An agent whose check failed is not one to hand a Thread to; one that was never asked is here and has not said it is signed out.
pub fn standing_of(state: &State) -> (bool, bool) {
    match state {
        State::NotFound => (false, false),
        State::Found | State::Ready => (true, true),
        State::NeedsSignIn | State::Failed(_) => (true, false),
    }
}

/// Whether an agent told that a window of its plan is full: one of its windows (the five hours, the week and the month) is used up. `limits::said`
/// leaves out a window that has reset, so what is said is live. What an agent has not told is not full (only Claude Code and Codex tell), and
/// one that has told less than all of it is not either.
pub fn is_full(said: Option<&Said>) -> bool {
    said.is_some_and(|said| [&said.five, &said.week, &said.month].into_iter().flatten().any(|part| part.percent >= 100))
}

/// Whether the agent that stopped says, and says it freshly, that it has room: at least one window of its plan is told, none is full, and it
/// was told within the last minutes (`Said::old` is none). That is the limit LIFTING while its line is shown, and the line then goes back to
/// the retry, which will work. What the agent has not told (every agent but Claude Code and Codex), and what it told long ago, is not known,
/// and the limit is taken to hold.
pub fn has_room(said: &Said) -> bool {
    said.old.is_none() && (said.five.is_some() || said.week.is_some() || said.month.is_some()) && !is_full(Some(said))
}

/// An agent that a Thread can go on with: the card it is, the id that the list of agents knows it by, and the name that its row says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub vendor: VendorId,
    /// What the catalogue and the config know it by (`claude-code`): the id that `ChatEvent::PickAgent` carries.
    pub id: String,
    /// What the catalogue calls it (`Claude Code`): the name of its row in the list of agents.
    pub name: String,
}

/// What the window tells a Thread that cannot go on with its own agent (stopped at a limit, or at the card that asks to sign in): every agent it could go on with, and
/// whether the agent itself says that it has room again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Next {
    /// The agents that are ready, in the order of `ready_list`: the first is the one that the button names, and where there are more they are behind its chevron. Empty
    /// where no agent is ready.
    pub ready: Vec<Ready>,
    /// The agent that stopped told, freshly, that it has room (`has_room`): its limit lifted, and the limit line goes back to the retry, which works. Only the limit line
    /// reads it; the card that asks to sign in has no limit.
    pub lifted: bool,
}

/// Where the window gets it from, when the Thread asks (once for a limit line that owns its button, and for each frame of a card that asks to sign in). None where the
/// Thread cannot be switched from here (it is on another computer, or it is a Manager's); where no agent is ready the list is empty.
pub type NextSource = Rc<dyn Fn(&gpui_kit::App) -> Option<Next>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firstrun::{Probe, Row};
    use crate::limits::{Limits, Window};
    use crate::welcome::plan::Dot;
    use crate::welcome::{Agent, Standing};

    const THREE: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Gemini];
    const NOW: i64 = 1_790_000_000;

    fn candidates(installed: [bool; 3], signed_in: [bool; 3], full: [bool; 3]) -> Vec<Candidate> {
        (0..3).map(|at| Candidate { agent: THREE[at], installed: installed[at], signed_in: signed_in[at], full: full[at] }).collect()
    }

    fn bits(of: usize) -> [bool; 3] {
        [of & 1 != 0, of & 2 != 0, of & 4 != 0]
    }

    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

    /// The answer worked out the long way round, from the definition in the module's own words: every agent that could be chosen, put in the
    /// order of "used last, then the cards", and the first of those that is ready.
    fn by_the_definition(limited: usize, installed: [bool; 3], signed_in: [bool; 3], full: [bool; 3], used: &[usize]) -> Option<VendorId> {
        let mut listed: Vec<(usize, usize)> = Vec::new();
        for (at, agent) in THREE.iter().enumerate() {
            let used_at = used.iter().position(|each| *each == at).unwrap_or(99);
            let card_at = VendorId::ALL.iter().position(|each| each == agent).unwrap();
            listed.push((used_at * 100 + card_at, at));
        }
        listed.sort();
        listed.into_iter().map(|(_, at)| at).find(|&at| at != limited && installed[at] && signed_in[at] && !full[at]).map(|at| THREE[at])
    }

    #[test]
    fn every_combination_of_the_five_facts_for_three_agents_has_the_answer_of_the_definition() {
        let mut cases = 0;
        for (limited, limited_agent) in THREE.iter().enumerate() {
            for installed in 0..8 {
                for signed_in in 0..8 {
                    for full in 0..8 {
                        // What was used last: every order, and the cases of only one used, and of none.
                        let mut uses: Vec<Vec<usize>> = ORDERS.iter().map(|order| order.to_vec()).collect();
                        uses.extend([vec![0], vec![1], vec![2], vec![]]);
                        for used in uses {
                            let last_used: Vec<VendorId> = used.iter().map(|at| THREE[*at]).collect();
                            let facts = candidates(bits(installed), bits(signed_in), bits(full));
                            let got = next_ready_agent(Some(*limited_agent), &facts, &last_used);
                            let want = by_the_definition(limited, bits(installed), bits(signed_in), bits(full), &used);
                            assert_eq!(got, want, "limited {limited}, installed {installed:03b}, signed in {signed_in:03b}, full {full:03b}, used {used:?}");
                            cases += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 3 * 8 * 8 * 8 * 10, "every case was looked at");
    }

    #[test]
    fn the_limited_agent_is_never_the_answer_and_an_agent_that_is_not_ready_is_never_either() {
        let all_ready = candidates([true; 3], [true; 3], [false; 3]);
        for limited in THREE {
            let got = next_ready_agent(Some(limited), &all_ready, &[limited]).expect("two others are ready");
            assert_ne!(got, limited);
        }
        // Not installed, signed out, or its plan full: each takes an agent out, and what is left is the answer.
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &candidates([true, false, true], [true; 3], [false; 3]), &[]), Some(VendorId::Gemini), "not installed");
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &candidates([true; 3], [true, false, true], [false; 3]), &[]), Some(VendorId::Gemini), "signed out");
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &candidates([true; 3], [true; 3], [false, true, false]), &[]), Some(VendorId::Gemini), "its plan is full");
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &candidates([true; 3], [true; 3], [false, true, true]), &[]), None, "none is ready");
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &[], &[]), None, "nothing is known of any agent");
        // A Thread whose agent is none of the cards has no agent to leave out: the first that is ready.
        assert_eq!(next_ready_agent(None, &candidates([true; 3], [true; 3], [false; 3]), &[]), Some(VendorId::Claude));
    }

    #[test]
    fn the_agent_used_last_comes_first_and_the_cards_settle_the_rest() {
        let all_ready = candidates([true; 3], [true; 3], [false; 3]);
        // Nothing used: the order of the cards, which is Claude, Codex, ... Gemini.
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &all_ready, &[]), Some(VendorId::Codex));
        assert_eq!(next_ready_agent(Some(VendorId::Codex), &all_ready, &[]), Some(VendorId::Claude));
        // The one used last wins over the cards, whatever the cards say.
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &all_ready, &[VendorId::Gemini, VendorId::Codex]), Some(VendorId::Gemini));
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &all_ready, &[VendorId::Codex, VendorId::Gemini]), Some(VendorId::Codex));
        // One that was used and is not ready is passed over for one that was used before it.
        let gemini_gone = candidates([true, true, false], [true; 3], [false; 3]);
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &gemini_gone, &[VendorId::Gemini, VendorId::Codex]), Some(VendorId::Codex));
        // An agent used that is among the candidates twice is still one agent.
        let twice = [all_ready[1], all_ready[1], all_ready[2]];
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &twice, &[]), Some(VendorId::Codex));
    }

    #[test]
    fn two_ready_agents_give_a_list_of_both_with_the_one_used_last_first_one_gives_a_list_of_one_and_none_an_empty_list() {
        let all_ready = candidates([true; 3], [true; 3], [false; 3]);
        // Claude is the one that asks: Codex and Gemini are ready, and with nothing used the order of the cards is the order.
        assert_eq!(ready_list(Some(VendorId::Claude), &all_ready, &[]), [VendorId::Codex, VendorId::Gemini]);
        // The one used last is first, whatever the cards say, and the first of the list is what `next_ready_agent` gives.
        assert_eq!(ready_list(Some(VendorId::Claude), &all_ready, &[VendorId::Gemini]), [VendorId::Gemini, VendorId::Codex]);
        assert_eq!(ready_list(Some(VendorId::Claude), &all_ready, &[VendorId::Codex, VendorId::Gemini]), [VendorId::Codex, VendorId::Gemini]);
        assert_eq!(next_ready_agent(Some(VendorId::Claude), &all_ready, &[VendorId::Gemini]), Some(VendorId::Gemini));
        // An agent that is not ready is not in the list, and one that is ready stands alone in it.
        assert_eq!(ready_list(Some(VendorId::Claude), &candidates([true, true, false], [true; 3], [false; 3]), &[]), [VendorId::Codex], "Gemini is not here");
        assert_eq!(ready_list(Some(VendorId::Claude), &candidates([true; 3], [true, false, true], [false; 3]), &[]), [VendorId::Gemini], "Codex is signed out");
        // None ready, and nothing known, are the empty list (a card then says so).
        assert!(ready_list(Some(VendorId::Claude), &candidates([true; 3], [true; 3], [false, true, true]), &[]).is_empty(), "the others are full");
        assert!(ready_list(Some(VendorId::Claude), &[], &[]).is_empty(), "nothing is known of any agent");
        // One that was told twice is one agent; a Thread whose agent is none of the cards leaves none out; the agent that asks is never in the list.
        let twice = [all_ready[1], all_ready[1], all_ready[2]];
        assert_eq!(ready_list(Some(VendorId::Claude), &twice, &[]), [VendorId::Codex, VendorId::Gemini]);
        assert_eq!(ready_list(None, &all_ready, &[]), THREE);
        for asking in THREE {
            assert!(!ready_list(Some(asking), &all_ready, &[asking]).contains(&asking), "{asking:?} asks and is not offered");
        }
    }

    #[test]
    fn all_nine_agents_are_known_to_the_card_order_and_only_the_limited_one_is_left_out() {
        let every: Vec<Candidate> = VendorId::ALL.iter().map(|&agent| Candidate { agent, installed: true, signed_in: true, full: false }).collect();
        for limited in VendorId::ALL {
            let got = next_ready_agent(Some(limited), &every, &[]).expect("eight others");
            let want = VendorId::ALL.iter().copied().find(|agent| *agent != limited).unwrap();
            assert_eq!(got, want, "the first card that is not {limited:?}");
        }
    }

    #[test]
    fn a_state_of_the_catalogue_is_ready_exactly_where_the_first_screen_says_the_agent_is_ready() {
        // MENDED to the new fact (build231, item 3): the first screen's dot is read from the model of how each agent is (`welcome::plan::Dot::of_row`) and the
        // first run has no `Phase` of its own any more, so the four states are the four rows that the first run can find an agent as. The rule they must agree with is the same.
        let answered = |signed_in| Probe::Answered { version: Some("1.0".into()), signed_in: Some(signed_in) };
        for (state, here, probe) in [(State::NotFound, false, Probe::Pending), (State::Found, true, Probe::Pending), (State::NeedsSignIn, true, answered(false)), (State::Ready, true, answered(true))] {
            let row = Row { agent: Agent::Claude, here, program: None, probe, hooks: Standing::Done };
            let (installed, signed_in) = standing_of(&state);
            // Mended to the new fact (b4738): the first screen's dot says `Found` for an agent that is here and has said nothing of being signed in, and `serves` is the old "here and not
            // known to be signed out" that this candidate has always been.
            assert_eq!(installed && signed_in, Dot::of_row(&row).serves(), "{state:?}");
            assert_eq!(installed, state.can_start(), "{state:?}: installed is what a chat can start from");
        }
        // A check that failed is here and is not an agent to hand a Thread to.
        assert_eq!(standing_of(&State::Failed("it did not answer".into())), (true, false));
    }

    fn window(used: f32, resets_at: i64) -> Option<Window> {
        Some(Window { used, resets_at })
    }

    #[test]
    fn a_plan_is_full_when_a_window_that_has_not_reset_is_used_up_and_is_not_when_nothing_was_told() {
        let said = |five_hour, week| crate::limits::said(&Limits { pools: Vec::new(), five_hour, week, month: None, seen_at: NOW, plan: None }, NOW, 0);
        assert!(!is_full(None), "an agent that told nothing has room");
        assert!(!is_full(said(None, None).as_ref()), "and so has one that told no window");
        assert!(is_full(said(window(100.0, NOW + 60), None).as_ref()), "the five hours are full");
        assert!(is_full(said(window(12.0, NOW + 60), window(100.0, NOW + 3 * 86_400)).as_ref()), "the week is full");
        assert!(!is_full(said(window(99.0, NOW + 60), window(40.0, NOW + 86_400)).as_ref()), "not used up");
        assert!(!is_full(said(window(100.0, NOW - 1), None).as_ref()), "a window that reset is a new one, of which nothing is known");
        assert!(!is_full(said(window(100.0, NOW), None).as_ref()), "one that resets at this second has reset");
        assert!(is_full(said(window(250.0, NOW + 1), None).as_ref()), "more than all of it is full");
    }

    #[test]
    fn an_agent_has_room_when_it_told_freshly_that_no_window_of_its_plan_is_full_and_not_otherwise() {
        let said = |five_hour, week, seen_at| crate::limits::said(&Limits { pools: Vec::new(), five_hour, week, month: None, seen_at, plan: None }, NOW, 0).expect("a window that has not reset is said");
        assert!(has_room(&said(window(12.0, NOW + 3600), None, NOW)), "told just now, with room: the limit has lifted");
        assert!(has_room(&said(window(12.0, NOW + 3600), window(40.0, NOW + 86_400), NOW - 60)), "told a minute ago is still fresh");
        assert!(!has_room(&said(window(100.0, NOW + 3600), None, NOW)), "the five hours are used up: the limit holds");
        assert!(!has_room(&said(window(12.0, NOW + 3600), window(100.0, NOW + 86_400), NOW)), "the week is used up: the limit holds");
        assert!(!has_room(&said(window(12.0, NOW + 3600), None, NOW - 1200)), "what was told twenty minutes ago says nothing of now: the limit is taken to hold");
        assert!(!has_room(&said(window(100.0, NOW + 3600), None, NOW - 1200)), "old and full is not room either");
    }
}
