//! Copying a run of a Thread's messages as Markdown, after a card that shows exactly what will be copied. The menu of a message has `Copy range from here...` and, once one end is picked,
//! `Copy range to here...` (`stops::open_msg_menu`): the two ends may be picked in either order, one message is a range of one, and picking the second end again moves it. The card that
//! then stands over the field draws the Markdown that Copy puts on the clipboard (`chat::range_copy`: the whole Thread's own document, cut to the two messages, with the same things left
//! out), says how many messages and lines it holds, and waits.
//!
//! Nothing is copied before Copy is pressed. Copy makes the document again at the press and puts it on the clipboard only where it is the very text that the card showed; where the
//! Thread changed in between, the card shows the new text and says so, and the press that follows copies what was seen. Nothing is sent to the agent, the rows are not touched, and what is in the field
//! is left as it was. A message of the range that goes (taken back, cut off, replaced by a replay) ends the range: the card says so and copies nothing. While the agent still writes a message of the
//! range the card keeps the text that it has and Copy waits, so that what is copied is a finished message.
//!
//! `Make an assistant...` beside Copy takes the same range to the sheet that makes an assistant (`range_make_assistant`): the role is proposed from the picked messages alone, by no model, and the
//! person changes it, chooses the agent and the Projects, and saves or leaves with nothing made. It waits and checks the range as Copy does.

use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::assistants::derive::{Said, from_messages};
use crate::chat::range_copy::{self as run, End, Made};
use crate::chat::RowsMark;
use crate::design::{self, Form, Shaped};

/// What the menu of a message offers of a range, for that message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Offers {
    /// A range may begin at this message.
    pub from: bool,
    /// A range that was begun may end at this message.
    pub to: bool,
}

/// How tall the text of the card is before it scrolls: about ten lines of code.
const TEXT_MOST: f32 = 210.0;

/// What a Thread holds of a range that is being picked.
#[derive(Default)]
pub(super) struct State {
    pick: Option<Pick>,
}

/// The range that the person is picking: its first end, its second once there is one, and what the card shows of it.
struct Pick {
    one: End,
    other: Option<End>,
    /// How the rows stood when what is shown was made: a Thread that did not change under the card costs it nothing.
    mark: RowsMark,
    /// The document of the range, once both ends are picked and both are there.
    shown: Option<Shown>,
    /// A message of the range is not among the rows any more: nothing is made or copied, and it does not come back.
    gone: bool,
    /// What the card shows is not what it showed a moment ago: the Thread changed under it.
    changed: bool,
    /// The document was put on the clipboard; the card says so and shows what was copied.
    copied: bool,
}

/// The document as it is drawn. The whole of it is in `made`; what is drawn stops at `chat::range_copy::MOST_SHOWN` letters.
struct Shown {
    made: Made,
    drawn: SharedString,
    /// How many lines of the document are not drawn (they are copied all the same).
    hidden: usize,
}

impl Shown {
    fn of(made: Made) -> Shown {
        let (part, hidden) = run::shown(&made.markdown);
        Shown { drawn: SharedString::from(part.to_string()), hidden, made }
    }
}

impl Pick {
    fn start(one: End, mark: RowsMark) -> Pick {
        Pick { one, other: None, mark, shown: None, gone: false, changed: false, copied: false }
    }
}

/// A message of the Thread as the words of a role are made from it: the person's own or the agent's. Rows that are no message (what the agent did) are none.
fn said_of(item: &Item) -> Option<Said<'_>> {
    match item {
        Item::User { text, .. } => Some(Said { person: true, text }),
        Item::Said(text) => Some(Said { person: false, text }),
        _ => None,
    }
}

/// A way of the card that puts it away: Cancel where nothing was copied, Close where something was or nothing can be.
fn put_away(probe: &'static str, label: impl Into<SharedString>, cx: &mut Context<ChatView>) -> Way {
    Way::new(probe, label, cx.listener(|this, _: &ClickEvent, window, cx| {
        this.cancel_range_copy(window, cx);
    }))
}

impl ChatView {
    /// What the menu of `item` offers of a range: a message begins one, and ends the one that was begun.
    pub(super) fn range_offers(&self, item: &Item) -> Offers {
        let message = crate::chat::export::is_message(item);
        Offers { from: message, to: message && self.range.pick.as_ref().is_some_and(|pick| !pick.gone) }
    }

    /// A single finished message can supply a role without changing a pending copy range.
    pub(super) fn assistant_from_message(&mut self, ix: usize, mark: u64, cx: &mut Context<Self>) {
        if self.message_mark(ix, cx) != Some(mark) {
            self.quiet_once(&super::plugin_acts::message_changed_words(), cx);
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(one) = log.items.get(ix).and_then(said_of) else { return };
        let role = from_messages(&[one]);
        cx.emit(ChatEvent::AssistantFromMessages { role, picked: 1 });
    }

    /// `Copy range from here...`: the message at `ix` is the first end of a range, and any range that was being picked is put aside for it.
    pub(super) fn range_from(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(one) = End::of(&log.items, ix) else { return };
        let mark = log.items.mark();
        self.range.pick = Some(Pick::start(one, mark));
        cx.notify();
    }

    /// `Copy range to here...`: the message at `ix` is the second end of the range that was begun, above or below the first, and the card shows the document that Copy would put on the clipboard.
    pub(super) fn range_to(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(one) = self.range.pick.as_ref().map(|pick| pick.one.clone()) else { return };
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(other) = End::of(&log.items, ix) else { return };
        let made = run::made(&log.who, &log.items, &one, &other, log.writing_item());
        let mark = log.items.mark();
        let (shown, gone) = match made {
            Ok(made) => (Some(Shown::of(made)), false),
            Err(run::Gone) => (None, true),
        };
        self.range.pick = Some(Pick { one, other: Some(other), mark, shown, gone, changed: false, copied: false });
        cx.notify();
    }

    /// Escape, Cancel or Close: the card is put away and nothing was done, and the keyboard goes back to the field. False where there was no card.
    pub(super) fn cancel_range_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.range.pick.take().is_none() {
            return false;
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// `Copy`: the document is made again from the rows as they are now, and put on the clipboard only where it is the text that the card showed and no message of it is being written. Where it
    /// is not, the card shows what the range is now and says so, and nothing is copied: what is copied is what was seen.
    pub(super) fn range_copy(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.range.pick.as_mut() else { return };
        let (Some(other), Some(shown)) = (pick.other.as_ref(), pick.shown.as_ref()) else { return };
        if pick.copied || shown.made.writing {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let now = run::made(&log.who, &log.items, &pick.one, other, log.writing_item());
        pick.mark = log.items.mark();
        match now {
            Err(run::Gone) => {
                pick.gone = true;
                pick.shown = None;
            }
            Ok(now) if now.writing => pick.shown = Some(Shown::of(now)),
            Ok(now) if now.markdown != shown.made.markdown => {
                pick.changed = true;
                pick.shown = Some(Shown::of(now));
            }
            Ok(_) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(shown.made.markdown.clone()));
                pick.copied = true;
            }
        }
        cx.notify();
    }

    /// `Make an assistant...`: the words that the messages of the range propose for what a new assistant is for (`assistants::derive::from_messages`) go to the window, which opens the sheet that makes
    /// one with them. Nothing is made, sent or asked of a model here, and no message outside the range is read. As with `Copy`, what is proposed is what the card showed: where the range changed in
    /// between, the card shows what it is now and says so, and the press that follows is the one that proposes.
    pub(super) fn range_make_assistant(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.range.pick.as_mut() else { return };
        let (Some(other), Some(shown)) = (pick.other.as_ref(), pick.shown.as_ref()) else { return };
        if pick.copied || shown.made.writing {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let now = run::made(&log.who, &log.items, &pick.one, other, log.writing_item());
        pick.mark = log.items.mark();
        let proposal = match now {
            Err(run::Gone) => {
                pick.gone = true;
                pick.shown = None;
                None
            }
            Ok(now) if now.writing => {
                pick.shown = Some(Shown::of(now));
                None
            }
            Ok(now) if now.markdown != shown.made.markdown => {
                pick.changed = true;
                pick.shown = Some(Shown::of(now));
                None
            }
            Ok(now) => {
                let picked: Vec<Said<'_>> = log.items[now.places.first..=now.places.last].iter().filter_map(said_of).collect();
                Some((from_messages(&picked), picked.len()))
            }
        };
        match proposal {
            Some((role, picked)) => cx.emit(ChatEvent::AssistantFromMessages { role, picked }),
            None => cx.notify(),
        }
    }

    /// What the card shows is made again where the Thread changed under it, and not otherwise. A range whose messages are all above the first row that changed is what it was. A message of it that
    /// the agent is writing is not taken piece by piece: the card keeps the text that it has until the agent has done with it, and is then made again whether a row changed or not. Asked from `sync`.
    pub(super) fn settle_range_copy(&mut self, cx: &mut Context<Self>) {
        let Some(pick) = self.range.pick.as_mut() else { return };
        if pick.copied || pick.gone {
            return;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let waiting = pick.shown.as_ref().is_some_and(|shown| shown.made.writing);
        if waiting && log.writing_item().is_some() {
            return;
        }
        if !waiting {
            let first = log.items.first_changed_since(pick.mark);
            if first == usize::MAX {
                return;
            }
            if pick.shown.as_ref().is_some_and(|shown| first > shown.made.places.last) {
                pick.mark = log.items.mark();
                return;
            }
        }
        match pick.other.as_ref() {
            None => pick.gone = pick.one.place(&log.items).is_none(),
            Some(other) => match run::made(&log.who, &log.items, &pick.one, other, log.writing_item()) {
                Err(run::Gone) => {
                    pick.gone = true;
                    pick.shown = None;
                }
                Ok(now) => match pick.shown.as_mut() {
                    Some(shown) if shown.made.markdown == now.markdown => shown.made = now,
                    had => {
                        pick.changed |= had.is_some();
                        pick.shown = Some(Shown::of(now));
                    }
                },
            },
        }
        pick.mark = log.items.mark();
        cx.notify();
    }

    /// What the card says, for a script (`chat`): a line for how the range stands, and the whole document that Copy would put on the clipboard, quoted as JSON so that a script can compare it with the
    /// clipboard character for character.
    pub fn range_describe(&self) -> Vec<String> {
        let Some(pick) = self.range.pick.as_ref() else { return Vec::new() };
        let writing = pick.shown.as_ref().is_some_and(|shown| shown.made.writing);
        let phase = if pick.copied {
            "copied"
        } else if pick.gone {
            "gone"
        } else if writing {
            "writing"
        } else if pick.shown.is_some() {
            "ready"
        } else {
            "start"
        };
        let mut out = vec![format!("range card: phase={phase} starts={}\n", serde_json::to_string(pick.one.words()).unwrap_or_default())];
        if let Some(shown) = &pick.shown {
            let (made, places) = (&shown.made, shown.made.places);
            out.push(format!(
                "range ends: first={} last={} messages={} lines={} hidden={} changed={}\n",
                places.first, places.last, made.messages, made.lines, shown.hidden, pick.changed
            ));
            out.push(format!("range words: {}\n", serde_json::to_string(&made.markdown).unwrap_or_default()));
        }
        out
    }

    /// The card over the field, or none where none stands (a question of the agent's has the place, or one of the kinds that come first in `over_order` does).
    pub(super) fn range_strip(&self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-range-");
        if asking {
            return None;
        }
        let pick = self.range.pick.as_ref()?;
        let theme = self.theme;
        let card = if pick.gone {
            FootCard::new(theme, "chat-range-card", Sign::Warn, tr!("A message of the range is gone"))
                .said(tr!("Nothing was copied. Pick the range again from the menu of a message."))
                .ways([put_away("chat-range-close", tr!("Close"), cx)])
        } else if let Some(shown) = &pick.shown {
            let messages = shown.made.messages;
            let title = match pick.copied {
                true => tr_n!(messages, "Copied {n} message as Markdown", "Copied {n} messages as Markdown"),
                false => tr_n!(messages, "Copy {n} message as Markdown", "Copy {n} messages as Markdown"),
            };
            let mut said: Vec<String> = Vec::new();
            if pick.changed && !pick.copied {
                said.push(tr!("The range changed, so this is what would be copied now.").to_string());
            }
            if shown.made.writing && !pick.copied {
                said.push(tr!("The agent is still writing a message of the range, so Copy waits until it is done.").to_string());
            }
            if shown.hidden > 0 {
                said.push(tr_n!(shown.hidden, "\u{2026} and {n} more line, which is copied too", "\u{2026} and {n} more lines, which are copied too"));
            }
            let sign = if pick.changed && !pick.copied { Sign::Warn } else { Sign::Info };
            let ways = if pick.copied {
                vec![put_away("chat-range-close", tr!("Close"), cx)]
            } else {
                let copy = Way::new("chat-range-copy", tr!("Copy"), cx.listener(|this, _: &ClickEvent, _, cx| this.range_copy(cx))).main();
                let assistant = Way::new("chat-range-assistant", tr!("Make an assistant\u{2026}"), cx.listener(|this, _: &ClickEvent, _, cx| this.range_make_assistant(cx)));
                let waits = shown.made.writing;
                vec![put_away("chat-range-cancel", tr!("Cancel"), cx), if waits { assistant.waiting() } else { assistant }, if waits { copy.waiting() } else { copy }]
            };
            let card = FootCard::new(theme, "chat-range-card", sign, title).note(tr_n!(shown.made.lines, "{n} line", "{n} lines")).field(self.range_text(shown.drawn.clone())).ways(ways);
            if said.is_empty() { card } else { card.said(said.join(" ")) }
        } else {
            FootCard::new(theme, "chat-range-card", Sign::Info, tr_f!("Range starts at \u{201c}{words}\u{201d}", words = pick.one.words()))
                .said(tr!("Open the menu of the last message and choose Copy range to here."))
                .ways([put_away("chat-range-cancel", tr!("Cancel"), cx)])
        };
        Some(card.width(self.foot_width()).element())
    }

    /// The Markdown that Copy puts on the clipboard, drawn as a block of code is, on the one surface of every block, in the Thread's mono, with a line that scrolls where it is taller than
    /// `TEXT_MOST`.
    fn range_text(&self, drawn: SharedString) -> AnyElement {
        let theme = self.theme;
        let text = div()
            .id("chat-range-scroll")
            .w_full()
            .max_h(px(TEXT_MOST))
            .overflow_y_scroll()
            .py(px(design::SM))
            .px(px(design::MD))
            .font_family(self.mono.clone())
            .text_size(px(code_text_size()))
            .line_height(relative(1.45))
            .text_color(theme.text)
            .child(drawn);
        div()
            .w_full()
            .relative()
            .shaped(Form::Chip)
            .overflow_hidden()
            .bg(super::code_blocks::well_ground(theme))
            .child(named(text, || "chat-range-text".to_string()))
            .child(super::code_blocks::rim_in(theme, Form::Chip))
            .into_any_element()
    }
}
