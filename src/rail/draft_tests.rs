//! The unsent reply of a card: which agent it is for, and that it comes back with its words and its caret and goes to no other card.

use super::*;
use crate::rail::{Gone, Look, Outside};
use std::collections::HashMap;

fn agent(host: Option<&str>, pane: u32, name: &str) -> Agent {
    Agent {
        key: (host.map(str::to_string), pane),
        name: name.to_string(),
        seat: None,
        place: None,
        look: Look::Working,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

/// The agent of pane `pane` of this computer, with no session said.
fn here(pane: u32) -> Target {
    Target::new(None, pane)
}

/// The agent of pane `pane` of the computer `host`.
fn on(host: &str, pane: u32) -> Target {
    Target::new(Some(host), pane)
}

/// A reply that was typed and left with the caret at its end.
fn said(text: &str) -> Reply {
    Reply::new(text, text.len())
}

fn thread(target: Target, session: &str) -> Target {
    target.in_thread(Some(session))
}

// ---- what tells one agent from another ------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_card_is_keyed_by_its_computer_its_pane_and_the_thread_its_agent_told() {
    let ours = Target::of(&agent(Some("studio"), 7, "Claude Code"), Some("s-1")).expect("a card that has a reply");
    assert_eq!(ours, thread(on("studio", 7), "s-1"));
    assert_ne!(ours, thread(here(7), "s-1"), "this computer is not the studio");
    assert_ne!(ours, thread(on("studio", 8), "s-1"), "another pane is another agent");
    assert_ne!(ours, thread(on("studio", 7), "s-2"), "another session is another Thread");
    assert_ne!(ours, on("studio", 7), "a Thread that is known is not one that is not");
}

#[test]
fn a_computer_or_a_session_with_no_word_in_it_is_none() {
    assert_eq!(Target::new(Some(""), 3), here(3), "the Thread's own draft says \"\" for this computer, and so does the rail with none");
    assert_eq!(here(3).in_thread(Some("")), here(3).in_thread(None));
}

#[test]
fn a_target_tells_the_session_it_is_in_and_none_where_it_is_not_known() {
    assert_eq!(here(3).session(), None);
    assert_eq!(thread(here(3), "s-1").session(), Some("s-1"));
    assert_eq!(here(3).in_thread(Some("")).session(), None, "a word with nothing in it is no session");
    assert_eq!(thread(here(3), "s-1").in_thread(None).session(), None);
}

#[test]
fn a_card_with_no_reply_has_no_target() {
    assert!(Target::of(&agent(None, 1, "Codex"), None).is_some());
    let mut outside = agent(None, 2, "Codex");
    outside.outside = Some(Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
    assert_eq!(Target::of(&outside, None), None, "an agent that runs outside Cursio has no pane to answer in");
    let mut gone = agent(Some("studio"), 3, "Codex");
    gone.gone = Some(Gone { last_seen_secs: None, agents: 0, waiting: 0, why: None, stuck: false });
    assert_eq!(Target::of(&gone, None), None, "the entry of a computer that cannot be reached has none");
    let mut runs = agent(None, 4, "Codex");
    runs.key = (None, crate::runs_inbox::ENTRY);
    assert_eq!(Target::of(&runs, None), None, "the entry of the schedules' runs lists runs and has no reply");
}

#[test]
fn an_unknown_thread_fits_any_and_two_known_ones_are_the_same_only_when_equal() {
    let (unknown, a, b) = (here(1), thread(here(1), "a"), thread(here(1), "b"));
    assert!(unknown.same_thread(&a) && a.same_thread(&unknown) && unknown.same_thread(&unknown));
    assert!(a.same_thread(&a));
    assert!(!a.same_thread(&b) && !b.same_thread(&a), "two Threads that are known and differ are two");
    assert!(a.same_agent(&b), "they are still the same pane");
    assert!(!a.same_thread(&thread(here(2), "a")), "the same session in another pane is not this pane");
    assert!(!a.same_thread(&thread(on("studio", 1), "a")), "nor on another computer");
    assert!(!here(1).same_agent(&on("studio", 1)));
}

#[test]
fn the_name_of_an_agent_is_no_part_of_who_it_is() {
    let one = Target::of(&agent(None, 4, "Codex"), None).unwrap();
    let renamed = Target::of(&agent(None, 4, "Codex (review)"), None).unwrap();
    assert_eq!(one, renamed, "an agent that is called another thing as it works is the same agent");
    let twin = Target::of(&agent(None, 5, "Codex"), None).unwrap();
    assert!(!one.same_agent(&twin), "two agents that are called alike are two");
}

// ---- two agents with the same name ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn two_agents_called_alike_keep_each_the_reply_typed_for_it() {
    let mut drafts = Drafts::default();
    let one = Target::of(&agent(None, 3, "Claude Code"), None).unwrap();
    let two = Target::of(&agent(None, 4, "Claude Code"), None).unwrap();
    assert_eq!(drafts.turn(None, Some(&one)), Turn::Clear);
    assert_eq!(drafts.turn(Some((&one, said("fix the build"))), Some(&two)), Turn::Clear, "nothing was typed for the second");
    assert_eq!(drafts.turn(Some((&two, said("and add a test"))), Some(&one)), Turn::Set(said("fix the build")));
    assert_eq!(drafts.turn(Some((&one, said("fix the build"))), Some(&two)), Turn::Set(said("and add a test")));
}

#[test]
fn the_same_pane_number_on_two_computers_is_two_agents() {
    let mut drafts = Drafts::default();
    let mine = Target::of(&agent(None, 3, "Codex"), None).unwrap();
    let studio = Target::of(&agent(Some("studio"), 3, "Codex"), None).unwrap();
    let pc = Target::of(&agent(Some("pc"), 3, "Codex"), None).unwrap();
    drafts.keep(&studio, said("for the studio"));
    assert_eq!(drafts.recall(&mine), None);
    assert_eq!(drafts.recall(&pc), None);
    drafts.keep(&pc, said("for the pc"));
    assert_eq!(drafts.recall(&studio), Some(said("for the studio")));
    assert_eq!(drafts.recall(&pc), Some(said("for the pc")));
}

#[test]
fn two_panes_that_say_the_same_session_have_a_reply_each_while_both_are_there() {
    let mut drafts = Drafts::default();
    let (one, two) = (thread(here(1), "s"), thread(here(2), "s"));
    drafts.keep(&one, said("in the first"));
    drafts.keep(&two, said("in the second"));
    drafts.sweep(&[one.clone(), two.clone()]);
    assert_eq!(drafts.recall(&one), Some(said("in the first")));
    assert_eq!(drafts.recall(&two), Some(said("in the second")));
}

// ---- text and caret across a card that turns --------------------------------------------------------------------------------------------------------------

#[test]
fn a_reply_comes_back_with_its_words_and_its_caret_when_its_card_is_shown_again() {
    let mut drafts = Drafts::default();
    let (a, b) = (here(1), here(2));
    let typed = Reply::new("deploy the staging branch", 7);
    assert_eq!(drafts.turn(Some((&a, typed.clone())), Some(&b)), Turn::Clear);
    let Turn::Set(back) = drafts.turn(Some((&b, Reply::default())), Some(&a)) else { panic!("the reply of the first card comes back") };
    assert_eq!(back.text(), "deploy the staging branch");
    assert_eq!(back.caret(), 7, "the caret is where it was left: after \"deploy \"");
}

#[test]
fn a_card_that_is_refreshed_for_the_same_agent_leaves_the_field_alone() {
    let mut drafts = Drafts::default();
    let a = here(1);
    assert_eq!(drafts.turn(Some((&a, said("half a reply"))), Some(&a)), Turn::Stay);
    assert_eq!(drafts.turn(Some((&a, said("half a reply, and more"))), Some(&a)), Turn::Stay);
    assert_eq!(drafts.recall(&a), Some(said("half a reply, and more")), "what the field held at the last turn is what is kept");
}

#[test]
fn a_card_that_comes_to_know_the_session_of_its_agent_keeps_the_reply_and_tells_the_next_thread_apart() {
    let mut drafts = Drafts::default();
    let known = thread(here(1), "s");
    assert_eq!(drafts.turn(Some((&here(1), said("almost"))), Some(&known)), Turn::Stay);
    let other = thread(here(1), "t");
    assert_eq!(drafts.turn(Some((&known, said("almost"))), Some(&other)), Turn::Clear, "the same pane, in a Thread that is not the one it was written in");
    assert_eq!(drafts.turn(Some((&other, Reply::default())), Some(&known)), Turn::Set(said("almost")), "and the first Thread has it back");
}

#[test]
fn a_session_that_flickers_to_none_does_not_lose_the_reply() {
    let mut drafts = Drafts::default();
    let known = thread(here(1), "s");
    drafts.keep(&known, said("still here"));
    assert_eq!(drafts.turn(Some((&known, said("still here"))), Some(&here(1))), Turn::Stay, "a program that begins again says no session for a moment");
    assert_eq!(drafts.recall(&known), Some(said("still here")));
    drafts.keep(&here(1), said("still here, and more"));
    assert_eq!(drafts.recall(&known), Some(said("still here, and more")), "what was typed in the gap is for the same Thread");
}

#[test]
fn a_session_that_goes_through_none_to_another_does_not_take_the_reply_with_it() {
    let mut drafts = Drafts::default();
    let (s, t) = (thread(here(1), "s"), thread(here(1), "t"));
    // The reply is written in Thread s; the program begins again and says no session for a moment; then the pane runs Thread t.
    assert_eq!(drafts.turn(Some((&s, said("for s"))), Some(&here(1))), Turn::Stay);
    assert_eq!(drafts.turn(Some((&here(1), said("for s"))), Some(&t)), Turn::Clear, "the field does not stay on into the next Thread");
    assert_eq!(drafts.turn(Some((&t, Reply::default())), Some(&s)), Turn::Set(said("for s")), "and Thread s has its reply back");
}

#[test]
fn a_card_shut_for_a_moment_gives_the_reply_back_when_it_opens_again() {
    let mut drafts = Drafts::default();
    let a = here(1);
    assert_eq!(drafts.turn(Some((&a, Reply::new("ok, go on", 2))), None), Turn::Clear, "no card: the field has nothing of anyone's");
    assert_eq!(drafts.turn(None, Some(&a)), Turn::Set(Reply::new("ok, go on", 2)));
}

#[test]
fn a_card_that_opens_for_another_agent_after_it_shut_does_not_show_the_reply_of_the_first() {
    let mut drafts = Drafts::default();
    drafts.turn(Some((&here(1), said("for one"))), None);
    assert_eq!(drafts.turn(None, Some(&here(2))), Turn::Clear);
    assert_eq!(drafts.turn(Some((&here(2), Reply::default())), Some(&here(1))), Turn::Set(said("for one")));
}

#[test]
fn spaces_are_no_reply_and_a_reply_that_was_sent_or_wiped_is_forgotten() {
    let mut drafts = Drafts::default();
    let a = here(1);
    drafts.turn(Some((&a, said("   \n "))), None);
    assert_eq!(drafts.recall(&a), None, "spaces are kept as none");
    drafts.keep(&a, said("send this"));
    drafts.keep(&a, said(""));
    assert_eq!(drafts.recall(&a), None, "the field was emptied when the reply was sent: nothing comes back");
    assert!(drafts.entries.is_empty());
}

#[test]
fn the_revision_changes_with_the_words_and_not_with_the_caret() {
    let mut drafts = Drafts::default();
    let a = here(1);
    assert_eq!(drafts.revision(&a), None);
    drafts.keep(&a, Reply::new("hello", 5));
    let first = drafts.revision(&a).unwrap();
    drafts.keep(&a, Reply::new("hello", 1));
    assert_eq!(drafts.revision(&a), Some(first), "the caret moved, the words did not");
    drafts.keep(&a, Reply::new("hello!", 6));
    assert_ne!(drafts.revision(&a), Some(first));
}

#[test]
fn an_agent_that_nothing_was_typed_for_has_an_empty_field_and_costs_nothing() {
    let mut drafts = Drafts::default();
    assert_eq!(drafts.turn(None, Some(&here(1))), Turn::Clear);
    assert_eq!(drafts.turn(Some((&here(1), Reply::default())), Some(&here(2))), Turn::Clear);
    assert!(drafts.entries.is_empty(), "a field that was never typed in is not kept");
}

#[test]
fn a_reply_is_kept_once_for_an_agent_and_what_is_typed_over_it_replaces_it() {
    let mut drafts = Drafts::default();
    let a = here(1);
    drafts.keep(&a, said("first"));
    drafts.keep(&a, said("second"));
    assert_eq!(drafts.entries.len(), 1);
    assert_eq!(drafts.recall(&a), Some(said("second")));
}

// ---- Unicode carets -------------------------------------------------------------------------------------------------------------------------------------------

/// "cafe" and an accent that is a char of its own (bytes 3 to 6), a space, one family (three people joined, bytes 7 to 25: ONE cluster), a space and "ok".
const MIXED: &str = "cafe\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} ok";

#[test]
fn a_caret_inside_a_letter_with_its_accent_or_inside_an_emoji_goes_to_the_edge_before_it() {
    assert_eq!(MIXED.len(), 28);
    for (put, kept) in [(0, 0), (3, 3), (4, 3), (5, 3), (6, 6), (7, 7), (11, 7), (14, 7), (24, 7), (25, 25), (26, 26), (28, 28)] {
        assert_eq!(Reply::new(MIXED, put).caret(), kept, "a caret at byte {put}");
    }
}

#[test]
fn a_caret_past_the_end_is_the_end_and_a_flag_is_one_place() {
    assert_eq!(Reply::new(MIXED, 999).caret(), MIXED.len());
    let flag = "go \u{1F1F7}\u{1F1FA}!";
    assert_eq!(Reply::new(flag, 7).caret(), 3, "between the two halves of a flag is inside it");
    assert_eq!(Reply::new(flag, 11).caret(), 11);
    assert_eq!(Reply::new("", 5).caret(), 0);
}

#[test]
fn a_caret_in_ordinary_text_is_where_it_was_put() {
    let text = "plain ascii words";
    for at in 0..=text.len() {
        assert_eq!(Reply::new(text, at).caret(), at);
    }
}

#[test]
fn a_caret_in_cyrillic_comes_back_where_it_was_and_never_inside_a_letter() {
    let text = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}"; // "привет, мир": two bytes a letter
    assert_eq!(text.len(), 20);
    assert_eq!(Reply::new(text, 3).caret(), 2, "byte 3 is the middle of the second letter");
    let mut drafts = Drafts::default();
    let (a, b) = (here(1), here(2));
    drafts.turn(Some((&a, Reply::new(text, 12))), Some(&b));
    let Turn::Set(back) = drafts.turn(Some((&b, Reply::default())), Some(&a)) else { panic!("the reply comes back") };
    assert_eq!(back.caret(), 12, "after \"привет\"");
    assert_eq!(&back.text()[..back.caret()], "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}");
    assert!(back.text().is_char_boundary(back.caret()));
}

// ---- agents that are not on the rail, and Threads that are not the one in the card -----------------------------------------------------------------------------

#[test]
fn a_reply_for_an_agent_that_left_waits_for_it_and_is_given_back_when_it_returns() {
    let mut drafts = Drafts::default();
    let (gone, stays) = (here(1), here(2));
    drafts.keep(&gone, Reply::new("for the one that left", 4));
    drafts.keep(&stays, said("for the one that stays"));
    drafts.sweep(std::slice::from_ref(&stays));
    assert_eq!(drafts.entries.len(), 2, "nothing is let go because an agent is not on the rail");
    assert_eq!(drafts.recall(&gone), Some(Reply::new("for the one that left", 4)));
    assert_eq!(drafts.recall(&stays), Some(said("for the one that stays")));
}

#[test]
fn a_roster_that_is_empty_for_a_moment_loses_nothing() {
    let mut drafts = Drafts::default();
    let a = thread(on("studio", 1 << 20), "s");
    drafts.keep(&a, said("the computer is being reached again"));
    drafts.sweep(&[]);
    drafts.sweep(std::slice::from_ref(&a));
    assert_eq!(drafts.recall(&a), Some(said("the computer is being reached again")));
}

#[test]
fn a_new_thread_in_a_pane_that_an_old_one_had_does_not_get_its_reply() {
    let mut drafts = Drafts::default();
    let old = thread(here(5), "a");
    let new = thread(here(5), "b");
    drafts.keep(&old, said("for the old Thread"));
    drafts.sweep(std::slice::from_ref(&new));
    assert_eq!(drafts.recall(&new), None, "the pane runs another Thread now");
    assert_eq!(drafts.turn(None, Some(&new)), Turn::Clear);
    assert_eq!(drafts.recall(&old), Some(said("for the old Thread")), "the old Thread has it still, for if it comes back");
}

#[test]
fn a_new_thread_is_not_given_a_reply_that_was_typed_before_the_pane_said_its_session() {
    let mut drafts = Drafts::default();
    drafts.keep(&here(5), said("typed before the session was said"));
    drafts.sweep(&[thread(here(5), "a")]);
    assert_eq!(drafts.recall(&thread(here(5), "b")), None, "the roster has taught the reply that its Thread is a");
    assert_eq!(drafts.recall(&thread(here(5), "a")), Some(said("typed before the session was said")));
}

#[test]
fn a_thread_that_comes_back_in_another_pane_has_its_reply_there_once() {
    let mut drafts = Drafts::default();
    let before = thread(on("studio", 5), "s");
    let after = thread(on("studio", 9), "s");
    drafts.keep(&before, Reply::new("mine", 2));
    drafts.sweep(&[]);
    drafts.sweep(std::slice::from_ref(&after));
    assert_eq!(drafts.recall(&after), Some(Reply::new("mine", 2)));
    assert_eq!(drafts.recall(&before), None, "it moved to the pane the Thread is in");
    assert_eq!(drafts.entries.len(), 1);
}

#[test]
fn a_thread_that_comes_back_on_another_computer_does_not_have_the_reply() {
    let mut drafts = Drafts::default();
    drafts.keep(&thread(on("studio", 5), "s"), said("for the studio"));
    drafts.sweep(&[]);
    assert_eq!(drafts.recall(&thread(on("pc", 9), "s")), None);
    assert_eq!(drafts.recall(&thread(here(9), "s")), None);
    assert_eq!(drafts.recall(&thread(on("studio", 9), "t")), None, "and another session on the same computer does not either");
}

#[test]
fn the_reply_of_a_thread_that_is_still_on_the_rail_is_not_taken_by_another_pane() {
    let mut drafts = Drafts::default();
    let (here_now, elsewhere) = (thread(here(5), "s"), thread(here(9), "s"));
    drafts.keep(&here_now, said("for pane 5"));
    drafts.sweep(&[here_now.clone(), elsewhere.clone()]);
    assert_eq!(drafts.recall(&elsewhere), None);
    assert_eq!(drafts.recall(&here_now), Some(said("for pane 5")));
}

#[test]
fn what_is_wiped_in_one_pane_says_nothing_of_the_reply_left_apart_by_another() {
    let mut drafts = Drafts::default();
    let (before, after) = (thread(here(5), "s"), thread(here(9), "s"));
    drafts.keep(&before, said("left apart"));
    drafts.sweep(&[]);
    drafts.keep(&after, Reply::default());
    assert_eq!(drafts.recall(&after), Some(said("left apart")), "an empty field of the pane that came is not a wipe of the one that left");
}

#[test]
fn only_a_few_replies_of_agents_that_are_gone_are_kept_and_the_one_left_longest_goes_first() {
    let mut drafts = Drafts::default();
    let many = MOST_APART as u32 + 4;
    for pane in 0..many {
        drafts.keep(&here(pane), said(&format!("reply {pane}")));
    }
    drafts.sweep(&[]);
    assert_eq!(drafts.entries.len(), MOST_APART);
    for pane in 0..4 {
        assert_eq!(drafts.recall(&here(pane)), None, "pane {pane} was left longest");
    }
    assert_eq!(drafts.recall(&here(4)), Some(said("reply 4")));
    assert_eq!(drafts.recall(&here(many - 1)), Some(said("reply 19")));
}

#[test]
fn a_roster_with_everybody_in_it_changes_nothing() {
    let mut drafts = Drafts::default();
    let panes: Vec<Target> = (0..5).map(here).collect();
    for (ix, pane) in panes.iter().enumerate() {
        drafts.keep(pane, said(&format!("reply {ix}")));
    }
    drafts.sweep(&panes);
    drafts.sweep(&panes);
    assert!(drafts.entries.iter().all(|entry| !entry.apart));
    for (ix, pane) in panes.iter().enumerate() {
        assert_eq!(drafts.recall(pane), Some(said(&format!("reply {ix}"))));
    }
}

// ---- no reply goes to a card it was not typed in --------------------------------------------------------------------------------------------------------------

/// A small deterministic generator, so that a walk through many turns is the same every time.
struct Walk(u64);

impl Walk {
    /// The next number below `most`.
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }

    /// One of three computers, four panes and, at times, a session of three: forty-eight agents that can be told apart and are alike enough to be mixed up.
    fn target(&mut self) -> Target {
        let host = [None, Some("studio"), Some("pc")][self.below(3)];
        let session = [None, Some("a"), Some("b"), Some("c")][self.below(4)];
        Target::new(host, self.below(4) as u32).in_thread(session)
    }
}

/// What was typed, and where, in the words themselves: `host/pane/session#n`.
fn tagged(target: &Target, n: usize) -> Reply {
    said(&format!("{:?}/{}/{:?}#{n}", target.host, target.pane, target.thread))
}

#[test]
fn a_long_walk_over_cards_rosters_and_threads_never_gives_a_reply_to_the_wrong_card() {
    let mut walk = Walk(0x9E37_79B9_7F4A_7C15);
    let mut drafts = Drafts::default();
    // The card that is shown, and what its field holds.
    let mut shown: Option<(Target, Reply)> = None;
    // For each reply that was typed (by its number), the card it was last typed in or given back to. A Thread that comes back in another pane takes its reply
    // there, and the cards of that pane may be given it from then on: the pane it was first typed in says nothing about them.
    let mut last: HashMap<usize, Target> = HashMap::new();
    let mut served = 0;
    for step in 0..4000 {
        match walk.below(10) {
            0 => {
                let live: Vec<Target> = (0..walk.below(6)).map(|_| walk.target()).collect();
                drafts.sweep(&live);
            }
            1 => {
                if let Some((was, field)) = shown.take() {
                    assert_eq!(drafts.turn(Some((&was, field)), None), Turn::Clear);
                }
            }
            _ => {
                let to = walk.target();
                // The person types in the card that is shown, empties it, or leaves it as it is.
                let from = shown.take().map(|(was, field)| {
                    let field = match walk.below(4) {
                        0 => Reply::default(),
                        1 | 2 => {
                            last.insert(step, was.clone());
                            tagged(&was, step)
                        }
                        _ => field,
                    };
                    (was, field)
                });
                let turned = drafts.turn(from.as_ref().map(|(was, field)| (was, field.clone())), Some(&to));
                let field = match turned {
                    Turn::Stay => {
                        let (was, field) = from.expect("a card stays only when there was one");
                        assert!(was.same_thread(&to));
                        field
                    }
                    Turn::Clear => Reply::default(),
                    Turn::Set(reply) => {
                        served += 1;
                        let (_, number) = reply.text().split_once('#').expect("a reply that was typed in a card");
                        let number: usize = number.parse().expect("the number of a reply");
                        // What was last known of the card it was in, and from now on it is in this one.
                        let origin = last.insert(number, to.clone()).expect("a reply that was typed in a card");
                        assert_eq!(origin.host, to.host, "a reply is never carried to another computer: {origin:?} for {to:?}");
                        if origin.pane != to.pane {
                            assert!(to.thread.is_some(), "a reply moves to another pane only for a Thread that says its session: {origin:?} for {to:?}");
                        }
                        if let (Some(was), Some(now)) = (&origin.thread, &to.thread) {
                            assert_eq!(was, now, "a reply is never carried to another Thread: {origin:?} for {to:?}");
                        }
                        assert!(reply.text().is_char_boundary(reply.caret()));
                        reply
                    }
                };
                shown = Some((to, field));
            }
        }
    }
    assert!(served > 100, "the walk gave replies back often enough to mean something ({served})");
}
