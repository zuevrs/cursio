//! What a person's keys become on the agent's own screen, agent by agent, by the keyboard mode that the agent really asks for.
//!
//! The recorded start of each agent (`vendors/real_screens/*.raw`, every byte that it wrote, 110 by 34) says what it asks of the keyboard: `CSI > n u` pushes the flags of the kitty protocol,
//! `CSI ? u` only asks whether the terminal has it. What a key is told as follows from those flags (`keys.rs`), so this table reads the recordings for the flags and then walks the keys that
//! an agent's screen needs: a new line in the box, Escape and Control-C to stop, the arrows, and the words of Option and Command. The agents that only ask the question are not told here what they would push:
//! the harness that recorded them answered nothing, so the flags that each takes after the reply are not in the stream (they are owed to a run that answers, and the table says so).

use super::*;
use crate::testkit::keys::parse;
use crate::testkit::vendors::real_screens_tests::STREAMS;

/// What an agent's recorded start asks of the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// It pushed these flags (`CSI > n u`): the last push of the stream.
    Pushed(u8),
    /// It asked `CSI ? u` and pushed nothing in the recording, whose terminal did not answer.
    OnlyQueried,
    /// It asked nothing of the keyboard: the old bytes are all it gets.
    Nothing,
    /// There is no recording of it.
    NoRecording,
}

/// The agents by the key of their cards, and what each asked.
const AGENTS: [(&str, Asked); 13] = [
    ("claude", Asked::OnlyQueried),
    ("codex", Asked::Pushed(7)),
    ("omp", Asked::OnlyQueried),
    ("pi", Asked::Pushed(7)),
    ("cursor", Asked::Pushed(1)),
    ("opencode", Asked::OnlyQueried),
    ("gemini", Asked::OnlyQueried),
    ("dsh", Asked::NoRecording),
    ("droid", Asked::OnlyQueried),
    ("devin", Asked::OnlyQueried),
    ("grok", Asked::Nothing),
    ("antigravity", Asked::Pushed(5)),
    ("hermes", Asked::Nothing),
];

/// What a recorded stream asked of the keyboard: the flags of its last `CSI > n u`, and whether it asked `CSI ? u` at all.
fn asked_in(raw: &[u8]) -> (Option<u8>, bool) {
    let mut pushed = None;
    let mut queried = false;
    let mut at = 0;
    while at + 2 < raw.len() {
        if raw[at] == 0x1b && raw[at + 1] == b'[' {
            let rest = &raw[at + 2..];
            let end = rest.iter().position(|byte| (0x40..=0x7e).contains(byte)).unwrap_or(rest.len().saturating_sub(1));
            let body = &rest[..end];
            let last = rest.get(end).copied();
            if last == Some(b'u') {
                if body == b"?" {
                    queried = true;
                } else if let Some(digits) = body.strip_prefix(b">") {
                    pushed = std::str::from_utf8(digits).ok().and_then(|flags| flags.parse::<u8>().ok());
                }
            }
            at += 2 + end;
        }
        at += 1;
    }
    (pushed, queried)
}

fn flags(bits: u8) -> TermMode {
    TermMode::from(alacritty_terminal::vte::ansi::KeyboardModes::from_bits_truncate(bits))
}

fn told(source: &str, mode: TermMode, event: Event) -> Option<String> {
    encode_event(&parse(source).unwrap(), mode, true, event).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// The mode that a program is in after it asked what `asked` says.
fn mode_of(asked: Asked) -> Option<TermMode> {
    match asked {
        Asked::Pushed(bits) => Some(flags(bits)),
        Asked::Nothing => Some(TermMode::NONE),
        Asked::OnlyQueried | Asked::NoRecording => None,
    }
}

#[test]
fn the_table_is_what_the_recordings_of_the_agents_ask_of_the_keyboard() {
    for (key, asked) in AGENTS {
        let streams: Vec<_> = STREAMS.iter().filter(|stream| stream.key == key && stream.columns == 110).collect();
        match asked {
            Asked::NoRecording => assert!(streams.is_empty(), "{key} has a recording now: say what it asks"),
            _ => {
                assert_eq!(streams.len(), 1, "{key}: one recording at 110 columns");
                let (pushed, queried) = asked_in(streams[0].raw);
                match asked {
                    Asked::Pushed(bits) => assert_eq!(pushed, Some(bits), "{key}"),
                    Asked::OnlyQueried => assert!(pushed.is_none() && queried, "{key}: pushed {pushed:?}, asked the question: {queried}"),
                    Asked::Nothing => assert!(pushed.is_none() && !queried, "{key}: pushed {pushed:?}, asked the question: {queried}"),
                    Asked::NoRecording => unreachable!(),
                }
            }
        }
    }
    let listed: Vec<&str> = AGENTS.iter().map(|(key, _)| *key).collect();
    for card in crate::testkit::vendors::all() {
        assert!(listed.contains(&card.spec().key), "{} has a card and no row here", card.spec().key);
    }
    assert_eq!(listed.len(), crate::testkit::vendors::all().len());
}

#[test]
fn an_agent_that_pushed_the_flags_is_told_a_new_line_and_a_stop_in_the_words_it_asked_for() {
    for (key, asked) in AGENTS {
        let Some(mode) = mode_of(asked).filter(|_| matches!(asked, Asked::Pushed(_))) else {
            continue;
        };
        // Shift-Enter is a key of its own, and so are Alt-Enter and Control-J: that is how the box is told a new line from a send.
        assert_eq!(told("shift-enter", mode, Event::Press).as_deref(), Some("\x1b[13;2u"), "{key}: Shift-Enter");
        assert_eq!(told("alt-enter", mode, Event::Press).as_deref(), Some("\x1b[13;3u"), "{key}: Alt-Enter");
        assert_eq!(told("ctrl-j", mode, Event::Press).as_deref(), Some("\x1b[106;5u"), "{key}: Control-J");
        // Enter alone is still the send, and Escape and Control-C are told from the bytes of a sequence.
        assert_eq!(told("enter", mode, Event::Press).as_deref(), Some("\r"), "{key}: Enter");
        assert_eq!(told("escape", mode, Event::Press).as_deref(), Some("\x1b[27u"), "{key}: Escape");
        assert_eq!(told("ctrl-c", mode, Event::Press).as_deref(), Some("\x1b[99;5u"), "{key}: Control-C");
        // The arrows keep their forms, the words of Option are the key with its modifier and not the Meta letters, and Command's line keys are the line's own.
        assert_eq!(told("up", mode, Event::Press).as_deref(), Some("\x1b[A"), "{key}: Up");
        assert_eq!(told("alt-left", mode, Event::Press).as_deref(), Some("\x1b[1;3D"), "{key}: Option-Left");
        assert_eq!(told("alt-right", mode, Event::Press).as_deref(), Some("\x1b[1;3C"), "{key}: Option-Right");
        assert_eq!(told("cmd-left", mode, Event::Press).as_deref(), Some("\x01"), "{key}: Command-Left");
        assert_eq!(told("cmd-backspace", mode, Event::Press).as_deref(), Some("\x15"), "{key}: Command-Backspace");
    }
}

#[test]
fn an_agent_that_asked_for_event_types_hears_the_key_let_go_and_one_that_did_not_does_not() {
    for (key, asked) in AGENTS {
        let Asked::Pushed(bits) = asked else {
            continue;
        };
        let mode = flags(bits);
        if bits & 2 != 0 {
            assert_eq!(told("escape", mode, Event::Release).as_deref(), Some("\x1b[27;1:3u"), "{key}: Escape let go");
            assert_eq!(told("ctrl-c", mode, Event::Release).as_deref(), Some("\x1b[99;5:3u"), "{key}: Control-C let go");
            assert_eq!(told("shift-enter", mode, Event::Release).as_deref(), Some("\x1b[13;2:3u"), "{key}: Shift-Enter let go");
            // The send is not told twice: Enter alone has no release unless every key is told.
            assert_eq!(told("enter", mode, Event::Release), None, "{key}: Enter let go");
        } else {
            for source in ["escape", "ctrl-c", "shift-enter", "enter", "up"] {
                assert_eq!(told(source, mode, Event::Release), None, "{key}: {source} let go is not told to a program that did not ask");
            }
        }
    }
}

#[test]
fn an_agent_that_asked_nothing_of_the_keyboard_gets_the_old_bytes_and_its_own_new_line_keys_reach_it() {
    for (key, asked) in AGENTS {
        if asked != Asked::Nothing {
            continue;
        }
        let mode = TermMode::NONE;
        assert_eq!(told("escape", mode, Event::Press).as_deref(), Some("\x1b"), "{key}: Escape");
        assert_eq!(told("ctrl-c", mode, Event::Press).as_deref(), Some("\x03"), "{key}: Control-C");
        assert_eq!(told("enter", mode, Event::Press).as_deref(), Some("\r"), "{key}: Enter");
        // Grok says `Opt+Enter:newline` in its key row, and Hermes takes Alt-Enter and Control-J: both reach them. Shift-Enter is Enter here, as it is in any terminal that was not asked for more.
        assert_eq!(told("alt-enter", mode, Event::Press).as_deref(), Some("\x1b\r"), "{key}: Option-Enter");
        assert_eq!(told("ctrl-j", mode, Event::Press).as_deref(), Some("\n"), "{key}: Control-J");
        assert_eq!(told("shift-enter", mode, Event::Press).as_deref(), Some("\r"), "{key}: Shift-Enter is Enter");
        assert_eq!(told("up", mode, Event::Press).as_deref(), Some("\x1b[A"), "{key}: Up");
        assert_eq!(told("alt-left", mode, Event::Press).as_deref(), Some("\x1bb"), "{key}: Option-Left is the word before");
        assert_eq!(told("alt-right", mode, Event::Press).as_deref(), Some("\x1bf"), "{key}: Option-Right is the word after");
        assert_eq!(told("cmd-left", mode, Event::Press).as_deref(), Some("\x01"), "{key}: Command-Left");
        // A key let go is told to nobody that did not ask.
        assert_eq!(told("escape", mode, Event::Release), None, "{key}");
    }
}

#[test]
fn every_agent_that_was_recorded_turned_on_the_brackets_of_a_paste_so_that_a_paste_goes_in_whole() {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    #[derive(Clone)]
    struct Quiet;
    impl alacritty_terminal::event::EventListener for Quiet {
        fn send_event(&self, _event: alacritty_terminal::event::Event) {}
    }
    struct Size;
    impl alacritty_terminal::grid::Dimensions for Size {
        fn total_lines(&self) -> usize {
            34
        }
        fn screen_lines(&self) -> usize {
            34
        }
        fn columns(&self) -> usize {
            110
        }
    }
    for stream in STREAMS.iter().filter(|stream| stream.columns == 110) {
        let mut term = alacritty_terminal::term::Term::new(crate::osc::emulator(100, alacritty_terminal::term::Osc52::Disabled), &Size, Quiet);
        let mut parser = Processor::<StdSyncHandler>::new();
        parser.advance(&mut term, stream.raw);
        parser.stop_sync(&mut term);
        assert!(term.mode().contains(TermMode::BRACKETED_PASTE), "{}: its screen does not take a paste in brackets", stream.stem());
    }
}

/// modifyOtherKeys (`CSI > 4 ; N m`) is not implemented, and pi and omp do not need it: read in their own sources, each pushes its kitty flags or asks `CSI ? u` and ends with the question for
/// the device attributes, takes ANY kitty answer for the terminal having the protocol, and turns modifyOtherKeys on only when the device answer comes first or the kitty answer says no flags (pi
/// takes it back when a kitty answer comes after). So the emulator answers the kitty question before the device one, with the flags that were pushed, a request for modifyOtherKeys changes
/// nothing, and with the flags on, the keys that the two ask for (a new line in the box, a word to the left) are told in the kitty words that the tests above pin. OpenCode turns it on at its start
/// whatever the answer (`CSI > 4 ; 1 m`, in its recording) and what it pushes after the answer is owed to a run that answers (`owed_runs.tsv`).
#[test]
fn the_probe_of_pi_and_omp_is_answered_in_the_order_that_makes_them_take_the_kitty_keys() {
    use alacritty_terminal::event::{Event as PtyEvent, EventListener};
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use std::sync::{Arc, Mutex};
    #[derive(Clone, Default)]
    struct Replies(Arc<Mutex<Vec<String>>>);
    impl EventListener for Replies {
        fn send_event(&self, event: PtyEvent) {
            if let PtyEvent::PtyWrite(text) = event {
                self.0.lock().unwrap().push(text);
            }
        }
    }
    struct Size;
    impl alacritty_terminal::grid::Dimensions for Size {
        fn total_lines(&self) -> usize {
            34
        }
        fn screen_lines(&self) -> usize {
            34
        }
        fn columns(&self) -> usize {
            110
        }
    }
    let emulator = || {
        let replies = Replies::default();
        (alacritty_terminal::term::Term::new(crate::osc::emulator(100, Osc52::Disabled), &Size, replies.clone()), replies)
    };
    for (who, bytes, kitty) in [("pi", &b"\x1b[>7u\x1b[?u\x1b[c"[..], "\x1b[?7u"), ("omp", &b"\x1b[?u\x1b[c"[..], "\x1b[?0u")] {
        let (mut term, replies) = emulator();
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes);
        assert_eq!(*replies.0.lock().unwrap(), [kitty, "\x1b[?6c"], "{who}: the kitty answer comes first, then the device attributes");
    }
    let (mut term, replies) = emulator();
    let mut parser = Processor::<StdSyncHandler>::new();
    parser.advance(&mut term, b"\x1b[>7u");
    let on = *term.mode();
    parser.advance(&mut term, b"\x1b[>4;2m\x1b[>4;1m\x1b[>4;0m");
    assert_eq!(*term.mode(), on, "a request for modifyOtherKeys changes nothing on the screen");
    assert!(replies.0.lock().unwrap().is_empty(), "and is not answered");
    assert_eq!(told("shift-enter", on, Event::Press).as_deref(), Some("\x1b[13;2u"), "a new line in the box");
    assert_eq!(told("alt-left", on, Event::Press).as_deref(), Some("\x1b[1;3D"), "a word to the left");
}
