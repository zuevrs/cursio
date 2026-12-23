//! What a press that begins the restart does about what the person was shown of what it ends (`impact::press_step`): the decision alone, with no window, so that each answer to a changed impact is
//! pinned as a fact of the logic.

use super::impact::press_step;
use super::*;
use crate::restart_impact::{Impact, Item, Kind, QUICK_TERMINAL};
use std::time::Instant;

fn ready() -> Phase {
    Phase::Ready(Language::Same)
}

fn ends() -> Phase {
    Phase::Ready(Language::Another { theirs: 9 })
}

fn at(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn impact(items: &[(Kind, &str)]) -> Impact {
    Impact::known(items.iter().map(|(kind, key)| Item::new(*kind, *key)))
}

#[test]
fn redrawing_the_same_counts_does_not_confirm_a_replacement_program() {
    let program = |swaps| Impact::known([Item::new(Kind::Terminal, "/1").with_front_swaps(swaps)]);
    let mut shown = None;
    impact::refresh_shown(&mut shown, program(0));
    impact::refresh_shown(&mut shown, program(1));
    let first = press_step(Some(&ends()), true, shown.as_ref(), None, at(10), program(1));
    assert_eq!(first.leave, Leave::Ask);
    let mut shown = first.shown;
    impact::refresh_shown(&mut shown, program(1));
    assert_eq!(press_step(Some(&ends()), true, shown.as_ref(), None, at(11), program(1)).leave, Leave::Go);

    let login = impact(&[(Kind::Remote, "/1")]);
    impact::refresh_shown(&mut shown, login.clone());
    assert_eq!(shown, Some(login));
    impact::refresh_shown(&mut shown, Impact::Unknown);
    assert_eq!(shown, Some(Impact::Unknown));
    impact::refresh_shown(&mut shown, Impact::nothing());
    assert_eq!(shown, Some(Impact::nothing()));
}

#[test]
fn a_restart_that_ends_nothing_goes_on_at_once_on_either_route() {
    for (phase, end_panes) in [(ready(), false), (ends(), true)] {
        let step = press_step(Some(&phase), end_panes, None, None, at(10), Impact::nothing());
        assert_eq!((step.leave, step.asked), (Leave::Go, None));
    }
}

#[test]
fn a_restart_that_keeps_the_panes_asks_about_the_quick_terminal_then_goes_on_after_the_reading() {
    let panel = impact(&[(Kind::Terminal, QUICK_TERMINAL)]);
    let first = press_step(Some(&ready()), false, None, None, at(10), panel.clone());
    assert_eq!((first.leave, first.asked), (Leave::Ask, Some(at(10))), "the card asks");
    assert_eq!(first.shown.as_ref(), Some(&panel), "and holds what it asked about");
    let quick = press_step(Some(&ready()), false, first.shown.as_ref(), first.asked, at(10) + READ_FOR / 2, panel.clone());
    assert_eq!(quick.leave, Leave::Keep, "a double press answers nothing");
    let answered = press_step(Some(&ready()), false, first.shown.as_ref(), first.asked, at(10) + READ_FOR, panel);
    assert_eq!((answered.leave, answered.asked), (Leave::Go, None));
}

#[test]
fn what_began_between_the_question_and_the_answer_is_asked_about_anew_even_at_the_same_count() {
    let asked_about = impact(&[(Kind::Thread, "/1"), (Kind::Thread, "/2")]);
    // A Thread ended and another began: two of them, as the card said.
    let now = impact(&[(Kind::Thread, "/1"), (Kind::Thread, "/7")]);
    let step = press_step(Some(&ready()), false, Some(&asked_about), Some(at(10)), at(10) + READ_FOR * 3, now.clone());
    assert_eq!(step.leave, Leave::Ask, "the yes was for other Threads");
    assert_eq!(step.asked, Some(at(10) + READ_FOR * 3), "the time to read starts again");
    assert_eq!(step.shown.as_ref(), Some(&now), "and the card says what ends now");
    assert_eq!(step.kept, None, "the old answer is gone");
    let answered = press_step(Some(&ready()), false, step.shown.as_ref(), step.asked, at(10) + READ_FOR * 4 + READ_FOR, now);
    assert_eq!(answered.leave, Leave::Go);
}

#[test]
fn a_program_that_took_the_place_of_the_one_that_was_shown_is_asked_about_anew_at_the_same_count_on_either_route() {
    let first = Instant::now();
    let later = first + Duration::from_secs(30);
    // A Thread and a program that runs in pane 2, which came in front of its shell at `began`.
    let both = |began: Instant| Impact::known([Item::new(Kind::Thread, "/1"), Item::new(Kind::Terminal, "/2").begun(Some(began))]);
    let shown = both(first);
    // The same program, after the line could be read, is answered by the press.
    let yes = press_step(Some(&ready()), false, Some(&shown), Some(at(10)), at(10) + READ_FOR, both(first));
    assert_eq!(yes.leave, Leave::Go);
    // That program ended and another began in its pane: one Terminal before and one now, and the press is not the answer to the one that runs now.
    let again = press_step(Some(&ready()), false, Some(&shown), Some(at(10)), at(10) + READ_FOR, both(later));
    assert_eq!((again.leave, again.asked), (Leave::Ask, Some(at(10) + READ_FOR)), "the yes was for another program");
    assert_eq!(again.shown, Some(both(later)), "and the card says what ends now");
    assert_eq!(again.kept, None, "the old answer is gone");
    // The card of a restart that ends the panes said what ended then: a press on it is not the answer to another program, and the one after it is.
    let card = press_step(Some(&ends()), true, Some(&shown), None, at(10), both(later));
    assert_eq!((card.leave, card.asked), (Leave::Ask, None));
    assert_eq!(card.shown, Some(both(later)));
    let answered = press_step(Some(&ends()), true, card.shown.as_ref(), None, at(11), both(later));
    assert_eq!(answered.leave, Leave::Go, "the next press is the answer to what is shown");
}

#[test]
fn what_ended_since_the_question_is_no_new_risk_and_the_answer_stands() {
    let asked_about = impact(&[(Kind::Thread, "/1"), (Kind::Thread, "/2")]);
    let now = impact(&[(Kind::Thread, "/2")]);
    let step = press_step(Some(&ready()), false, Some(&asked_about), Some(at(10)), at(10) + READ_FOR, now);
    assert_eq!(step.leave, Leave::Go);
}

#[test]
fn a_restart_that_ends_the_panes_is_answered_by_the_press_on_what_the_card_showed() {
    let shown = impact(&[(Kind::Thread, "/1"), (Kind::Terminal, "/2")]);
    let step = press_step(Some(&ends()), true, Some(&shown), None, at(10), shown.clone());
    assert_eq!((step.leave, step.asked), (Leave::Go, None), "the card said it: one press");
    // The button of the card does not turn into `Restart anyway`: a restart that ends the panes never keeps an asked clock.
    let grown = impact(&[(Kind::Thread, "/1"), (Kind::Terminal, "/2"), (Kind::Thread, "/3")]);
    let again = press_step(Some(&ends()), true, Some(&shown), None, at(10), grown.clone());
    assert_eq!((again.leave, again.asked), (Leave::Ask, None), "a Thread that began since is asked about");
    assert_eq!(again.shown.as_ref(), Some(&grown), "the card says it now");
    let answered = press_step(Some(&ends()), true, again.shown.as_ref(), again.asked, at(11), grown);
    assert_eq!(answered.leave, Leave::Go, "the next press is the answer to what is shown");
}

#[test]
fn a_restart_that_ends_the_panes_asks_when_nothing_was_shown_or_what_ends_cannot_be_read_or_is_read_for_the_first_time() {
    let some = impact(&[(Kind::Thread, "/1")]);
    assert_eq!(press_step(Some(&ends()), true, None, None, at(1), some.clone()).leave, Leave::Ask, "nothing was shown");
    let unread = press_step(Some(&ends()), true, Some(&some), None, at(1), Impact::Unknown);
    assert_eq!((unread.leave, unread.shown.as_ref()), (Leave::Ask, Some(&Impact::Unknown)), "an impact that cannot be read is a new risk");
    let told_so = press_step(Some(&ends()), true, unread.shown.as_ref(), None, at(2), Impact::Unknown);
    assert_eq!(told_so.leave, Leave::Go, "and a person who was told that more may end has been told");
    // Mended to the new fact (it went on): the card said that more may end, and a Thread that can be read now is what it did not name.
    let named_later = press_step(Some(&ends()), true, Some(&Impact::Unknown), None, at(2), some.clone());
    assert_eq!((named_later.leave, named_later.shown.as_ref()), (Leave::Ask, Some(&some)), "the first list that can be read is shown and asked about");
    assert_eq!(named_later.asked, None, "the card of a restart that ends the panes keeps no clock: its next press is the answer");
    let answered = press_step(Some(&ends()), true, named_later.shown.as_ref(), None, at(3), some);
    assert_eq!((answered.leave, answered.asked), (Leave::Go, None), "the same list is not asked about again");
    let emptied = press_step(Some(&ends()), true, Some(&Impact::Unknown), None, at(3), Impact::nothing());
    assert_eq!((emptied.leave, emptied.asked), (Leave::Go, None), "and a list with nothing on it goes on at once");
}

#[test]
fn a_question_whose_clock_was_put_aside_asks_again_for_what_was_shown_and_goes_on_where_nothing_ends() {
    let panel = impact(&[(Kind::Terminal, QUICK_TERMINAL)]);
    let long_after = at(10) + READ_FOR * 5;
    // The person's own press, long after the line could be read, is the yes.
    let yes = press_step(Some(&ready()), false, Some(&panel), Some(at(10)), long_after, panel.clone());
    assert_eq!((yes.leave, yes.asked), (Leave::Go, None));
    // A start that nobody pressed for puts the clock aside (`update_start_unasked`): the same program is asked about again, from this moment, and nothing goes on.
    let look = press_step(Some(&ready()), false, Some(&panel), None, long_after, panel.clone());
    assert_eq!((look.leave, look.asked), (Leave::Ask, Some(long_after)));
    assert_eq!(look.shown.as_ref(), Some(&panel), "and the card holds what it asked about");
    // What a look that comes right after it finds is the question as it was asked: a double press is no answer either.
    let soon = press_step(Some(&ready()), false, look.shown.as_ref(), look.asked, long_after + READ_FOR / 2, panel.clone());
    assert_eq!(soon.leave, Leave::Keep);
    // Where the program has ended since, nothing would end and no yes is needed.
    let free = press_step(Some(&ready()), false, Some(&panel), None, long_after, Impact::nothing());
    assert_eq!((free.leave, free.asked), (Leave::Go, None));
}

#[test]
fn a_press_before_the_new_build_is_ready_does_nothing() {
    for phase in [Phase::File, Phase::Open, Phase::Check, Phase::Leaving, Phase::Failed("it stopped".into())] {
        let step = press_step(Some(&phase), false, None, None, at(1), impact(&[(Kind::Thread, "/1")]));
        assert_eq!(step.leave, Leave::Nothing, "{phase:?}");
    }
    assert_eq!(press_step(None, false, None, None, at(1), Impact::nothing()).leave, Leave::Nothing);
}

#[test]
fn the_card_says_the_program_of_the_quick_terminal_in_its_own_words_and_anything_more_in_the_impact() {
    use super::impact::held_words;
    let panel = impact(&[(Kind::Terminal, QUICK_TERMINAL)]);
    assert_eq!(held_words(Some(&panel)), tr!(HELD_WORDS));
    assert_eq!(held_words(None), tr!(HELD_WORDS), "nothing shown yet: the line the card always had");
    let more = impact(&[(Kind::Terminal, QUICK_TERMINAL), (Kind::Thread, "/4")]);
    assert_eq!(held_words(Some(&more)), "The restart ends 1 Thread, 1 Terminal.");
    assert_eq!(held_words(Some(&Impact::Unknown)), crate::restart_impact::UNKNOWN_WORDS);
}
