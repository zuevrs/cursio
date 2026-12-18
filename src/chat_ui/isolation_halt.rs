//! The card that hangs under the field while the making of a Worktree is held at a step that did not end well. The window makes the words (`workspace::isolation::halt`) and the Thread
//! draws them as the card of the foot that every other card of the Thread is (`FootCard`): a sign, the one sentence that says which step stopped and after how long, at its right the ways
//! on, and under it the line that was run, the end of what the step said and the quiet sentence that says what Retry does. Nothing here runs anything: each way is a press that the
//! window answers, and a press that came while a step runs is one that the window finds nothing to do for.
//!
//! The same card holds a making that git stopped before any Worktree was made (`Halt::git`): there is no folder to open a shell in or to go on in, so its ways are Cancel and Retry,
//! which makes the Worktree again from the same words and files, and it says what git said from its start, where the reason is.

use super::foot_card::{FootCard, Sign, Way};
use super::isolation::{making_words, Choice, Making};
use super::thread_card;
use super::*;

/// What the window tells the Thread of a making that is held. All of it is words that the window made, and the Thread says them as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Halt {
    /// What stopped, in a sentence: the step, how long it took and how it ended. While a step runs again, what is being done.
    pub words: String,
    /// The line that was run, in one line (the window cut it where it was very long): it stands under the sentence in the face of code.
    pub command: String,
    /// The end of what the step said, a line each, bounded and with nothing in it that a terminal would take for a command.
    pub output: Vec<String>,
    /// What Retry does and what it leaves as it is, or what is left to do: the quiet sentence under the head.
    pub note: String,
    /// Why the press that was last made was not taken (the folder changed, the project moved on), in the ink of a warning.
    pub refused: Option<String>,
    /// A step runs: the one way is Cancel.
    pub busy: bool,
    /// How long that step has run, for its words.
    pub age: std::time::Duration,
    /// Whether Retry is offered: a step failed, and it can be run in the folder that it ran in.
    pub retry: bool,
    /// Whether a step is still failed: the sign is a warning. Where none is (the step that was run again ended well) the sign is a quiet mark and Continue is the way on.
    pub failed: bool,
    /// Git stopped before it had made the Worktree: the output is what git said, to be read from its start, and the ways are Cancel and Retry only, for there is no folder to go on in.
    pub git: bool,
}

/// A line of what the step said, in the mono face of the Thread's code.
const OUTPUT_LINE: f32 = 16.0;
/// A line of the sentences under the head (the quiet one and the refusal): the words of the card on the line that the window's text gives them, reckoned at the tallest it has so that a
/// card that is said to fit does.
const SAID_LINE: f32 = 21.0;
/// What the card takes besides its head, its lines of code and its sentences: the room at its top and its foot, its edge, and the row of the ways, which stands under the head where the
/// sentence wraps (reckoned for every card, so that a card that gets its ways beside a short sentence is only the less tall than the room it asked for).
const FRAME_AND_WAYS: f32 = 34.0;
/// A little over what was measured, for the pane's room is read from boxes that are laid out on whole points and the card's lines are guessed from the window's own text.
const SLACK: f32 = 12.0;

/// How many lines each sentence of the card takes at the width the card is drawn at, and whether it has a line of code: all of it measured before the card is drawn, in the window's own
/// face, so that the room that it needs is asked for before it is drawn and not read from what it took the last time (a card that was not drawn would have taken none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Measure {
    /// The sentence of the head.
    pub title: usize,
    /// The quiet sentence under it; none while a step runs.
    pub note: usize,
    /// The refusal under the output; none while a step runs.
    pub refused: usize,
    /// Whether the line that was run stands under the head.
    pub command: bool,
}

/// How many lines `text` takes in a column `line` points wide, set in the window's own face at `size` and wrapped as the layout wraps it: 0 for no words.
fn lines_of(window: &Window, text: &str, size: f32, line: f32) -> usize {
    if text.is_empty() {
        return 0;
    }
    let run = window.text_style().to_run(text.len());
    let shaped = window.text_system().shape_text(SharedString::from(text.to_string()), px(size), &[run], Some(px(line.max(1.0))), None);
    shaped.map_or(1, |lines| lines.iter().map(|one| one.wrap_boundaries().len() + 1).sum()).max(1)
}

/// How much room the card needs under the block of the field when it shows `lines` lines of the output: from the block's foot, the card and the air that the starters keep from the
/// pane's foot.
pub(super) fn halt_need(measure: Measure, lines: usize) -> f32 {
    let head = (measure.title.max(1) as f32 * thread_card::LINE + 2.0).max(thread_card::ROW);
    let code = lines + usize::from(measure.command);
    let refusal = if measure.refused > 0 { S1 + measure.refused as f32 * SAID_LINE } else { 0.0 };
    let field = if code > 0 || measure.refused > 0 { S1 + code as f32 * OUTPUT_LINE + refusal } else { 0.0 };
    let said = if measure.note > 0 { S1 + measure.note as f32 * SAID_LINE } else { 0.0 };
    S1 + FRAME_AND_WAYS + head + field + said + chat_states::starters::AIR_UNDER + SLACK
}

/// How many lines of the output the card shows in `room`: all of them where the pane has the room, fewer where it has less, and none where the card with no output is all that
/// fits. None where not even that does: it is not drawn then (it hangs from the foot of the block and takes no room of its own, so a card that did not fit would run past the pane's
/// foot, where nothing scrolls, with its ways), and Escape still asks for Cancel. A pane that has not measured its room yet gives it all of it, and the next frame says what stays.
pub(super) fn halt_lines(halt: &Halt, measure: Measure, running: bool, room: Option<chat_states::starters::Room>) -> Option<usize> {
    let most = if running { 0 } else { halt.output.len() };
    let Some(room) = room else { return Some(most) };
    (0..=most).rev().find(|lines| room.under + 0.5 >= halt_need(measure, *lines))
}

/// The sentence of the card's head: what is being done while a step runs or a Cancel waits for it, else what stopped.
fn halt_title(making: &Making, halt: &Halt) -> String {
    if making.stopping {
        making_words(&making.words, making.age)
    } else if halt.busy {
        making_words(&halt.words, halt.age)
    } else {
        halt.words.clone()
    }
}

impl ChatView {
    /// What the sentences of the card take at the width it is drawn at, and whether a step runs (the card is then the sentence and Cancel only).
    pub(super) fn halt_measure(&self, window: &Window, making: &Making, halt: &Halt) -> (Measure, bool) {
        let running = making.stopping || halt.busy;
        // The words of the head and of what stands under it begin after the room at the sides, the mark and the room after it, and end at the room at the other side.
        let line = (self.foot_width() - 2.0 * thread_card::ROOM - 2.0 * thread_card::SIDE - thread_card::SIGN - thread_card::GAP).max(1.0);
        let measure = Measure {
            title: lines_of(window, &halt_title(making, halt), thread_card::NAME, line).max(1),
            note: if running { 0 } else { lines_of(window, &halt.note, thread_card::FIGURE, line) },
            refused: if running { 0 } else { halt.refused.as_deref().map_or(0, |text| lines_of(window, text, thread_card::FIGURE, line)) },
            command: !running && !halt.command.is_empty(),
        };
        (measure, running)
    }

    /// The card of a making that is held, with `lines` lines of the end of what the step said.
    pub(super) fn isolation_halt_view(&self, making: &Making, halt: &Halt, lines: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let ask = move |choice: Choice| {
            let view = view.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::Isolation(choice.clone()))).ok();
            }
        };
        // A Cancel that was asked while a step ran: the words say what is waited for, and there is nothing to press until it ends.
        let running = making.stopping || halt.busy;
        let sign = if running {
            Sign::Working
        } else if halt.failed {
            Sign::Warn
        } else {
            Sign::Info
        };
        let mut ways = Vec::new();
        if !making.stopping {
            ways.push(Way::new("chat-isolation-cancel", tr!("Cancel"), ask(Choice::Cancel)));
        }
        if !running && halt.git {
            // No Worktree is there to open or to go on in: Retry makes it again, and Cancel is the other way.
            if halt.retry {
                ways.push(Way::new("chat-isolation-retry", tr!("Retry"), ask(Choice::Retry)).main());
            }
        } else if !running {
            ways.push(Way::new("chat-isolation-terminal", tr!("Terminal"), ask(Choice::Terminal)));
            let go = Way::new("chat-isolation-continue", tr!("Continue"), ask(Choice::GoOn));
            if halt.retry {
                ways.push(go);
                ways.push(Way::new("chat-isolation-retry", tr!("Retry"), ask(Choice::Retry)).main());
            } else {
                ways.push(go.main());
            }
        }
        let mut card = FootCard::new(theme, "chat-isolation-halt", sign, halt_title(making, halt)).width(self.foot_width()).ways(ways);
        if !running {
            // What the step said and why the last press was not taken stand under the head, where its words begin: the line that was run and the end of the output in the face of code, one
            // line each and cut at the pane's edge, and the refusal in the ink of a warning.
            let mut under = div().flex().flex_col().w_full().min_w_0();
            let code = |theme: Theme| div().flex().flex_col().w_full().min_w_0().text_size(px(THREAD_META)).line_height(px(OUTPUT_LINE)).text_color(dim(theme)).font_family(self.mono.clone());
            // The end of a step's output says why it stopped; what git said says it at its start.
            let shown = if halt.git { &halt.output[..lines.min(halt.output.len())] } else { &halt.output[halt.output.len().saturating_sub(lines)..] };
            if !halt.command.is_empty() {
                let line = div().w_full().min_w_0().truncate().text_color(theme.text).child(SharedString::from(format!("$ {}", halt.command)));
                under = under.child(named(code(theme).child(line), || "chat-isolation-halt-command".to_string()));
            }
            if lines > 0 && !shown.is_empty() {
                let output = code(theme).children(shown.iter().map(|line| div().w_full().min_w_0().truncate().child(SharedString::from(line.clone()))));
                under = under.child(named(output, || "chat-isolation-halt-output".to_string()));
            }
            if let Some(refused) = &halt.refused {
                under = under.child(named(div().w_full().min_w_0().pt(px(S1)).text_size(px(THREAD_META)).text_color(theme.warn).child(SharedString::from(refused.clone())), || {
                    "chat-isolation-halt-refused".to_string()
                }));
            }
            if !halt.command.is_empty() || (lines > 0 && !halt.output.is_empty()) || halt.refused.is_some() {
                card = card.field(under);
            }
            if !halt.note.is_empty() {
                card = card.said(halt.note.clone());
            }
        }
        card.element()
    }
}
