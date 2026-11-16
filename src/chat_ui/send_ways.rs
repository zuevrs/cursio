//! What the two send keys of a Thread's field do while the agent works, and what the send button says of them (`build138_thread_send_models`, t1).
//!
//! A message that is written while a turn is at work waits for the turn to end: that is what Return and a press on the button do, and the message
//! stands in the strip over the field. Command and Return is the other way, where the agent has one: it sends the message INTO the turn at once, as
//! `Send now` on a message that waits does (`Engine::send_now`: the agent is asked to take it in, and a steer that is not answered in 10 seconds
//! goes back to the strip with a note). Where the agent cannot take a message into a turn, Command and Return does what Return does and the tip of
//! the button says so, so that no key of the field does nothing. With no turn at work nothing is changed: both keys send, and the tip is the one it
//! always had.
//!
//! This file is the rule as plain data. `ChatView::send_with` (`view_draft.rs`) does it, `render.rs` draws the tip, and the `chat` step of a script
//! reads `ChatView::send_describe`. The button names the way itself too (`build307`, his A900c): while a turn is at work and a message is written it grows over about a
//! quarter of a second into a capsule that says `Queue`, or `Steer` while Command is held where the agent steers; the last section of the file is that (`Pill`, `button_face`).

use super::*;
use crate::design::springs::{self, Glide};
use crate::keymap::live::chord_or;
use gpui_kit::{ElementId, Modifiers, ModifiersChangedEvent};

/// What a press of a send key does with the words that are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SendAs {
    /// No turn is at work: the message goes to the agent at once.
    Send,
    /// A turn is at work: the message waits in the strip until it ends.
    Queue,
    /// A turn is at work and the agent takes the message into it.
    Steer,
}

impl SendAs {
    /// The word of the key's row in the tip, and the name of the button to a screen reader.
    pub(super) fn word(self) -> &'static str {
        match self {
            SendAs::Send => "Send",
            SendAs::Queue => "Queue",
            SendAs::Steer => "Steer",
        }
    }
}

/// Which of the two keys a press was: Return and the button, or Command and Return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SendKey {
    Plain,
    Command,
}

/// What decides what the two keys do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SendFacts {
    /// A turn is at work.
    pub(super) working: bool,
    /// The turn is being stopped: a message is not taken into a turn that ends.
    pub(super) stopping: bool,
    /// A question of the agent waits for the person: a message lets it go first (`ask_gives_way`) and the turn is not in the state of one that
    /// takes a message in, so both keys do what Return does.
    pub(super) asked: bool,
    /// The agent takes a message into a turn that is at work (`ChatLog::send_now_tip` has no word against it): Codex and omp by what their cards say,
    /// Claude Code where its adapter said so in `initialize`.
    pub(super) steers: bool,
    /// The agent takes the whole of a message into the turn, files with it (`ChatLog::takes_in_turn`, which only an adapter that said so has). Codex's
    /// `turn/steer` and omp's follow-up carry words and nothing else, so for a message with files the engine would stop the turn to send it, and a key
    /// that says Steer must never do that.
    pub(super) takes_files: bool,
    /// The message that is written has files with it.
    pub(super) files: bool,
}

impl SendFacts {
    /// The facts of a Thread whose agent is asked: `files` is whether the message has any, `stopping` whether a stop is on its way.
    pub(super) fn of(log: &chat::ChatLog, files: bool, stopping: bool) -> SendFacts {
        SendFacts {
            working: log.working.is_some(),
            stopping,
            asked: log.asked().is_some(),
            steers: log.send_now_tip().is_none(),
            takes_files: log.takes_in_turn,
            files,
        }
    }

    /// Whether Command and Return may take the message into the turn: the agent does it, the turn is neither ending nor waiting for an answer, and the
    /// message is of a kind that the agent takes in.
    fn may_steer(self) -> bool {
        self.steers && !self.stopping && !self.asked && (!self.files || self.takes_files)
    }
}

/// What each key does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ways {
    /// Return, and a press on the button.
    pub(super) plain: SendAs,
    /// Command and Return.
    pub(super) command: SendAs,
}

impl Ways {
    /// What a press of `key` does.
    pub(super) fn of_key(self, key: SendKey) -> SendAs {
        match key {
            SendKey::Plain => self.plain,
            SendKey::Command => self.command,
        }
    }
}

/// What the keys do: with no turn at work both send; while one is, Return queues and Command and Return steers where it may and queues where it
/// may not.
pub(super) fn ways(facts: SendFacts) -> Ways {
    if !facts.working {
        return Ways { plain: SendAs::Send, command: SendAs::Send };
    }
    Ways { plain: SendAs::Queue, command: if facts.may_steer() { SendAs::Steer } else { SendAs::Queue } }
}

/// The line under the rows of the tip where Command and Return queues as Return does and the person may wonder why: the agent has no way to take a
/// message into a turn, or has none for files. None where the reason is plain (a turn that is being stopped, a question that waits) or where there
/// is no wonder.
pub(super) fn why_it_waits(facts: SendFacts) -> Option<&'static str> {
    if !facts.working || facts.stopping || facts.asked || facts.may_steer() {
        return None;
    }
    Some(if facts.steers { FILES_WAIT } else { TURN_END_ONLY })
}

/// For an agent that has no way to take a message into a turn.
pub(super) const TURN_END_ONLY: &str = "This agent takes it only when its turn ends";
/// For an agent that takes words into a turn and not files (Codex, omp).
pub(super) const FILES_WAIT: &str = "Files wait for the turn to end";

/// The keys of the tip, as the system says them: a Mac's glyphs, and on a PC the chord that the field takes there (`keymap::live::chord_or`). The field reads Return, Command and
/// Return (the library's secondary key: Control on a PC) and Shift and Return.
pub(super) fn return_key() -> &'static str {
    chord_or("\u{21a9}", "enter")
}

fn command_return() -> &'static str {
    chord_or("\u{2318}\u{21a9}", "ctrl-enter")
}

pub(super) fn shift_return() -> &'static str {
    chord_or("\u{21e7}\u{21a9}", "shift-enter")
}

/// What the tip of the button says: a row for each key, the first the key that the button itself is, and the line under them where there is one.
pub(super) struct Tip {
    pub(super) rows: Vec<(&'static str, Option<String>)>,
    pub(super) hint: Option<&'static str>,
}

/// The tip of the button for these facts. With no turn at work it is what it has always been (`Send` on Return, `New line` on Shift and Return).
pub(super) fn tip(facts: SendFacts) -> Tip {
    let ways = ways(facts);
    let mut rows = vec![(ways.plain.word(), Some(return_key().to_string()))];
    if ways.plain != SendAs::Send {
        rows.push((ways.command.word(), Some(command_return().to_string())));
    }
    rows.push(("New line", Some(shift_return().to_string())));
    Tip { rows, hint: why_it_waits(facts) }
}

impl ChatView {
    /// The facts of the field as it is now.
    pub(super) fn send_facts(&self, cx: &App) -> SendFacts {
        let files = !self.files.is_empty();
        let stopping = self.stopping(cx);
        match self.terminal.read(cx).chat() {
            Some(log) => SendFacts::of(log, files, stopping),
            None => SendFacts { working: false, stopping, asked: false, steers: false, takes_files: false, files },
        }
    }

    /// What the two keys do while a turn is at work, in a line, for the `chat` step of a script (`Return Queue, Command-Return Steer`); none while no
    /// turn is at work, where both send.
    pub fn send_describe(&self, cx: &App) -> Option<String> {
        let facts = self.send_facts(cx);
        let ways = ways(facts);
        (ways.plain != SendAs::Send).then(|| {
            let mut line = format!("Return {}, Command-Return {}", ways.plain.word(), ways.command.word());
            if let Some(why) = why_it_waits(facts) {
                line.push_str(&format!(" ({why})"));
            }
            line
        })
    }
}

// ---- the button names the action -------------------------------------------------------------------------------------------------

/// How big the word on the button is: the size of the labels of the card's row, in medium so that it reads on the lit fill that a message to send gives the button.
pub(super) const WORD: f32 = THREAD_META;
/// How much room the capsule leaves at each side of its word.
const PAD: f32 = 12.0;
/// Where in the opening of the capsule the arrow is gone and the word is come: the arrow fades over the first half, the word over the last two thirds.
const ARROW_GONE: f32 = 0.5;
const WORD_FROM: f32 = 0.35;

/// The word that the button says: none while it is the round arrow (no turn at work, so both keys send, or nothing written, where it is the Stop), and while one is and a
/// message is written the word of the way the message goes: Return's, and Command and Return's while Command is held (`command`).
pub(super) fn pill_word(facts: SendFacts, sending: bool, command: bool) -> Option<SendAs> {
    if !facts.working || !sending {
        return None;
    }
    let ways = ways(facts);
    Some(if command { ways.command } else { ways.plain })
}

/// Whether Command is held so as to make Return the second way: the secondary modifier of the system, and not with Shift, which makes Return a new line.
fn command_held(held: &Modifiers) -> bool {
    crate::keymap::windows::secondary(held) && !held.shift
}

/// How wide the capsule is that says a word `word` design points wide: the word and its room at both sides, never narrower than the round button.
pub(super) fn pill_width(word: f32) -> f32 {
    (word.ceil() + 2.0 * PAD).max(SEND)
}

/// Whether the one row can spare the room for a capsule `full` wide in the place of the round button: with it the words of the field keep `field::TEXT_LEAST` in the bar
/// that was last measured, the chip of the model saying less where it has to (`slots::one_row`, which is how the card itself decides). It asks the room of the one row and never
/// the shape the card has just now, so that a second line written does not take the word off the button.
pub(super) fn pill_room(seen: &slots::Measured, full: f32) -> bool {
    let items: Vec<slots::Item> = seen.items.iter().map(|item| if item.slot == slots::Slot::Send { slots::Item { slot: item.slot, width: full } } else { *item }).collect();
    slots::one_row(seen.width, &items, seen.short).text + 0.01 >= field::TEXT_LEAST
}

/// What stands on the button now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Said {
    /// The word stands.
    Still(SendAs),
    /// `done` (0 to 1) of the roll from one word to the next is done: `leaving` goes up and out as `coming` comes up from below.
    Rolling { leaving: SendAs, coming: SendAs, done: f32 },
}

/// What a frame draws of the button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    /// How wide the button is, in design points.
    pub(super) width: f32,
    /// How far open the capsule is, from the round arrow (0) to the capsule with its word (1).
    pub(super) open: f32,
    /// The word on it: none while it is the round arrow and no word is on its way out.
    pub(super) said: Option<Said>,
    /// The window is to be drawn again for the button to go on.
    pub(super) moving: bool,
}

/// What the window asks of motion in a frame, read once (`Motion::asked`) so that the button's rule below is a function of what it is told and never of a flag of the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Motion {
    /// Motion is wanted: it is not reduced, the run is not a script's and the picture is not one that is kept still (`widgets::moves`).
    pub(super) wanted: bool,
    /// A script holds the clock and steps it by hand, so no frame is asked for (`widgets::step_mode`).
    pub(super) by_hand: bool,
}

impl Motion {
    pub(super) fn asked() -> Motion {
        Motion { wanted: widgets::moves(), by_hand: widgets::step_mode() }
    }
}

/// What the button keeps from one frame to the next: how wide it is on its way to being and the word that stands on it. The width is the quiet spring (`springs::SOFT`, over in about a
/// quarter of a second), which goes on from where it is at the speed it has when the word is turned half way, so a Command that is let go of while the capsule opens does not jump; the
/// word rolls as the status line does (`Tempo::ROLL`) and is told at once, with no hold: what the button says is what a key does now. Where motion is not wanted the button is as it ends.
#[derive(Debug)]
pub(super) struct Pill {
    /// How wide the button is: `SEND` round, or the capsule that says the word.
    width: Glide<1>,
    /// The word on it and the width of the capsule that says it, kept while the capsule closes so that the word fades with the width and does not vanish at once.
    word: Option<(SendAs, f32)>,
    /// The word that rolls out as `word` rolls in, and when the roll began.
    gone: Option<(SendAs, Instant)>,
}

impl Pill {
    /// A button that is as `want` says from the first frame it is drawn in: a Thread that opens with a turn at work and a message written has no capsule that grows.
    pub(super) fn new(want: Option<(SendAs, f32)>, now: Instant) -> Pill {
        Pill { width: Glide::resting(springs::SOFT, [want.map_or(SEND, |(_, full)| full)], now), word: want, gone: None }
    }

    /// The button is told what is wanted of it at `now` (the word and the width of the capsule that says it, or none for the round button) and says what to draw.
    pub(super) fn follow(&mut self, want: Option<(SendAs, f32)>, now: Instant, motion: Motion) -> Drawn {
        self.width.retarget([want.map_or(SEND, |(_, full)| full)], now);
        if let Some((word, full)) = want {
            if let Some((was, _)) = self.word.filter(|(was, _)| *was != word)
                && motion.wanted
            {
                self.gone = Some((was, now));
            }
            self.word = Some((word, full));
        }
        let settled = self.width.settled(now);
        let [width] = if motion.wanted && !settled { self.width.at(now) } else { self.width.target() };
        // The word goes when the button is round again and has stopped.
        if want.is_none() && (!motion.wanted || settled) {
            self.word = None;
            self.gone = None;
        }
        let full = self.word.map_or(SEND, |(_, full)| full);
        let open = if full > SEND { ((width - SEND) / (full - SEND)).clamp(0.0, 1.0) } else { 0.0 };
        let said = match (self.word, self.gone) {
            (Some((coming, _)), Some((leaving, since))) => {
                let done = (now.saturating_duration_since(since).as_secs_f32() / widgets::Tempo::ROLL.time.as_secs_f32()).clamp(0.0, 1.0);
                if done < 1.0 {
                    Some(Said::Rolling { leaving, coming, done })
                } else {
                    self.gone = None;
                    Some(Said::Still(coming))
                }
            }
            (Some((word, _)), None) => Some(Said::Still(word)),
            (None, _) => None,
        };
        let rolling = matches!(said, Some(Said::Rolling { .. }));
        Drawn { width, open, said, moving: motion.wanted && !motion.by_hand && (!settled || rolling) }
    }
}

/// What watches Command for the field (`ChatView::draw` hands it to the box of the field, which is on the way of the keyboard whenever the field has it): when the Command that Return
/// is the second way with goes down or up, the Thread is drawn again, so the word of the button says what a key does now. The truth is what the window reads of the modifiers when it
/// draws (`ChatView::send_pill`); this is the state that is only the way to a new frame, and asks for one only when Command changed.
pub(super) fn watch_command(window: &mut Window, key: ElementId, cx: &mut App) -> impl Fn(&ModifiersChangedEvent, &mut Window, &mut App) + 'static {
    let held = window.use_keyed_state(key, cx, |_, _| false);
    move |event, _, cx| {
        let now = command_held(&event.modifiers);
        held.update(cx, |held, cx| {
            if *held != now {
                *held = now;
                cx.notify();
            }
        });
    }
}

impl ChatView {
    /// What the send button is in this frame (`Pill`): the round arrow, or a capsule with the word of the way a message goes, and how far on its way to either. The word is Command and
    /// Return's only while Command is held and the field has the keyboard (that is where the key is pressed); where the pane has no room for the capsule the button stays round.
    pub(super) fn send_pill(&self, facts: SendFacts, sending: bool, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let command = command_held(&window.modifiers()) && self.focus.is_focused(window);
        let factor = crate::scale::factor();
        let widths = [SendAs::Queue, SendAs::Steer].map(|word| pill_width(super::selection::measure(window, word.word(), WORD, FontWeight::MEDIUM) / factor));
        let width_of = |word: SendAs| if word == SendAs::Steer { widths[1] } else { widths[0] };
        let room = self.row.seen.borrow().as_ref().is_some_and(|seen| pill_room(seen, widths[0].max(widths[1])));
        let want = pill_word(facts, sending, command).filter(|_| room).map(|word| (word, width_of(word)));
        let now = widgets::now();
        // One button for each Thread of the window: the state is keyed by the view, so a window with two Threads in its panes has two buttons that move on their own.
        let state = window.use_keyed_state(("chat-send-pill", cx.entity_id()), cx, move |_, _| Pill::new(want, now));
        let drawn = state.update(cx, |pill, _| pill.follow(want, now, Motion::asked()));
        if drawn.moving {
            window.request_animation_frame();
        }
        drawn
    }
}

/// What stands on the button for `drawn`: the round arrow where it is round, and for the capsule the arrow that fades out as the word comes in, the word rolling to the next one when the
/// way changes. The word is raised as the words of the row's other controls are (`field::lifted`), so that its letters stand on their axis; it is known by `chat-send-word` and by
/// `chat-send-word-queue` or `-steer`.
pub(super) fn button_face(drawn: Drawn, colours: widgets::Colours) -> AnyElement {
    let arrow = glyph(assets::SEND, crate::controls::ICON, colours.text);
    let Some(said) = drawn.said else {
        forget_named("chat-send-word");
        return arrow.into_any_element();
    };
    let line = |word: SendAs, top: f32, clear: f32, known: bool| {
        let words = field::lifted(SharedString::from(word.word()), WORD).text_size(px(WORD)).font_weight(FontWeight::MEDIUM).text_color(colours.text).whitespace_nowrap();
        let words = if known { named(named(words, || "chat-send-word".to_string()), move || format!("chat-send-word-{}", word.word().to_lowercase())) } else { words };
        div().absolute().left_0().right_0().top(px(top)).h(px(SEND)).flex().items_center().justify_center().opacity(clear).child(words)
    };
    let fade = ((drawn.open - WORD_FROM) / (1.0 - WORD_FROM)).clamp(0.0, 1.0);
    let lines = match said {
        Said::Still(word) => vec![line(word, 0.0, fade, true)],
        Said::Rolling { leaving, coming, done } => {
            let way = widgets::Tempo::ROLL.curve.at(done);
            vec![line(leaving, -way * SEND, (1.0 - way) * fade, false), line(coming, (1.0 - way) * SEND, way * fade, true)]
        }
    };
    let arrow = div().absolute().size_full().flex().items_center().justify_center().opacity((1.0 - drawn.open / ARROW_GONE).clamp(0.0, 1.0)).child(arrow);
    div().absolute().top_0().left_0().size_full().overflow_hidden().child(arrow).children(lines).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn at work, an agent that steers the words of a message, and a message of words alone.
    const STEERS: SendFacts = SendFacts { working: true, stopping: false, asked: false, steers: true, takes_files: false, files: false };

    #[test]
    fn with_no_turn_at_work_both_keys_send() {
        for steers in [false, true] {
            let facts = SendFacts { working: false, steers, ..STEERS };
            assert_eq!(ways(facts), Ways { plain: SendAs::Send, command: SendAs::Send }, "nothing changes when the agent is idle (steers {steers})");
        }
    }

    #[test]
    fn at_work_return_queues_and_command_return_steers_where_the_agent_takes_a_message_in() {
        assert_eq!(ways(STEERS), Ways { plain: SendAs::Queue, command: SendAs::Steer });
    }

    #[test]
    fn at_work_an_agent_that_cannot_steer_gets_the_same_of_both_keys() {
        let facts = SendFacts { steers: false, ..STEERS };
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue }, "no key of the field does nothing: it queues, as Return does");
    }

    #[test]
    fn files_are_steered_only_by_an_agent_that_takes_them_into_a_turn() {
        let codex = SendFacts { files: true, ..STEERS };
        assert_eq!(ways(codex).command, SendAs::Queue, "Codex and omp take words into a turn, and the engine would stop the turn for files");
        let claude = SendFacts { files: true, takes_files: true, ..STEERS };
        assert_eq!(ways(claude).command, SendAs::Steer, "Claude Code's steering request carries the whole message");
    }

    #[test]
    fn a_turn_that_is_being_stopped_is_not_steered_into() {
        assert_eq!(ways(SendFacts { stopping: true, ..STEERS }).command, SendAs::Queue);
    }

    #[test]
    fn a_question_that_waits_is_let_go_by_either_key_and_neither_steers() {
        let facts = SendFacts { asked: true, ..STEERS };
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue });
        assert_eq!(tip(facts).hint, None, "the card says what waits");
    }

    #[test]
    fn a_press_does_what_its_key_does() {
        let steers = ways(STEERS);
        assert_eq!(steers.of_key(SendKey::Plain), SendAs::Queue);
        assert_eq!(steers.of_key(SendKey::Command), SendAs::Steer);
    }

    #[test]
    fn the_words_of_the_three_ways() {
        assert_eq!((SendAs::Send.word(), SendAs::Queue.word(), SendAs::Steer.word()), ("Send", "Queue", "Steer"));
    }

    /// The rows of the tip as one string each: the words, a space and the caps.
    fn rows_of(facts: SendFacts) -> Vec<String> {
        tip(facts).rows.iter().map(|(words, key)| format!("{words} {}", key.as_deref().unwrap_or(""))).collect()
    }

    #[test]
    fn the_tip_of_an_idle_thread_is_the_one_it_always_had() {
        let idle = SendFacts { working: false, ..STEERS };
        assert_eq!(rows_of(idle), ["Send \u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(idle).hint, None);
    }

    #[test]
    fn the_tip_of_a_thread_at_work_names_what_each_key_does() {
        assert_eq!(rows_of(STEERS), ["Queue \u{21a9}", "Steer \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(STEERS).hint, None, "where it steers there is nothing to explain");
    }

    #[test]
    fn the_tip_of_an_agent_that_cannot_steer_says_so_and_why() {
        let facts = SendFacts { steers: false, ..STEERS };
        assert_eq!(rows_of(facts), ["Queue \u{21a9}", "Queue \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(facts).hint, Some(TURN_END_ONLY));
    }

    #[test]
    fn the_tip_of_a_message_with_files_to_codex_says_that_files_wait() {
        let facts = SendFacts { files: true, ..STEERS };
        assert_eq!(rows_of(facts)[1], "Queue \u{2318}\u{21a9}");
        assert_eq!(tip(facts).hint, Some(FILES_WAIT));
    }

    #[test]
    fn a_turn_that_is_ending_needs_no_word_of_why_the_message_waits() {
        let facts = SendFacts { stopping: true, ..STEERS };
        assert_eq!(rows_of(facts)[1], "Queue \u{2318}\u{21a9}");
        assert_eq!(tip(facts).hint, None);
    }

    #[test]
    fn the_words_of_the_tip_are_plain_and_short() {
        for words in [TURN_END_ONLY, FILES_WAIT] {
            assert!(words.chars().count() <= 44, "a tip is one line: {words}");
            assert!(!words.contains('!') && words.is_ascii(), "{words}");
        }
    }

    // ---- the capsule ----

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// What the button is asked to say: `Queue` in a capsule of 62 points, `Steer` in one of 60.
    const QUEUE: Option<(SendAs, f32)> = Some((SendAs::Queue, 62.0));
    const STEER: Option<(SendAs, f32)> = Some((SendAs::Steer, 60.0));
    /// Motion that is wanted, and motion that is not (reduced, or a script's run): told to the button, never read from the process.
    const MOVES: Motion = Motion { wanted: true, by_hand: false };
    const STILL: Motion = Motion { wanted: false, by_hand: false };

    #[test]
    fn the_button_says_a_word_only_while_a_turn_is_at_work_and_a_message_is_written() {
        assert_eq!(pill_word(STEERS, true, false), Some(SendAs::Queue), "Return queues a message while a turn is at work");
        assert_eq!(pill_word(STEERS, true, true), Some(SendAs::Steer), "Command and Return steers where the agent takes a message into a turn");
        assert_eq!(pill_word(SendFacts { steers: false, ..STEERS }, true, true), Some(SendAs::Queue), "and queues where it cannot");
        assert_eq!(pill_word(SendFacts { stopping: true, ..STEERS }, true, true), Some(SendAs::Queue), "a turn that is ending is not steered into");
        assert_eq!(pill_word(SendFacts { asked: true, ..STEERS }, true, true), Some(SendAs::Queue), "nor one that waits for an answer");
        assert_eq!(pill_word(STEERS, false, false), None, "nothing written: the button is the Stop, which is round");
        assert_eq!(pill_word(SendFacts { working: false, ..STEERS }, true, true), None, "no turn at work: both keys send, and the button is the arrow");
    }

    #[test]
    fn what_the_button_says_is_what_the_key_that_is_held_does() {
        for facts in [STEERS, SendFacts { steers: false, ..STEERS }, SendFacts { files: true, ..STEERS }, SendFacts { stopping: true, ..STEERS }] {
            let ways = ways(facts);
            assert_eq!(pill_word(facts, true, false), Some(ways.of_key(SendKey::Plain)), "{facts:?}");
            assert_eq!(pill_word(facts, true, true), Some(ways.of_key(SendKey::Command)), "{facts:?}");
        }
    }

    #[test]
    fn command_is_the_secondary_key_of_the_system_and_never_with_shift() {
        let secondary = if crate::keymap::windows::windows_keys() { Modifiers { control: true, ..Modifiers::none() } } else { Modifiers { platform: true, ..Modifiers::none() } };
        assert!(command_held(&secondary));
        assert!(!command_held(&Modifiers { shift: true, ..secondary }), "Shift and Return is a new line, not the second way");
        assert!(!command_held(&Modifiers::none()));
    }

    #[test]
    fn the_capsule_is_the_word_and_its_room_and_never_narrower_than_the_round_button() {
        assert_eq!(pill_width(37.2), 38.0 + 2.0 * PAD);
        assert_eq!(pill_width(0.0), SEND, "a word that is not there leaves the round button");
    }

    #[test]
    fn the_capsule_grows_from_the_round_button_over_the_quiet_spring_and_stops_at_its_width() {
        let t0 = Instant::now();
        let mut pill = Pill::new(None, t0);
        let first = pill.follow(QUEUE, t0, MOVES);
        assert!((first.width - SEND).abs() < 0.01 && first.open < 0.001, "the first frame is the round arrow, and the growth begins from there: {first:?}");
        assert!(first.moving, "a frame is asked for while it grows");
        let mut last = SEND;
        for ms in (16u64..=400).step_by(16) {
            let now = pill.follow(QUEUE, at(t0, ms), MOVES);
            assert!(now.width >= last - 0.001 && now.width <= 62.0 + 0.001, "it only grows and never passes its end: {now:?} at {ms} ms");
            assert!((0.0..=1.0).contains(&now.open), "{now:?}");
            if ms == 96 {
                assert!(now.width > SEND + 2.0 && now.width < 62.0 - 2.0 && now.moving, "it is on its way at about 100 ms: {now:?}");
            }
            last = now.width;
        }
        let done = pill.follow(QUEUE, at(t0, 700), MOVES);
        assert_eq!((done.width, done.open, done.said, done.moving), (62.0, 1.0, Some(Said::Still(SendAs::Queue)), false), "over: the capsule with its word, and no frame is asked for");
    }

    #[test]
    fn the_capsule_that_is_there_from_the_first_frame_does_not_grow() {
        let t0 = Instant::now();
        let mut pill = Pill::new(QUEUE, t0);
        let first = pill.follow(QUEUE, t0, MOVES);
        assert_eq!((first.width, first.open, first.said, first.moving), (62.0, 1.0, Some(Said::Still(SendAs::Queue)), false), "a Thread that opens with a turn at work and a message written is not seen to grow");
    }

    #[test]
    fn the_word_rolls_to_the_next_at_once_and_with_no_hold() {
        let t0 = Instant::now();
        let mut pill = Pill::new(QUEUE, t0);
        // Command goes down a moment after the capsule stood: the word rolls in that frame, whatever the time since it last changed.
        let down = pill.follow(STEER, at(t0, 50), MOVES);
        assert_eq!(down.said, Some(Said::Rolling { leaving: SendAs::Queue, coming: SendAs::Steer, done: 0.0 }), "{down:?}");
        let half = pill.follow(STEER, at(t0, 50) + widgets::Tempo::ROLL.time / 2, MOVES);
        assert!(matches!(half.said, Some(Said::Rolling { done, .. }) if (done - 0.5).abs() < 0.01), "half of the roll: {half:?}");
        // And it is let go of within the hold that a status line would keep: the word goes back at once, so that it never says what the key does not.
        let up = pill.follow(QUEUE, at(t0, 90), MOVES);
        assert_eq!(up.said, Some(Said::Rolling { leaving: SendAs::Steer, coming: SendAs::Queue, done: 0.0 }), "{up:?}");
        let over = pill.follow(QUEUE, at(t0, 90) + widgets::Tempo::ROLL.time, MOVES);
        assert_eq!(over.said, Some(Said::Still(SendAs::Queue)));
    }

    #[test]
    fn the_capsule_goes_on_from_where_it_is_when_the_word_changes_on_its_way() {
        let t0 = Instant::now();
        let mut pill = Pill::new(None, t0);
        pill.follow(QUEUE, t0, MOVES);
        let before = pill.follow(QUEUE, at(t0, 80), MOVES).width;
        let turned = pill.follow(STEER, at(t0, 80), MOVES).width;
        assert!((turned - before).abs() < 0.01, "the width does not jump when the capsule is turned to another end: {before} {turned}");
        let end = pill.follow(STEER, at(t0, 700), MOVES);
        assert_eq!(end.width, 60.0, "and it ends where the new word wants it");
    }

    #[test]
    fn the_capsule_closes_to_the_round_button_with_its_word_going_as_the_width_does() {
        let t0 = Instant::now();
        let mut pill = Pill::new(QUEUE, t0);
        let mut last = 62.0;
        let mut seen_open = Vec::new();
        for ms in (0u64..=64).step_by(16) {
            let now = pill.follow(None, at(t0, ms), MOVES);
            assert!(now.width <= last + 0.001 && now.width >= SEND - 0.001, "it only shrinks, and not past the round button: {now:?} at {ms} ms");
            assert!(now.said.is_some(), "the word is still on it while it closes: {now:?} at {ms} ms");
            last = now.width;
            seen_open.push((ms, now.open));
        }
        assert!(seen_open.last().is_some_and(|(_, open)| *open > 0.0 && *open < 1.0), "the word is on its way out at 64 ms: {seen_open:?}");
        assert!(seen_open.windows(2).all(|pair| pair[1].1 <= pair[0].1 + 0.001), "it fades as it closes and never back: {seen_open:?}");
        let done = pill.follow(None, at(t0, 900), MOVES);
        assert_eq!((done.width, done.open, done.said, done.moving), (SEND, 0.0, None, false), "round again: no word, no frame asked for");
    }

    #[test]
    fn where_motion_is_not_wanted_the_button_is_as_it_ends_at_once() {
        let t0 = Instant::now();
        let mut pill = Pill::new(None, t0);
        let on = pill.follow(QUEUE, t0, STILL);
        assert_eq!((on.width, on.open, on.said, on.moving), (62.0, 1.0, Some(Said::Still(SendAs::Queue)), false), "the capsule in the frame it is wanted in");
        let steer = pill.follow(STEER, at(t0, 1), STILL);
        assert_eq!((steer.width, steer.said, steer.moving), (60.0, Some(Said::Still(SendAs::Steer)), false), "the word is told with no roll");
        let off = pill.follow(None, at(t0, 2), STILL);
        assert_eq!((off.width, off.open, off.said, off.moving), (SEND, 0.0, None, false), "and the round button in the frame it is wanted in");
    }

    #[test]
    fn a_script_that_holds_the_clock_is_never_asked_for_a_frame() {
        let t0 = Instant::now();
        let mut pill = Pill::new(None, t0);
        let by_hand = Motion { wanted: true, by_hand: true };
        let opening = pill.follow(QUEUE, t0, by_hand);
        assert!(!opening.moving && (opening.width - SEND).abs() < 0.01, "it is where it began, and nothing asks the window for a frame to go on: {opening:?}");
        let later = pill.follow(STEER, at(t0, 100), by_hand);
        assert!(!later.moving && matches!(later.said, Some(Said::Rolling { .. })), "the roll is told in its frames too: {later:?}");
    }

    /// A bar `width` wide as the card measures it: the `+`, the model's chip (whole, its level, its mark), the mic and the send.
    fn measured(width: f32, send: f32) -> slots::Measured {
        let items = [(slots::Slot::Attach, 28.0), (slots::Slot::Model, 150.0), (slots::Slot::Voice, 28.0), (slots::Slot::Send, send)].into_iter().map(|(slot, width)| slots::Item { slot, width }).collect();
        slots::Measured { width, items, bare: None, short: Some(slots::Short { level: Some(80.0), mark: 28.0 }), chain: false }
    }

    #[test]
    fn the_capsule_is_wanted_only_where_the_words_of_the_row_keep_their_room_with_it() {
        assert!(pill_room(&measured(700.0, SEND), 62.0), "a wide bar has room for it");
        assert!(!pill_room(&measured(280.0, SEND), 62.0), "a narrow pane keeps the button round, as it keeps the model's chip to its mark");
        // Whatever the button is at the moment: the answer is the room of the capsule, so the button never flips between the two for being wider.
        for width in (200u32..=900).step_by(20) {
            assert_eq!(pill_room(&measured(width as f32, SEND), 62.0), pill_room(&measured(width as f32, 62.0), 62.0), "at {width}");
        }
        let wanted: Vec<bool> = (200u32..=900).step_by(20).map(|width| pill_room(&measured(width as f32, SEND), 62.0)).collect();
        assert!(wanted.windows(2).all(|pair| !pair[0] || pair[1]), "a wider bar never has less room: {wanted:?}");
        let least = (200u32..=900).find(|width| pill_room(&measured(*width as f32, SEND), 62.0)).expect("some width has room");
        println!("the capsule is wanted from a bar of {least} points");
    }
}
