//! A start that no word answered says the words of the agent's card where the card has them (`fix193`, b819). OpenCode with no provider set up says nothing
//! at all, not even an error; its card knows (`silent_start_note`), and the Thread's line of the wait already said it, but the start that gave up after its
//! 30 s said `the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?`, a question for an agent that cannot be spoken to
//! and not for one that waits for a provider. An agent whose card has no note keeps that line as it was, and what an agent printed first wins over both.
//! The clock is `Talk::later`: nothing here waits, and no program is run.

use super::*;
use crate::vendors::VendorId;

/// What every agent that has no note of its own is told, as it was.
const QUESTION: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";

/// What the Thread was told went wrong, as the window shows it: the red notes, in the order they came.
fn told_wrong(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// A conversation with a program that was started, said nothing, and is looked at once, `secs` later.
fn silent_for(options: Options, secs: u64) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(secs));
    talk.ev(Ev::Tick);
    talk
}

fn command(words: &[&str]) -> Options {
    Options { command: words.iter().map(|word| word.to_string()).collect(), ..chatty() }
}

/// The words that OpenCode's card has for a start that is silent.
fn opencode_note() -> &'static str {
    VendorId::OpenCode.spec().acp_quirks.silent_start_note().expect("OpenCode's card knows why it is silent")
}

#[test]
fn opencode_that_said_nothing_is_told_by_the_words_of_its_card_and_not_by_a_question_about_the_protocol() {
    let note = opencode_note();
    // By its name and by a path to it, which is told by the name of the program at its end.
    for program in ["opencode", "/opt/homebrew/bin/opencode"] {
        let talk = silent_for(command(&[program, "acp"]), 31);
        assert_eq!(talk.exit, Some(1), "{program}: {}", talk.plain());
        assert_eq!(told_wrong(&talk), [note], "{program}");
        assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)), "{program}: {:?}", talk.chat);
        // The terminal of the pane says the same, as it says every failure, and has no question in it.
        assert!(talk.plain().contains(&format!("\u{2717} {note}")), "{program}: {}", talk.plain());
        assert!(!talk.plain().contains("does it speak"), "{program}: {}", talk.plain());
    }
    // Inside its 30 s nothing is said at all, as before.
    let waiting = silent_for(command(&["opencode", "acp"]), 25);
    assert_eq!(waiting.exit, None, "{}", waiting.plain());
    assert!(told_wrong(&waiting).is_empty(), "{:?}", waiting.chat);
}

#[test]
fn an_agent_whose_card_has_no_note_and_a_program_that_no_card_names_keep_the_question_byte_for_byte() {
    for &id in crate::vendors::all() {
        let card = id.spec();
        if card.acp_quirks.silent_start_note().is_some() {
            continue;
        }
        // Mended to the new fact (b3472): a card that says its start is long (`initialize_within_secs`: Hermes Agent's launcher syncs a new data root first) gives up at that number and not at 30 s, and the
        // question is the same byte for byte when it does. The pin said 31 s for every card that has no note.
        let secs = card.initialize_within_secs.map_or(31, |own| own.max(30) + 1);
        let talk = silent_for(command(&[card.tui_binary, "acp"]), secs);
        assert_eq!(talk.exit, Some(1), "{}: {}", card.display_name, talk.plain());
        // Mended to the new fact (b5659, b5660): a card that says its first start is long (dsh, Hermes Agent) is asked no question about the protocol when its program is still there and has said nothing: it was slow, and the words say so
        // (`slow_first_start.rs` holds them whole). The question is the same byte for byte for every card that says nothing of a long start.
        if card.initialize_within_secs.is_some() {
            let words = told_wrong(&talk);
            assert_eq!(words.len(), 1, "{}: {:?}", card.display_name, talk.chat);
            assert!(words[0].starts_with("the agent did not answer when Cursio started it, after ") && words[0].ends_with("it had printed nothing"), "{}: {words:?}", card.display_name);
            assert!(!words[0].contains("does it speak"), "{}: {words:?}", card.display_name);
        } else {
            assert_eq!(told_wrong(&talk), [QUESTION], "{}", card.display_name);
        }
    }
    // No card names this program.
    let talk = silent_for(command(&["/opt/fake/agent", "--acp"]), 31);
    assert_eq!(told_wrong(&talk), [QUESTION]);
    assert!(talk.plain().contains(&format!("\u{2717} {QUESTION}")), "{}", talk.plain());
    // And a note is OpenCode's alone today: this says so, where a card that gets one would change a line that people may have looked up.
    let with_note: Vec<&str> = crate::vendors::all().iter().filter(|id| id.spec().acp_quirks.silent_start_note().is_some()).map(|id| id.spec().display_name).collect();
    assert_eq!(with_note, ["OpenCode"], "a card with a note says it at the end of a quiet start: look at its failure too");
}

#[test]
fn what_the_agent_printed_first_wins_over_the_note_and_over_the_question() {
    for (program, what) in [("opencode", "EPERM: uv_cwd"), ("/opt/fake/agent", "npm WARN something")] {
        let mut talk = Talk::new(command(&[program, "acp"]));
        talk.ev(Ev::Start);
        talk.later(Duration::from_secs(10));
        talk.ev(Ev::Noise(what.into()));
        talk.later(Duration::from_secs(25));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, Some(1), "{program}: {}", talk.plain());
        assert_eq!(told_wrong(&talk), [format!("the agent did not answer when Cursio started it; the first it printed was: {what}")], "{program}");
        assert!(!talk.plain().contains(opencode_note()) && !talk.plain().contains("does it speak"), "{program}: {}", talk.plain());
    }
}

#[test]
fn the_note_is_said_in_every_way_the_start_can_end_and_a_launcher_is_still_told_by_what_it_is() {
    let note = opencode_note();
    // A Thread that goes back to a session stays for the window to let go of (`Try again` is its button), so there is no exit; the words are the same.
    let resumed = silent_for(Options { resume: Some("sess-1".into()), ..command(&["opencode", "acp"]) }, 31);
    assert_eq!(resumed.exit, None, "{}", resumed.plain());
    assert_eq!(told_wrong(&resumed), [note]);
    // `cursio acp` run by hand has no window: the words end the line on its screen.
    let by_hand = silent_for(Options { chat: false, ..command(&["opencode", "acp"]) }, 31);
    assert_eq!(by_hand.exit, Some(1), "{}", by_hand.plain());
    assert!(by_hand.plain().contains(&format!("\u{2717} {note}\n")), "{}", by_hand.plain());
    // A launcher that starts it has the window of a launcher and the words of one: it is the launcher that may be fetching, and nothing is known of
    // the agent that it has not run yet. That arm is as it was.
    let launched = silent_for(command(&["bunx", "opencode", "acp"]), 125);
    assert_eq!(launched.exit, Some(1), "{}", launched.plain());
    let words = told_wrong(&launched).pop().unwrap_or_default();
    assert!(words.starts_with("`bunx` did not start the agent in 2m: "), "{words}");
    assert!(!words.contains(note), "{words}");
}

#[test]
fn the_card_that_a_failed_start_has_reads_the_note_as_its_line_and_keeps_the_way_to_the_agents_own_screen() {
    use crate::thread_states::{DeadEnd, DeadEndButton, state_buttons_of};
    let note = opencode_note();
    let plain = crate::thread_states::plain_error(note);
    // The line is the first sentence, as it is for any failure, and nothing in the note is taken for a limit, a sign-in or a missing model.
    assert_eq!(plain.line, "OpenCode says nothing until a provider is set up", "{plain:?}");
    assert_eq!(plain.action, Some(crate::thread_states::Action::TryAgain), "{plain:?}");
    // All of it is behind `Details`, where the person finds the way that the note names.
    assert_eq!(plain.details, note, "{plain:?}");
    // The way to the agent's own screen is the card's button for how the Thread ended, not a word of the failure: a Thread that was asked for a
    // session has a card, a new one a band, and both have it for OpenCode on this computer.
    for kind in [DeadEnd::DidNotOpen, DeadEnd::Stopped] {
        let buttons = state_buttons_of(kind, "OpenCode", false, false, false, true);
        assert!(buttons.contains(&DeadEndButton::OpenInTerminal), "{kind:?}: {buttons:?}");
    }
}
