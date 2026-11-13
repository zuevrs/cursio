//! What the line under a row of the Agents page says, and what it leaves to the head of the row (`build231_agents_page_health`, item 2): the worst of the facts
//! that the head does not say, the fix that is not the head's own button, and what the page knows laid over what the look at the computer found.

use super::*;
use crate::adapters::OnDisk;
use crate::agents_health::{judge, AdapterFound, Fix, Found, Kind, Newest, Sessions};
use crate::catalogue::State;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use crate::welcome::{Agent, Standing as Hooks};
use agents_page::press::{Course, Press};
use catalogue_page::health::{found_for, said_of, said_with_press, said_without, told_of, Head, Told};
use catalogue_page::rows::Step;

/// An agent with everything in place.
fn fine() -> Found {
    Found {
        here: true,
        version: Some("2.1.2".into()),
        place: None,
        signed_in: Some(true),
        hooks: Some(Hooks::Done),
        adapter: None,
        sessions: Some(Sessions::Counted { n: 3, more: false }),
        update: None,
        folder: Some("/agent".into()),
    }
}

fn newest() -> Option<Newest> {
    Some(Newest { installed: "2.1.2".into(), newest: "2.1.310".into() })
}

fn said(vendor: VendorId, found: &Found, head: Head) -> Option<(Kind, String, Option<Fix>)> {
    said_of(&judge(vendor.spec(), found, false), &head).map(|said| (said.kind, said.words, said.fix))
}

const RESTING: Head = Head { stand: Stand::Ready, step: None, update: false };

#[test]
fn an_agent_with_nothing_wrong_has_nothing_to_say() {
    for vendor in VendorId::ALL {
        assert_eq!(said(vendor, &fine(), RESTING), None, "{}", vendor.spec().key);
    }
}

#[test]
fn a_fact_that_the_head_says_in_its_own_word_is_left_out_and_the_next_worst_is_said() {
    let signed_out_and_no_hooks = Found { signed_in: Some(false), hooks: Some(Hooks::Open), ..fine() };
    // Nothing of it is said by the head: the worst is the first that is missing, which is the sign-in, and its fix is the card's own.
    assert_eq!(said(VendorId::Claude, &signed_out_and_no_hooks, RESTING), Some((Kind::SignedIn, "Signed out".to_string(), Some(Fix::SignIn))));
    // The head says `Needs sign-in` with its Sign in: the line is about the hooks, and its fix is another act than the head's button.
    let head = Head { stand: Stand::SignIn, step: Some(Step::SignIn), update: false };
    assert_eq!(said(VendorId::Claude, &signed_out_and_no_hooks, head), Some((Kind::Hooks, "Hooks are not installed".to_string(), Some(Fix::InstallHooks))));
    // A row that is not installed has the head say so, and nothing else is told of a program that is not there.
    let head = Head { stand: Stand::NotInstalled, step: Some(Step::Install), update: false };
    assert_eq!(said(VendorId::Claude, &Found { here: false, ..fine() }, head), None);
}

#[test]
fn the_fix_that_the_heads_own_button_does_is_not_offered_twice() {
    let no_hooks = Found { hooks: Some(Hooks::Open), ..fine() };
    // `Needs one step` with its Set up IS the hooks that are not in place: the head says it, and the line says nothing.
    let set_up = Head { stand: Stand::OneStep, step: Some(Step::SetUp(Agent::Claude)), update: false };
    assert_eq!(said(VendorId::Claude, &no_hooks, set_up), None);
    // A head that has the button of Set up and says another word (a row that is working, say) leaves the line its words and not a second button for the act.
    let working = Head { stand: Stand::Ready, ..set_up };
    assert_eq!(said(VendorId::Claude, &no_hooks, working), Some((Kind::Hooks, "Hooks are not installed".to_string(), None)), "Set up does it");
    assert_eq!(said(VendorId::Claude, &no_hooks, RESTING), Some((Kind::Hooks, "Hooks are not installed".to_string(), Some(Fix::InstallHooks))));
    // The words are pi's own where its thing is an extension.
    let no_extension = Found { hooks: Some(Hooks::Open), ..fine() };
    assert_eq!(said(VendorId::Pi, &no_extension, RESTING).map(|said| said.1), Some("The extension is not installed".to_string()));
    // A fix that opens a folder is never the head's: there is no such button in a head.
    let trouble = Found { hooks: Some(Hooks::Trouble("not valid JSON".into())), ..fine() };
    assert_eq!(said(VendorId::Codex, &trouble, working), Some((Kind::Hooks, "Its settings file cannot be read".to_string(), Some(Fix::OpenFolder("/agent".into())))));
}

#[test]
fn a_fact_that_is_held_back_is_left_out_and_the_next_worst_stays_in_its_line() {
    // From the card's Set up until the facts are read again the hooks are held back (b1461): what they said before the step is not said under a row that does it.
    let card = VendorId::Claude.spec();
    let line = |found: &Found, held| said_without(&judge(card, found, false), &RESTING, held).map(|said| (said.kind, said.words));
    let only_hooks = Found { hooks: Some(Hooks::Open), ..fine() };
    assert_eq!(line(&only_hooks, None).map(|said| said.0), Some(Kind::Hooks), "they are the worst thing when nothing holds them back");
    assert_eq!(line(&only_hooks, Some(Kind::Hooks)), None, "held back, the row says nothing: it said nothing before the step either, as its head said the hooks");
    // Another thing that is wrong keeps its line all along: it does not go away for the step and come back, which would move the row below it twice.
    let and_a_newer = Found { update: newest(), ..only_hooks };
    assert_eq!(line(&and_a_newer, None).map(|said| said.0), Some(Kind::Hooks));
    assert_eq!(line(&and_a_newer, Some(Kind::Hooks)), Some((Kind::Update, "2.1.310 is out".to_string())));
    // `said_of` is the same with nothing held back.
    assert_eq!(said_of(&judge(card, &and_a_newer, false), &RESTING).map(|said| said.kind), Some(Kind::Hooks));
}

#[test]
fn a_newer_version_that_the_head_tells_is_not_told_again_and_one_that_it_does_not_is() {
    let news = Found { update: newest(), ..fine() };
    let told = Head { update: true, ..RESTING };
    assert_eq!(said(VendorId::Claude, &news, told), None, "the notice of the row says it, and the Update beside it is the button");
    assert_eq!(said(VendorId::Claude, &news, RESTING), Some((Kind::Update, "2.1.310 is out".to_string(), Some(Fix::ShowUpdateLine))));
    let update = Head { stand: Stand::Update, step: Some(Step::Update("claude update")), update: false };
    assert_eq!(said(VendorId::Claude, &news, update).map(|said| said.2), Some(None), "the row's own Update types the same line");
    // An agent whose card has no line to update by is told, with no button.
    assert!(VendorId::Gemini.spec().update_line.is_none());
    assert_eq!(said(VendorId::Gemini, &news, RESTING).map(|said| said.2), Some(None));
}

#[test]
fn what_the_page_knows_is_laid_over_what_the_look_at_the_computer_found() {
    let read = Found { here: false, signed_in: None, update: newest(), ..fine() };
    // A program that the page finds is here, whatever the look at the folders found, and how Check left it says whether it is signed in.
    assert!(found_for(&read, &State::Found, None).here && !found_for(&read, &State::NotFound, None).here);
    assert_eq!(found_for(&read, &State::NeedsSignIn, None).signed_in, Some(false));
    assert_eq!(found_for(&read, &State::Ready, None).signed_in, Some(true));
    assert_eq!(found_for(&read, &State::Found, None).signed_in, None, "a program that was not asked says nothing of it");
    assert_eq!(found_for(&Found { signed_in: Some(true), ..read.clone() }, &State::Failed("no answer".into()), None).signed_in, Some(true), "a failed check changes nothing");
    // The newer version is the one that the About page's record says, which the head draws: none there is none here.
    assert_eq!(found_for(&read, &State::Found, None).update, None);
    let record = about_page::AgentNewer { vendor: VendorId::Claude, installed: "2.1.2".into(), newest: "2.1.9".into(), line: None };
    assert_eq!(found_for(&read, &State::Found, Some(&record)).update, Some(Newest { installed: "2.1.2".into(), newest: "2.1.9".into() }));
}

#[test]
fn the_first_screen_and_the_page_say_one_thing_of_how_an_agent_stands_for_every_card() {
    // The first screen's dot is read from the model (`welcome::plan::Dot::of`) and the page's head from the state that Check left; both are the same two
    // facts, `Installed` and `Signed in`, and the page lays what it knows over the files (`found_for`), so for every state the two words are one.
    use crate::welcome::plan::Dot;
    let read = Found { here: false, signed_in: None, ..fine() };
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        for state in [State::NotFound, State::Found, State::NeedsSignIn, State::Ready] {
            let health = judge(card, &found_for(&read, &state, None), false);
            assert_eq!(Dot::of(&health).stand(), Stand::of(&state, false), "{} {state:?}", card.key);
        }
        // `Failed` is the page's own state: the first screen never asks an agent through ACP, so it has no such row; the facts still say that the agent is here.
        let health = judge(card, &found_for(&read, &State::Failed("no answer".into()), None), false);
        assert_eq!(Dot::of(&health), Dot::Ready, "{}", card.key);
    }
}

#[test]
fn a_press_that_goes_on_is_what_the_line_says_and_one_that_is_done_hides_no_fault_of_another_fact() {
    // MENDED to the new fact (the owner's A741, a press keeps its answer): `Move` is a `Press` with a `Course` now, `said_with_move` is `said_with_press`, and the line
    // that a press leaves is the same words as before; what is new is `fresh`, below.
    let off = Found { adapter: Some(AdapterFound { disk: OnDisk::Installed { version: Some("0.0.1".into()), trial: false }, cached: None }), ..fine() };
    let no_hooks = Found { hooks: Some(Hooks::Open), ..off.clone() };
    let said = |found: &Found, told: Option<&Told>| {
        let line = said_with_press(said_of(&judge(VendorId::Claude.spec(), found, false), &RESTING), told);
        line.map(|said| (said.kind, said.words, said.fix))
    };
    let moves = |course: Course, fresh: bool| told_of(Press::Move, &course, fresh, false);
    let (going, done) = (moves(Course::Going(Some("0.4.2".into())), true), moves(Course::Done(Some("0.4.2".into())), true));
    // Nothing goes on: the line is what the facts say, and an adapter that is not the pinned one has `Move now`.
    let own = said(&off, None).expect("the adapter is not the one that this Cursio uses");
    assert_eq!((own.0, own.2.clone()), (Kind::Adapter, Some(Fix::MoveAdapter)));
    // While it goes on the row has one thing to say, whatever else is wrong, and no button for a second press.
    let moving = Some((Kind::Adapter, "Moving to 0.4.2".to_string(), None));
    assert_eq!(said(&off, going.as_ref()), moving);
    assert_eq!(said(&no_hooks, going.as_ref()), moving);
    // When it is done the version is said in place of no line and of the adapter's own line, which may not have been read again yet; the fault of another fact stays.
    let version = Some((Kind::Adapter, "Version 0.4.2".to_string(), None));
    assert_eq!(said(&fine(), done.as_ref()), version);
    assert_eq!(said(&off, done.as_ref()), version);
    assert_eq!(said(&no_hooks, done.as_ref()), Some((Kind::Hooks, "Hooks are not installed".to_string(), Some(Fix::InstallHooks))));
    // Once the facts were read again (`fresh` is false) the version is kept, ten minutes, where nothing else is said; and a fault of the very fact that the press was
    // about is the line again: what the files say now is not what the press hoped for, and its answer must not hide it.
    let kept = moves(Course::Done(Some("0.4.2".into())), false);
    assert_eq!(said(&fine(), kept.as_ref()), version);
    assert_eq!(said(&off, kept.as_ref()), Some((own.0, own.1.clone(), own.2.clone())));
    assert_eq!(said(&no_hooks, kept.as_ref()), Some((Kind::Hooks, "Hooks are not installed".to_string(), Some(Fix::InstallHooks))));
}

#[test]
fn the_words_of_a_press_are_those_of_the_line_it_was_pressed_in_and_a_failed_one_has_none() {
    let hooks = |press: Press, course: Course, extension: bool| told_of(press, &course, true, extension).map(|told| (told.kind, told.words, told.going));
    // The line's own buttons for the hooks say `Installing hooks` and then `Hooks are installed`, or the same of the extension for the agents that load one.
    assert_eq!(hooks(Press::Hooks, Course::Going(None), false), Some((Kind::Hooks, "Installing hooks".to_string(), true)));
    assert_eq!(hooks(Press::Hooks, Course::Done(None), false), Some((Kind::Hooks, "Hooks are installed".to_string(), false)));
    assert_eq!(hooks(Press::Hooks, Course::Going(None), true), Some((Kind::Hooks, "Installing the extension".to_string(), true)));
    assert_eq!(hooks(Press::Hooks, Course::Done(None), true), Some((Kind::Hooks, "The extension is installed".to_string(), false)));
    // The head's buttons say what they did in the head, and what failed is told in the colour of a fault under the line, not as a line of its own.
    for press in [Press::SetUp, Press::TakeOut] {
        assert_eq!(hooks(press, Course::Going(None), false), None);
        assert_eq!(hooks(press, Course::Done(None), false), None);
    }
    for press in [Press::Hooks, Press::Move] {
        assert_eq!(hooks(press, Course::Failed(vec!["no".into()]), false), None);
    }
    // A move that does not know where it goes or what it came to has nothing to say either.
    assert_eq!(hooks(Press::Move, Course::Going(None), false), None);
}
