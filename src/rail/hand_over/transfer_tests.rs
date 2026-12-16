//! The reply of a card on its way to the Thread: what the composer is to hold, that the handoff goes through once, and that one that does not goes nowhere and
//! loses nothing.

use super::*;

fn said(text: &str) -> Reply {
    Reply::new(text, text.len())
}

/// The agent of pane 3 of the studio, in the Thread `s`.
fn target() -> Target {
    Target::new(Some("studio"), 3).in_thread(Some("s"))
}

/// A stand-in for the composer of a Thread: its words, its caret, the files attached to it, and what was sent. A handoff has no way to add to `sent`, and the
/// tests never call `send`; they look at it to see that it stayed empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Composer {
    text: String,
    caret: usize,
    files: Vec<String>,
    sent: Vec<String>,
}

impl Composer {
    fn holding(text: &str, files: &[&str]) -> Composer {
        Composer { text: text.to_string(), caret: text.len(), files: files.iter().map(|file| file.to_string()).collect(), sent: Vec::new() }
    }

    /// Does what a landing says (puts the words and the caret in, and touches nothing else) and says whether it did.
    fn take(&mut self, landing: &Landing) -> bool {
        match landing {
            Landing::Fill(words) | Landing::Append(words) => {
                self.text = words.text.clone();
                self.caret = words.caret;
                true
            }
            Landing::Ask | Landing::Hold => false,
        }
    }
}

/// The store of replies and the handoffs over it, as a window has them.
struct Desk {
    drafts: Drafts,
    handoffs: Handoffs,
}

impl Desk {
    fn new() -> Desk {
        Desk { drafts: Drafts::default(), handoffs: Handoffs::new() }
    }

    fn offer(&mut self, target: &Target, reply: Reply) -> Option<Handoff> {
        self.handoffs.offer(&mut self.drafts, target, reply)
    }

    fn claim(&mut self, handoff: &Handoff, at: &Target, field: &str, choice: Option<Choice>) -> Result<Landing, Refused> {
        self.handoffs.claim(&mut self.drafts, handoff, at, field, choice)
    }

    fn confirm(&mut self, handoff: &Handoff) -> Confirmed {
        self.handoffs.confirm(&mut self.drafts, handoff)
    }

    fn fail(&mut self, handoff: &Handoff) {
        self.handoffs.fail(&mut self.drafts, handoff)
    }
}

// ---- what the field is to hold ----------------------------------------------------------------------------------------------------------------------------------

#[test]
fn an_empty_field_takes_the_reply_as_it_is_with_its_caret() {
    let reply = Reply::new("deploy the staging branch", 7);
    assert_eq!(land(&reply, "", None), Landing::Fill(Words { text: "deploy the staging branch".into(), caret: 7 }));
}

#[test]
fn a_field_of_spaces_is_an_empty_field() {
    let reply = Reply::new("deploy", 3);
    let fill = Landing::Fill(Words { text: "deploy".into(), caret: 3 });
    assert_eq!(land(&reply, "  \n\t ", None), fill, "the spaces are no draft: the Thread's own composer says so too");
    assert_eq!(land(&reply, "  \n\t ", Some(Choice::Append)), fill, "and there is nothing to add after");
}

#[test]
fn a_field_with_words_is_asked_and_nothing_is_decided_for_the_person() {
    assert_eq!(land(&said("the reply"), "my own words", None), Landing::Ask);
}

#[test]
fn adding_puts_the_reply_after_the_words_as_a_paragraph_of_its_own() {
    let Landing::Append(words) = land(&Reply::new("reply", 3), "words", Some(Choice::Append)) else { panic!("the reply is added") };
    assert_eq!(words.text, "words\n\nreply");
    assert_eq!(words.caret, "words".len() + 2 + 3, "the caret is in the reply where it was left");
}

#[test]
fn adding_joins_as_the_thread_joins_a_text_that_is_dropped_in_it() {
    for (field, joined) in [("words", "words\n\nreply"), ("words\n", "words\n\nreply"), ("words\n\n", "words\n\nreply"), ("words\n\n\n", "words\n\n\nreply")] {
        let Landing::Append(words) = land(&said("reply"), field, Some(Choice::Append)) else { panic!("the reply is added") };
        assert_eq!(words.text, joined, "after {field:?}");
        assert_eq!(&words.text[words.caret..], "", "the caret is at the end of a reply whose caret was at its end");
    }
}

#[test]
fn holding_leaves_the_field_alone_whatever_it_holds() {
    assert_eq!(land(&said("the reply"), "", Some(Choice::Hold)), Landing::Hold);
    assert_eq!(land(&said("the reply"), "my own words", Some(Choice::Hold)), Landing::Hold);
}

#[test]
fn the_files_of_a_composer_are_out_of_the_way_of_a_reply() {
    let reply = Reply::new("what is in this picture?", 5);
    let mut only_files = Composer::holding("", &["shot.png", "log.txt"]);
    assert!(only_files.take(&land(&reply, &only_files.text, None)), "a composer that has files and no words takes the reply");
    assert_eq!((only_files.text.as_str(), only_files.caret), ("what is in this picture?", 5));
    assert_eq!(only_files.files, ["shot.png", "log.txt"]);

    let mut both = Composer::holding("look at these", &["shot.png"]);
    assert_eq!(land(&reply, &both.text, None), Landing::Ask);
    assert!(!both.take(&Landing::Ask), "asking changes nothing");
    assert!(both.take(&land(&reply, &both.text, Some(Choice::Append))));
    assert_eq!(both.text, "look at these\n\nwhat is in this picture?");
    assert_eq!(both.files, ["shot.png"], "the files stay where they were");
    assert!(both.sent.is_empty());
}

#[test]
fn a_reply_comes_with_the_spaces_it_was_typed_with() {
    let reply = said("/Users/me/notes.md ");
    assert_eq!(land(&reply, "", None), Landing::Fill(Words { text: "/Users/me/notes.md ".into(), caret: 19 }), "a path that was dropped in has its space after it");
}

#[test]
fn a_caret_in_a_reply_added_after_cyrillic_words_is_in_the_reply_where_it_was_left() {
    let field = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"; // "привет"
    let reply = Reply::new("\u{434}\u{43e}\u{431}\u{440}\u{44b}\u{439} \u{434}\u{435}\u{43d}\u{44c}", 12); // "добрый день", after "добрый"
    let Landing::Append(words) = land(&reply, field, Some(Choice::Append)) else { panic!("the reply is added") };
    assert_eq!(words.caret, 12 + 2 + 12);
    assert_eq!(&words.text[..words.caret], "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}\n\n\u{434}\u{43e}\u{431}\u{440}\u{44b}\u{439}");
}

#[test]
fn a_caret_after_words_that_end_in_an_emoji_is_still_the_edge_of_a_cluster() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let field = format!("ok {family}");
    let reply = Reply::new("yes please", 3);
    let Landing::Append(words) = land(&reply, &field, Some(Choice::Append)) else { panic!("the reply is added") };
    assert_eq!(&words.text[..words.caret], format!("ok {family}\n\nyes"));
    assert_eq!(crate::graphemes::head_bytes(&words.text, words.caret).len(), words.caret, "the caret is not inside a cluster");
}

// ---- a handoff goes through once -------------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_handoff_into_an_empty_composer_goes_through_once_and_the_card_lets_go_after_the_words_are_in() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, Reply::new("fix the build", 4)).expect("there are words to hand over");
    assert_eq!(desk.drafts.recall(&t), Some(Reply::new("fix the build", 4)), "while it is under way the card has its words");

    let landing = desk.claim(&handoff, &t, "", None).expect("the composer is the one");
    assert_eq!(landing, Landing::Fill(Words { text: "fix the build".into(), caret: 4 }));
    assert!(desk.drafts.recall(&t).is_some(), "nothing is let go before the composer says the words are in");

    let mut composer = Composer::default();
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!(desk.drafts.recall(&t), None);
    assert_eq!((composer.text.as_str(), composer.caret), ("fix the build", 4));
    assert!(composer.sent.is_empty(), "the words are a draft in the composer, and nothing was sent");
}

#[test]
fn a_second_claim_is_turned_away_so_the_words_are_put_in_once() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("once")).unwrap();
    assert!(desk.claim(&handoff, &t, "", None).is_ok());
    assert_eq!(desk.claim(&handoff, &t, "", None), Err(Refused::Underway), "the first is not yet confirmed: a second click is no second handoff");
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!(desk.claim(&handoff, &t, "", None), Err(Refused::Taken), "and once it is done it is done");
    assert_eq!(desk.confirm(&handoff), Confirmed::Stale, "a second word that the words are in changes nothing");
}

#[test]
fn a_handoff_that_fails_keeps_the_reply_where_it_was_and_goes_no_further() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, Reply::new("keep me", 2)).unwrap();
    assert!(desk.claim(&handoff, &t, "", None).is_ok());
    desk.fail(&handoff);
    assert_eq!(desk.drafts.recall(&t), Some(Reply::new("keep me", 2)), "the reply is in the card as it was, caret and all");
    assert_eq!(desk.claim(&handoff, &t, "", None), Err(Refused::Closed));
    assert_eq!(desk.confirm(&handoff), Confirmed::Stale, "a word that it got there after all is not believed");
    assert_eq!(desk.drafts.recall(&t), Some(Reply::new("keep me", 2)));
}

#[test]
fn the_person_tries_again_after_a_failure_and_the_words_arrive_once() {
    let mut desk = Desk::new();
    let t = target();
    let first = desk.offer(&t, said("second try")).unwrap();
    assert!(desk.claim(&first, &t, "", None).is_ok());
    desk.fail(&first);

    let again = desk.offer(&t, said("second try")).expect("the reply is still there to offer");
    assert_ne!(again, first);
    assert_eq!(desk.claim(&first, &t, "", None), Err(Refused::Closed), "the ticket of the first try opens nothing");
    let mut composer = Composer::default();
    let landing = desk.claim(&again, &t, &composer.text, None).unwrap();
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&again), Confirmed::Cleared);
    assert_eq!(composer.text, "second try", "once, and not twice");
}

#[test]
fn a_composer_that_is_not_the_one_is_turned_away_and_the_handoff_waits_for_the_right_one() {
    let mut desk = Desk::new();
    let handoff = desk.offer(&target(), said("for the studio, pane 3, Thread s")).unwrap();
    for (what, at) in [
        ("another pane", Target::new(Some("studio"), 4).in_thread(Some("s"))),
        ("another computer", Target::new(Some("pc"), 3).in_thread(Some("s"))),
        ("this computer", Target::new(None, 3).in_thread(Some("s"))),
        ("another Thread", Target::new(Some("studio"), 3).in_thread(Some("t"))),
    ] {
        assert_eq!(desk.claim(&handoff, &at, "", None), Err(Refused::Elsewhere), "{what}");
    }
    // Mended to the new fact: a composer that tells no session used to be taken for the Thread ("the pane is the one"), and is not now, since it may be the
    // next Thread of the pane. The composer that tells the Thread the words are for is the one that takes them (more in the tests of the next section).
    assert_eq!(desk.claim(&handoff, &unsure(), "", None), Err(Refused::Elsewhere), "a composer that tells no session is not the Thread the words are for");
    assert!(desk.claim(&handoff, &target(), "", None).is_ok(), "and the one that tells it is");
}

#[test]
fn a_later_offer_of_the_same_card_overtakes_the_earlier_one() {
    let mut desk = Desk::new();
    let t = target();
    let first = desk.offer(&t, said("clicked")).unwrap();
    let second = desk.offer(&t, said("clicked")).unwrap();
    assert_eq!(desk.claim(&first, &t, "", None), Err(Refused::Closed), "a click that is made twice is one handoff");
    assert!(desk.claim(&second, &t, "", None).is_ok());
    assert_eq!(desk.confirm(&first), Confirmed::Stale);
    assert_eq!(desk.confirm(&second), Confirmed::Cleared);
}

#[test]
fn an_offer_for_another_thread_of_the_pane_lets_go_of_the_hold_on_the_reply_of_the_first() {
    let mut desk = Desk::new();
    let (a, b) = (Target::new(Some("studio"), 5).in_thread(Some("a")), Target::new(Some("studio"), 5).in_thread(Some("b")));
    desk.offer(&a, said("for a")).unwrap();
    desk.offer(&b, said("for b")).unwrap();
    // The pane goes, and Thread a comes back in another: its reply follows it, as it does when nothing was ever under way.
    desk.drafts.sweep(&[]);
    let back = Target::new(Some("studio"), 9).in_thread(Some("a"));
    assert_eq!(desk.drafts.recall(&back), Some(said("for a")));
    assert_eq!(desk.drafts.recall(&b), Some(said("for b")), "the one that is on its way is where it was");
}

#[test]
fn an_offer_by_a_card_that_says_no_session_is_for_the_thread_the_words_were_written_in() {
    let mut desk = Desk::new();
    let written_in = Target::new(Some("studio"), 3).in_thread(Some("s"));
    desk.drafts.keep(&written_in, said("written in s"));
    // The card says no session for a moment when the reply is offered.
    let handoff = desk.offer(&Target::new(Some("studio"), 3), said("written in s")).unwrap();
    let other = Target::new(Some("studio"), 3).in_thread(Some("t"));
    assert_eq!(desk.claim(&handoff, &other, "", None), Err(Refused::Elsewhere), "the composer of another Thread is turned away");
    assert!(desk.claim(&handoff, &written_in, "", None).is_ok());
}

#[test]
fn two_cards_hand_over_at_the_same_time_without_meeting() {
    let mut desk = Desk::new();
    let (one, two) = (target(), Target::new(Some("studio"), 4).in_thread(Some("s")));
    let for_one = desk.offer(&one, said("for pane 3")).unwrap();
    let for_two = desk.offer(&two, said("for pane 4")).unwrap();
    assert_eq!(desk.claim(&for_one, &two, "", None), Err(Refused::Elsewhere));
    assert_eq!(desk.claim(&for_two, &one, "", None), Err(Refused::Elsewhere));
    assert_eq!(desk.claim(&for_two, &two, "", None), Ok(Landing::Fill(Words { text: "for pane 4".into(), caret: 10 })));
    assert_eq!(desk.claim(&for_one, &one, "", None), Ok(Landing::Fill(Words { text: "for pane 3".into(), caret: 10 })));
}

#[test]
fn a_ticket_of_another_set_of_handoffs_is_unknown() {
    let mut desk = Desk::new();
    let mut other = Desk::new();
    let t = target();
    let theirs = other.offer(&t, said("not ours")).unwrap();
    let ours = desk.offer(&t, said("ours")).unwrap();
    assert_eq!(desk.claim(&theirs, &t, "", None), Err(Refused::Unknown), "the same number in two sets is not the same handoff");
    assert_eq!(desk.confirm(&theirs), Confirmed::Stale);
    desk.fail(&theirs);
    assert!(desk.claim(&ours, &t, "", None).is_ok(), "and a ticket that is not theirs touched nothing of ours");
}

#[test]
fn a_reply_that_the_person_typed_on_after_the_offer_is_kept_when_the_words_are_confirmed() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("one")).unwrap();
    desk.drafts.keep(&t, said("one two"));
    let landing = desk.claim(&handoff, &t, "", None).unwrap();
    assert_eq!(landing, Landing::Fill(Words { text: "one".into(), caret: 3 }), "what was offered is what arrives");
    assert_eq!(desk.confirm(&handoff), Confirmed::Kept);
    assert_eq!(desk.drafts.recall(&t), Some(said("one two")), "what they typed since is theirs");
}

#[test]
fn a_reply_that_the_person_wiped_during_a_handoff_is_not_brought_back_by_it() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("wiped")).unwrap();
    desk.drafts.keep(&t, said(""));
    assert!(desk.claim(&handoff, &t, "", None).is_ok());
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!(desk.drafts.recall(&t), None);
}

#[test]
fn holding_ends_the_handoff_and_the_reply_stays_in_the_card() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("stay here")).unwrap();
    assert_eq!(desk.claim(&handoff, &t, "my own words", Some(Choice::Hold)), Ok(Landing::Hold));
    assert_eq!(desk.drafts.recall(&t), Some(said("stay here")));
    assert_eq!(desk.claim(&handoff, &t, "my own words", Some(Choice::Append)), Err(Refused::Closed));
    assert_eq!(desk.confirm(&handoff), Confirmed::Stale);
    assert_eq!(desk.drafts.recall(&t), Some(said("stay here")));
}

#[test]
fn asking_does_not_use_up_the_handoff() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("the reply")).unwrap();
    assert_eq!(desk.claim(&handoff, &t, "mine", None), Ok(Landing::Ask));
    assert_eq!(desk.claim(&handoff, &t, "mine", None), Ok(Landing::Ask), "the person is still choosing");
    let Ok(Landing::Append(words)) = desk.claim(&handoff, &t, "mine", Some(Choice::Append)) else { panic!("the person chose to add") };
    assert_eq!(words.text, "mine\n\nthe reply");
    assert_eq!(desk.claim(&handoff, &t, "mine", Some(Choice::Append)), Err(Refused::Underway), "and chose once");
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
}

#[test]
fn a_choice_made_after_the_field_was_emptied_fills_it_and_does_not_add_to_nothing() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("the reply")).unwrap();
    assert_eq!(desk.claim(&handoff, &t, "mine", None), Ok(Landing::Ask));
    assert_eq!(desk.claim(&handoff, &t, "", Some(Choice::Append)), Ok(Landing::Fill(Words { text: "the reply".into(), caret: 9 })));
}

#[test]
fn a_composer_with_words_is_never_changed_by_a_claim_that_asks_or_holds() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("the reply")).unwrap();
    let mut composer = Composer::holding("my own words", &["shot.png"]);
    let before = composer.clone();
    for choice in [None, None, Some(Choice::Hold)] {
        let landing = desk.claim(&handoff, &t, &composer.text, choice);
        if let Ok(landing) = landing {
            assert!(!composer.take(&landing));
        }
    }
    assert_eq!(composer, before);
}

#[test]
fn a_blank_reply_is_nothing_to_hand_over() {
    let mut desk = Desk::new();
    assert_eq!(desk.offer(&target(), said("")), None);
    assert_eq!(desk.offer(&target(), said(" \n ")), None);
    assert!(desk.drafts.kept() == 0 && desk.handoffs.open.is_empty());
}

#[test]
fn confirming_a_handoff_that_was_never_claimed_changes_nothing() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("not yet")).unwrap();
    assert_eq!(desk.confirm(&handoff), Confirmed::Stale);
    assert_eq!(desk.drafts.recall(&t), Some(said("not yet")));
    assert!(desk.claim(&handoff, &t, "", None).is_ok(), "and it can still be claimed");
}

#[test]
fn failing_a_handoff_that_is_over_changes_nothing() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, said("done")).unwrap();
    assert!(desk.claim(&handoff, &t, "", None).is_ok());
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    desk.fail(&handoff);
    desk.fail(&handoff);
    assert_eq!(desk.drafts.recall(&t), None, "a handoff that was taken is not undone by a late word that it failed");
    assert_eq!(desk.claim(&handoff, &t, "", None), Err(Refused::Taken));
}

#[test]
fn a_reply_that_a_handoff_carries_is_not_let_go_with_the_ones_of_agents_that_left() {
    let mut desk = Desk::new();
    let carried = Target::new(None, 0);
    let handoff = desk.offer(&carried, said("on its way")).unwrap();
    for pane in 1..=(crate::rail::draft::MOST_APART as u32 + 4) {
        desk.drafts.keep(&Target::new(None, pane), said(&format!("reply {pane}")));
    }
    desk.drafts.sweep(&[]);
    assert!(desk.drafts.revision(&carried).is_some(), "it is the oldest, and it is on its way");
    desk.fail(&handoff);
    desk.drafts.sweep(&[]);
    assert_eq!(desk.drafts.revision(&carried), None, "once it is not on its way it is one of the many, and the oldest goes");
    assert_eq!(desk.drafts.kept(), crate::rail::draft::MOST_APART);
}

#[test]
fn the_memory_of_handoffs_that_are_over_is_short_and_an_old_ticket_is_still_refused() {
    let mut desk = Desk::new();
    let t = target();
    let first = desk.offer(&t, said("first")).unwrap();
    assert!(desk.claim(&first, &t, "", None).is_ok());
    assert_eq!(desk.confirm(&first), Confirmed::Cleared);
    for n in 0..(MOST_OVER + 8) {
        let handoff = desk.offer(&t, said(&format!("reply {n}"))).unwrap();
        assert!(desk.claim(&handoff, &t, "", None).is_ok());
        assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    }
    assert!(desk.handoffs.over.len() <= MOST_OVER);
    assert!(desk.claim(&first, &t, "", None).is_err(), "it is forgotten, and refused all the same");
}

// ---- the Thread the words are for: a pause in what the composer tells does not change it ---------------------------------------------------------------------------

/// The pane of the studio as its composer says it while the program in it begins again: no session told, for a moment.
fn unsure() -> Target {
    Target::new(Some("studio"), 3)
}

/// The same pane in the Thread whose session is `session`.
fn in_thread(session: &str) -> Target {
    Target::new(Some("studio"), 3).in_thread(Some(session))
}

#[test]
fn words_for_a_known_thread_are_not_given_to_a_composer_that_tells_no_session() {
    let mut desk = Desk::new();
    let handoff = desk.offer(&in_thread("a"), said("for Thread a")).unwrap();
    assert_eq!(desk.claim(&handoff, &unsure(), "", None), Err(Refused::Elsewhere), "it may be the next Thread of the pane, which has not told yet");
    desk.fail(&handoff);
    assert_eq!(desk.drafts.recall(&in_thread("a")), Some(said("for Thread a")), "the reply is in the card as it was");
    assert_eq!(desk.confirm(&handoff), Confirmed::Stale, "a word that it got there after all is not believed");
}

#[test]
fn a_pane_that_goes_from_one_thread_through_none_to_another_is_not_given_the_reply_of_the_first() {
    let mut desk = Desk::new();
    let handoff = desk.offer(&in_thread("a"), said("for Thread a")).unwrap();
    // What the composer of the pane tells, in the order the pane goes through: a, none (the program begins again), b.
    assert_eq!(desk.claim(&handoff, &unsure(), "", None), Err(Refused::Elsewhere), "none is not Thread a");
    assert_eq!(desk.claim(&handoff, &in_thread("b"), "", None), Err(Refused::Elsewhere), "and what speaks next is another Thread");
    assert_eq!(desk.drafts.recall(&in_thread("b")), None, "Thread b has nothing of it");
    let back = desk.claim(&handoff, &in_thread("a"), "", None);
    assert_eq!(back, Ok(Landing::Fill(Words { text: "for Thread a".into(), caret: 12 })), "Thread a is still the one the words wait for");
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
}

#[test]
fn a_choice_made_after_the_thread_changed_does_not_put_the_reply_in_the_field_of_the_new_one() {
    let mut desk = Desk::new();
    let handoff = desk.offer(&in_thread("a"), said("for Thread a")).unwrap();
    assert_eq!(desk.claim(&handoff, &in_thread("a"), "mine", None), Ok(Landing::Ask), "the field of Thread a has words: the person is asked");
    // While the question is on the card the pane goes to Thread b, through a moment of none, and the person chooses: the field is b's now.
    let mut theirs = Composer::holding("what b has", &["b.png"]);
    let before = theirs.clone();
    for at in [unsure(), in_thread("b")] {
        let claimed = desk.claim(&handoff, &at, &theirs.text, Some(Choice::Append));
        assert_eq!(claimed, Err(Refused::Elsewhere));
        if let Ok(landing) = claimed {
            theirs.take(&landing);
        }
    }
    assert_eq!(theirs, before, "the field of the new Thread and its files are as they were, and nothing was sent");
    desk.fail(&handoff);
    assert_eq!(desk.drafts.recall(&in_thread("a")), Some(said("for Thread a")), "the reply is in the card as it was");
    assert_eq!(desk.drafts.recall(&in_thread("b")), None);
}

#[test]
fn a_reply_offered_with_no_thread_known_fills_the_first_composer_that_tells_its_session() {
    // The first Thread of a pane has no session until it has begun: the card and the store say none, and the reply is for the Thread that tells one.
    let mut desk = Desk::new();
    let handoff = desk.offer(&unsure(), said("written before the first message")).unwrap();
    let elsewhere = Target::new(Some("studio"), 4).in_thread(Some("x"));
    assert_eq!(desk.claim(&handoff, &elsewhere, "", None), Err(Refused::Elsewhere), "another pane is not the one, whatever it tells");
    let mut composer = Composer::default();
    let landing = desk.claim(&handoff, &in_thread("s"), &composer.text, None).expect("a Thread that tells its session is the one");
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!(composer.text, "written before the first message");
    assert!(composer.sent.is_empty());
}

#[test]
fn a_reply_offered_with_no_thread_known_is_for_the_first_thread_that_tells_one_and_for_no_other_after_it() {
    let mut desk = Desk::new();
    let handoff = desk.offer(&unsure(), said("written before the first message")).unwrap();
    assert_eq!(desk.claim(&handoff, &unsure(), "mine", None), Ok(Landing::Ask), "a composer that tells none is the pane's: the Thread is not known yet");
    assert_eq!(desk.claim(&handoff, &in_thread("s"), "mine", None), Ok(Landing::Ask), "the first that tells its session is the Thread");
    for (what, at) in [("none again", unsure()), ("another Thread", in_thread("t"))] {
        assert_eq!(desk.claim(&handoff, &at, "mine", Some(Choice::Append)), Err(Refused::Elsewhere), "{what}: from then on it is for Thread s only");
    }
    let Ok(Landing::Append(words)) = desk.claim(&handoff, &in_thread("s"), "mine", Some(Choice::Append)) else { panic!("Thread s takes it") };
    assert_eq!(words.text, "mine\n\nwritten before the first message");
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
}

#[test]
fn an_offer_by_a_card_that_says_no_session_is_not_given_to_a_composer_that_says_none_either() {
    let mut desk = Desk::new();
    desk.drafts.keep(&in_thread("s"), said("written in s"));
    // The card says none when the reply is offered, and the store knows the Thread the words were written in.
    let handoff = desk.offer(&unsure(), said("written in s")).unwrap();
    assert_eq!(desk.claim(&handoff, &unsure(), "", None), Err(Refused::Elsewhere), "the words are for Thread s, and a composer that tells none may not be it");
    assert!(desk.claim(&handoff, &in_thread("s"), "", None).is_ok());
}

#[test]
fn a_choice_for_a_handoff_that_a_later_offer_overtook_is_turned_away_and_leaves_the_later_one_alone() {
    let mut desk = Desk::new();
    let a = in_thread("a");
    let first = desk.offer(&a, said("first")).unwrap();
    assert_eq!(desk.claim(&first, &a, "mine", None), Ok(Landing::Ask));
    // The arrow of the card is pressed again before the person chooses: the second offer makes the first void.
    let second = desk.offer(&a, said("first and more")).unwrap();
    assert_eq!(desk.claim(&first, &a, "mine", Some(Choice::Append)), Err(Refused::Closed), "the choice is for a question that is gone");
    desk.fail(&first);
    assert_eq!(desk.confirm(&first), Confirmed::Stale);
    let Ok(Landing::Append(words)) = desk.claim(&second, &a, "mine", Some(Choice::Append)) else { panic!("the second goes through") };
    assert_eq!(words.text, "mine\n\nfirst and more", "what the later offer holds is what arrives, once");
    assert_eq!(desk.confirm(&second), Confirmed::Cleared);
}

// ---- flows with nothing real in them ------------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_handoff_to_a_computer_that_had_to_be_opened_waits_for_it_and_arrives_once() {
    let mut desk = Desk::new();
    let t = Target::new(Some("studio"), 1 << 20).in_thread(Some("s-9"));
    let handoff = desk.offer(&t, Reply::new("go on", 2)).unwrap();
    // The computer is not open: none of its agents is on the rail for a while.
    for _ in 0..3 {
        desk.drafts.sweep(&[]);
    }
    assert_eq!(desk.drafts.recall(&t), Some(Reply::new("go on", 2)));
    // It opens, and its pane is there.
    desk.drafts.sweep(std::slice::from_ref(&t));
    let mut composer = Composer::default();
    let landing = desk.claim(&handoff, &t, &composer.text, None).unwrap();
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!((composer.text.as_str(), composer.caret), ("go on", 2));
    assert!(composer.sent.is_empty());
}

#[test]
fn a_pane_that_goes_while_the_words_are_put_in_leaves_the_reply_in_the_card_for_a_second_try() {
    let mut desk = Desk::new();
    let t = target();
    let handoff = desk.offer(&t, Reply::new("not lost", 3)).unwrap();
    assert!(desk.claim(&handoff, &t, "", None).is_ok());
    // The pane goes before the composer says the words are in.
    desk.fail(&handoff);
    desk.drafts.sweep(&[]);
    assert_eq!(desk.drafts.recall(&t), Some(Reply::new("not lost", 3)), "it is apart, not gone");
    // The agent is back, and the person tries again.
    desk.drafts.sweep(std::slice::from_ref(&t));
    let again = desk.offer(&t, Reply::new("not lost", 3)).unwrap();
    let mut composer = Composer::default();
    let landing = desk.claim(&again, &t, &composer.text, None).unwrap();
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&again), Confirmed::Cleared);
    assert_eq!((composer.text.as_str(), composer.caret), ("not lost", 3));
}

#[test]
fn a_thread_that_changed_in_the_pane_before_the_composer_was_ready_is_not_given_the_reply() {
    let mut desk = Desk::new();
    let a = Target::new(Some("studio"), 3).in_thread(Some("a"));
    let b = Target::new(Some("studio"), 3).in_thread(Some("b"));
    let handoff = desk.offer(&a, said("for Thread a")).unwrap();
    assert_eq!(desk.claim(&handoff, &b, "", None), Err(Refused::Elsewhere));
    desk.fail(&handoff);
    assert_eq!(desk.drafts.recall(&b), None, "the Thread that is there now has nothing of it");
    assert_eq!(desk.drafts.recall(&a), Some(said("for Thread a")), "the Thread it was written for has it");
}

#[test]
fn the_words_arrive_as_a_draft_to_read_and_nothing_is_sent() {
    let mut desk = Desk::new();
    let t = target();
    let mut composer = Composer::holding("what I wrote in the Thread", &["a.png"]);
    let handoff = desk.offer(&t, said("what I wrote in the card")).unwrap();
    assert_eq!(desk.claim(&handoff, &t, &composer.text, None), Ok(Landing::Ask));
    let landing = desk.claim(&handoff, &t, &composer.text, Some(Choice::Append)).unwrap();
    assert!(composer.take(&landing));
    assert_eq!(desk.confirm(&handoff), Confirmed::Cleared);
    assert_eq!(composer.text, "what I wrote in the Thread\n\nwhat I wrote in the card");
    assert_eq!(composer.files, ["a.png"]);
    assert!(composer.sent.is_empty(), "the person reads it and sends it");
}

#[test]
fn a_caret_in_cyrillic_and_emoji_arrives_where_it_was_left() {
    let text = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{1F44D} \u{43c}\u{438}\u{440}"; // "привет 👍 мир": the emoji is bytes 13 to 17
    assert_eq!(text.len(), 24);
    // A caret that falls inside the emoji is moved to the edge before it when the reply is made, and that edge is what arrives.
    for (put, arrives) in [(12, 12), (13, 13), (15, 13), (17, 17), (99, 24)] {
        let mut desk = Desk::new();
        let t = target();
        let handoff = desk.offer(&t, Reply::new(text, put)).unwrap();
        let Ok(Landing::Fill(words)) = desk.claim(&handoff, &t, "", None) else { panic!("an empty field takes it") };
        assert_eq!(words.caret, arrives, "a caret at byte {put}");
        assert!(words.text.is_char_boundary(words.caret));
        assert_eq!(crate::graphemes::head_bytes(&words.text, words.caret).len(), words.caret, "and never inside a cluster");
    }
}
