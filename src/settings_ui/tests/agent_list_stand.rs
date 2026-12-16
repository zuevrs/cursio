//! What the LIST of agents says of an agent that is not all set up (the owner's A1395: Codex, dsh and Hermes Agent stood at `Needs one step` with a `Set up`, though a Thread of each works fully).
//! The step of a row is the hooks, which tell Cursio the state of the agent in a Terminal tab: a Thread has that from the agent's own protocol, and the skill only teaches the agent about Cursio.
//! So the list asks a step of an agent only where it is used in a Terminal tab and its hooks are not all in place (`listed_setup`), and says in a person's words how much of it Cursio hears; the
//! page of the agent keeps every step it had. The tables are decisions on facts, with no window: each says the stand that an agent and its state give, and none pins a word or a look.

use super::*;
use crate::agent_page::Hears;
use crate::agent_page::hearing::Hearing;
use crate::catalogue::{self, Entry, Kind, State};
use crate::library::State as Has;
use crate::settings_ui::agents_page::press::{Course, KEPT, Press, Presses};
use crate::welcome::Standing as Hooks;
use crate::welcome::stand::Stand;
use agents_page::{Can, Look, Setup, can_of, line_of, listed_line, listed_setup};
use catalogue_page::agent_page::list::{head_says_word, list_says_word, list_word};
use catalogue_page::rows;
use std::time::{Duration, Instant};

fn entry(agent: welcome::Agent, kind: Kind) -> Entry {
    Entry {
        id: catalogue::slug(agent.title()),
        name: agent.title().to_string(),
        kind,
        command: vec![agent.title().to_lowercase()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: agent.title().to_lowercase(),
        own: false,
    }
}

#[test]
fn the_list_asks_a_step_of_an_agent_used_in_a_terminal_tab_whose_hooks_are_not_all_in_place_and_of_no_other() {
    use Kind::{Acp, TerminalOnly};
    use welcome::Agent as A;
    let hermes = A::from(crate::vendors::VendorId::Hermes);
    // (agent, its card's kind, how its hooks stand, its skill, how it opens (None: one way only), its state,
    //  the stand that the LIST gives, the stand that its PAGE gives, how much of it Cursio hears)
    type Row = (welcome::Agent, Kind, Option<Hooks>, Option<Has>, Option<bool>, State, Stand, Stand, Hears);
    let table: Vec<Row> = vec![
        // Nothing is in place, and the agent opens as a Thread: it works fully there, so its line stands as the agent does. The page keeps the step.
        (A::Codex, Acp, Some(Hooks::Open), Some(Has::Not), Some(true), State::Ready, Stand::Ready, Stand::OneStep, Hears::Not),
        (A::Dsh, Acp, Some(Hooks::Open), Some(Has::Not), Some(true), State::Ready, Stand::Ready, Stand::OneStep, Hears::Not),
        (hermes, Acp, Some(Hooks::Open), None, Some(true), State::Ready, Stand::Ready, Stand::OneStep, Hears::Not),
        (A::Gemini, Acp, Some(Hooks::Open), None, Some(true), State::Found, Stand::Found, Stand::OneStep, Hears::Not),
        // The same agents opened in a Terminal tab are the ones whose hooks matter: the line has its step.
        (A::Codex, Acp, Some(Hooks::Open), Some(Has::Not), Some(false), State::Ready, Stand::OneStep, Stand::OneStep, Hears::Not),
        (A::Codex, Acp, Some(Hooks::Untrusted), Some(Has::Installed), Some(false), State::Ready, Stand::OneStep, Stand::OneStep, Hears::Not),
        (A::Codex, Acp, Some(Hooks::Some(1, 3)), Some(Has::Installed), Some(false), State::Ready, Stand::OneStep, Stand::OneStep, Hears::Part),
        (hermes, Acp, Some(Hooks::Open), None, Some(false), State::Found, Stand::OneStep, Stand::OneStep, Hears::Not),
        // An agent that has one way to open is where its card puts it: a program with a screen of its own is in a Terminal tab, one that speaks the protocol is not.
        (A::Gemini, TerminalOnly, Some(Hooks::Open), None, None, State::Ready, Stand::OneStep, Stand::OneStep, Hears::Not),
        (A::Gemini, Acp, Some(Hooks::Open), None, None, State::Ready, Stand::Ready, Stand::OneStep, Hears::Not),
        // The hooks are all in place and what is left is the skill, or nothing: the agent works fully in a Terminal tab as it is.
        (A::Codex, Acp, Some(Hooks::Done), Some(Has::Not), Some(false), State::Ready, Stand::Ready, Stand::OneStep, Hears::Other),
        (A::Omp, Acp, None, Some(Has::Not), Some(false), State::Ready, Stand::Ready, Stand::OneStep, Hears::Other),
        (A::Claude, Acp, Some(Hooks::Done), Some(Has::Installed), Some(false), State::Ready, Stand::Ready, Stand::Ready, Hears::Other),
        // An older extension still tells the state, so it is no step for the list either.
        (A::Pi, Acp, Some(Hooks::Old), Some(Has::Installed), Some(false), State::Ready, Stand::Ready, Stand::OneStep, Hears::Other),
        // What is somebody else's is left alone: that is no step, anywhere.
        (A::Codex, Acp, Some(Hooks::Trouble("not valid".into())), Some(Has::Not), Some(false), State::Ready, Stand::Ready, Stand::Ready, Hears::Other),
        // Another state outranks the step, in the list as on the page: it is what the person has to mend first.
        (A::Codex, Acp, Some(Hooks::Open), Some(Has::Not), Some(false), State::NeedsSignIn, Stand::SignIn, Stand::SignIn, Hears::Not),
        (A::Codex, Acp, Some(Hooks::Open), Some(Has::Not), Some(false), State::Failed("no answer".into()), Stand::Failed, Stand::Failed, Hears::Not),
        (A::Codex, Acp, Some(Hooks::Open), Some(Has::Not), Some(false), State::NotFound, Stand::NotInstalled, Stand::NotInstalled, Hears::Other),
    ];
    for (agent, kind, hooks, skill, opens, state, in_list, on_page, hears) in table {
        let entry = entry(agent, kind);
        let look = |_: welcome::Agent| Look { hooks: hooks.clone(), skill: skill.clone(), ..Look::default() };
        let line = line_of(&entry, &state, false, opens, &look);
        let said = format!("{} ({kind:?}, {hooks:?}, {skill:?}, opens {opens:?}, {state:?})", agent.title());
        assert_eq!(line.hears, hears, "{said}");
        assert_eq!(rows::stand_of(&state, &line), on_page, "the page: {said}");
        assert_eq!(rows::stand_of(&state, &listed_line(&entry, &line)), in_list, "the list: {said}");
    }
}

#[test]
fn hooks_that_a_file_of_the_project_has_are_heard_and_ask_no_step_of_the_list() {
    let codex = entry(welcome::Agent::Codex, Kind::Acp);
    for (hearing, step) in [(Hearing::Project, false), (Hearing::Local, false), (Hearing::User, true), (Hearing::Not, true)] {
        let look = |_: welcome::Agent| Look { hooks: Some(Hooks::Open), skill: Some(Has::Installed), beside: Some(hearing) };
        let line = line_of(&codex, &State::Ready, false, Some(false), &look);
        assert_eq!(line.hears == Hears::Not, step, "{hearing:?}");
        assert_eq!(matches!(listed_setup(&codex, &line), Setup::Off | Setup::Part(_)), step, "{hearing:?}");
    }
}

#[test]
fn an_agent_that_cursio_has_nothing_to_put_into_asks_no_step_and_a_line_that_is_on_stays_on() {
    let codex = entry(welcome::Agent::Codex, Kind::Acp);
    let off = |_: welcome::Agent| Look { hooks: Some(Hooks::Open), skill: Some(Has::Not), ..Look::default() };
    // The person's own agent has no hooks or skill of Cursio's to put in, and one that is not here has nothing set up in it.
    let own = Entry { name: "My agent".to_string(), own: true, ..codex.clone() };
    let mine = line_of(&own, &State::Ready, false, Some(false), &off);
    assert_eq!((mine.setup.clone(), mine.hears), (Setup::Nothing, Hears::Other));
    assert_eq!(listed_setup(&own, &mine), Setup::Nothing);
    let gone = line_of(&codex, &State::NotFound, false, Some(false), &off);
    assert_eq!((gone.setup.clone(), gone.hears), (Setup::Nothing, Hears::Other));
    assert_eq!(listed_setup(&codex, &gone), Setup::Nothing);
    // What is all in place stays so, and what is left alone is kept as it is and is not a step.
    let on = |_: welcome::Agent| Look { hooks: Some(Hooks::Done), skill: Some(Has::Installed), ..Look::default() };
    let line = line_of(&codex, &State::Ready, false, Some(false), &on);
    assert_eq!(listed_setup(&codex, &line), Setup::On);
    let left = |_: welcome::Agent| Look { hooks: Some(Hooks::Trouble("not valid".into())), skill: Some(Has::Not), ..Look::default() };
    let line = line_of(&codex, &State::Ready, false, Some(false), &left);
    assert_eq!(listed_setup(&codex, &line), line.setup, "what is left alone is kept, and is not a step");
}

#[test]
fn an_agent_that_has_only_one_of_the_two_things_to_put_in_has_a_tip_for_set_up_that_says_only_that() {
    use std::collections::HashSet;
    let both = rows::set_up_tip(Can { hooks: true, skill: true });
    let mut kinds = HashSet::new();
    for agent in welcome::Agent::all().iter().copied() {
        let can = can_of(agent);
        let tip = rows::set_up_tip(can);
        assert!(!tip.is_empty(), "{}", agent.title());
        if can.hooks != can.skill {
            assert_ne!(tip, both, "{} has only one of the two", agent.title());
        }
        kinds.insert((can.hooks, can.skill, tip));
    }
    // The first run has all three kinds of agent (both, hooks alone, a skill alone), and each says a thing of its own.
    assert!(kinds.contains(&(true, true, both)), "an agent with both says what both do");
    assert_eq!(kinds.iter().filter(|(hooks, skill, _)| hooks != skill).map(|(_, _, tip)| *tip).collect::<HashSet<_>>().len(), 2, "{kinds:?}");
}

#[test]
fn the_word_of_a_line_that_has_a_step_says_how_much_is_heard_and_when_a_set_up_failed_and_no_other_word_is_touched() {
    let one_step = Stand::OneStep;
    let plain = list_word(one_step, None, Hears::Other, false);
    assert_eq!(&*plain, rows::word_of(one_step, None), "an agent with nothing to say of its hooks has the word of its stand");
    // How much of it is heard is said in words of its own, and a Set up that failed is the one thing that outranks them.
    let (not, part, failed) = (list_word(one_step, None, Hears::Not, false), list_word(one_step, None, Hears::Part, false), list_word(one_step, None, Hears::Other, true));
    assert!(not != plain && part != plain && not != part && failed != plain && failed != not && failed != part, "{plain:?} {not:?} {part:?} {failed:?}");
    assert_eq!(list_word(one_step, None, Hears::Not, true), failed, "a failure is said whatever was heard");
    // While a press is at work its own word stands alone; every other stand has its own word, whatever the hooks say.
    let working = Some("Setting up\u{2026}");
    assert_eq!(&*list_word(one_step, working, Hears::Not, true), rows::word_of(one_step, working));
    for stand in [Stand::Ready, Stand::Found, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update] {
        for (hears, was_failed) in [(Hears::Not, false), (Hears::Part, true), (Hears::Other, false)] {
            assert_eq!(&*list_word(stand, None, hears, was_failed), rows::word_of(stand, None), "{stand:?}");
        }
    }
}

#[test]
fn a_line_says_how_an_agent_stands_once_by_its_word_or_by_its_button_and_not_by_both() {
    use Hears::{Not, Other, Part};
    // (stand, how much is heard, the Set up of the line failed, the line has a button, the line says its word)
    let table = [
        // Where nothing can be pressed the word is the whole of what is said, and every listed agent has one. MENDED to the new fact: `Installed` (it runs, a sign-in is unknown) and `Found` (only seen) said
        // nothing here, on the ground that the lead of the page said it of every line, and a list of agents with no word at all left a person to guess what each of its lines was.
        (Stand::Ready, Other, false, false, true),
        (Stand::Found, Other, false, false, true),
        (Stand::Seen, Other, false, false, true),
        (Stand::SignIn, Other, false, false, true),
        (Stand::Update, Other, false, false, true),
        (Stand::NotInstalled, Other, false, false, true),
        (Stand::OneStep, Other, false, false, true),
        (Stand::Failed, Other, false, false, true),
        // A button that does the very thing the word would say is the line's only word.
        (Stand::SignIn, Other, false, true, false),
        (Stand::Update, Other, false, true, false),
        (Stand::NotInstalled, Other, false, true, false),
        (Stand::OneStep, Other, false, true, false),
        // A word that says what the button does not stays: how much of the agent is heard, that the Set up failed, that the Check failed.
        (Stand::OneStep, Not, false, true, true),
        (Stand::OneStep, Part, false, true, true),
        (Stand::OneStep, Other, true, true, true),
        (Stand::Failed, Other, false, true, true),
    ];
    for (stand, hears, failed, button, says) in table {
        assert_eq!(list_says_word(stand, None, hears, failed, button), says, "{stand:?}, heard {hears:?}, failed {failed}, button {button}");
    }
    // While a press is at work its own word stands, whatever the line would say at rest.
    for stand in [Stand::Ready, Stand::Found, Stand::Seen, Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update] {
        assert!(list_says_word(stand, Some("Checking\u{2026}"), Other, false, false), "{stand:?}");
    }
}

#[test]
fn the_head_of_a_page_says_how_the_agent_stands_once_by_its_word_or_by_its_button() {
    // (stand, the head has its one button, the head says its word)
    let table = [
        (Stand::SignIn, true, false),
        (Stand::Update, true, false),
        (Stand::NotInstalled, true, false),
        // No button: the word is all there is. A word that says more than the button does stays beside it.
        (Stand::SignIn, false, true),
        (Stand::Update, false, true),
        (Stand::NotInstalled, false, true),
        (Stand::OneStep, true, true),
        (Stand::Failed, true, true),
        (Stand::Ready, false, true),
        (Stand::Found, false, true),
    ];
    for (stand, button, says) in table {
        assert_eq!(head_says_word(stand, None, button), says, "{stand:?}, button {button}");
    }
    // A press that is at work says its own word.
    assert!(head_says_word(Stand::SignIn, Some("Signing in\u{2026}"), true));
}

#[test]
fn a_set_up_that_failed_is_known_while_it_is_kept_and_no_other_press_is_taken_for_it() {
    use welcome::Agent as A;
    let (mut presses, t) = (Presses::default(), Instant::now());
    assert!(!presses.set_up_failed(A::Codex, t), "nothing was pressed");
    presses.begin(A::Codex, Press::SetUp, None, t);
    assert!(!presses.set_up_failed(A::Codex, t), "a press that goes on has not failed");
    presses.end(A::Codex, Press::SetUp, Course::Failed(vec!["Cursio could not be set up".into()]), t);
    assert!(presses.set_up_failed(A::Codex, t));
    assert!(!presses.set_up_failed(A::Claude, t), "it is the agent's own");
    assert!(presses.set_up_failed(A::Codex, t + KEPT - Duration::from_secs(1)));
    assert!(!presses.set_up_failed(A::Codex, t + KEPT), "after its ten minutes the line says nothing of it");
    // A try that works takes the failure away, and a failure of another button is not a failed Set up.
    presses.begin(A::Codex, Press::SetUp, None, t);
    presses.end(A::Codex, Press::SetUp, Course::Done(None), t);
    assert!(!presses.set_up_failed(A::Codex, t));
    presses.begin(A::Codex, Press::TakeOut, None, t);
    presses.end(A::Codex, Press::TakeOut, Course::Failed(vec!["Cursio could not be taken out".into()]), t);
    assert!(!presses.set_up_failed(A::Codex, t), "Take out is not Set up");
}
