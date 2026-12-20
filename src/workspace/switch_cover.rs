//! A pane that is switched between the conversation and the agent's own screen, until the other form has drawn.
//!
//! The switch drops the pane and opens another, which is given the command of the other form (`forms::switch_form_with`), and what that
//! pane is before the agent is up is a bare shell: the folder for its name, the prompt for its tile, an empty screen, then the line that is
//! typed into it. None of that is what was asked for, and it goes by in half a second or two. So the new pane keeps what the old one wore
//! (`Switching`: the name and the tile, which its head and its tab go on showing) and says the wait in its head (`switch_wait`): the words
//! the card used to say, the mark breathing and a line that sweeps. Nothing covers the body: where the Thread drew, it stays as its last
//! picture (`switch_picture`), unveiled and read with the wheel, and the screen, which is not shown before it has drawn, comes in over it
//! while the Thread goes out, over `GOES_OUT`, so that it is one movement and not a blink. Only a start that failed has a card (`Cover::Failed`).
//! `switch_cover` says what is shown, from what the window sees of the pane and never from the clock alone, except to give up; `pane_view.rs`
//! draws the layer and the head.
//!
//! While the wait is shown the pane's switch (the icon, its line in the pane's menu, the palette's line) and Escape stay pressable and say the
//! place the person came from: a press, once the wait has come in, goes back to it (`switch_back`), and where that cannot be done it says that
//! the form is still opening. `forms::press_of_switch` decides that; this file keeps what it is decided from (`Workspace::flight_of`).

use super::*;
use crate::chat_states::Look;
use crate::sessions::Product;
use crate::switch_timeline::{Carried, Stage, Way, Why};
use alacritty_terminal::term::TermMode;
use gpui_kit::AnyElement;

/// How long the wait is shown for the other form while NOTHING moves (no stage of the start comes, no row, no second of a first-time install:
/// `Progress`) before it gives way to whatever the pane is by then. It was a flat 6 s from the press, and an adapter that was being fetched
/// was given up on while it worked (fix105, `w8`).
pub(super) const GIVES_UP_AFTER: Duration = Duration::from_secs(8);
/// The most a start is waited for, whatever moves: a first install of the adapter may be quiet for three minutes (`adapters::INSTALL_QUIET_FOR`), and
/// the start of an agent that is fetched two more (`FETCHING_START_WITHIN`).
pub(super) const GIVES_UP_AT_MOST: Duration = Duration::from_secs(300);
/// From this long on a wait that is still shown says the way back (`switch_wait::HINT`), where there is one: the press of the switch and Escape have gone back since the
/// wait came in, and a start that is slow is where a person looks for the way out. The failure's card has its button (`Switching::way_back_label`) from the first moment.
pub(super) const OFFERS_BACK_AFTER: Duration = Duration::from_secs(3);
/// How long a press on the switch is not yet an answer to the wait (`forms::press_of_switch`: the second click of a double click lands there), and how long the failure's card
/// takes to come in. A fade, and no longer: the pane under it is already there.
pub(super) const COMES_IN: Duration = widgets::Motion::FAST;
/// How long the pane takes to change when the screen has drawn: the screen comes in while the Thread (or the failure's card) goes out. 0.15 s, and not at all where motion is not wanted.
pub(super) const GOES_OUT: Duration = widgets::Dur::NORMAL;
/// How long after the card began to go out the pane is made to keep its name and tile when it does not say it is the agent: a program that
/// no hook knows is never more than a program in a window, and then the pane is as it is.
const WEAR_FOR: Duration = Duration::from_millis(2000);
/// How long a switch that drew no card (`Switching::cardless`) goes on being a switch that is on its way. The second click of a double click
/// lands on the switch of the pane that took the place of the first, and it is told from an answer only while a switch is on its way
/// (`forms::press_of_switch`): a card used to stand for as long as the form took to come up, which is longer than a double click, and a
/// Thread that is there at its first frame must not make that second click a press of its own.
pub(super) const REPEAT_HOLD: Duration = Duration::from_millis(700);
/// How often a pane that is switched is looked at: a conversation tells the window at once, a screen that took over does not.
const WATCH: Duration = Duration::from_millis(33);
/// How long the note stays that says a form did not come up.
const NOTE_LASTS: Duration = Duration::from_secs(8);
/// The size of the words that stand under the failure of a card (`Switching::then_says`): the quiet size of the Thread's own states (`chat_states`), under a failure that is
/// said in the size of a row.
const FAILURE_SIZE: f32 = crate::chat_ui::THREAD_ROW;
const SAYS_SIZE: f32 = crate::chat_ui::THREAD_META;
/// The most of a program's last line that the failure's card names (`Terminal::last_failed_line`), in characters: a line longer than that is cut at a whole letter.
const REASON_LONGEST: usize = 160;

/// What a pane keeps of itself from the press that switched it until the other form has drawn.
#[derive(Clone)]
pub(super) struct Switching {
    /// The form that is being opened.
    pub(super) to: Form,
    /// When it was asked for.
    pub(super) since: Instant,
    /// The same moment on the motion clock (`widgets::now`), which the head's sweep and breath are told from: `since` is the wall's.
    pub(super) pressed: Instant,
    /// The agent, as the card names it.
    pub(super) agent: String,
    /// What the head and the tab of the pane said, and the tile they wore, before the press: they go on saying it.
    pub(super) name: String,
    pub(super) face: widgets::Face,
    pub(super) tint: widgets::Tint,
    /// When the pane began to change over to the other form (the Thread, or the card of a failure, to go out). The window sets it at the first look that finds the other form drawn.
    pub(super) left: Option<Instant>,
    /// Whether the pane still wears the name and the tile it had. They are let go when the pane itself says it is the agent (its tile is
    /// no longer the shell's prompt), a moment after the card has begun to go out: the screen draws first and the window learns what it is
    /// a little later, and the head must not say the folder in between.
    pub(super) wearing: bool,
    /// What opens the form it came from: the way out when the other one does not come up.
    pub(super) back: Option<WayBack>,
    /// What the pane says once the other form has drawn, said once: that the agent began a new session because the one the form came
    /// from had nothing written to go back to, that the folder is gone, what a Thread keeps of a screen on another Computer. Said then,
    /// and not at the press, because the card is what the pane shows until that moment. A form that never comes up has its own words
    /// (`failure`, `gave_up`), and these stand with them: under the failure on the card of a pane that ended, after the note of a card
    /// that gave the wait up (`Cover`).
    pub(super) then_says: Option<String>,
    /// What the window saw of the start at the last look, and when it last saw it change: the patience of the card is counted from there.
    pub(super) seen: Progress,
    pub(super) moved: Instant,
    /// Whether the wait has been told that it may say the way back (it is drawn again once, when `OFFERS_BACK_AFTER` is over, for a window that is not drawn each 33 ms).
    pub(super) offered: bool,
    /// Whether the form that is opened is there at its first frame, so that there is nothing for a card to keep from being seen: a Thread is
    /// (`thread_at_once`). The pane still wears the name and the tile it had, and says what the form has to say of how it began.
    pub(super) cardless: bool,
    /// The view of the Thread that the pane had before the press, kept as its last picture while the agent's own screen is on its way
    /// (`switch_picture`). Let go of when the screen has come in, when the start fails or is given up on, and with the switch.
    pub(super) old: Option<Entity<crate::chat_ui::ChatView>>,
}

/// What moves while a form is opened: the notes of the programs of the pane (the shell is up, the line is typed, the adapter was
/// started, it answered: each is a line in a file that grows), the rows of the Thread, the seconds of a first-time install, the program that is
/// in front and the modes of the screen. Two looks that see the same are a start that stands still.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Progress {
    notes: u64,
    rows: usize,
    ready: bool,
    preparing: Option<u32>,
    mode: u32,
    program: u64,
}

/// What it takes to open a form again: the command, and where and at which session.
#[derive(Clone)]
pub(super) struct WayBack {
    pub(super) command: String,
    pub(super) cwd: Option<PathBuf>,
    pub(super) session: Option<String>,
}

impl Switching {
    pub(super) fn new(to: Form, agent: &str, name: String, face: widgets::Face, tint: widgets::Tint, since: Instant) -> Switching {
        Switching {
            to,
            since,
            pressed: widgets::now(),
            agent: agent.to_string(),
            name,
            face,
            tint,
            left: None,
            wearing: true,
            back: None,
            then_says: None,
            seen: Progress::default(),
            moved: since,
            offered: false,
            cardless: false,
            old: None,
        }
    }

    /// The name that a Thread which takes the place of a screen is called by until it says its own: the title that the Thread had for its session (what the
    /// agent named it, kept with the session by `Terminal::keep_thread_title`), and else its agent. Never what the program set as the title of its screen.
    fn thread_name(&self) -> String {
        let kept = self.back.as_ref().and_then(|back| back.session.as_deref()).and_then(|session| crate::thread_titles::recall(&self.agent, session));
        kept.and_then(|title| crate::tabs::clean_title(&title)).unwrap_or_else(|| self.agent.clone())
    }

    /// What the card says while the other form is on its way. While the agent's adapter is put on this computer for the first time it says
    /// that instead, with the seconds once they are worth telling (`adapters::preparing_line`, the words of the Thread's own start line).
    pub(super) fn words(&self) -> String {
        match self.to {
            Form::Terminal => tr_f!("Opening {} in Terminal\u{2026}", self.agent),
            Form::Chat => match self.seen.preparing {
                Some(secs) => {
                    let who = crate::adapters::display_of(&self.agent).map_or(self.agent.as_str(), |display| display);
                    crate::adapters::preparing_line(who, secs)
                }
                None => tr!("Opening the Thread\u{2026}").to_string(),
            },
        }
    }

    /// What the card says when the pane ended before the other form was up.
    fn failure(&self) -> String {
        match self.to {
            Form::Terminal => tr_f!("{} did not open in Terminal", self.agent),
            Form::Chat => tr!("The Thread did not open").to_string(),
        }
    }

    /// The quiet note that says why the card gave way to what is there, and how long it had waited. What the switch knew of how the form began follows in the same note: a
    /// pane has one note, and a second would put this one away.
    fn gave_up(&self, waited: Duration) -> String {
        let after = crate::elapsed::span(waited.as_secs());
        let said = match self.to {
            Form::Terminal => tr_f!("{} did not open in Terminal after {after}. This is the pane as it is.", self.agent, after = after),
            Form::Chat => tr_f!("The Thread did not open after {after}. This is the pane as it is.", after = after),
        };
        match &self.then_says {
            Some(then) => format!("{said} {then}"),
            None => said,
        }
    }

    /// What the button says that opens the form it came from.
    pub(super) fn way_back_label(&self) -> &'static str {
        match self.to {
            Form::Terminal => tr!("Back to Thread"),
            Form::Chat => tr!("Back to Terminal"),
        }
    }

    /// The tile of the pane as the tab and the head draw it while it is switched: the one it had.
    pub(super) fn badge(&self, pane: PaneId) -> Badge {
        Badge {
            pane,
            face: self.face.clone(),
            tint: self.tint,
            look: rail::Look::Idle,
            unseen: false,
            limit: false,
            said: format!("{} \u{b7} {}", self.agent, self.words().trim_end_matches(['.', '\u{2026}'])),
        }
    }
}

/// What a pane that was switched shows in the place of its body.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Cover {
    /// Nothing: no switch, or the other form has drawn.
    None,
    /// The card, with the words it says.
    Card { words: String },
    /// The pane ended before the other form was up: what went wrong, and under it what the switch knew of how the form began (`Switching::then_says`: the folder that
    /// is gone), which the form would have said once it had drawn. The way to the other form is `Switching::way_back_label`.
    Failed { why: String, then: Option<String> },
    /// The other form was not up and nothing moved for `GIVES_UP_AFTER` (or it took `GIVES_UP_AT_MOST`): the card gives way to what is there,
    /// and this is the quiet note that says why, with what the switch knew of how the form began after it.
    GaveUp { note: String },
}

/// What a pane that is switched covers its body with. `own_form_drawn` is whether the form that was asked for has drawn (a conversation
/// that began to tell, a screen that took over from the shell), `failed` whether the pane ended before it did.
pub(super) fn switch_cover(switching: Option<&Switching>, own_form_drawn: bool, failed: bool, now: Instant) -> Cover {
    let Some(switching) = switching else {
        return Cover::None;
    };
    if own_form_drawn || switching.left.is_some() {
        return Cover::None;
    }
    if failed {
        return Cover::Failed { why: switching.failure(), then: switching.then_says.clone() };
    }
    let waited = now.saturating_duration_since(switching.since);
    if now.saturating_duration_since(switching.moved) >= GIVES_UP_AFTER || waited >= GIVES_UP_AT_MOST {
        return Cover::GaveUp { note: switching.gave_up(waited) };
    }
    Cover::Card { words: switching.words() }
}

/// Whether the agent's own screen is up: the program has taken the whole screen (`alt_screen`), or a program that is no shell is in front and
/// has put the cursor away (`cursor_hidden`, as an agent that draws its own does) or has drawn something (`drew`:
/// `Terminal::drew_since_program_began`, for an agent that draws among the lines of the shell and leaves the cursor where it was). A program
/// that is only in front is not enough, and neither is the time it has been there: the shell has typed its name, and a screen that is not
/// drawn yet is a bare shell, which is what the card is there to keep from being seen (an agent that took 2.5 s to boot showed the shell for a
/// moment, one that took 4.5 s for two seconds).
pub(super) fn screen_is_up(alt_screen: bool, cursor_hidden: bool, process: Option<&str>, drew: bool) -> bool {
    let program = process.is_some_and(|name| !is_shell(name));
    alt_screen || (program && (cursor_hidden || drew))
}

/// Whether the agent's own screen is up in `terminal`, as the window sees it: the card's look at a pane and the clock of a start both ask this. A pane whose
/// program is over (`exited`, or the shell said that its command is done: `Terminal::ended`) has no program in front, whatever process the window still has for
/// it. The server looks at what is in front of a pane only every 700 ms (`watch_panes`), so a program that was seen in front and then stopped at once stays the
/// pane's process until the next look, and the prompt that its shell drew in the meantime is a screen that "has changed since the program began". Taken for a
/// screen that is up, a start that failed lost its card at that look and left the pane as an ended band, with the failure never said. What a program that took
/// the whole screen left on it still counts.
pub(super) fn terminal_screen_is_up(terminal: &Terminal) -> bool {
    let mode = terminal.mode();
    let over = terminal.exited.is_some() || terminal.ended().is_some();
    let in_front = if over { None } else { terminal.process.as_deref() };
    screen_is_up(mode.contains(TermMode::ALT_SCREEN), !mode.contains(TermMode::SHOW_CURSOR), in_front, terminal.drew_since_program_began())
}

/// Whether a pane that is switched to `to` ended before that form was up: its program is gone (`exited`), or the agent's own screen was
/// asked for and what the pane tells is an ended Thread. The pane keeps the command of the Thread it came from, and a program that is
/// started in it and stops at once (`omp` that does not know the session it was asked to go on from) is told as an ended Thread
/// (`Terminal::thread_ended`): a Thread that nobody asked for, drawn over a pane whose switch says `Show Thread`. It is a start that
/// failed, and the card says so and offers the way back, as it does for a program that is gone.
pub(super) fn ended_before_up(to: Form, exited: bool, thread_ended: bool) -> bool {
    exited || (to == Form::Terminal && thread_ended)
}

/// Whether the Thread that a switch asked for has drawn: its view is there, and the agent is no longer being put on this computer for the first
/// time (`ChatLog::preparing`, which the first `Hello` ends). While it is, the card stays: it keeps the head and the tile of the agent, which
/// the bare Thread has not before the agent has said who it is, and it says what is waited for and for how long (fix105, `w8`).
pub(super) fn thread_is_drawn(view: bool, preparing: bool) -> bool {
    view && !preparing
}

/// Whether the card has been in long enough to go out: a form that is up before the card has come in (a conversation, which a warm
/// shell starts in a few tens of milliseconds) is let in after it, so that the card is not a flash that goes before it is there, and
/// what goes out has come in whole. Where nothing moves there is nothing to wait for.
fn card_has_come_in(since: Instant, now: Instant, moves: bool) -> bool {
    !moves || now.saturating_duration_since(since) >= COMES_IN
}

/// Whether the pane lets go of the name and the tile it kept: it says by itself that it is the agent, or it has not in `WEAR_FOR` since the
/// card began to go out, and then it is what it is.
fn wear_ends(says_agent: bool, since_card_went: Duration) -> bool {
    says_agent || since_card_went >= WEAR_FOR
}

/// How the live body of a pane (its screen or its conversation) is drawn while the pane is switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Live {
    /// As it always is: no switch, or it is over.
    Whole,
    /// Laid out, so that the program is told the room it has, and neither drawn nor answered to: the Thread's picture, or the failure's card, stands in its place.
    Hidden,
    /// Coming in while the Thread's picture (or the failure's card) goes out.
    Arriving,
}

impl Live {
    /// The body in this state. Where it is `Whole` this is the body itself and nothing around it.
    pub(super) fn wrap(self, id: PaneId, body: impl IntoElement + 'static) -> AnyElement {
        match self {
            Live::Whole => body.into_any_element(),
            Live::Hidden => div().size_full().opacity(0.0).invisible().child(body).into_any_element(),
            Live::Arriving => widgets::eased(true, div().size_full().child(body), ("switch-live-in", id), GOES_OUT, |live, done| {
                live.opacity(widgets::settle(done))
            }),
        }
    }
}

/// What `render_pane` lays over and under the body of a pane: how the body is drawn, and the card over it.
pub(super) struct Layer {
    pub(super) live: Live,
    /// The card of a start that failed, over the body. The wait of a switch has none (it is said in the head: `switch_wait`), and neither has the change-over.
    pub(super) card: Option<AnyElement>,
    /// The Thread's last picture, under the body, while the switch kept one (`switch_picture`): what the pane shows while the screen is on its way.
    pub(super) under: Option<AnyElement>,
}

impl Pane {
    /// What the pane still wears of itself, if it is switched and has not been let go of it: until the pane says by itself that it is the
    /// agent, what it says of itself is a shell's (the folder for a name, the prompt for a tile).
    pub(super) fn held(&self) -> Option<&Switching> {
        self.switching.as_ref().filter(|held| held.wearing)
    }

    /// Whether the form the pane is in, for its switch, is the thread: while it is switched that is the form that is being opened (what is
    /// live in it is a shell until then), and otherwise the one that is shown. The switch names the other one.
    pub(super) fn form_shown_is_chat(&self) -> bool {
        self.held().map_or_else(|| self.shows_chat(), |held| held.to == Form::Chat)
    }
}

impl Workspace {
    /// The switch of the pane `id` that is on its way: the other form has not drawn (and the card has not begun to go out), or it is a form that
    /// drew no card and was pressed for less than `REPEAT_HOLD` ago. What a press of the pane's switch is told about it (`forms::press_of_switch`).
    pub(super) fn flight_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<forms::Flight> {
        let held = self.panes.get(&id)?.switching.as_ref()?;
        let (drawn, ended) = self.switch_seen(id, cx);
        let age = Instant::now().saturating_duration_since(held.since);
        if (held.left.is_some() || drawn) && !(held.cardless && age < REPEAT_HOLD) {
            return None;
        }
        Some(forms::Flight { opening: held.to, age, way_back: held.back.is_some(), ended })
    }

    /// What the head and the tab of the pane `id` call it: the name it had while it is switched, else the program's.
    pub(super) fn head_name(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        match self.panes.get(&id) {
            // A page of the new tab is `New tab` in its head as it is in the tab's name, and `New pane` where the pane shares its tab (`page_name`).
            Some(pane) if pane.page => self.page_name(id).to_string(),
            // The Browser is called by its page (`browser_view::pane`).
            Some(pane) if pane.browser.is_some() => self.browser_name(),
            Some(pane) => pane.held().map_or_else(|| self.heading_of(pane.terminal.read(cx)), |held| held.name.clone()),
            None => String::new(),
        }
    }

    /// What the pane `id` wears now, to give to the pane that takes its place when its agent is switched to the other form.
    pub(super) fn hold_for_switch(&self, id: PaneId, switch: &Switch, back: Option<WayBack>, cx: &gpui_kit::App) -> Option<Switching> {
        let badge = self.badges(&[id], &self.agents(cx)).into_iter().next()?;
        let mut held = Switching::new(switch.from.other(), switch.product.name(), self.head_name(id, cx), badge.face, badge.tint, Instant::now());
        held.back = back;
        // A Thread that takes the place of a screen is called by its own name from the press on, and not by the title that the program set on the screen: that title
        // is the program's state and its folder (`◇ Ready (proj)`) or has the program's own prefix (`devin: first words`), and the Thread is neither. What the cover
        // says is what the pane wears when the cover is gone (`begin_switching`), so it is told here, once. A title that only says what every session of the agent
        // says (`π > proj`) stays as it is, so that the name that the person saw does not change at the press.
        if switch.from == Form::Terminal
            && let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.read(cx))
            && terminal.title.as_deref() == Some(held.name.as_str())
            && !crate::tabs::is_default_title(&held.name, terminal.folder().as_deref())
        {
            held.name = held.thread_name();
        }
        // A Thread that drew is kept as the picture that the card stands over (`switch_picture`).
        held.old = self.picture_to_keep(id, switch.from, cx);
        Some(held)
    }

    /// From now on the pane `id` is switched: it wears what `held` says, and is looked at until the other form has drawn.
    pub(super) fn begin_switching(&mut self, id: PaneId, held: Switching, cx: &mut Context<Self>) {
        // The Thread that stays as a picture is made still before it is drawn again: no timer, no strip, and nothing from its pane (`ChatView::keep_still`).
        if let Some(old) = held.old.as_ref() {
            old.update(cx, |view, cx| view.keep_still(cx));
        }
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        // The session wears the name that its other form had for as long as no title comes that is a name, also after the pane lets go of `held`
        // (`Terminal::wears`, build225 item 3).
        let (terminal, worn) = (pane.terminal.clone(), held.name.clone());
        pane.switching = Some(held);
        terminal.update(cx, |terminal, _| terminal.wears(worn));
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WATCH).await;
                if !this.update(cx, |this, cx| this.watch_switch(id, cx)).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// What the window sees of a pane that is switched: whether the form that was asked for has drawn, and whether the pane ended first.
    fn switch_seen(&self, id: PaneId, cx: &gpui_kit::App) -> (bool, bool) {
        let Some(pane) = self.panes.get(&id) else {
            return (false, false);
        };
        let Some(held) = pane.switching.as_ref() else {
            return (false, false);
        };
        let terminal = pane.terminal.read(cx);
        let drawn = match held.to {
            Form::Chat => thread_is_drawn(pane.chat.is_some(), terminal.chat().is_some_and(|log| log.preparing.is_some())),
            Form::Terminal => terminal_screen_is_up(terminal),
        };
        let ended = ended_before_up(held.to, terminal.exited.is_some(), terminal.ended().is_some());
        (drawn && (held.cardless || card_has_come_in(held.since, Instant::now(), widgets::moves())), ended)
    }

    /// Whether the pane says by itself what it is: a program that is no shell is in front (or the conversation is up) and its tile is no
    /// longer the shell's prompt. The screen draws first and the window learns what is on it a little later.
    fn says_agent(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        let program = pane.terminal.read(cx).process.as_deref().is_some_and(|name| !is_shell(name));
        let tile = self.badges_as(&[id], &self.agents(cx), false).into_iter().next();
        let prompt = tile.as_ref().is_some_and(|badge| matches!(&badge.face, widgets::Face::Glyph(path) if *path == assets::PROMPT));
        (program || pane.chat.is_some()) && tile.is_some() && !prompt
    }

    /// What the window sees move in the start of the pane `id` (`Progress`).
    fn progress_of(&self, id: PaneId, cx: &gpui_kit::App) -> Progress {
        let Some(pane) = self.panes.get(&id) else {
            return Progress::default();
        };
        let terminal = pane.terminal.read(cx);
        let (rows, ready, preparing) =
            terminal.chat().map_or((0, false, None), |log| (log.items.len(), log.ready, log.preparing.as_ref().map(|(_, secs)| *secs)));
        let program = terminal.process.as_deref().map_or(0, |name| name.bytes().fold(1469598103934665603u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(1099511628211)));
        // A pane of another computer has no notes here: its rows and its screen are what moves.
        let notes = if self.machine.is_none() { crate::switch_timeline::notes_len(id) } else { 0 };
        Progress { notes, rows, ready, preparing, mode: terminal.mode().bits(), program }
    }

    /// One look at a pane that is switched, and whether it still is: the card goes out once the other form has drawn (or the wait is
    /// given up, which the pane says in a quiet note), and the pane lets go of the name and the tile it kept when it says by itself what
    /// it is, and of the switch when both have been done.
    pub(super) fn watch_switch(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let (drawn, failed) = self.switch_seen(id, cx);
        let agent = self.says_agent(id, cx);
        let progress = self.progress_of(id, cx);
        let Some(pane) = self.panes.get_mut(&id) else {
            return false;
        };
        // The patience of the card is counted from the last time something moved (`Progress`), and not from the press.
        if let Some(held) = pane.switching.as_mut()
            && held.seen != progress
        {
            held.seen = progress;
            held.moved = now;
        }
        let verdict = switch_cover(pane.switching.as_ref(), drawn, failed, now);
        let Some(held) = pane.switching.as_mut() else {
            return false;
        };
        match verdict {
            Cover::Card { .. } => {
                // Once the wait has stood for `OFFERS_BACK_AFTER` the head says the way back after its words (`switch_wait::HINT`).
                if !held.offered && held.back.is_some() && now.saturating_duration_since(held.since) >= OFFERS_BACK_AFTER {
                    held.offered = true;
                    cx.notify();
                }
                // The line under the head sweeps and the mark breathes (`switch_wait`): a frame at each look, about 30 a second, only while the wait is shown and motion is wanted.
                if widgets::moves() {
                    cx.notify();
                }
                true
            }
            Cover::Failed { .. } => {
                // The card of a start that failed stands over nothing: the picture is not wanted any more.
                held.old = None;
                true
            }
            Cover::GaveUp { note } => {
                // The pane is as it is: what it says of itself is all there is.
                held.left = Some(now);
                held.wearing = false;
                held.old = None;
                // What the switch knew of how the form began is in the note (`gave_up`), and is not said again with the way back that is kept.
                held.then_says = None;
                // What opened the form is kept with the pane, so that it can still be opened again: a program that never started leaves a shell with
                // its error, which has no switch of its own to go back by (`switch_offer`).
                pane.given_up = held.back.is_some().then(|| held.clone());
                self.say_plain_for(id, note, NOTE_LASTS, cx);
                cx.notify();
                true
            }
            Cover::None => {
                let first = held.left.is_none();
                let mut changed = first;
                let at = *held.left.get_or_insert(now);
                if held.wearing && wear_ends(agent, now.saturating_duration_since(at)) {
                    held.wearing = false;
                    changed = true;
                }
                // What the form has to say of how it began is said as the card goes out, once.
                let says = if first { held.then_says.take() } else { None };
                // The picture goes out with the card, and is let go of once it has: where nothing moves, with the look that found the form drawn.
                if held.old.is_some() && (!widgets::moves() || now.saturating_duration_since(at) >= GOES_OUT) {
                    held.old = None;
                    changed = true;
                }
                // The card is gone once it has gone out (where nothing moves it is gone with the look that found the form drawn), and the
                // switch with it, but not before the pane has let go of the name and the tile: they are what it is shown by.
                let over = !held.wearing
                    && if held.cardless {
                        now.saturating_duration_since(held.since) >= REPEAT_HOLD
                    } else {
                        now.saturating_duration_since(at) >= GOES_OUT + WATCH || !widgets::moves()
                    };
                if over {
                    pane.switching = None;
                }
                if let Some(words) = says {
                    self.say_plain_for(id, words, NOTE_LASTS, cx);
                }
                if changed || over {
                    cx.notify();
                }
                !over
            }
        }
    }

    /// What a pane that is switched shows in its body, and how the body is drawn with it. While the other form is on its way there is no card: the screen is hidden, and the
    /// Thread that was there stays as its last picture, as it was (`switch_picture`); the head says the wait (`switch_wait`). A start that failed has its card, with the way
    /// back. When the other form has drawn it comes in while the picture goes out.
    pub(super) fn switch_layer(&self, id: PaneId, cx: &mut Context<Self>) -> Layer {
        let whole = Layer { live: Live::Whole, card: None, under: None };
        let Some(held) = self.panes.get(&id).and_then(|pane| pane.switching.as_ref()) else {
            return whole;
        };
        // The form is up at its first frame: nothing is covered, and nothing crosses over (a Thread that goes out over a Thread that was there
        // all along is a blink at the press).
        if held.cardless {
            return whole;
        }
        let theme = self.theme;
        let (drawn, failed) = self.switch_seen(id, cx);
        let look = Look { theme, dim: theme.text_dim, red: theme.danger };
        let tile = || widgets::disc(32.0, held.tint, held.face.clone(), None, theme);
        match switch_cover(Some(held), drawn, failed, Instant::now()) {
            // The wait is in the head. The body is the Thread's picture, or nothing where there is none to keep, and the screen is not shown before it has drawn.
            Cover::Card { .. } => Layer { live: Live::Hidden, card: None, under: self.picture_under(id, held, false) },
            Cover::Failed { why, then } => {
                let button = widgets::button(("switch-cover-back", id), held.way_back_label(), widgets::Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.switch_back(id, window, cx)));
                // What the switch knew of how the form began, in the quiet size and no wider than the Thread's own states are (`chat_states`).
                let says = then.map(|words| {
                    let line = div().max_w(px(420.0)).text_center().text_size(px(SAYS_SIZE)).text_color(look.dim).child(SharedString::from(words));
                    probe::named(line, || "switch-cover-says".to_string())
                });
                // What the program said last, when it ended with a failure: the card hides the pane, and the reason is in the pane. A program that said nothing, or a shell that
                // marks nothing, has none, and then the card is as it was.
                let reason = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).last_failed_line()).map(|line| {
                    let words = SharedString::from(crate::graphemes::head(&line, REASON_LONGEST).to_string());
                    let line = div().max_w(px(420.0)).text_center().text_size(px(SAYS_SIZE)).text_color(look.dim).child(words);
                    probe::named(line, || "switch-cover-reason".to_string())
                });
                let room = div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .px(px(24.0))
                    .text_center()
                    .child(tile())
                    .child(div().text_size(px(FAILURE_SIZE)).text_color(theme.text).child(SharedString::from(why)))
                    .children(reason)
                    .children(says)
                    .children(held.back.as_ref().map(|_| probe::named(div().pt(px(4.0)).child(button), || "switch-cover-back".to_string())));
                Layer { live: Live::Hidden, card: Some(probe::named(room, || "switch-cover-failed".to_string()).into_any_element()), under: None }
            }
            // The other form has drawn, or the wait was given up: the screen comes in over `GOES_OUT` while the Thread's picture goes out (a given-up wait has let the picture go
            // already). Where nothing moves, the pane is the screen at once.
            Cover::None | Cover::GaveUp { .. } if !widgets::moves() => whole,
            Cover::None | Cover::GaveUp { .. } => Layer { live: Live::Arriving, card: None, under: self.picture_under(id, held, true) },
        }
    }

    /// What the head of the pane `id` says while the other form is on its way: the words the card used to say, and how long ago the press was (`switch_wait`), for as long as it is the
    /// wait that the pane shows. A form that is up at its first frame (`cardless`), a start that failed (the card says that), a wait that was given up and a switch that has begun
    /// to change over have none.
    pub(super) fn switch_wait(&self, id: PaneId, cx: &gpui_kit::App) -> Option<switch_wait::Wait> {
        let held = self.panes.get(&id)?.switching.as_ref()?;
        if held.cardless {
            return None;
        }
        let (drawn, failed) = self.switch_seen(id, cx);
        let now = Instant::now();
        let Cover::Card { words } = switch_cover(Some(held), drawn, failed, now) else {
            return None;
        };
        // Once the wait has stood for `OFFERS_BACK_AFTER` the head says the way out, where there is one.
        let hint = (held.back.is_some() && now.saturating_duration_since(held.since) >= OFFERS_BACK_AFTER).then_some(tr!(switch_wait::HINT));
        // The head says the words without their three dots (or the one sign that stands for them): the line that sweeps says that it goes on (the tab's tooltip drops them as well).
        let words = words.trim_end_matches(['.', '\u{2026}']).to_string();
        Some(switch_wait::Wait { words, hint, at: widgets::now().saturating_duration_since(held.pressed) })
    }

    /// Escape, before the program in the pane is given it (`panes.rs` hears the keys of the window before they go to the pane): while the wait of the pane the keyboard is in is shown
    /// and there is a way back, it goes back, as a press of the pane's switch does (`switch_form_with`), and the key is used up. In a Thread that was there at its first frame, in a pane
    /// whose start failed (its card has the button) and in one that cannot be turned back, Escape is the program's.
    pub(super) fn escape_switch(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return false;
        };
        if !self.panes.get(&id).is_some_and(|pane| pane.focus_handle(cx).contains_focused(window, cx)) {
            return false;
        }
        let Some(flight) = self.flight_of(id, cx) else {
            return false;
        };
        if !flight.way_back || flight.ended || flight.age < COMES_IN || self.switch_wait(id, cx).is_none() {
            return false;
        }
        self.switch_form_with(id, None, false, window, cx);
        true
    }

    /// The way out of a pane whose other form is not up: the form it came from, in the place of the pane, which wears the same name and
    /// tile again while that one opens. It is what a press of the switch does while the card is up (`forms::press_of_switch`), and what
    /// the button of a pane that ended before the other form was up does. The form that was opening is let go of (`replace_pane` drops its
    /// pane first, so the session is never in two agents at once), and the words and files that were in the field of the Thread that was
    /// left go on to the Thread that comes back (`replace_for_switch`). The form that opens again has no way back of its own: it was opened
    /// to undo a press, and a press on it says that it is still opening, so that a hand that goes on pressing does not start one agent after
    /// another.
    pub(super) fn switch_back(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&id).and_then(|pane| pane.switching.as_ref()) else {
            return;
        };
        let Some(back) = held.back.clone() else {
            return;
        };
        let again = Switching::new(held.to.other(), &held.agent, held.name.clone(), held.face.clone(), held.tint, Instant::now());
        let pressed = switch_timeline::Pressed::now();
        let way = if again.to == Form::Chat { Way::ToThread } else { Way::ToTerminal };
        let agent = Product::named(&again.agent).map_or("agent", |product| product.spec().key);
        let decided = Instant::now();
        // The note of a switch of agent, and the rows above a session that the agent has not written (it writes its file with the first message), are in no file: the form that
        // is let go of holds them, and the form that comes back is given them as the press that waited for the other form to open gives them (`switch_form_with`). A session
        // that is written has them in the window's own file, which the Thread that goes back to it reads.
        let seam = self.panes.get(&id).and_then(|pane| super::carry_on::seam_of_terminal(pane.terminal.read(cx)));
        let above = if back.session.is_none() { self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).held_above()) } else { None };
        // What this press carries: the session that it goes back to, where it has one; and where it has none, what the press that is undone carried (the form that comes back begins anew for the
        // reason that the one that was opened did).
        let carry = if back.session.is_some() { (Carried::Yes, Why::Found) } else { Self::carry_of(id).unwrap_or((Carried::No, Why::Other)) };
        if let Some(new) = self.replace_for_switch(id, format!("{}\r", back.command), back.cwd, back.session, window, cx) {
            let early = [(Stage::Decided, decided), (Stage::OldEnded, Instant::now())];
            self.start_clock(new, way, agent, pressed, &early, cx);
            Self::note_carry(new, carry.0, carry.1);
            if let (Some(seam), Some(pane)) = (seam, self.panes.get(&new)) {
                pane.terminal.update(cx, |terminal, _| terminal.pending_seam = Some(seam));
            }
            if let (Some(above), Some(pane)) = (above, self.panes.get(&new)) {
                pane.terminal.update(cx, |terminal, _| terminal.holds_above(above));
            }
            self.begin_switching(new, again, cx);
        }
    }

    /// What a script reads of a pane that is switched: the name its head says, the tile of its tab, and what is drawn over its body.
    pub(super) fn switching_report(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        let held = pane.switching.as_ref()?;
        let tile = self.badges(&[id], &self.agents(cx)).first().map(|badge| match &badge.face {
            widgets::Face::Logo(logo) => format!("logo {logo}"),
            widgets::Face::Initials(letters) => format!("letters {letters}"),
            widgets::Face::Glyph(path) if *path == assets::PROMPT => "prompt".to_string(),
            widgets::Face::Glyph(_) => "glyph".to_string(),
        });
        let (drawn, failed) = self.switch_seen(id, cx);
        // A switch that drew no card is told so whatever the cover would say of it: `switch_layer` puts nothing over its body.
        let cover = match switch_cover(Some(held), drawn, failed, Instant::now()) {
            _ if held.cardless => "no card".to_string(),
            Cover::None if held.left.is_some() => "going out".to_string(),
            Cover::None => "none".to_string(),
            Cover::Card { words } => format!("card {words:?}"),
            Cover::Failed { why, then: None } => format!("failed {why:?}"),
            Cover::Failed { why, then: Some(then) } => format!("failed {why:?} says {then:?}"),
            Cover::GaveUp { .. } => "gave up".to_string(),
        };
        Some(format!(
            "switching to {}: head {:?}, tab tile {}, {cover}",
            held.to.word(),
            held.name,
            tile.unwrap_or_else(|| "none".to_string())
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(to: Form, since: Instant) -> Switching {
        Switching::new(to, "omp", "omp".to_string(), widgets::Face::Logo("omp"), widgets::Tint::from(0x5b8def), since)
    }

    #[test]
    fn a_pane_that_is_not_switched_has_no_card() {
        let now = Instant::now();
        for (drawn, failed) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(switch_cover(None, drawn, failed, now), Cover::None);
        }
    }

    #[test]
    fn the_card_is_there_from_the_press_and_says_what_is_opened() {
        let began = Instant::now();
        let to_screen = held(Form::Terminal, began);
        assert_eq!(switch_cover(Some(&to_screen), false, false, began), Cover::Card { words: "Opening omp in Terminal\u{2026}".to_string() });
        let to_chat = held(Form::Chat, began);
        assert_eq!(switch_cover(Some(&to_chat), false, false, began), Cover::Card { words: "Opening the Thread\u{2026}".to_string() });
        // And it stays while the form takes its time, up to the last moment before it gives up.
        let late = began + GIVES_UP_AFTER - Duration::from_millis(1);
        assert!(matches!(switch_cover(Some(&to_screen), false, false, late), Cover::Card { .. }));
    }

    #[test]
    fn the_card_of_a_thread_names_the_first_install_of_the_adapter_and_only_that() {
        let began = Instant::now();
        let mut claude = Switching::new(Form::Chat, "claude", "claude".to_string(), widgets::Face::Logo("claude"), widgets::Tint::from(0x5b8def), began);
        claude.seen.preparing = Some(0);
        assert_eq!(switch_cover(Some(&claude), false, false, began), Cover::Card { words: "Getting Claude Code ready (first time only)\u{2026}".to_string() });
        claude.seen.preparing = Some(5);
        assert_eq!(switch_cover(Some(&claude), false, false, began), Cover::Card { words: "Getting Claude Code ready (first time only)\u{2026} 5s".to_string() });
        // The agent may be named as the Thread names it, and an agent that has no adapter keeps the name it was given.
        let mut named = Switching::new(Form::Chat, "Codex", "Codex".to_string(), widgets::Face::Logo("codex"), widgets::Tint::from(0x5b8def), began);
        named.seen.preparing = Some(1);
        assert_eq!(named.words(), "Getting Codex ready (first time only)\u{2026}");
        let mut other = held(Form::Chat, began);
        other.seen.preparing = Some(1);
        assert_eq!(other.words(), "Getting omp ready (first time only)\u{2026}");
        // The way to the agent's own screen has no install to name, and the card with nothing to name says what it always said.
        let mut screen = held(Form::Terminal, began);
        screen.seen.preparing = Some(4);
        assert_eq!(screen.words(), "Opening omp in Terminal\u{2026}");
        assert_eq!(held(Form::Chat, began).words(), "Opening the Thread\u{2026}");
    }

    /// fix105: the first thing a Thread says while its adapter is put on this computer is the install, and that made the Thread's view exist
    /// before the agent had said who it was: the card went out at once, over a bare Thread with the head of a plain pane ("cursio", the tile
    /// of the shell) and the field shut. The card stays till the first `Hello` ends the install.
    #[test]
    fn a_thread_is_drawn_when_its_view_is_there_and_its_adapter_is_not_being_put_on_this_computer() {
        assert!(!thread_is_drawn(false, false), "no view yet");
        assert!(!thread_is_drawn(true, true), "the view is there and the install goes on: the card stays");
        assert!(!thread_is_drawn(false, true));
        assert!(thread_is_drawn(true, false), "the first Hello ended the install, or there was none");
    }

    #[test]
    fn the_card_is_gone_at_the_first_look_that_finds_the_other_form_drawn() {
        let began = Instant::now();
        let switching = held(Form::Terminal, began);
        assert!(matches!(switch_cover(Some(&switching), false, false, began + Duration::from_millis(40)), Cover::Card { .. }));
        assert_eq!(switch_cover(Some(&switching), true, false, began + Duration::from_millis(41)), Cover::None);
        // A form that drew, and then the pane ended, is not a start that failed.
        assert_eq!(switch_cover(Some(&switching), true, true, began + Duration::from_millis(900)), Cover::None);
        // Once it has begun to go out it does not come back, whatever the screen does next.
        let mut going = held(Form::Chat, began);
        going.left = Some(began + Duration::from_millis(50));
        assert_eq!(switch_cover(Some(&going), false, false, began + Duration::from_millis(60)), Cover::None);
    }

    #[test]
    fn after_eight_quiet_seconds_the_card_gives_way_and_says_why() {
        // Mended to the new fact (fix105, w8): the card gives way when nothing has moved for eight seconds, where it was six from the press whatever
        // moved. A start that did not move at all is therefore given up on at eight seconds, and the note says how long the card waited.
        let began = Instant::now();
        let screen = held(Form::Terminal, began);
        match switch_cover(Some(&screen), false, false, began + GIVES_UP_AFTER) {
            Cover::GaveUp { note } => assert_eq!(note, "omp did not open in Terminal after 8s. This is the pane as it is."),
            other => panic!("{other:?}"),
        }
        let chat = held(Form::Chat, began);
        match switch_cover(Some(&chat), false, false, began + GIVES_UP_AFTER + Duration::from_secs(3)) {
            Cover::GaveUp { note } => assert_eq!(note, "The Thread did not open after 11s. This is the pane as it is."),
            other => panic!("{other:?}"),
        }
        // A form that drew in time says nothing of the wait, however late the window looks.
        assert_eq!(switch_cover(Some(&chat), true, false, began + Duration::from_secs(30)), Cover::None);
    }

    #[test]
    fn a_start_that_moves_is_waited_for_and_one_that_stands_still_is_not() {
        let ms = Duration::from_millis;
        let began = Instant::now();
        let mut switching = held(Form::Chat, began);
        // Something moved at seven seconds: at fourteen the card still stands, and eight seconds after the move it gives way.
        switching.moved = began + Duration::from_secs(7);
        assert!(matches!(switch_cover(Some(&switching), false, false, began + Duration::from_secs(14)), Cover::Card { .. }));
        assert!(matches!(switch_cover(Some(&switching), false, false, began + Duration::from_secs(15) - ms(1)), Cover::Card { .. }));
        match switch_cover(Some(&switching), false, false, began + Duration::from_secs(15)) {
            Cover::GaveUp { note } => assert_eq!(note, "The Thread did not open after 15s. This is the pane as it is."),
            other => panic!("{other:?}"),
        }
        // A start that moves for ever is not waited for for ever.
        switching.moved = began + GIVES_UP_AT_MOST - ms(1);
        assert!(matches!(switch_cover(Some(&switching), false, false, began + GIVES_UP_AT_MOST - ms(1)), Cover::Card { .. }));
        assert!(matches!(switch_cover(Some(&switching), false, false, began + GIVES_UP_AT_MOST), Cover::GaveUp { .. }));
        // What is seen to move is told by `Progress`: the same look twice is a start that stands, a number that grew is one that moves.
        let a = Progress { notes: 40, ..Progress::default() };
        assert_eq!(a, Progress { notes: 40, ..Progress::default() });
        for moved in [
            Progress { notes: 41, ..a },
            Progress { rows: 1, ..a },
            Progress { ready: true, ..a },
            Progress { preparing: Some(3), ..a },
            Progress { mode: 4, ..a },
            Progress { program: 9, ..a },
        ] {
            assert_ne!(moved, a);
        }
        // The way back is offered from three seconds on, well before the card gives up.
        assert!(OFFERS_BACK_AFTER < GIVES_UP_AFTER);
        assert_eq!(OFFERS_BACK_AFTER, Duration::from_secs(3));
    }

    #[test]
    fn a_pane_that_ended_first_shows_what_failed_and_the_way_to_the_other_form() {
        let began = Instant::now();
        let screen = held(Form::Terminal, began);
        assert_eq!(
            switch_cover(Some(&screen), false, true, began + Duration::from_millis(300)),
            Cover::Failed { why: "omp did not open in Terminal".to_string(), then: None }
        );
        // It stays what it is, with no giving up: the person is to choose.
        assert!(matches!(switch_cover(Some(&screen), false, true, began + Duration::from_secs(60)), Cover::Failed { .. }));
        assert_eq!(screen.way_back_label(), "Back to Thread");
        assert_eq!(held(Form::Chat, began).way_back_label(), "Back to Terminal");
    }

    #[test]
    fn a_screen_that_was_asked_for_and_came_up_as_an_ended_thread_is_a_start_that_failed() {
        // The program is gone: a start that failed, whichever form was asked for.
        assert!(ended_before_up(Form::Terminal, true, false));
        assert!(ended_before_up(Form::Chat, true, false));
        assert!(ended_before_up(Form::Terminal, true, true));
        // The screen was asked for and the pane tells an ended Thread (the command of the Thread it came from stopped at once): nobody
        // asked for that Thread, and the card says that the screen did not open.
        assert!(ended_before_up(Form::Terminal, false, true));
        // A Thread that was asked for and came up ended is what it is: its band says so, and the card has gone to it, as it did.
        assert!(!ended_before_up(Form::Chat, false, true));
        // And nothing has failed where nothing has ended.
        assert!(!ended_before_up(Form::Terminal, false, false));
        assert!(!ended_before_up(Form::Chat, false, false));
        // The card of such a start says the screen, with the way back to the Thread (`Switching::way_back_label`).
        let began = Instant::now();
        let screen = held(Form::Terminal, began);
        let failed = ended_before_up(screen.to, false, true);
        assert_eq!(switch_cover(Some(&screen), false, failed, began), Cover::Failed { why: "omp did not open in Terminal".to_string(), then: None });
    }

    #[test]
    fn what_a_form_has_to_say_of_how_it_began_is_kept_for_when_it_is_up() {
        let mut switching = held(Form::Terminal, Instant::now());
        assert_eq!(switching.then_says, None, "a switch says nothing of its own beginning unless it was given words");
        switching.then_says = Some("omp began a new session".to_string());
        // The card is what is shown until the form has drawn, and the words are not in it.
        assert_eq!(switch_cover(Some(&switching), false, false, Instant::now()), Cover::Card { words: "Opening omp in Terminal\u{2026}".to_string() });
        assert_eq!(switching.then_says.as_deref(), Some("omp began a new session"));
    }

    #[test]
    fn a_form_that_never_comes_up_says_what_the_switch_knew_after_its_own_words() {
        let began = Instant::now();
        let mut screen = held(Form::Terminal, began);
        screen.then_says = Some("~/old is not there any more, so this pane started somewhere else".to_string());
        // The card of a pane that ended has it under the failure, as its own line.
        assert_eq!(
            switch_cover(Some(&screen), false, true, began),
            Cover::Failed { why: "omp did not open in Terminal".to_string(), then: screen.then_says.clone() }
        );
        // The card that gave the wait up has it after the words that say so, in the same note (a pane has one note).
        match switch_cover(Some(&screen), false, false, began + GIVES_UP_AFTER) {
            Cover::GaveUp { note } => assert_eq!(
                note,
                "omp did not open in Terminal after 8s. This is the pane as it is. ~/old is not there any more, so this pane started somewhere else"
            ),
            other => panic!("{other:?}"),
        }
        // The words under a failure are the quiet size, under the failure's own.
        const { assert!(SAYS_SIZE < FAILURE_SIZE) };
    }

    #[test]
    fn a_form_that_is_up_early_waits_for_the_card_to_come_in_where_things_move() {
        let since = Instant::now();
        let ms = Duration::from_millis;
        assert!(!card_has_come_in(since, since + COMES_IN / 2, true), "up at half of its time: the card is half in, let it come in first");
        assert!(!card_has_come_in(since, since + COMES_IN - ms(1), true));
        assert!(card_has_come_in(since, since + COMES_IN, true), "in whole: it may go out");
        assert!(card_has_come_in(since, since + ms(50), false), "nothing moves: nothing to wait for");
    }

    #[test]
    fn the_name_and_the_tile_are_kept_until_the_pane_says_it_is_the_agent_or_has_had_its_time() {
        let ms = Duration::from_millis;
        // The screen has drawn and the card goes out, but the window has not yet learned what is on it: the pane is still a shell's.
        assert!(!wear_ends(false, ms(0)));
        assert!(!wear_ends(false, WEAR_FOR - ms(1)));
        assert!(wear_ends(true, ms(0)), "it says it is the agent: the head may say so too");
        assert!(wear_ends(false, WEAR_FOR), "no hook ever says it: the pane is as it is");
        // What is kept is what the pane had, until it is let go of, and not after.
        let mut switching = held(Form::Terminal, Instant::now());
        assert!(switching.wearing);
        switching.wearing = false;
        assert!(!switching.wearing);
    }

    #[test]
    fn the_screen_is_up_when_the_program_took_it_or_has_put_the_cursor_away_or_has_drawn() {
        // The shell is in front, and has typed the name: nothing is drawn yet, whatever the cursor does, and whatever the screen holds.
        assert!(!screen_is_up(false, false, None, false));
        assert!(!screen_is_up(false, false, Some("zsh"), true));
        assert!(!screen_is_up(false, true, Some("-zsh"), true));
        // The program is in front, and that is all that is known: it is booting, however long it has been (there is no time that makes a
        // screen of a shell's prompt the agent's own: a bare shell was shown for two seconds of a boot of four and a half).
        assert!(!screen_is_up(false, false, Some("omp"), false));
        // It took the whole screen, or put the cursor away to draw its own, or has drawn something among the lines of the shell.
        assert!(screen_is_up(true, false, Some("omp"), false));
        assert!(screen_is_up(true, false, None, false));
        assert!(screen_is_up(false, true, Some("omp"), false));
        assert!(screen_is_up(false, false, Some("omp"), true));
    }

    #[test]
    fn a_pane_that_is_switched_wears_the_tile_and_name_it_had() {
        let switching = held(Form::Terminal, Instant::now());
        let badge = switching.badge(7);
        assert_eq!(badge.pane, 7);
        assert!(matches!(badge.face, widgets::Face::Logo("omp")));
        assert_eq!(badge.tint, widgets::Tint::from(0x5b8def));
        assert_eq!(badge.look, rail::Look::Idle);
        assert_eq!(badge.said, "omp \u{b7} Opening omp in Terminal");
        assert_eq!(switching.name, "omp");
    }
}
