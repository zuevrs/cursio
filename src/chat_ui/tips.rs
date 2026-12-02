//! The quiet line of tips under the field of the empty Thread (b3395, his A1065 after the survey: the line that Cursor's empty agent screen has, one tip in the faintest ink that changes
//! by itself with a fade, that can be sent away, and that a setting turns off). It says one thing of Cursio at a time that a person who has just opened a Thread may not know yet, in
//! the place where the starters hung (they are gone, fix394) and under their rule: it takes no room of its own, and a pane that has less under the field than it needs has none.
//!
//! What it says is true of the window and said only for what is there. A tip that names a key says the key that the person's own table of keys has for the command now (the palette
//! and the menus read the same), and a command that has no key is no tip (`available`). The tips that name no key say what a `/` and an `@` in the field open.
//!
//! The change is the clock's, read where the Thread is drawn anyway: the line asks for no frame of its own to change, and asks for frames only while a fade is on its way, so that a
//! window that rests stays at rest (the field of glyphs behind the room stops asking after twenty seconds without input, and nothing here wakes it). Where motion is not wanted
//! (`widgets::moves`: the system asked for less, a run that a script drives) the first tip stays and nothing fades.
//!
//! The cross sends the line away for good: it writes the setting `show_tips` off (`ChatEvent::TipsOff`, `Workspace::tips_dismissed`), which is the switch `Show tips in a new Thread`
//! of the settings; the window tells every Thread, and the line is not drawn in any.

use super::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long a tip stands whole before the next comes: long enough to be read twice.
pub(super) const HOLD: Duration = Duration::from_secs(12);
/// How long the change takes: the tip fades out for the first half of it and the next fades in for the second.
pub(super) const FADE: Duration = Duration::from_millis(600);
/// How tall the line is: the cross at its end is the tallest thing in it, and the words stand in its middle.
pub(super) const LINE: f32 = PILL;

/// What the person is told, one line each. The order is the order that they come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tip {
    /// What a `/` as the first word of the field opens: the agent's commands.
    Commands,
    /// What an `@` in the field opens: the files that can be named.
    Files,
    /// The command palette, with its key.
    Palette,
    /// The jump to the next pane that needs the person, with its key.
    Attention,
    /// The split of a pane, with its key.
    Split,
    /// All the tabs at once, with the key of the Board.
    Tabs,
}

impl Tip {
    /// Every tip, in the order that they come in.
    pub(super) const ALL: [Tip; 6] = [Tip::Commands, Tip::Files, Tip::Palette, Tip::Attention, Tip::Split, Tip::Tabs];

    /// The command of the key map whose keys the tip says (`keymap::table`), none for a tip that names no key.
    pub(super) fn command(self) -> Option<&'static str> {
        match self {
            Tip::Commands | Tip::Files => None,
            Tip::Palette => Some("command-palette"),
            Tip::Attention => Some("next-attention"),
            Tip::Split => Some("split-right"),
            Tip::Tabs => Some("show-all-tabs"),
        }
    }

    /// What the tip says, with `keys` where it names them (a tip with no command ignores them).
    fn words(self, keys: &str) -> String {
        match self {
            Tip::Commands => tr!("Type / to see the commands of the agent").to_string(),
            Tip::Files => tr!("Type @ to mention a file").to_string(),
            Tip::Palette => tr_f!("{keys} opens the command palette", keys = keys),
            Tip::Attention => tr_f!("{keys} jumps to the next pane that needs you", keys = keys),
            Tip::Split => tr_f!("{keys} splits the pane in two", keys = keys),
            Tip::Tabs => tr_f!("{keys} shows all your tabs at once", keys = keys),
        }
    }
}

/// The tips that say something here, as the words that are shown, in order: those that name no key, and those whose command has a key (`hint` says it: the person's own table, as the palette
/// and the menus say it). A tip whose command has none is left out, as a tip that named a key that does nothing would be a false one.
pub(super) fn available(hint: impl Fn(&str) -> Option<&'static str>) -> Vec<String> {
    Tip::ALL
        .into_iter()
        .filter_map(|tip| match tip.command() {
            None => Some(tip.words("")),
            Some(command) => hint(command).map(|keys| tip.words(keys)),
        })
        .collect()
}

/// Which tip stands and how much of it shows, a while after the line was first drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beat {
    /// How many tips on from the first the line is: the tip that is drawn is this many places after the one that the line began with.
    pub step: usize,
    /// How much of the tip shows: 1 whole, 0 gone. Under 1 only while a change is on its way.
    pub shown: f32,
}

/// The tip that stands `since` the line was first drawn. Each stays for `HOLD`, fades out in the first half of `FADE` and the next fades in in the second half, so that the line is
/// gone for a moment and never two tips at once. With no motion (`motion` false) the first tip stays, whole, whatever the time.
pub(super) fn beat(since: Duration, motion: bool) -> Beat {
    if !motion {
        return Beat { step: 0, shown: 1.0 };
    }
    let period = HOLD + FADE;
    let periods = since.as_nanos() / period.as_nanos();
    let into = Duration::from_nanos((since.as_nanos() % period.as_nanos()) as u64);
    let half = FADE / 2;
    let step = usize::try_from(periods).unwrap_or(usize::MAX - 1);
    if into < HOLD {
        Beat { step, shown: 1.0 }
    } else if into < HOLD + half {
        Beat { step, shown: 1.0 - (into - HOLD).as_secs_f32() / half.as_secs_f32() }
    } else {
        Beat { step: step + 1, shown: (into - HOLD - half).as_secs_f32() / half.as_secs_f32() }
    }
}

/// How much room the line needs under the block of the field: from the block's foot, the line and the air that what hangs there keeps from the pane's foot.
pub(super) fn need() -> f32 {
    S1 + LINE + chat_states::starters::AIR_UNDER
}

/// Whether the line stands in `room`. It hangs from the foot of the block like the note of the first Task and takes no room of its own, so a pane that is too low would run it past its foot,
/// where nothing scrolls: where the room under the block is less than it needs the line is not drawn. A pane that has not measured its room yet (the first frame) gives it its room, and
/// the next frame says whether it stays. A hair of slack: the room is read from a box that is laid out on whole points.
pub(super) fn fits(room: Option<chat_states::starters::Room>) -> bool {
    room.is_none_or(|room| room.under + 0.5 >= need())
}

/// The Threads that this run has made, counted: a Thread begins with the tip after the one that the Thread before it began with, so that the first words of the line are not the same each
/// time a Thread is opened.
static BEGUN: AtomicUsize = AtomicUsize::new(0);

/// What a Thread keeps of its line of tips.
pub(super) struct Tips {
    /// Whether the line may stand: the setting `show_tips` as the file says it when the Thread is made, and as the window says it after that (`set_show_tips`).
    pub on: bool,
    /// The place in the list (`available`) of the tip that the line began with.
    start: usize,
    /// When the line was first drawn: the clock of its changes (`beat`), read from the motion clock.
    since: Cell<Option<Instant>>,
    /// The place in the list of the tip that was drawn last, which a test reads.
    #[cfg(test)]
    pub drawn: Cell<Option<usize>>,
}

impl Tips {
    /// The line of a Thread that is made now, `on` where the setting is on.
    pub(super) fn of(on: bool) -> Tips {
        Tips {
            on,
            start: BEGUN.fetch_add(1, Ordering::Relaxed),
            since: Cell::new(None),
            #[cfg(test)]
            drawn: Cell::new(None),
        }
    }
}

impl ChatView {
    /// The window tells the Thread whether it shows the line of tips (`Config::show_tips`): a Thread that is open follows the switch of the settings with no restart.
    pub fn set_show_tips(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.tips.on != on {
            self.tips.on = on;
            cx.notify();
        }
    }

    /// The cross of the line was pressed: this Thread stops showing it at once, and the window writes the setting off (`ChatEvent::TipsOff`) and tells the others.
    pub(super) fn tips_dismissed(&mut self, cx: &mut Context<Self>) {
        self.tips.on = false;
        cx.emit(ChatEvent::TipsOff);
        cx.notify();
    }

    /// The line as it hangs under the field now: one tip, in the faintest ink, with the cross at its end. None where the setting is off, where the pane has not the room for it (`fits`)
    /// and where no tip has anything to say (`available`). A frame is asked for only while a change is on its way, unless the clock is stepped by hand.
    pub(super) fn tips_line(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.tips.on || !fits(self.starters_room()) {
            return None;
        }
        let tips = available(crate::keymap::live::hint);
        if tips.is_empty() {
            return None;
        }
        let now = widgets::now();
        let since = self.tips.since.get().unwrap_or_else(|| {
            self.tips.since.set(Some(now));
            now
        });
        let Beat { step, shown } = beat(now.saturating_duration_since(since), widgets::moves());
        if shown < 1.0 && !widgets::step_mode() {
            window.request_animation_frame();
        }
        let at = self.tips.start.wrapping_add(step) % tips.len();
        #[cfg(test)]
        self.tips.drawn.set(Some(at));
        let theme = self.theme;
        let words = div().flex_1().min_w_0().truncate().text_size(px(THREAD_META)).text_color(theme.text_faint.opacity(shown)).child(SharedString::from(tips[at].clone()));
        let mut cross = super::cards::icon_button(("chat-tips-dismiss", 0), assets::CLOSE, theme, cx).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.tips_dismissed(cx)));
        cross.interactivity().tooltip(widgets::tip(tr!("Hide tips"), None, None, theme));
        let line = div()
            .w_full()
            .min_w_0()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(words)
            .child(div().flex_none().child(named(cross, || "chat-tips-dismiss".to_string())));
        Some(named(line, || "chat-tips".to_string()).into_any_element())
    }
}
