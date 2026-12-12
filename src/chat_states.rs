//! What a conversation shows while it goes back to a session of an earlier time, and when it cannot.
//!
//! An agent that is asked for an old session takes a moment (the program that held it may be on its way out), may fail, and may
//! take it without telling what was said in it. None of those is an empty conversation, and an empty one says nothing of why: this
//! draws each as what it is, in the place of the greeting, with the way out where there is one. What a state is, is decided by
//! `state_of`, from what the program told (`chat::ChatLog`); `States` is the view that draws it over the list of messages.
//!
//! A conversation that is new and empty is the one place where this takes the greeting over: the agent and the folder it works in, as one
//! calm group, and nothing else, for every agent (it offered three things to begin with to an agent that told no commands and none to one
//! that did, so one empty Thread differed from another by a rule of data: fix394). The model, the branch and what Cursio's tools give are
//! said where they already are: the head of the pane and the bar under the field. What the field takes (`/`, `@`) is said once, by the
//! field's own placeholder.

use crate::chat::ChatLog;
// The tests of this file and of its folder write the items of a log as they were read in this module.
#[cfg(test)]
use crate::chat::Item;
use crate::design::{self, Surface as _, Tone};
use crate::probe::{forget_named, named};
use crate::sessions::{self, Product};
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::wait_ladder::{Wait, Way as LadderWay, wait_ladder};
use crate::widgets;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
};

mod band;
pub use band::install_probe_of;
mod details_trigger;
pub(crate) use details_trigger::{CHEVRON as DETAILS_CHEVRON, details_trigger};
// Every word and fact of these states that has no drawing in it is `thread_states`', which the session server and the tests of the engine read too; its names are
// re-exported here, so that what calls them by this path does not change.
pub use crate::thread_states::*;
// What only the window asks of the dead ends and of the words of an error, which `thread_states` does not name for a build that has no window.
pub use crate::thread_states::ended::{
    NotBroughtBack, Why, action_here, plain_here, ended_from_log, end_thread, install_note_of, install_words_of,
    command_for_reason, dead_end_buttons, is_ended_item, is_ended_note, keep_last_two, node_is_missing, not_brought_back_events, not_installed_reason, screen_program_missing, who_of_command,
    ended_details_in, reads_in_words, asked_folder_gone, not_started_in, not_started_line, tell_not_started,
};
pub use crate::thread_states::errors_form::request_id_of as extract_request_id;
use crate::design::{Form, Shaped};
pub mod continue_with;
pub(crate) mod cold;
pub(crate) mod starters;

// The scale that chat_ui sets the conversation on, so that these stand in its rhythm.
const S1: f32 = 4.0;
const S2: f32 = 8.0;
const S3: f32 = 12.0;
const S4: f32 = 16.0;
const S5: f32 = 24.0;
// The Thread's own type, read from its table and not copied (`build15_thread_type_b`: they were 12, 13 and 14 here, a copy of the classic
// numbers that stood right by chance): what the Thread shows while it loads, fails or is empty is set in the size of the conversation it
// takes the place of, whatever that is.
const META: f32 = crate::chat_ui::THREAD_META;
const ROW: f32 = crate::chat_ui::THREAD_ROW;
const PROSE: f32 = crate::chat_ui::PROSE;

/// How high one line of a row's words stands (the window's line is 1.6 of the size).
const ROW_LINE: f32 = ROW * 1.6;

/// The dot that marks a reason (the danger one of a failure, the quiet one of a Thread that was stopped), as high as the first line of the words beside it and centred on it: a reason of two
/// lines has its dot by the first line and not between the two.
pub(super) fn reason_dot(colour: gpui_kit::Hsla) -> gpui_kit::Div {
    div().h(px(ROW_LINE)).flex().flex_none().items_center().child(widgets::dot(colour, 6.0))
}
/// How high the buttons of a card of these states are (`look_button_as`): the band of an ended Thread keeps its padding to the row that the field is at rest by it.
const BUTTON: f32 = 28.0;
/// Whether the files of the agent say that the session has something in it (`sessions::has_content_here`). A window test says what they hold
/// (`files_hold_in_test`), since the files of whoever runs the test are not what it asks about.
fn files_hold(product: Product, who: &str, cwd: &std::path::Path, id: &str) -> bool {
    #[cfg(test)]
    if let Some(held) = FILES_IN_TEST.with(std::cell::Cell::get) {
        return held;
    }
    sessions::has_content_here(product, who, cwd, id)
}

#[cfg(test)]
std::thread_local! {
    /// What the files of the agents hold for the lookups of this test thread, where a test says (`files_hold_in_test`); none: they are read.
    static FILES_IN_TEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Says that the files of the agents hold a session with something in it (`held`) or none, for the lookups made on this test thread until the
/// guard is dropped. The lookup runs on the test's own thread (a test executor runs its background tasks where it is pumped).
#[cfg(test)]
pub(crate) fn files_hold_in_test(held: bool) -> impl Drop {
    struct Guard(Option<bool>);
    impl Drop for Guard {
        fn drop(&mut self) {
            FILES_IN_TEST.with(|slot| slot.set(self.0));
        }
    }
    Guard(FILES_IN_TEST.with(|slot| slot.replace(Some(held))))
}

/// The summary of the session `id` of `product`, which was in `cwd`, as its agent's own file says it (`handoff::read_file`, then the one
/// `carry_summary` that every door uses): none where the agent keeps no file here, the file is not there, or nothing was asked in it. A
/// window test says what the files hold (`summary_in_test`), since the files of whoever runs the test are not what it asks about.
fn summary_from_file(product: Product, who: &str, cwd: &std::path::Path, id: &str) -> Option<String> {
    #[cfg(test)]
    if let Some(found) = SUMMARY_IN_TEST.with(|slot| slot.borrow().clone()) {
        return found;
    }
    let file = sessions::past_here(product, cwd, id)?.file?;
    let origin = crate::handoff::Origin {
        product: who.trim().to_string(),
        session: Some(id.to_string()),
        folder: cwd.to_string_lossy().into_owned(),
        branch: None,
    };
    // What the load failed of is Cursio's try and not the work, so the summary says no error.
    crate::chat_ui::carry_summary::of_brief(&crate::handoff::read_file(product, &file, origin, &[])?, None)
}

#[cfg(test)]
std::thread_local! {
    /// What the lookup of a summary finds for this test thread, where a test says (`summary_in_test`); none: the files are read.
    static SUMMARY_IN_TEST: std::cell::RefCell<Option<Option<String>>> = const { std::cell::RefCell::new(None) };
}

/// Says what the files of the agents give as the summary of a session that did not open (`found`: none is no summary), for the lookups made on
/// this test thread until the guard is dropped.
#[cfg(test)]
pub(crate) fn summary_in_test(found: Option<&str>) -> impl Drop {
    struct Guard(Option<Option<String>>);
    impl Drop for Guard {
        fn drop(&mut self) {
            SUMMARY_IN_TEST.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    Guard(SUMMARY_IN_TEST.with(|slot| slot.replace(Some(found.map(str::to_string)))))
}

/// What a pill of the card is filled with when it is no more than a tone: the tone's fill at rest, pointed at and pressed, and the text's own ink on it.
fn tone_fills(theme: &Theme, tone: Tone) -> design::Fills {
    design::Fills { fill: design::fill(theme, tone), hover: design::hover(theme, tone), pressed: design::pressed(theme, tone), ink: theme.text }
}

/// What the colours of the conversation are, which `chat_ui` decides: the quiet words and the red of a failure.
#[derive(Clone, Copy)]
pub struct Look {
    pub theme: Theme,
    pub dim: gpui_kit::Hsla,
    pub red: gpui_kit::Hsla,
}

/// What the person chose in a state that has a way out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// The same session, in the agent's own screen.
    Terminal,
    /// The program that ended is started again in this one's place, going back to the session the conversation was in (`None`: it had
    /// none yet, and a new conversation begins in the same place). See `Workspace::resume_thread_here`.
    Resume(Option<String>),
    /// A copy of the session is started in this pane (`--fork`), when the session itself is held by another program.
    Fork(Option<String>),
    /// A NEW session of the same agent is started in this pane, and this summary of the one that did not open stands in its field, not sent
    /// (`carry_summary`; `Workspace::carry_on_in_place`).
    Carry(String),
    /// The first install line of the agent's card is wanted in a new terminal tab, typed and not run (`Install in a terminal`).
    TypeInstall(String),
    /// A new Thread of the same agent is wanted in this pane, in the place of the one that could not go back to its session (b2231).
    NewThread,
    /// The Agents page of Settings is wanted (b2232).
    OpenAgents,
    /// `Close tab` on the card or the band of a Thread that cannot go on: the pane is closed as its own x closes it (`ChatEvent::CloseThread`), so that a Thread that could not start is never
    /// a tab with no way out but its x.
    CloseTab,
    /// The official page of Node.js is wanted in the browser (`Open nodejs.org`), where Node.js is missing and this computer has no Homebrew to type the line of. It carries no address: the page
    /// is the one fixed address of the program's own (`welcome::plan::NODE_GET_IT`), so that nothing a Thread says can be opened by this.
    OpenNodePage,
}

impl EventEmitter<Way> for States {}

/// Another pane of this window that has the same session open, and the name of its tab as the strip calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub pane: u32,
    pub tab: String,
}

pub type HolderSource = std::rc::Rc<dyn Fn(&App, &str) -> Option<Holder>>;
pub type HolderOpen = std::rc::Rc<dyn Fn(u32, &mut Window, &mut App)>;
/// How long ago the session of a given id was last written to, as the window's Sessions list knows it: none where it does not (`cold`).
pub type AgeSource = std::rc::Rc<dyn Fn(&App, &str) -> Option<std::time::Duration>>;

/// The view over the list of messages that draws a state, when there is one.
pub struct States {
    terminal: Entity<Terminal>,
    look: Look,
    mono: SharedString,
    /// Whether the agent is on this computer, where the files of its sessions are.
    local: bool,
    /// Whether the session has something in it, as its file says (once it was looked at), and whether it is being looked at.
    content: Option<bool>,
    looking: bool,
    /// Whether what the program printed is open under the failure.
    open: bool,
    _subscriptions: Vec<Subscription>,
    /// Whether the line that installs a program that was not found is shown under the band (see `ended`).
    how: bool,
    /// What the band is tracked by: the keyboard is put on it while the field is gone, so that the Tab key (the window root's, which is
    /// only heard from a focus that is in the window) goes on to the band's buttons. Not a stop of Tab itself.
    focus: FocusHandle,
    holder_source: Option<HolderSource>,
    on_holder: Option<HolderOpen>,
    /// Where the age of the session that loads is read (`cold`), and what was decided of it: once a resume has been found cold or not it stays so for
    /// this wait, so that the Sessions list read again while the Thread loads does not take the line away.
    age_source: Option<AgeSource>,
    cold: std::cell::Cell<Option<bool>>,
    /// What the files of the agent said of the session that did not open, for the button that goes on from a summary of it (`find_summary`).
    carry: Carry,
}

/// Whether the session that did not open has been looked into, for the summary that `Continue from a summary` carries: the card asks once.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Carry {
    /// Not asked yet: the Thread has not failed to open, or has not said which session it was.
    Unasked,
    /// The files of the agent are being read, off the thread that draws.
    Looking,
    /// What they said: a summary, or none (an agent that keeps no files of its own, a session with nothing asked in it).
    Found(Option<String>),
}

/// The room of a wait, in the middle of whatever it is laid over: the tile of the agent, and under it a turning spinner and what is
/// being waited for. The conversation draws it while a session is asked for (`States::loading`); the window draws it as the card of a
/// pane that is switched between its two forms (`workspace/switch_cover.rs`), so that one calm card follows the other. `name` and
/// `spin` are how a script and the spinner's own motion know this one.
pub(crate) fn waiting_room(tile: Div, words: SharedString, look: Look, name: &'static str, spin: &'static str) -> Div {
    waiting_room_with(tile, div().min_w_0().text_center().child(words).into_any_element(), look, name, spin)
}

/// What a wait that has gone on long says it is still waited for (`wait_ladder::Rung::still`): the agent, by its name where the Thread has one, and how long. The seconds are the window's own count, said in the
/// words that a turn's time is said in.
pub(crate) fn still_words(who: &str, secs: u64) -> String {
    let who = who.trim();
    let took = crate::elapsed::took_secs(secs);
    if who.is_empty() { tr_f!("Still waiting for the agent \u{b7} {took}", took = took) } else { tr_f!("Still waiting for {who} \u{b7} {took}", who = who, took = took) }
}

fn waiting_room_with(tile: Div, body: AnyElement, look: Look, name: &'static str, spin: &'static str) -> Div {
    let Look { theme, dim, .. } = look;
    named(
        States::centred().child(tile).child(
            // The words are as long as the sentence of a held session: in a narrow pane they go on to a second line, inside the room, and do
            // not run out of the pane.
            div()
                .max_w_full()
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(PROSE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(div().flex_none().child(widgets::spinner(12.0, dim, spin)))
                .child(body),
        ),
        move || name.to_string(),
    )
}

// ---- the skeleton: the lines of the thread that is coming, while the session is asked for -----------------------------------------

/// How wide the skeleton is at the most, and how tall a bar of it is: a few quiet lines of a thread, not a page.
const SKELETON_WIDTH: f32 = 320.0;
const SKELETON_BAR: f32 = 8.0;
/// The bars, a group for each paragraph, each a part of the widest: three lines of which the last is short, and then two. They are
/// not alike on purpose: it is a thread that is coming, and not a ruled page.
const SKELETON_GROUPS: [&[f32]; 2] = [&[1.0, 0.94, 0.58], &[0.84, 0.36]];

/// Whether a state is drawn with the skeleton under its words: only the wait for a session is (`States::loading` draws it, and no other room
/// does). A failure keeps its words and its way to the agent's own screen and nothing moves in it; the others have nothing coming. The
/// window does not read this since g1 (the skeleton asks for its frames by its own timer, `paced_skeleton`), so it is for the test that
/// says which states those are, and is compiled for tests only.
#[cfg(test)]
fn has_skeleton(state: &State) -> bool {
    matches!(state, State::Loading { .. })
}

/// One half of the band of light that passes over a bar: a ramp from `from` to `to` (parts of the bar's width, from its start) that is
/// lit as much as `lit_from` at its start and `lit_to` at its end (`0.0` is the bar as it rests, `1.0` the middle of the band).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ramp {
    from: f32,
    to: f32,
    lit_from: f32,
    lit_to: f32,
}

/// What of the band is over a bar when the shimmer is at `phase` (`widgets::shimmer_phase`, `0.0..=1.0`): the ramp up to the middle of
/// the band and the ramp down from it, each cut where the bar ends. The band comes in from beyond the start and goes out beyond the end,
/// as the shimmer of a text does, so that at the two ends of the sweep none of it is over the bar. It is the width of the text's
/// (`widgets::SHIMMER_SPREAD` on each side of its middle), so that the two shimmers are one.
fn band(phase: f32) -> [Option<Ramp>; 2] {
    let half = widgets::SHIMMER_SPREAD;
    let margin = half + 0.05;
    let middle = phase.clamp(0.0, 1.0) * (1.0 + 2.0 * margin) - margin;
    let lit = |at: f32| (1.0 - (at - middle).abs() / half).max(0.0);
    let ramp = |start: f32, end: f32| {
        let (from, to) = (start.max(0.0), end.min(1.0));
        (to > from).then(|| Ramp { from, to, lit_from: lit(from), lit_to: lit(to) })
    };
    [ramp(middle - half, middle), ramp(middle, middle + half)]
}

/// Where the shimmer is over the bars while they move, which is by the one clock that the window's motion reads (so that every
/// shimmer there is passes at one time), and nothing where motion is not wanted: the bars are then plain.
fn skeleton_phase() -> Option<f32> {
    widgets::moves().then(|| widgets::shimmer_phase(widgets::clock_elapsed()))
}

/// One ramp of the band, laid over the bar that it is on. Where it reaches an end of the bar it has the round corners of that end, as
/// if it were cut by it: a box that is cut by its parent is cut square, and the bar is not. The bar is a pill, whose end is round by
/// as much as the painter allows (half its height), so the ramp asks for the pill's corner and gets the same.
fn ramp_over(ramp: Ramp, light: gpui_kit::Hsla) -> Div {
    let Ramp { from, to, lit_from, lit_to } = ramp;
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(gpui_kit::relative(from))
        .w(gpui_kit::relative(to - from))
        .bg(gpui_kit::linear_gradient(
            90.0,
            gpui_kit::linear_color_stop(design::fade(light, lit_from), 0.0),
            gpui_kit::linear_color_stop(design::fade(light, lit_to), 1.0),
        ))
        .when(from <= 0.0, |ramp| ramp.shaped_left(Form::Round))
        .when(to >= 1.0, |ramp| ramp.shaped_right(Form::Round))
}

/// The skeleton: a few quiet bars where the lines of the thread will be. Where motion is wanted (`phase` is where the shimmer is) a
/// soft band of light passes over all of them at once, as the shimmer of a text does; at rest they are plain. The bars are the pane
/// with a step of the text over it, as a chip or a hovered row is (the well of a tool's output is too dark for lines that are not
/// there yet), and the band is a deeper step of the same.
fn skeleton(theme: Theme, phase: Option<f32>) -> Div {
    let pane = crate::theme::to_hsla(theme.term.bg);
    let (rest, light) = (crate::design::hover_over(&theme, pane), crate::design::pressed_over(&theme, pane));
    let bar = |width: f32| {
        div()
            .relative()
            .flex_none()
            .h(px(SKELETON_BAR))
            .w(gpui_kit::relative(width))
            .shaped(Form::Round)
            .bg(rest)
            .children(phase.into_iter().flat_map(band).flatten().map(|ramp| ramp_over(ramp, light)))
    };
    named(
        div().w_full().max_w(px(SKELETON_WIDTH)).mt(px(S3)).flex().flex_col().gap(px(S4)).children(SKELETON_GROUPS.iter().map(|group| {
            div().flex().flex_col().gap(px(S2)).children(group.iter().map(|width| bar(*width)))
        })),
        || "chat-state-skeleton".to_string(),
    )
}

/// The skeleton as the wait for a session draws it. Where its band moves, the frames are asked for by a timer at the pace of the word's
/// shimmer (`widgets::shimmer_pace`, 24 a second) and the bars are laid out again for where the band is each time (it is read from the one
/// clock of the window's motion, as the word's is); it asked the display for every frame before, 60 or 120 a second, to move a band that
/// changes its place 22 times in 900 ms (fix104 g1). Where motion is not wanted the bars are plain, and in a run that steps the clock by hand
/// they are where the clock says and nothing is asked for: the script draws its own frames.
///
/// A wait is blank for `SKELETON_BEAT` before its bars show, once for each wait (`widgets::eased` keeps when it began for as long as the room is drawn): a session that comes in
/// sooner than that never shows bars that are there and gone in the same breath. The bars have their room from the first frame, so that nothing round them moves when they
/// come, and they come whole, with no fade. Where motion is not wanted, or the clock is stepped by a script, there is no beat and they are drawn as they were.
pub(crate) fn paced_skeleton(theme: Theme) -> AnyElement {
    if !widgets::moves() || widgets::step_mode() {
        return skeleton(theme, skeleton_phase()).into_any_element();
    }
    widgets::eased(true, div().into_any_element(), "chat-state-skeleton-beat", SKELETON_BEAT, move |_, done| {
        if done < 1.0 {
            return skeleton(theme, None).opacity(0.0).into_any_element();
        }
        div().with_animation("chat-state-skeleton-pace", widgets::shimmer_pace(), move |_, _| skeleton(theme, skeleton_phase())).into_any_element()
    })
}

/// How long the wait for a session is blank before its bars are drawn (`paced_skeleton`).
pub(crate) const SKELETON_BEAT: std::time::Duration = widgets::Dur::FAST;

impl States {
    pub fn new(terminal: Entity<Terminal>, look: Look, mono: SharedString, local: bool, cx: &mut Context<Self>) -> States {
        let subscriptions = vec![cx.observe(&terminal, |this, _, cx| {
            this.find_out(cx);
            this.find_summary(cx);
            cx.notify();
        })];
        let mut states = States {
            terminal,
            look,
            mono,
            local,
            content: None,
            looking: false,
            open: false,
            _subscriptions: subscriptions,
            how: false,
            focus: cx.focus_handle(),
            holder_source: None,
            on_holder: None,
            age_source: None,
            cold: std::cell::Cell::new(None),
            carry: Carry::Unasked,
        };
        states.find_out(cx);
        states.find_summary(cx);
        states
    }

    pub fn set_holder_source(&mut self, source: HolderSource, on_open: HolderOpen) {
        self.holder_source = Some(source);
        self.on_holder = Some(on_open);
    }

    fn holder_in_window(&self, cx: &App) -> Option<Holder> {
        let source = self.holder_source.as_ref()?;
        let session = self.terminal.read(cx).session()?;
        source(cx, session)
    }

    pub fn set_age_source(&mut self, source: AgeSource) {
        self.age_source = Some(source);
    }

    /// Whether the resume that is loading reads the whole session again (`cold::cold_resume`): a Claude session that has been quiet for an hour. It is decided
    /// from the first age that is known and is not decided again for this wait; an age that is not known (no source, a session the list does not have) is no
    /// line and is asked again in the next frame.
    fn cold_resume_now(&self, who: &str, cx: &App) -> bool {
        if let Some(decided) = self.cold.get() {
            return decided;
        }
        let (Some(source), Some(product)) = (self.age_source.as_ref(), Product::named(who)) else { return false };
        let Some(age) = self.terminal.read(cx).session().and_then(|session| source(cx, session)) else { return false };
        let decided = cold::cold_resume(Some(age), product);
        self.cold.set(Some(decided));
        decided
    }

    /// The handle that the band of an ended Thread is tracked by (see `focus`).
    pub fn band_focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        cx.notify();
    }

    /// The family that the words of the band of an ended Thread that are code are set in (`font.code_family`).
    pub fn set_mono(&mut self, mono: SharedString, cx: &mut Context<Self>) {
        if self.mono != mono {
            self.mono = mono;
            cx.notify();
        }
    }

    fn state(&self, cx: &App) -> State {
        let terminal = self.terminal.read(cx);
        let state = terminal.chat().map_or(State::Plain, |log| match state_of(log, self.content, terminal.began_anew()) {
            // A pane that was started to go back to a session (`Terminal::resumes`) knows it before the program has said which: until the
            // program is up (or over) the Thread waits for it, as it does once the first thing the program says carries the session
            // (`state_of`). So the room is the wait, and the field is not in the middle for the moments before that. So does a Thread that
            // is shown before its program has said a word and whose line says `--resume` (`waits_for_a_session_unheard`).
            State::Plain
                if !log.ready
                    && !log.over
                    && !log.login
                    && (terminal.resumed_from().is_some() || terminal.waits_for_a_session_unheard())
                    && !log.previewing()
                    && !wakes_over_its_rows(log) =>
            {
                State::Loading { waiting: None }
            }
            // The agent loaded the session and told nothing, and its files are being looked into (`find_out`): which room this is, the plain one
            // or the one that says what the agent keeps, is not known until they answer, so the wait goes on. The field stays at the foot where it
            // stood in it, and the answer keeps it there (the plain room of a Thread that went back to a session has its field at the foot,
            // `field_wants_middle`), not up to the middle for the moments of the lookup and down after them.
            State::Plain if self.looking && awaits_the_look(log) => State::Loading { waiting: None },
            state => state,
        });
        // A conversation that is over and was up is plainly the conversation, with a band in the place of the field; one that could not
        // come up or whose program is not installed has its own card in the room.
        match (state, terminal.ended()) {
            (_, Some(ended)) if ended.why == Why::NotInstalled => State::Ended(ended),
            (State::Plain, Some(ended)) => State::Ended(ended),
            (state, _) => state,
        }
    }

    /// Whether something is drawn here that is in the place of the greeting: a state, or the empty room that offers a start.
    pub fn covers(&self, cx: &App) -> bool {
        !matches!(self.state(cx), State::Plain | State::Anew | State::Ended(Ended { why: Why::Stopped | Why::TimedOut | Why::NotReady(_) | Why::Refused | Why::NotStarted, .. })) || self.fresh(cx)
    }

    /// Whether the conversation is empty and nothing else is told of it (see `is_fresh`): the room that is drawn here then.
    pub fn fresh(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| is_fresh(log, &self.state(cx)))
    }

    /// Whether the empty room is the plain one: nothing is in the conversation and nothing else is told of it, and it did not begin anew (that
    /// one has a line of its own, and keeps the room it always had: `anew`). It is the room that the field stands in the middle of
    /// (`chat_ui::newroom`), and nothing is drawn here for it: nothing hangs under the field, for any agent (fix394).
    pub fn plain_fresh(&self, cx: &App) -> bool {
        self.fresh(cx) && matches!(self.state(cx), State::Plain)
    }

    /// Whether the Thread was asked to go back to a session and is in it still: the pane was told that it resumes one (`Terminal::resumes`: a switch,
    /// the card of the Sessions) or was started with a line that says `--resume ID` (`Terminal::thread_goes_back_to`: a tab that the window restored
    /// without its saved session, a line that a person typed), and its agent has named no other (a `/new` makes the agent say another, and the room of
    /// a new conversation is a new Thread's). Its field stood at the foot while the session loaded, and stays there (`field_wants_middle`). Before
    /// build225 (item 5) only the pane that was TOLD had it, and a line of `--resume` whose session loaded with nothing in it sent the field up to
    /// the middle once the agent was up, which a person who asked for a session saw as the field jumping for nothing.
    pub fn went_back(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.thread_goes_back_to().is_some_and(|asked| terminal.chat().is_none_or(|log| log.session.as_deref().is_none_or(|told| told == asked)))
    }

    /// Whether what is drawn here is all that is shown, the list of messages not being: while the session is asked for (what the
    /// agent tells of it as it goes is not shown before it is all there), when it could not be had, and when its program is not installed.
    pub fn hides_the_list(&self, cx: &App) -> bool {
        matches!(
            self.state(cx),
            State::Loading { .. } | State::Failed { .. } | State::Ended(Ended { why: Why::NotInstalled, .. })
        )
    }

    /// The state, in a line, for a test to read.
    pub fn line(&self, cx: &App) -> String {
        let state = self.state(cx);
        let (who, loaded, total) = {
            let terminal = self.terminal.read(cx);
            let (who, loaded, total) = terminal
                .chat()
                .map(|log| {
                    let (loaded, total) = loading_counts(log);
                    (log.who.trim().to_string(), loaded, total)
                })
                .unwrap_or_default();
            let who = if who.is_empty() {
                terminal.chat_command().and_then(who_of_command).unwrap_or_default()
            } else {
                who
            };
            (who, loaded, total)
        };
        if let State::Loading { waiting: None } = &state
            && loaded > 0
        {
            return format!("loading: {}", loading_words(None, loaded, total));
        }
        // The band of a Thread whose folder is gone says that, in place of the stop (`ended::folder_gone`).
        if let State::Ended(over) = &state
            && over.why == Why::Stopped
            && let Some(folder) = self.folder_gone(cx)
        {
            return ended_state(&ended::folder_gone_line(&folder));
        }
        // The band of a pane that could not be started says why in the server's words (`ended::not_started_line`), which the line of `describe_with_command` has no log to read.
        if let State::Ended(over) = &state
            && over.why == Why::NotStarted
        {
            return ended_state(&ended::not_started_line(&who, self.terminal.read(cx).chat().and_then(not_started_in)));
        }
        if let Some(line) = self.lookup_line(&state, &who, cx) {
            return line;
        }
        let holder = self.holder_in_window(cx);
        let terminal = self.terminal.read(cx);
        let command = command_for_reason(terminal.chat(), terminal.chat_command()).map(str::to_string);
        // What the program printed as it ended is read as the band reads it: a launcher that found no Node.js says so there and nowhere else.
        let details = terminal.chat().map(ended_details_in).unwrap_or_default();
        describe_with_command(&state, &who, holder.as_ref().map(|h| h.tab.as_str()), command.as_deref(), &details)
    }

    /// What a script reads of a Thread that is held while its agent says which conversation the screen was in (`finding: ...`), and of one that began anew for a reason
    /// that the switch found (`new: ...` in the words of that reason): the two states that `describe_with_command` knows nothing of, as it is not told what the pane was asked.
    fn lookup_line(&self, state: &State, who: &str, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        match state {
            State::Plain if says_it_looks(terminal) => Some(["finding:", finding_line().as_str()].join(" ")),
            State::Anew => terminal.why_anew().and_then(|why| anew_because(who, why)).map(|words| ["new:", words.as_str()].join(" ")),
            _ => None,
        }
    }

    /// A session that was loaded and told nothing is looked for among the files of the agent, once: if it had something in it, the
    /// agent leaves out what it knows, which is said; if it had nothing, there was nothing to tell.
    fn find_out(&mut self, cx: &mut Context<Self>) {
        if self.looking || self.content.is_some() || !self.local {
            return;
        }
        let terminal = self.terminal.read(cx);
        let (Some(log), Some(cwd)) = (terminal.chat(), terminal.cwd.clone()) else {
            return;
        };
        let (Some(product), Some(id)) = (Product::named(&log.who), log.session.clone()) else {
            return;
        };
        if !(log.ready && log.resumed == Some((true, 0)) && said_nothing(log)) {
            return;
        }
        let who = log.who.clone();
        self.looking = true;
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { files_hold(product, &who, &cwd, &id) }).await;
            let _ = this.update(cx, |this, cx| {
                this.looking = false;
                this.content = Some(found);
                // The list was not synced while the wait stood (`hides_the_list`, `awaits_the_look`): the window syncs it when the pane tells
                // its observers, as it does after anything the program says.
                this.terminal.update(cx, |_, cx| cx.notify());
                cx.notify();
            });
        })
        .detach();
    }

    /// The session that did not open is looked for among the files of its agent, once, for the summary that `Continue from a summary` goes
    /// on from: a Thread that failed to load holds no row to make one of, and its agent's own file is what is left. An agent that keeps no
    /// file here and a session with nothing asked in it give none, and the card has the buttons it had.
    fn find_summary(&mut self, cx: &mut Context<Self>) {
        if self.carry != Carry::Unasked || !self.local {
            return;
        }
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat().filter(|log| did_not_open(log)) else {
            return;
        };
        let (Some(product), Some(id)) = (Product::named(&log.who), log.session.clone()) else {
            return;
        };
        let Some(cwd) = terminal.cwd.clone().or_else(|| log.folder()) else {
            return;
        };
        let who = log.who.clone();
        self.carry = Carry::Looking;
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { summary_from_file(product, &who, &cwd, &id) }).await;
            let _ = this.update(cx, |this, cx| {
                this.carry = Carry::Found(found);
                cx.notify();
            });
        })
        .detach();
    }

    fn centred() -> Div {
        div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap(px(S2)).px(px(S5))
    }

    /// Whether the agent of this Thread is on its way up and the pane is young (`quiet_start::loading_is_young`): the room says nothing of the wait for
    /// a session yet.
    fn loading_is_young(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.chat().is_some_and(|log| crate::quiet_start::loading_is_young(takes_words_while_starting(log), terminal.start_age()))
    }

    /// The mark that heads a room, and the room under it that every state keeps: twelve points from it to the first line, in the room
    /// of a new conversation, in the one that waits, and in the one that was silent.
    fn mark(who: &str, size: f32, theme: Theme) -> Div {
        Self::disc(who, size, theme).mb(px(S1))
    }

    fn disc(who: &str, size: f32, theme: Theme) -> Div {
        let face = match crate::mark::auto_logo(who) {
            Some(logo) => widgets::Face::Logo(logo),
            None => widgets::Face::Initials(crate::rail::monogram(who)),
        };
        widgets::disc(size, crate::mark::auto_rgb(who), face, None, theme)
    }

    /// A button as the states draw them, without what it does, filled as `fills` say: `tone_fills` of a tone (raised, on the list's own ground; sunken, on a card that
    /// is raised itself: the band of an ended Thread, where in light a raised button is as white as the card) or `design::primary` for the one thing to do, which is
    /// what the first way of the card of a Thread that did not open is (Cursor's card has one bright pill and the rest as words; b2587). The one thing to do is given its fill
    /// to the button itself as well: the kit lays the colour of a custom button on what is under it at a fifth of its strength, which left its label on a washed pill that it
    /// could hardly be read on (`cards::error_button_as` and `widgets::on_picked` do the same).
    fn look_button_as(&self, name: impl Into<SharedString>, label: &'static str, fills: design::Fills, cx: &mut Context<Self>) -> Button {
        let name: SharedString = name.into();
        let look = ButtonCustomVariant::new(cx).color(fills.fill).foreground(fills.ink).hover(fills.hover).active(fills.pressed);
        let button = Button::new(name.clone())
            .label(label)
            .custom(look)
            .with_size(Size::Small)
            .h(px(BUTTON))
            .px(px(S3))
            .shaped(Form::Control)
            .text_size(px(ROW))
            .font_weight(FontWeight::MEDIUM)
            .tab_stop(true)
            .key_context(crate::controls::stop_context(name));
        if fills == design::primary(&self.look.theme) { button.bg(fills.fill) } else { button }
    }

    /// A button with its name for the scripts, which says what the person chose.
    fn button(&self, name: impl Into<SharedString>, label: &'static str, way: Way, cx: &mut Context<Self>) -> AnyElement {
        self.button_of(Tone::Raised, name, label, way, cx)
    }

    /// The same, filled as `tone` (see `look_button_as`).
    fn button_of(&self, tone: Tone, name: impl Into<SharedString>, label: &'static str, way: Way, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, .. } = self.look;
        self.button_as(tone_fills(&theme, tone), name, label, way, cx)
    }

    /// The same, filled as `fills` say (see `look_button_as`).
    fn button_as(&self, fills: design::Fills, name: impl Into<SharedString>, label: &'static str, way: Way, cx: &mut Context<Self>) -> AnyElement {
        let name: SharedString = name.into();
        let me = cx.entity().downgrade();
        let button = self.look_button_as(name.clone(), label, fills, cx).on_click(move |_: &ClickEvent, _, cx| {
            me.update(cx, |_, cx| cx.emit(way.clone())).ok();
        });
        named(button, move || name.to_string()).into_any_element()
    }

    /// A clickable pill for the name of the tab in this window that holds the session (`chat-state-holder-tab`).
    fn holder_tab_button(&self, holder: &Holder, tone: Tone, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, .. } = self.look;
        let pane = holder.pane;
        let on_holder = self.on_holder.clone();
        let look = ButtonCustomVariant::new(cx)
            .color(design::fill(&theme, tone))
            .foreground(theme.text)
            .hover(design::hover(&theme, tone))
            .active(design::pressed(&theme, tone));
        let button = Button::new("chat-state-holder-tab")
            .label(SharedString::from(holder.tab.clone()))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(24.0))
            .px(px(S2))
            .shaped(Form::Chip)
            .text_size(px(ROW))
            .font_weight(FontWeight::MEDIUM)
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-state-holder-tab"))
            .on_click(move |_: &ClickEvent, window, cx| {
                if let Some(open) = &on_holder {
                    open(pane, window, cx);
                }
            });
        named(button, || "chat-state-holder-tab".to_string()).into_any_element()
    }

    fn held_sentence(&self, who: &str, holder: Option<&Holder>, tone: Tone, centered: bool, cx: &mut Context<Self>) -> AnyElement {
        match holder.filter(|h| !h.tab.trim().is_empty()) {
            Some(holder) => {
                let agent = held_agent_name(who);
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(centered, |d| d.items_center().text_center())
                    .gap(px(2.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .when(centered, |d| d.justify_center())
                            .gap_x(px(S1))
                            .gap_y(px(2.0))
                            .child(tr!(words::HELD_OPEN_IN))
                            .child(self.holder_tab_button(holder, tone, cx)),
                    )
                    .child(div().min_w_0().child(SharedString::from(tr_f!("{agent} lets only one write to it.", agent = agent))))
                    .into_any_element()
            }
            None => div().min_w_0().when(centered, |d| d.text_center()).child(SharedString::from(held_words(who, None))).into_any_element(),
        }
    }

    fn loading(&self, who: &str, _cwd: &str, waiting: Option<String>, loaded: usize, total: Option<u64>, cx: &mut Context<Self>) -> AnyElement {
        let held = waiting.as_deref().is_some_and(|w| !w.trim().is_empty());
        let holder = held.then(|| self.holder_in_window(cx)).flatten();
        let mut room = if held {
            let body = self.held_sentence(who, holder.as_ref(), Tone::Raised, true, cx);
            waiting_room_with(Self::mark(who, 32.0, self.look.theme), body, self.look, "chat-state-loading", "chat-state-spin")
        } else {
            let line = loading_words(waiting.as_deref(), loaded, total);
            waiting_room(Self::mark(who, 32.0, self.look.theme), line.into(), self.look, "chat-state-loading", "chat-state-spin")
        };
        if held {
            let (session, refusal) = {
                let terminal = self.terminal.read(cx);
                (terminal.session().map(str::to_string), terminal.chat().and_then(refusal_of))
            };
            let ways = div()
                .pt(px(S1))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap(px(S2))
                .child(self.button("chat-state-retry", tr!(words::TRY_AGAIN), Way::Resume(session.clone()), cx))
                .child(self.button("chat-state-fork", tr!(words::CONTINUE_IN_COPY), Way::Fork(session), cx));
            room = room.child(ways).children(refusal.map(|said| {
                named(
                    div().max_w(px(420.0)).text_center().text_size(px(META)).text_color(self.look.dim).child(SharedString::from(said)),
                    || "chat-state-refusal".to_string(),
                )
            }));
        }
        // A Claude session that has been quiet for an hour is read whole when it is gone back to: the wait says so in one dim line under its words (`cold`).
        if !held && self.cold_resume_now(who, cx) {
            room = room.child(named(
                div().max_w_full().text_center().text_size(px(META)).text_color(self.look.dim).child(SharedString::from(tr!(words::COLD_RESUME))),
                || "chat-state-cold".to_string(),
            ));
        }
        // The wait is old: from `STILL_AT` a quiet line says what is still waited for and for how long, and from `WAYS_AT` the card has the ways that a session that did not open has, `Try again` and `Open in
        // Terminal` (`wait_ladder`). A session that another program holds has its own two ways (`held`) and its own words, and keeps them.
        if !held {
            let rung = wait_ladder(Wait::Loading, self.terminal.read(cx).start_age());
            if let Some(still) = rung.still {
                room = room.child(named(
                    div().max_w_full().text_center().text_size(px(META)).text_color(self.look.dim).child(SharedString::from(still_words(who, still.secs))),
                    || "chat-state-still".to_string(),
                ));
            }
            if rung.ways.contains(&LadderWay::TryAgain) && rung.ways.contains(&LadderWay::OpenInTerminal) {
                let session = self.terminal.read(cx).session().map(str::to_string);
                room = room.child(
                    div()
                        .pt(px(S1))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap(px(S2))
                        .child(self.button("chat-state-retry", tr!(words::TRY_AGAIN), Way::Resume(session), cx))
                        .child(self.button("chat-state-terminal", tr!(words::OPEN_IN_TERMINAL), Way::Terminal, cx)),
                );
            }
        }
        // The lines to come, under the words. They are drawn only here, and when the first row is there the list is drawn and this
        // is not: they are gone in that frame, and nothing fades.
        room.child(paced_skeleton(self.look.theme)).into_any_element()
    }

    /// The card of a Thread that did not open, or whose program is not installed: the one thing in the room. It says so, says why in
    /// plain words (`plain_error` or `<Agent> is not installed`: the program's own are behind `Details`), and has the ways on decided
    /// by `state_buttons`. A press that could not be carried out says why under the buttons (`refusal_of`), and the reason above them
    /// stays the one that was.
    fn failed(&self, kind: DeadEnd, who: &str, words: &str, details: &[String], cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, red, .. } = self.look;
        let reason = match kind {
            DeadEnd::NotInstalled => words.to_string(),
            _ => reason_line(who, words),
        };
        let lines = match kind {
            DeadEnd::NotInstalled => detail_lines("", details),
            _ => detail_lines(words, details),
        };
        let (session, refusal, command, too_old) = {
            let terminal = self.terminal.read(cx);
            (
                terminal.session().map(str::to_string),
                terminal.chat().and_then(refusal_of),
                command_for_reason(terminal.chat(), terminal.chat_command()).map(str::to_string),
                // A program older than the start line that asks it to go back to a session ends with a parser's usage error, and the band of a new Thread says that it is too old (`ended_from_log`): so does this card.
                kind == DeadEnd::DidNotOpen && terminal.ended().is_some_and(|ended| ended.why == Why::NotReady(crate::adapters::Reason::OldProgram)),
            )
        };
        let reason = if too_old { crate::thread_states::ended::ended_line(who, None, Why::NotReady(crate::adapters::Reason::OldProgram)) } else { reason };
        // Where it is Node.js that is not there (the launcher `npx`) and the card says so, the agent's own install line is no way on and is not offered, nor is the page of Agents: the agent
        // may well be installed, and neither of them gives a person Node.js. What the card types is Node's own line where this computer has Homebrew to run it, and nothing where it has not
        // (the card names the address then).
        let node_missing = kind == DeadEnd::NotInstalled && node_is_missing(command.as_deref());
        let install = match (kind == DeadEnd::NotInstalled, node_missing) {
            (true, false) => install_line_of(who, command.as_deref()),
            (true, true) => crate::welcome::plan::node_install_line(),
            _ => None,
        };
        // An agent whose card has no line for this system and says where to look (Cursor Agent on Windows) has those words where the line would be, and nothing to type.
        let look_at = (kind == DeadEnd::NotInstalled && !node_missing).then(|| install_words_of(who, command.as_deref())).flatten();
        // What the line needs of the computer and does not say (dsh's npm line asks for a newer Node): one plain sentence under the line, where the line is shown.
        let install_note = (kind == DeadEnd::NotInstalled && !node_missing && self.how).then(|| install_note_of(who, command.as_deref())).flatten();
        // Whether the agent's own screen is out of reach: the one thing that `missing` is asked for is the button that goes to it (`Open in Terminal`).
        let missing = match kind {
            DeadEnd::NotInstalled => command.as_deref().is_none_or(|command| screen_program_missing(who, command)),
            _ => command.as_deref().is_some_and(|command| screen_program_missing(who, command)),
        };
        let toggle = named(
            div()
                .id("chat-state-fold")
                .cursor_pointer()
                .text_size(px(META))
                .text_color(dim)
                .hover(move |style| style.text_color(theme.text))
                .child(details_trigger(self.open, theme.text_faint))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.open = !this.open;
                    cx.notify();
                })),
            || "chat-state-details".to_string(),
        );
        // The quiet word beside `Details`, where there is something behind it: the reason and the program's words go on the clipboard in one press, to send on (the card of a failed turn has the same word).
        let copy_text = details_to_copy(&reason, &lines);
        let copy = named(
            div()
                .id("chat-state-copy")
                .cursor_pointer()
                .text_size(px(META))
                .text_color(dim)
                .hover(move |style| style.text_color(theme.text))
                .child(SharedString::from(tr!(words::COPY_DETAILS)))
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(copy_text.clone()));
                }),
            || "chat-state-copy-details".to_string(),
        );
        let shown = (self.open && !lines.is_empty()).then(|| {
            named(
                // The program's own words, selectable: they are what a person copies to look the failure up or to send it on.
                div()
                    .w_full()
                    .p(px(S2))
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    .child(crate::controls::said_words(&lines.join("\n"), self.mono.clone(), META - 0.5, 16.0, dim)),
                || "chat-state-detail-lines".to_string(),
            )
        });
        // What was being done, in plain words, stands over what the program said (`doing_line`), so that what a person meets first under `Details` is no path.
        let doing = (self.open && !lines.is_empty()).then(|| {
            named(
                div().w_full().min_w_0().text_size(px(META)).text_color(dim).child(SharedString::from(doing_line(session.is_some()))),
                || "chat-state-doing".to_string(),
            )
        });
        let held = kind == DeadEnd::DidNotOpen && is_held_failure(words);
        // A start that was given up on for taking too long is told by one sentence that is the card's title (`Claude Code did not start in time`), with the
        // same buttons and the agent's own words behind `Details` (build240, his A710): no second line says it again.
        let timed_out = kind == DeadEnd::DidNotOpen && !held && is_start_timeout(words);
        let title = if timed_out { did_not_start_line(who) } else { did_not_open_line(who) };
        let holder = held.then(|| self.holder_in_window(cx)).flatten();
        let reason_body: AnyElement = if held {
            self.held_sentence(who, holder.as_ref(), Tone::Sunken, false, cx)
        } else {
            div().min_w_0().child(SharedString::from(keep_last_two(&reason))).into_any_element()
        };
        let mut buttons: Vec<AnyElement> = Vec::new();
        // The first way is the one thing to do and is the bright pill (`design::primary`), as the one button of Cursor's card is; the others are the raised pills they were.
        let raised = tone_fills(&theme, Tone::Raised);
        let fills_of = |drawn: usize| if drawn == 0 { design::primary(&theme) } else { raised };
        let mut doors = dead_end_buttons(kind, who, words, install.is_some() || look_at.is_some(), missing, held, self.local);
        // Where it is Node.js that is missing and this computer has no Homebrew to type the line of, the one step is its official page in the browser, and it is the first way and the bright pill as the
        // line is where there is one (`InstallInTerminal`). A Thread of another computer is not sent to the browser of this one for a program that is missing there.
        if node_missing && install.is_none() && self.local {
            buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-open-node", tr!("Open nodejs.org"), Way::OpenNodePage, cx));
        }
        if too_old {
            crate::thread_states::ended::old_program_way(&mut doors, Why::NotReady(crate::adapters::Reason::OldProgram), who, command.as_deref(), self.local);
        }
        for button in doors {
            // Neither the page of Agents nor the toggle that shows the install line is a way on for a Node.js that is missing: the line, where this computer has Homebrew, is typed by its own button.
            if node_missing && matches!(button, DeadEndButton::OpenAgents | DeadEndButton::ShowInstall) {
                continue;
            }
            match button {
                DeadEndButton::TryAgain => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-retry", tr!(words::TRY_AGAIN), Way::Resume(session.clone()), cx));
                }
                DeadEndButton::ContinueInCopy => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-fork", tr!(words::CONTINUE_IN_COPY), Way::Fork(session.clone()), cx));
                }
                DeadEndButton::ResumeThread => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-ended-resume", tr!("Resume Thread"), Way::Resume(session.clone()), cx));
                }
                DeadEndButton::ShowInstall => {
                    buttons.push(
                        named(
                            self.look_button_as("chat-ended-install", tr!("Show how to install"), fills_of(buttons.len()), cx).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.how = !this.how;
                                    cx.notify();
                                },
                            )),
                            || "chat-ended-install".to_string(),
                        )
                        .into_any_element(),
                    );
                }
                DeadEndButton::OpenInTerminal => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-terminal", tr!(words::OPEN_IN_TERMINAL), Way::Terminal, cx));
                }
                DeadEndButton::NewThread => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-new-thread", tr!(errors_form::say::NEW_THREAD), Way::NewThread, cx));
                }
                DeadEndButton::OpenAgents => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-open-agents", tr!(words::OPEN_AGENTS), Way::OpenAgents, cx));
                }
                DeadEndButton::InstallInTerminal => {
                    // The first line of the agent's card is typed into a new tab of the window and not run (`Way::TypeInstall`); words that say where to look are not typed. Where it is Node.js
                    // that is missing the line is Node's, and the button says so.
                    let (name, label) = if node_missing {
                        (Some("chat-state-install-node".to_string()), tr!("Install Node.js in a terminal"))
                    } else {
                        (install_probe_of(who, command.as_deref()), tr!(crate::firstrun::INSTALL_IN_A_TERMINAL))
                    };
                    if let (Some(line), Some(name)) = (install, name) {
                        buttons.push(self.button_as(fills_of(buttons.len()), name, label, Way::TypeInstall(line.to_string()), cx));
                    }
                }
                DeadEndButton::CloseTab => {
                    buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-close", tr!("Close tab"), Way::CloseTab, cx));
                }
            }
        }
        // What was done in the session, where its agent's own file says it: a new session of the same agent goes on from that. A session that
        // another program holds is gone back to as a copy (`Continue in a copy`), which keeps the whole of it.
        if kind == DeadEnd::DidNotOpen
            && !held
            && let Carry::Found(Some(summary)) = &self.carry
        {
            buttons.push(self.button_as(fills_of(buttons.len()), "chat-state-carry", tr!(words::CONTINUE_FROM_SUMMARY), Way::Carry(summary.clone()), cx));
        }
        let ways = div().pt(px(S1)).flex().flex_wrap().items_center().gap(px(S2)).children(buttons);
        let how = install.or(look_at).filter(|_| self.how);
        let card = div()
            .w_full()
            .max_w(px(460.0))
            .flex()
            .flex_col()
            .gap(px(S2))
            .p(px(S4))
            .shaped(Form::Panel)
            // A card has the one line of a card (`Surface::edge`): the raised step is one step from the pane and, with no line, the card was a place on the page that nothing bounded.
            .tone(&theme, Tone::Raised)
            .edge(&theme, Tone::Raised)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(Self::disc(who, 20.0, theme))
                    .child(named(
                        div().font_weight(FontWeight::MEDIUM).text_size(px(PROSE)).text_color(theme.text).child(SharedString::from(title)),
                        || "chat-state-title".to_string(),
                    )),
            )
            // The reason has the mark of a failure, a dot in the danger tone, and is no louder than that: the words are the ordinary ones.
            .when(!timed_out, |card| {
                card.child(named(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(S2))
                        .text_size(px(ROW))
                        .text_color(theme.text)
                        .child(reason_dot(red))
                        .child(reason_body),
                    || "chat-state-reason".to_string(),
                ))
            })
            .child(ways)
            .children(how.map(|how| {
                named(
                    div()
                        .w_full()
                        .min_w_0()
                        .px(px(S2))
                        .py(px(S1))
                        .shaped(Form::Chip)
                        .tone(&theme, Tone::Sunken)
                        .font_family(self.mono.clone())
                        .text_size(px(META))
                        .text_color(dim)
                        .child(SharedString::from(how)),
                    || "chat-ended-install-line".to_string(),
                )
            }))
            .children(install_note.map(|note| named(div().text_size(px(META)).text_color(dim).child(SharedString::from(tr!(note))), || "chat-ended-install-note".to_string())))
            .children(refusal.map(|said| named(div().text_size(px(META)).text_color(dim).child(SharedString::from(said)), || "chat-state-refusal".to_string())))
            .when(!lines.is_empty(), |card| card.child(div().flex().items_center().gap(px(S3)).child(toggle).child(copy)).children(doing).children(shown));
        named(Self::centred().child(named(card, || "chat-state-card".to_string())), || "chat-state-failed".to_string()).into_any_element()
    }

    /// The line under an empty conversation that is new for want of the old one's id: at the foot of the room above the field, where
    /// the eye goes when it looks for what it came back to. It says why, for the reason that the switch found (`Terminal::why_anew`): the agent named none, it did not say in time, another screen of
    /// it stands in the folder, or its files do not hold the messages; where no road said a reason it is the line that was always there.
    fn anew(&self, who: &str, why: Option<crate::switch_timeline::Why>) -> AnyElement {
        let words = why.and_then(|why| anew_because(who, why)).unwrap_or_else(|| anew_line(who));
        self.line_at_the_foot(words, "chat-state-anew")
    }

    /// The one quiet line of a Thread that is held while its agent is asked which conversation the screen was in, where the line of one that began anew stands.
    fn finding(&self) -> AnyElement {
        self.line_at_the_foot(finding_line(), "chat-state-finding")
    }

    /// A line of the quiet kind at the foot of the room above the field (`anew`, `finding`).
    fn line_at_the_foot(&self, words: String, name: &'static str) -> AnyElement {
        named(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(S4))
                .px(px(S5))
                .flex()
                .justify_center()
                .text_center()
                .text_size(px(META))
                .text_color(self.look.dim)
                .child(SharedString::from(words)),
            || name.to_string(),
        )
        .into_any_element()
    }

    fn silent(&self, who: &str, _cwd: &str, cx: &mut Context<Self>) -> AnyElement {
        let Look { theme, dim, .. } = self.look;
        // The door is there for every agent that has a screen to go to, and for one Cursio does not know (as it always was); an agent that
        // is known to have none (dsh where its `tui` profile is not made, or on another computer) has nowhere to be sent.
        let screen = Product::named(who).is_none_or(|product| product.has_screen(self.local));
        named(
            Self::centred()
                .child(Self::mark(who, 32.0, theme))
                .child(
                    div()
                        .max_w(px(420.0))
                        .text_center()
                        .text_size(px(PROSE))
                        .text_color(dim)
                        .child(tr!("Previous messages aren't shown here. Send a message to continue.")),
                )
                .children(screen.then(|| div().mt(px(S1)).child(self.button("chat-state-terminal", tr!(words::OPEN_IN_TERMINAL), Way::Terminal, cx)))),
            || "chat-state-silent".to_string(),
        )
        .into_any_element()
    }

    /// The conversation before anything is said, in the place of the greeting that `chat_ui` draws when nothing covers the room: the mark,
    /// the name of the agent and the folder it works in as one calm group, and nothing under it, for every agent. What the field takes is the
    /// field's own to say (its placeholder tells `/` and `@` once), and the model, the branch and the tools are said where they already are,
    /// so none of that is here.
    fn room(&self, who: &str, cwd: &str) -> AnyElement {
        let Look { theme, dim, .. } = self.look;
        let name = if who.is_empty() { tr!("The agent").to_string() } else { who.to_string() };
        let home = crate::os_paths::home_var().map(|home| home.to_string_lossy().into_owned()).filter(|home| !home.is_empty());
        let folder = match home {
            Some(home) if cwd == home => "~".to_string(),
            Some(home) if cwd.strip_prefix(&home).is_some_and(|rest| rest.starts_with(crate::os_paths::separators())) => format!("~{}", crate::os_paths::with_slashes(&cwd[home.len()..])),
            #[cfg(feature = "offscreen")]
            Some(home) if cwd.starts_with(&format!("/private{home}/")) => format!("~{}", &cwd[("/private".len() + home.len())..]),
            _ => cwd.to_string(),
        };
        named(
            Self::centred()
                .child(Self::mark(who, 36.0, theme))
                .child(div().text_size(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(name)))
                // The folder stands close under the name: they are one thing said in two lines.
                .when(!folder.is_empty(), |this| {
                    this.child(div().mt(px(-S1)).max_w_full().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(folder)))
                }),
            || "chat-state-room".to_string(),
        )
        .into_any_element()
    }
}

impl Render for States {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The controls of a state that was left are not there any more.
        forget_named("chat-state-");
        forget_named("chat-ended-install");
        let state = self.state(cx);
        let (who, cwd) = {
            let terminal = self.terminal.read(cx);
            let (who, cwd) = terminal.chat().map(|log| (log.who.trim().to_string(), log.cwd.clone())).unwrap_or_default();
            let who = if who.is_empty() {
                terminal.chat_command().and_then(who_of_command).unwrap_or_default()
            } else {
                who
            };
            (who, cwd)
        };
        let fresh = self.fresh(cx);
        let (finding, why) = {
            let terminal = self.terminal.read(cx);
            (says_it_looks(terminal), terminal.why_anew())
        };
        match state {
            // A pane that is held while its agent says which conversation the screen was in has nothing to show yet and would look frozen: one quiet line says that it looks.
            State::Plain if finding => self.finding(),
            // The room of a Thread that has nothing in it is the field in the middle of the pane (`chat_ui::newroom`), and nothing hangs under
            // it, for every agent (fix394): what is drawn here is nothing, as it already was for an agent that told its commands.
            State::Plain => div().into_any_element(),
            // The line that says why it is empty goes under the room, where it stood under the greeting.
            State::Anew if fresh => div().absolute().inset_0().child(self.room(&who, &cwd)).child(self.anew(&who, why)).into_any_element(),
            State::Anew => self.anew(&who, why),
            // A Thread on its way back to a session whose last rows are being read from the agent's file draws nothing for the first moments:
            // they are there in a few tens of milliseconds, and the card of the wait that goes in two frames is a flash. The field is where it
            // stands for the wait, and the list is hidden as for it (`hides_the_list`): only the card is held back (`Terminal::preview_pending`).
            State::Loading { waiting: None } if widgets::moves() && self.terminal.read(cx).preview_pending() => div().into_any_element(),
            // The wait for a session says nothing for the first `quiet_start::LOADING_AFTER` of a start (build240, his A709): the room is the plain one, with
            // the field ready, and the list is hidden as it was until the session is there. Past it the card comes as it always came, so that a quick open
            // shows nothing at all (Orca's spinner waits 250 ms, Synara's 150, Zeron's 300). A session that another program holds is a problem from the first
            // moment and has its card at once (`waiting: Some`).
            State::Loading { waiting: None } if self.loading_is_young(cx) => div().into_any_element(),
            // The count of the rows that came is made only for the card that shows it: a Thread of a day that is drawn again for each key does not count its rows at each frame.
            State::Loading { waiting } => {
                let (loaded, total) = self.terminal.read(cx).chat().map(loading_counts).unwrap_or_default();
                self.loading(&who, &cwd, waiting, loaded, total, cx)
            }
            State::Failed { words, details } => self.failed(DeadEnd::DidNotOpen, &who, &words, &details, cx),
            State::Ended(Ended { why: Why::NotInstalled, code }) => {
                let terminal = self.terminal.read(cx);
                let command = command_for_reason(terminal.chat(), terminal.chat_command()).map(str::to_string);
                let reason = not_installed_reason(&who, code, command.as_deref());
                let details = self.terminal.read(cx).chat().map(|log| failure_of(log).1).unwrap_or_default();
                self.failed(DeadEnd::NotInstalled, &who, &reason, &details, cx)
            }
            State::Silent { .. } => self.silent(&who, &cwd, cx),
            // The conversation is what is shown; the band is in the place of the field (`States::band`).
            State::Ended(_) => div().into_any_element(),
        }
    }
}

/// Whether the Thread says that it looks for the conversation of its screen: it is held while the agent is asked (`Terminal::finding_the_conversation`) and has nothing else to show. A screen
/// that was used is a Thread that begins anew where nothing is found, with its field at the foot and an empty room (`began_anew`); a screen that nothing was sent into is a plain new Thread
/// that shows the start that every new Thread shows, and is not told twice.
fn says_it_looks(terminal: &Terminal) -> bool {
    terminal.finding_the_conversation() && terminal.began_anew()
}

#[cfg(test)]
mod balance_tests;
#[cfg(test)]
mod errors_form_tests;
#[cfg(test)]
mod errors_form_proxy_tests;
#[cfg(test)]
mod errors_form_disk_tests;
#[cfg(test)]
mod errors_form_clock_tests;
#[cfg(test)]
mod account_refused_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod failed_load_tests;
#[cfg(test)]
mod language_tests;
// What a line of a failure's words is read as, and what the card says was being done (b2587).
#[cfg(test)]
mod said_plain_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::thread_states::{describe, describe_with};
    use crate::chat::Event;

    fn log(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    fn hello(ready: bool, session: Option<&str>) -> Event {
        Event::Hello { who: "Claude Code".into(), cwd: "~/work".into(), ready, session: session.map(str::to_string) }
    }

    fn note(text: &str, bad: bool) -> Event {
        Event::Note { text: text.into(), bad }
    }

    #[test]
    fn a_session_that_is_asked_for_and_not_yet_given_is_loading_and_not_an_empty_conversation() {
        let asked = log(vec![hello(false, Some("old-1"))]);
        assert_eq!(state_of(&asked, None, false), State::Loading { waiting: None });
        // A conversation that is new has no session before the agent begins it: that is starting, which the pill says.
        assert_eq!(state_of(&log(vec![hello(false, None)]), None, false), State::Plain);
        // What the program waits for is said in it.
        let held = log(vec![hello(false, Some("old-1")), note("waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}", false)]);
        match state_of(&held, None, false) {
            State::Loading { waiting: Some(waiting) } => assert!(waiting.starts_with("waiting for the program"), "{waiting}"),
            other => panic!("{other:?}"),
        }
        // Another note is not what it waits for.
        assert_eq!(state_of(&log(vec![hello(false, Some("old-1")), note("starting claude\u{2026}", false)]), None, false), State::Loading { waiting: None });
        // The agent's own sign-in is at the screen of the pane, and that is what is shown.
        let signing = log(vec![hello(false, Some("old-1")), Event::Login { on: true }]);
        assert_eq!(state_of(&signing, None, false), State::Plain);
        // Up: it is the conversation.
        assert_eq!(state_of(&log(vec![hello(false, Some("old-1")), hello(true, Some("old-1"))]), None, false), State::Plain);
    }

    #[test]
    fn a_session_that_could_not_be_gone_back_to_is_a_failure_with_the_words_and_what_the_program_printed() {
        let failed = log(vec![
            hello(false, Some("01a121f8-aaaa")),
            note("no session: Internal error (ACP session load was cancelled: 01a121f8-aaaa)", true),
            note("first line\n  at one (a.js:1)\n\n  at two (b.js:2)", false),
            Event::Over,
        ]);
        assert_eq!(
            state_of(&failed, None, false),
            State::Failed {
                words: "ACP session load was cancelled".into(),
                details: vec!["first line".into(), "at one (a.js:1)".into(), "at two (b.js:2)".into()],
            }
        );
        // The card says it did not open and why in plain words, and counts what is behind `Details`: what the program said, and what it printed.
        // Mended to the new fact: the title of the card names the agent.
        assert_eq!(describe(&state_of(&failed, None, false), "Claude Code"), "failed: Claude Code did not open this Thread: Claude Code could not load the earlier messages [4 lines]");
        // Without the quiet note there are no details; without any note, a failure is still one.
        let bare = log(vec![hello(false, Some("old-1")), note("the agent ended (exit code 1)", true), Event::Over]);
        assert_eq!(state_of(&bare, None, false), State::Failed { words: "the agent ended (exit code 1)".into(), details: vec![] });
        let none = log(vec![hello(false, Some("old-1")), Event::Over]);
        assert!(matches!(state_of(&none, None, false), State::Failed { words, .. } if words == "it stopped before it was up"));
        // A conversation that was up and ended is not a failure to go back.
        let ended = log(vec![hello(true, Some("old-1")), note("the agent ended", true), Event::Over]);
        assert_eq!(state_of(&ended, None, false), State::Plain);
        // A new conversation that failed to start is not one that failed to go back.
        let new = log(vec![hello(false, None), note("no session: nope", true), Event::Over]);
        assert_eq!(state_of(&new, None, false), State::Plain);
        // Many lines are cut, and so are long ones.
        let lines = (0..30).map(|n| format!("line {n} {}", "x".repeat(400))).collect::<Vec<_>>().join("\n");
        let long = log(vec![hello(false, Some("old-1")), note("no session: x", true), note(&lines, false), Event::Over]);
        let State::Failed { details, .. } = state_of(&long, None, false) else { panic!("not a failure") };
        assert_eq!(details.len(), MOST_DETAILS);
        assert!(details.iter().all(|line| line.chars().count() == DETAIL_LINE), "{details:?}");
    }

    #[test]
    fn a_thread_that_did_not_open_is_told_apart_from_one_that_was_up_and_then_ended() {
        let never = log(vec![hello(false, Some("old-1")), note("no session: the session file is locked", true), Event::Over]);
        assert!(did_not_open(&never));
        // It was up, and then it was over: that is a Thread that ended, which has its band and keeps what was said.
        let ended = log(vec![hello(true, Some("old-1")), note("the agent ended (exit code 1)", true), Event::Over]);
        assert!(!did_not_open(&ended));
        // Still asked for, or a new Thread that had no session to go back to: neither is a Thread that did not open.
        assert!(!did_not_open(&log(vec![hello(false, Some("old-1"))])));
        assert!(!did_not_open(&log(vec![hello(false, None), note("no session: nope", true), Event::Over])));
    }

    #[test]
    fn a_press_that_was_refused_is_said_under_the_card_and_is_not_what_went_wrong() {
        let events = || vec![hello(false, Some("old-1")), note("no session: Internal error (the session file is locked)", true), note("at open (adapter.js:12:3)", false), Event::Over];
        let untouched = log(events());
        let mut refused = log(events());
        refused.say_here(NOT_RESUMED_RECONNECTING);
        assert_eq!(refusal_of(&untouched), None);
        assert_eq!(refusal_of(&refused).as_deref(), Some(NOT_RESUMED_RECONNECTING));
        // The reason and the lines behind it are still what the program said, and not the window's note that came after.
        assert_eq!(state_of(&refused, None, false), state_of(&untouched, None, false));
        assert_eq!(
            state_of(&refused, None, false),
            State::Failed { words: "the session file is locked".into(), details: vec!["at open (adapter.js:12:3)".into()] }
        );
        for text in [NOT_RESUMED_BUSY, NOT_RESUMED_RECONNECTING, NOT_RESUMED_UNKNOWN] {
            assert!(is_refusal(text), "{text}");
        }
        assert!(!is_refusal("no session: the session file is locked"));
    }

    #[test]
    fn behind_details_are_the_words_of_the_program_and_what_it_printed_with_no_line_twice() {
        let printed = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect::<Vec<_>>();
        // MENDED to the new fact (`errors_form`): a reason that no row of the table says is not the line (which says only that the agent stopped with an error), so it
        // is given whole and first, and what was printed comes after it. It was the printed lines alone, while the line was the first words of the reason.
        assert_eq!(detail_lines("the session file is locked", &printed(&["at open (adapter.js:12:3)"])), ["the session file is locked", "at open (adapter.js:12:3)"]);
        // A reason that the line says as it was said, which is what the engine's own sentence is, has nothing of its own behind it: the lines that were printed are all.
        assert_eq!(detail_lines("it stopped before it was up", &printed(&["at open (adapter.js:12:3)"])), ["at open (adapter.js:12:3)"]);
        // One that the line made plain is given whole, and first.
        assert_eq!(detail_lines("ECONNRESET: socket hang up", &printed(&["at open (adapter.js:12:3)"])), ["ECONNRESET: socket hang up", "at open (adapter.js:12:3)"]);
        assert_eq!(detail_lines("ECONNRESET: socket hang up", &printed(&["ECONNRESET: socket hang up"])), ["ECONNRESET: socket hang up"]);
        // Not more of them than the card holds.
        let many = (0..30).map(|n| format!("line {n}")).collect::<Vec<_>>();
        assert_eq!(detail_lines("ECONNRESET: socket hang up", &many).len(), MOST_DETAILS);
    }

    #[test]
    fn a_line_that_has_a_path_in_it_is_not_behind_details_and_the_lines_of_words_stay() {
        // His A1103 on the pictures of A1061e: omp's own error, and the lines it printed with it, one of them a path of its own sessions folder twice. A path is what a person meets
        // first under `Details` and can do nothing with. The lines of words stay as they were: they are what is copied to look the failure up.
        let thread = log(vec![
            hello(false, Some("01a1fd66-7815")),
            note("no session: Resource not found: session not found", true),
            note(
                "omp does not have the session\nSession ~/.omp/agent/sessions/-/2026-11-21T09-18-33-493Z_01a1fd66-7815-7175-9c4d-5b3c1c1c3085.jsonl went on in \
                 ~/.omp/agent/sessions/-/2026-11-22T15-25-26-757Z_01a203dc-b965-74b5-8d9d-d41ed72805fb.jsonl\n    at open (/Users/me/.omp/agent/adapter.js:12:3)",
                false,
            ),
            Event::Over,
        ]);
        let State::Failed { words, details } = state_of(&thread, None, false) else { panic!("not a failure") };
        assert_eq!(details.len(), 3, "the state keeps what was printed as it was printed: {details:?}");
        assert_eq!(detail_lines(&words, &details), ["Resource not found: session not found", "omp does not have the session"]);
        // The count that a script and the card read is the lines that are shown.
        assert!(describe(&State::Failed { words, details }, "Claude Code").ends_with("[2 lines]"));
        // Each of the four marks of a path takes its line out by itself, wherever it stands in the line, the words that said it (the reason) as well as the lines that were printed.
        for line in ["cannot open ~/work/a.txt", "could not open /Users/me/a", "no room in /home/me", "the file session.jsonl is corrupted"] {
            assert_eq!(detail_lines("ECONNRESET: socket hang up", &[line.to_string()]), ["ECONNRESET: socket hang up"], "{line}");
            assert_eq!(detail_lines(line, &["at open (adapter.js:12:3)".to_string()]), ["at open (adapter.js:12:3)"], "{line}");
        }
        // A card of which every line has a path has nothing behind `Details`: it is not drawn and the count says none.
        assert!(detail_lines("could not open /Users/me/a", &["Session ~/.omp/s.jsonl is gone".to_string()]).is_empty());
        // What has none of the four stays, a stack line and a mention of a folder by its name too.
        for line in ["at open (adapter.js:12:3)", "ECONNRESET: socket hang up", "the Users folder is full", "no room in the home folder", "message: 'Invalid params',"] {
            assert_eq!(detail_lines("boom", &[line.to_string()]), ["boom", line], "{line}");
        }
    }

    #[test]
    fn what_a_failure_says_is_the_reason_without_the_name_of_the_code_or_the_id_of_the_session() {
        let said = |raw: &str, session: Option<&str>| failure_words(raw, session);
        assert_eq!(said("no session: Internal error (ACP session load was cancelled: s-1)", Some("s-1")), "ACP session load was cancelled");
        assert_eq!(said("no session: Internal error (ACP session load was cancelled: s-1)", None), "ACP session load was cancelled: s-1");
        assert_eq!(said("no session: no such session", Some("s-1")), "no such session");
        assert_eq!(said("no session: Internal error", Some("s-1")), "Internal error");
        assert_eq!(said("no session: the session is in use (s-1)", Some("s-1")), "the session is in use");
        assert_eq!(
            said("the agent did not answer when Cursio started it; the first it printed was: EPERM: uv_cwd", Some("s-1")),
            "the agent did not answer when Cursio started it; the first it printed was: EPERM: uv_cwd"
        );
        assert_eq!(said("  ", Some("s-1")), "");
    }

    #[test]
    fn an_agent_that_shows_nothing_of_the_session_it_has_says_so_and_one_whose_session_had_nothing_does_not() {
        let resumed = |loaded: bool, told: u64| log(vec![hello(true, Some("old-1")), Event::Resumed { loaded, told }]);
        // It only goes on from a session: what was said is not shown, whatever there was.
        assert_eq!(state_of(&resumed(false, 0), None, false), State::Silent { only_resumed: true });
        assert_eq!(state_of(&resumed(false, 0), Some(false), false), State::Silent { only_resumed: true });
        // It loads, and tells nothing: that is said where the session is known to have had something in it.
        assert_eq!(state_of(&resumed(true, 0), Some(true), false), State::Silent { only_resumed: false });
        assert_eq!(state_of(&resumed(true, 0), Some(false), false), State::Plain, "a session with nothing in it is an empty conversation");
        assert_eq!(state_of(&resumed(true, 0), None, false), State::Plain, "not known yet");
        // It told something: it is the conversation.
        assert_eq!(state_of(&resumed(true, 3), Some(true), false), State::Plain);
        // Said something since: it is the conversation (and what a note says is not of it).
        let said_since = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }, Event::User { text: "go on".into(), queued: false, files: vec![] }]);
        assert_eq!(state_of(&said_since, None, false), State::Plain);
        let noted = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }, note("this agent has none of Cursio's tools", false)]);
        assert_eq!(state_of(&noted, None, false), State::Silent { only_resumed: true });
        // A new conversation has no `Resumed`.
        assert_eq!(state_of(&log(vec![hello(true, Some("new-1"))]), Some(true), false), State::Plain);
        assert_eq!(silent_line("Codex"), "Codex does not show the earlier messages, but it remembers them");
        assert_eq!(silent_line(""), "The agent does not show the earlier messages, but it remembers them");
    }

    #[test]
    fn the_room_waits_for_the_files_only_where_the_log_cannot_say_which_room_it_is() {
        // An agent that loaded the session and told nothing: the plain room or the silent one, and the files say which (b207).
        let resumed = |loaded: bool, told: u64| log(vec![hello(true, Some("old-1")), Event::Resumed { loaded, told }]);
        assert!(awaits_the_look(&resumed(true, 0)));
        // One that only goes on from a session is silent whatever the files hold, and one that told something is the conversation.
        assert!(!awaits_the_look(&resumed(false, 0)));
        assert!(!awaits_the_look(&resumed(true, 3)));
        // A new conversation has no `Resumed`; one that is not up or is over has no room of this kind; a word said since is the conversation.
        assert!(!awaits_the_look(&log(vec![hello(true, Some("new-1"))])));
        assert!(!awaits_the_look(&log(vec![hello(false, Some("old-1")), Event::Resumed { loaded: true, told: 0 }])));
        assert!(!awaits_the_look(&log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 0 }, Event::Over])));
        let said = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 0 }, Event::User { text: "go on".into(), queued: false, files: vec![] }]);
        assert!(!awaits_the_look(&said));
        // A quiet note of the start is no word said.
        assert!(awaits_the_look(&log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: true, told: 0 }, note("this agent has none of Cursio's tools", false)])));
        // Wherever it waits, the answer of the files is what `state_of` takes, as before.
        assert_eq!(state_of(&resumed(true, 0), Some(true), false), State::Silent { only_resumed: false });
        assert_eq!(state_of(&resumed(true, 0), Some(false), false), State::Plain);
    }

    #[test]
    fn a_conversation_that_began_anew_for_want_of_a_session_says_so_until_something_is_said_in_it() {
        let up = log(vec![hello(true, Some("new-1"))]);
        assert_eq!(state_of(&up, None, true), State::Anew);
        assert_eq!(state_of(&up, None, false), State::Plain);
        // Not up yet, ended, or said something in: there is nothing to explain.
        assert_eq!(state_of(&log(vec![hello(false, None)]), None, true), State::Plain);
        let said = log(vec![hello(true, Some("new-1")), Event::User { text: "hello".into(), queued: false, files: vec![] }]);
        assert_eq!(state_of(&said, None, true), State::Plain);
        let ended = log(vec![hello(true, Some("new-1")), Event::Over]);
        assert_eq!(state_of(&ended, None, true), State::Plain);
        // Mended to the new fact (fix174, t3): the words say in plain English what happened, the same way the other direction's do
        // (`Workspace::begins_anew_words`); they were "began a new Thread: the earlier one was not known by its id".
        // Mended again (the voice pack, `voice.md`): "session" is the program's word, a person reads the messages of a Thread and of a screen.
        assert_eq!(anew_line("Codex"), "Codex could not find the earlier messages, so this Thread starts a new one.");
        assert_eq!(describe(&State::Anew, ""), "new: The agent could not find the earlier messages, so this Thread starts a new one.");
    }

    #[test]
    fn the_room_is_fresh_when_the_conversation_is_up_and_nothing_was_said_and_no_state_covers_it() {
        let up = log(vec![hello(true, Some("new-1"))]);
        assert!(is_fresh(&up, &state_of(&up, None, false)));
        assert!(is_fresh(&up, &state_of(&up, None, true)), "a conversation that began anew is empty too");
        // Not up yet, ended, or something said or gone wrong in it: it is no empty room, and `chat_ui` greets in none of these. A QUIET note
        // is no longer one of them (it stood in this list until 2026-10-23, `note("starting", false)`: see
        // `a_quiet_note_that_the_start_put_there_by_itself_does_not_end_the_empty_room`); a note of a failure still is.
        let user = Event::User { text: "hi".into(), queued: false, files: vec![] };
        for events in [vec![hello(false, None)], vec![hello(true, None), Event::Over], vec![hello(true, None), note("it failed", true)], vec![hello(true, None), user]] {
            let room = log(events);
            assert!(!is_fresh(&room, &state_of(&room, None, false)), "{:?}", room.items);
        }
        // What covers the room says what it is: a session that was gone back to and shows nothing is not a new conversation.
        let silent = log(vec![hello(true, Some("old-1")), Event::Resumed { loaded: false, told: 0 }]);
        assert!(!is_fresh(&silent, &state_of(&silent, None, false)));
        assert!(!is_fresh(&up, &State::Loading { waiting: None }));
        // The state of an empty conversation stays plain, so that what is told of a state in a line (`describe`) is as it was.
        assert_eq!(describe(&state_of(&up, None, false), "A"), "plain");
    }

    #[test]
    fn a_quiet_note_that_the_start_put_there_by_itself_does_not_end_the_empty_room() {
        // What a plain start says by itself once the agent is up: an omp that fell back from its RPC to ACP, an MCP server that did not
        // start. Neither is a word of the person, and neither says that something is wrong. (fix125: the omp note is in plain words now.)
        let by_itself = [
            "omp ended before it answered. This Thread starts it again with omp acp.",
            "MCP server cursio could not start and was left out.",
        ];
        for words in by_itself {
            let room = log(vec![hello(true, Some("new-1")), note(words, false)]);
            assert_eq!(room.items.len(), 1, "the note is in the log: it is told, not hidden");
            assert!(is_fresh(&room, &state_of(&room, None, false)), "{words}");
            // The same for a Thread that began anew: it keeps its line, and a note does not turn it into a plain one.
            assert_eq!(state_of(&room, None, true), State::Anew, "{words}");
            assert!(is_fresh(&room, &state_of(&room, None, true)), "{words}");
        }
        // Two of them, and a note that came before the agent was up and went with its hello, are the same.
        let two = log(vec![hello(false, None), note("waiting", false), hello(true, Some("new-1")), note(by_itself[0], false), note(by_itself[1], false)]);
        assert_eq!(two.items.len(), 2);
        assert!(is_fresh(&two, &state_of(&two, None, false)));
    }

    #[test]
    fn a_note_of_a_failure_or_a_refusal_and_everything_said_still_end_the_empty_room() {
        let quiet = note("omp ended before it answered. This Thread starts it again with omp acp.", false);
        let user = Event::User { text: "hi".into(), queued: false, files: vec![] };
        // A failure, a press the window refused (`Terminal::resume_refusal`) and a note the window said of itself: all of them are `bad`,
        // and a quiet note beside them does not take that away.
        for events in [
            vec![hello(true, Some("new-1")), note("it said no", true)],
            vec![hello(true, Some("new-1")), note(NOT_SENT_NOT_OPEN, true)],
            vec![hello(true, Some("new-1")), quiet.clone(), note("it said no", true)],
            vec![hello(true, Some("new-1")), note("it said no", true), quiet.clone()],
            vec![hello(true, Some("new-1")), quiet.clone(), user.clone()],
            vec![hello(true, Some("new-1")), user, quiet],
        ] {
            let room = log(events);
            assert!(!is_fresh(&room, &state_of(&room, None, false)), "{:?}", room.items);
            assert!(!is_fresh(&room, &state_of(&room, None, true)), "{:?}", room.items);
        }
        // The window's own plain note (`say_plainly`: it is put there for the person, and stays) is quiet too: a Thread that has only
        // that is untouched by words.
        let mut said = log(vec![hello(true, Some("new-1"))]);
        said.say_plainly("a note of the window's own");
        assert!(is_fresh(&said, &state_of(&said, None, false)));
        // But where the window or the program says something went wrong, it is not.
        said.say_here("a press the window could not carry out");
        assert!(!is_fresh(&said, &state_of(&said, None, false)));
    }

    fn thought(text: &str) -> Event {
        Event::Thought { text: text.into() }
    }

    #[test]
    fn the_notice_of_an_extension_of_omp_that_is_worded_as_a_thought_does_not_end_the_empty_room() {
        // An extension of omp that notifies, sets a status or sets a widget sends `extension_ui_request`; the bridge words it as a thought of
        // one bracketed line (`\n[words]\n`, see `acp::tests::omp_retry_line`) and the engine tells it as a thought outside a turn too. It is no
        // word of the person and none of the agent, and ends nothing, as a quiet note ends nothing.
        for chunk in ["\n[hindsight: memory ready]\n", "\n[plan: step 1 / step 2]\n", "\n[Loaded 3 extensions]\n", "\n[a]\n"] {
            let room = log(vec![hello(true, Some("new-1")), thought(chunk)]);
            assert!(matches!(room.items.as_slice(), [Item::Thought(_)]), "the notice is in the log, told and not hidden: {:?}", room.items);
            assert!(is_fresh(&room, &state_of(&room, None, false)), "{chunk:?}");
            assert_eq!(state_of(&room, None, true), State::Anew, "a Thread that began anew keeps its line, as it does for a quiet note: {chunk:?}");
        }
        // Two of them in a row are one thought of the log, and so are a notice and a quiet note.
        let two = log(vec![hello(true, Some("new-1")), thought("\n[a]\n"), thought("\n[b]\n"), note("waiting", false)]);
        assert!(matches!(&two.items[0], Item::Thought(joined) if joined == "\n[a]\n\n[b]\n"), "{:?}", two.items);
        assert!(is_fresh(&two, &state_of(&two, None, false)));
        // Before the agent is up it is the same: the start that is quiet is still a start.
        let early = log(vec![hello(false, None), thought("\n[hindsight: loading]\n")]);
        assert!(starts_quietly(&early) && !is_fresh(&early, &state_of(&early, None, false)), "{:?}", early.items);
    }

    #[test]
    fn a_thought_that_is_not_a_notice_and_a_notice_with_a_word_beside_it_still_end_the_empty_room() {
        let user = Event::User { text: "hi".into(), queued: false, files: vec![] };
        // What the agent thinks is not in brackets from end to end; a notice that goes on into a thought is one thought.
        for events in [
            vec![hello(true, Some("new-1")), thought("Let me look at the folder first.")],
            vec![hello(true, Some("new-1")), thought("[a notice]\n\nand then it went on to think")],
            vec![hello(true, Some("new-1")), thought("I read [the file]")],
            vec![hello(true, Some("new-1")), thought("[]")],
            vec![hello(true, Some("new-1")), thought("  ")],
            vec![hello(true, Some("new-1")), thought("\n[hindsight: memory ready]\n"), user.clone()],
            vec![hello(true, Some("new-1")), user, thought("\n[hindsight: memory ready]\n")],
            vec![hello(true, Some("new-1")), thought("\n[hindsight: memory ready]\n"), note("it said no", true)],
            vec![hello(true, Some("new-1")), thought("\n[hindsight: memory ready]\n"), Event::Said { text: "Hello.".into(), fresh: true }],
        ] {
            let room = log(events);
            assert!(!is_fresh(&room, &state_of(&room, None, false)), "{:?}", room.items);
            assert!(!is_fresh(&room, &state_of(&room, None, true)), "{:?}", room.items);
            assert!(!starts_quietly(&room), "an agent that is up is not starting: {:?}", room.items);
        }
        let thinking = log(vec![hello(false, None), thought("Let me look at the folder first.")]);
        assert!(!starts_quietly(&thinking), "a thought of the agent is something said, before it is up too");
    }

    #[test]
    fn the_start_is_quiet_while_the_agent_is_not_up_and_nothing_was_said_or_went_wrong_in_it() {
        assert!(starts_quietly(&log(vec![hello(false, None)])));
        assert!(starts_quietly(&log(vec![Event::Reset])), "before the program has said a word");
        assert!(starts_quietly(&log(vec![hello(false, None), note("waiting", false)])), "a quiet note of the start");
        // Up, over, something said, something wrong, or a question that waits for the person: not a start that is quiet.
        let up = log(vec![hello(true, None)]);
        let over = log(vec![hello(false, None), Event::Over]);
        let said = log(vec![hello(false, None), Event::Said { text: "x".into(), fresh: true }]);
        let wrong = log(vec![hello(false, None), note("it failed", true)]);
        for room in [up, over, said, wrong] {
            assert!(!starts_quietly(&room), "{:?}", room.items);
        }
    }

    #[test]
    fn the_field_stands_in_the_middle_for_the_plain_room_and_for_a_new_start_and_not_for_a_thread_that_began_anew() {
        // `plain_fresh, starting, covered, anew, went_back`
        assert!(field_wants_middle(true, false, false, false, false), "the plain room with nothing said");
        assert!(field_wants_middle(false, true, false, false, false), "a new Thread whose agent starts");
        assert!(!field_wants_middle(false, true, true, false, false), "a state covers the start (the wait for a session)");
        assert!(!field_wants_middle(false, true, false, true, false), "a Thread that began anew has the field at the foot from its first frame, and keeps it there");
        assert!(!field_wants_middle(false, false, false, false, false), "a Thread with something said in it");
        assert!(!field_wants_middle(false, false, true, true, false), "and one that is covered or began anew with nothing starting");
        assert!(!field_wants_middle(true, false, false, false, true), "b51: a session that was asked for and loaded with nothing in it keeps its field at the foot");
        assert!(field_wants_middle(false, true, false, false, true), "and the start of a Thread is the start's, which `went_back` does not touch");
    }

    #[test]
    fn a_start_with_nothing_said_in_it_is_the_start_of_an_empty_room_and_one_that_is_signing_in_or_has_no_agent_or_is_over_is_not() {
        assert!(starts_empty(&log(vec![hello(false, None)])), "an agent on its way");
        assert!(starts_empty(&log(vec![Event::Reset])), "before the program has said a word");
        assert!(starts_empty(&log(vec![hello(false, None), note("the start went like this", false)])), "a quiet note of the start says nothing in the room");
        let signing = log(vec![hello(false, None), Event::Login { on: true }]);
        let said = log(vec![hello(false, None), Event::Said { text: "x".into(), fresh: true }]);
        let wrong = log(vec![hello(false, None), note("it failed", true)]);
        let over = log(vec![hello(false, None), Event::Over]);
        let up = log(vec![hello(true, None)]);
        let mut agentless = log(vec![hello(false, None)]);
        agentless.agentless = true;
        for (room, why) in [
            (signing, "the card of the sign-in is the person's own to answer, and the room is not the room of a start"),
            (said, "something was said in it"),
            (wrong, "something went wrong in it"),
            (over, "the program ended"),
            (up, "the agent is up, and the room is the plain one then"),
            (agentless, "the room that offers the list of agents has no agent on its way"),
        ] {
            assert!(!starts_empty(&room), "{why}: {:?}", room.items);
        }
    }

    #[test]
    fn the_room_has_its_animation_for_the_plain_room_and_from_the_first_frame_of_a_new_start_and_not_where_a_state_covers_it_or_it_began_anew() {
        // `plain_fresh, starting, covered, anew`
        assert!(room_is_alive(true, false, false, false), "the plain room with nothing said");
        assert!(room_is_alive(false, true, false, false), "a new Thread whose agent starts, from its first frame");
        assert!(!room_is_alive(false, true, true, false), "a state covers the start (the wait for a session, a program that could not start)");
        assert!(!room_is_alive(false, true, false, true), "a Thread that began anew has its field at the foot and no animation of this kind");
        assert!(!room_is_alive(false, true, true, true), "and one that is both");
        assert!(!room_is_alive(false, false, false, false), "a Thread with something said in it, or one that is over");
        assert!(!room_is_alive(false, false, true, true), "and one that is covered or began anew with nothing starting");
        // The two rules are decided by the same facts (`went_back` aside, which only the field is told of: a room that went back to a session keeps its animation
        // and its field at the foot), so the animation never stands over a field that sits at the foot of a Thread that began anew, or the other way round.
        for bits in 0..16u8 {
            let (plain_fresh, starting, covered, anew) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
            assert_eq!(room_is_alive(plain_fresh, starting, covered, anew), field_wants_middle(plain_fresh, starting, covered, anew, false), "{bits:04b}");
        }
    }

    #[test]
    fn a_state_is_told_in_a_line() {
        assert_eq!(describe(&State::Plain, "A"), "plain");
        assert_eq!(describe(&State::Loading { waiting: None }, "A"), "loading");
        // MENDED to the new fact (`errors_form`): words that no row says are one line that the agent stopped with an error, and they are the first line behind `Details`.
        // Mended again to the new fact: the title of the card names the agent.
        assert_eq!(describe(&State::Failed { words: "boom".into(), details: vec!["x".into()] }, "A"), "failed: A did not open this Thread: The agent stopped with an error [2 lines]");
        assert_eq!(describe(&State::Silent { only_resumed: true }, "Codex"), "silent: Codex does not show the earlier messages, but it remembers them");
        assert_eq!(capitalised("waiting for it"), "Waiting for it");
        assert_eq!(capitalised(""), "");
    }

    /// What the program said, the profile of another account that is ready (if any), the line that is told, and the one thing to do about it.
    type Case = (&'static str, Option<&'static str>, &'static str, Option<Action>);

    #[test]
    fn a_failure_is_told_in_one_plain_line_and_the_one_thing_to_do_about_it() {
        let now = 1_700_000_000;
        let again = Some(Action::TryAgain);
        let switch = |profile: &str| Some(Action::SwitchAccount { profile: profile.to_string() });
        let table: Vec<Case> = vec![
            // A limit says which it is, and when it lifts where the program said it: in the words of its own text, as a time.
            ("it failed: rate_limit_error: 5-hour limit reached \u{b7} resets in 2h", None, "Rate limit reached. Try again in 2h", again.clone()),
            ("it failed: rate_limit_error: 5-hour limit reached \u{b7} resets in 2h", Some("work"), "Rate limit reached. Try again in 2h", switch("work")),
            ("it failed: You exceeded your current quota (insufficient_quota). Try again in 45m.", Some("backup"), "Plan limit reached. Try again in 45m", switch("backup")),
            ("429 Too Many Requests: retry after 90", None, "Rate limit reached. Try again in 1m", again.clone()),
            // Where it did not say, a rate limit is for later and a plan limit is for the person's plan.
            ("rate_limit_error: 5-hour limit reached", None, "Rate limit reached. Try again later", again.clone()),
            ("RESOURCE_EXHAUSTED: fast requests limit reached", None, "Rate limit reached. Try again later", again.clone()),
            ("insufficient_quota", None, "Plan limit reached. Check your plan", again.clone()),
            // A model that is not to be had: the menu of models.
            ("it failed: not_found_error: model: claude-3-opus-20240229", Some("work"), "This model is not available", Some(Action::SwitchModel)),
            ("model_not_found: The model 'gpt-5-preview' does not exist or you do not have access to it", None, "This model is not available", Some(Action::SwitchModel)),
            ("Model not available: This model is not available on your plan", None, "This model is not available", Some(Action::SwitchModel)),
            // Signed out, or signing in that failed: the agent's own sign-in.
            ("claude is not signed in: start claude in a pane and use /login, or set the provider's key", None, "You are not signed in", Some(Action::SignIn)),
            ("authentication_error: invalid x-api-key", None, "You are not signed in", Some(Action::SignIn)),
            ("HTTP 401 Unauthorized", None, "You are not signed in", Some(Action::SignIn)),
            // SEEN on a real Droid 1.17.0 (2026-11-21): with nobody signed in, `session/new` was refused with -32000 and these words, over three paragraphs
            // (the code that follows `Your code:` is a one-time pairing code, written here as a placeholder). The Thread says one line, "You are not signed in", and its one thing to do is the sign-in.
            (
                "it failed: Authentication required: \n\nYour code: XXXX-XXXX\n\nClick the \"Login\" button to authenticate, or set a FACTORY_API_KEY environment variable.",
                None,
                "You are not signed in",
                Some(Action::SignIn),
            ),
            ("it failed: Authentication required", None, "You are not signed in", Some(Action::SignIn)),
            ("signing in failed: the browser was closed", None, "Signing in failed", Some(Action::SignIn)),
            // The connection was lost, or the service is busy: try again.
            ("Connection reset by peer (ECONNRESET) [request_id: req_019abcxyz99]", None, "The connection was lost", again.clone()),
            ("read ECONNRESET: connection reset by peer", None, "The connection was lost", again.clone()),
            ("fetch failed", None, "The connection was lost", again.clone()),
            ("HTTP 502 Bad Gateway: upstream server error", None, "The service is busy", again.clone()),
            ("overloaded_error: Overloaded", None, "The service is busy", again.clone()),
            // A session that another program holds, one that is gone, one that did not load.
            ("the session is in use (s-1)", None, "Another program has this Thread open", again.clone()),
            ("No conversation found with session ID: 5c2e", None, "The agent no longer has the earlier messages", again.clone()),
            ("ACP session load was cancelled", None, "The agent could not load the earlier messages", again.clone()),
            ("it refused", None, "The agent declined to answer", again.clone()),
            // Nothing that a person could use was said: the agent gave no reason (`Something went wrong` said nothing of who or what).
            ("", None, "The agent gave no reason", again.clone()),
            ("it failed:", None, "The agent gave no reason", again.clone()),
            // An error that carried no message is `it failed` in the engine, and the turn's line is `it failed: it failed`.
            ("it failed: it failed", None, "The agent gave no reason", again.clone()),
            ("It failed.", None, "The agent gave no reason", again.clone()),
            ("error", None, "The agent gave no reason", again.clone()),
            // The other way to nothing: words were said, and there is no sentence in them once the program's own prefix is off.
            ("Error:", None, "The agent gave no reason", again.clone()),
            ("it failed: Internal error ()", None, "The agent gave no reason", again.clone()),
            // MENDED to the new fact (`errors_form`): what no row of its table says is the one line that the agent stopped with an error, and what was
            // said is whole behind `more`. It was the first sentence of what was said, which was half of a raw sentence.
            ("it failed: Error: the session file is locked\n  at open (adapter.js:12:3)", None, "The agent stopped with an error", again.clone()),
            ("Disk full. Free some space and try again", None, "The agent stopped with an error", again.clone()),
            ("it failed: Internal error (the plugin store is read-only)", None, "The agent stopped with an error", again.clone()),
            // MENDED likewise: a body that says the prompt is too long for the model is that, in the window's words, and the way on is a new Thread.
            (
                "API Error: 400 {\"type\":\"error\",\"error\":{\"type\":\"invalid_request_error\",\"message\":\"prompt is too long: 215000 tokens > 200000 maximum\"}}",
                None,
                "The messages are too long for this model",
                Some(Action::NewThread),
            ),
        ];
        for (raw, profile, line, action) in table {
            let plain = plain_error_with(raw, profile, now);
            assert_eq!(plain.line, line, "the line for {raw:?}");
            assert_eq!(plain.action, action, "the action for {raw:?}");
            assert!(!plain.line.ends_with('.') && !plain.line.contains('\n'), "one line, with no full stop at its end: {:?}", plain.line);
        }
    }

    #[test]
    fn a_failure_with_no_message_says_that_the_agent_gave_no_reason_and_still_offers_try_again() {
        let plain = |raw: &str| plain_error_with(raw, None, 1_700_000_000);
        // Both ways to nothing say it: the words are the program's own word for "it failed", or there is no sentence left in them once the name of
        // a code and the program's own prefix are off (`errors_form`, `says_nothing`).
        for raw in ["", "it failed: it failed", "unknown error", "internal error", "Error:", "it failed: Internal error ()"] {
            let said = plain(raw);
            assert_eq!(said.line, "The agent gave no reason", "the line for {raw:?}");
            assert_eq!(said.action, Some(Action::TryAgain), "the one thing to do for {raw:?}");
        }
        // Nothing else on the line changed: what the program said is behind `more` as it was said, and a failure that said something is as before.
        assert_eq!(plain("").details, "");
        assert_eq!(plain("Error:").details, "Error:");
        // MENDED to the new fact: a sentence that no row says is no longer told by its first words, and the whole of it is behind `more`.
        assert_eq!(plain("Disk full. Free some space and try again").line, "The agent stopped with an error");
        assert_eq!(plain("Disk full. Free some space and try again").details, "Disk full. Free some space and try again");
        // The card of a Thread that did not open says it under its heading, with nothing behind `Details` to read.
        assert_eq!(
            describe(&State::Failed { words: String::new(), details: Vec::new() }, "Claude Code"),
            // Mended to the new fact: the title of the card names the agent.
            "failed: Claude Code did not open this Thread: The agent gave no reason [0 lines]"
        );
    }

    /// (B3) A provider that fills the gap of a missing message with a placeholder (`<none>`, `null`) says nothing, as much as one that says
    /// nothing at all: the line is that the agent gave no reason, and the placeholder is behind `more` as it was said.
    #[test]
    fn an_error_that_says_only_none_or_null_says_that_the_agent_gave_no_reason() {
        let plain = |raw: &str| plain_error_with(raw, None, 1_700_000_000);
        for raw in [
            "<none>",
            "it failed: <none>",
            "it failed: <None>",
            "it failed: (none)",
            "it failed: [none]",
            "none",
            "it failed: None.",
            "it failed: null",
            "it failed: (null)",
            "it failed: <null>",
            "it failed: undefined",
            "it failed: nil",
            "it failed: N/A",
            // The name of a code with a placeholder for its reason (`Failure::said`), and a prefix of the program's own.
            "it failed: Internal error (<none>)",
            "it failed: Internal error (null)",
            "it failed: Error: <none>",
            "it failed: error: null",
        ] {
            let said = plain(raw);
            assert_eq!(said.line, "The agent gave no reason", "the line for {raw:?}");
            assert_eq!(said.action, Some(Action::TryAgain), "the one thing to do for {raw:?}");
            assert!(!said.details.is_empty(), "what the program said stays behind `more` for {raw:?}");
        }
        // Words that only begin with the letters of one are no placeholder: they are a sentence that no row says (MENDED to the new fact: it was said as
        // its first words), and the whole of it is behind `more`.
        for raw in ["it failed: None of the files could be read", "it failed: Null pointer in the adapter", "it failed: Internal error (the plugin store is read-only)"] {
            let said = plain(raw);
            assert_eq!(said.line, "The agent stopped with an error", "{raw}");
            assert_eq!(said.details, clean_error_words(raw), "{raw}");
        }
    }

    #[test]
    fn what_the_program_said_is_kept_behind_the_line_and_not_a_word_of_it_is_lost() {
        let plain = |raw: &str| plain_error_with(raw, None, 1_700_000_000);
        // A line that is not the words themselves leaves them whole behind it, without the engine's `it failed:`.
        assert_eq!(plain("it failed: ECONNRESET: socket hang up").details, "ECONNRESET: socket hang up");
        assert_eq!(plain("it failed: Error: the session file is locked\n  at open (adapter.js:12:3)").details, "Error: the session file is locked\n  at open (adapter.js:12:3)");
        // MENDED to the new fact: what no row says is no longer the first words of what was said, so the whole of it is behind the line, and no sentence of the
        // program's own is "the line itself" (the engine's own sentences are the one exception, `errors_form::OWN`).
        assert_eq!(plain("Disk full").details, "Disk full");
        assert_eq!(plain("boom").details, "boom");
        assert_eq!(plain("The answer did not come after pi tried again").details, "", "the engine's own sentence says all of it");
        assert_eq!(plain("").details, "");
        // A text that runs on is one line all the same, and the whole is behind it.
        let long = format!("Unexpected failure while serializing the tool payload: {}", "alpha beta gamma delta ".repeat(15));
        let cut = plain(&long);
        assert_eq!(cut.line, "The agent stopped with an error");
        assert_eq!(cut.details, long.trim());
        // The request id the service gave stays where it can be found, for the button that copies it.
        let said = "Connection reset by peer (ECONNRESET) [request_id: req_019abcxyz99]";
        assert_eq!(extract_request_id(clean_error_words(said)).as_deref(), Some("req_019abcxyz99"));
        assert_eq!(plain(said).details, said);
    }

    #[test]
    fn the_tries_that_failed_are_counted_in_one_line() {
        assert_eq!(words::failed_times(1), "Failed once");
        assert_eq!(words::failed_times(2), "Failed 2 times");
        assert_eq!(words::failed_times(12), "Failed 12 times");
    }

    #[test]
    fn each_action_has_its_own_label_and_a_stopped_turn_says_why_it_stopped() {
        assert_eq!(Action::TryAgain.label(), "Try again");
        assert_eq!(Action::SwitchModel.label(), "Switch model");
        assert_eq!(Action::SwitchAccount { profile: "work".into() }.label(), "Switch account");
        assert_eq!(Action::SignIn.label(), "Sign in");
        // The line of a stopped turn: always "Stopped" or more, and the reason where the agent gave one. Mended to the new fact: the agent's `cancelled` is the answer to the person's own
        // Stop, and the line says so (`You stopped this`) where it said `Stopped` alone.
        assert_eq!(stopped_line_words(""), "Stopped");
        assert_eq!(stopped_line_words("cancelled"), "You stopped this");
        assert_eq!(stopped_line_words("stopped"), "Stopped");
        assert_eq!(stopped_line_words("stopped: out of output tokens"), "Stopped \u{b7} out of output tokens");
        // The words of a Stop that left a command running are kept whole (`fix192` t4): they are the one thing here that does not say `Stopped` alone or who stopped it.
        assert_eq!(stopped_line_words(crate::chat::STOPPED_MAY_RUN), "Stopped, may still be running");
        assert_eq!(stopped_line_words("  Stopped, may still be running \n"), "Stopped, may still be running");
    }

    #[test]
    fn loading_words_shows_grouped_progress_while_session_replay_arrives() {
        assert_eq!(loading_words(None, 0, None), "Loading Thread");
        assert_eq!(loading_words(None, 0, Some(1_000)), "Loading Thread");
        assert_eq!(loading_words(None, 240, None), "Loading 240");
        assert_eq!(loading_words(None, 240, Some(1_000)), "Loading 240 of 1,000");
        assert_eq!(loading_words(None, 1_250, Some(10_000)), "Loading 1,250 of 10,000");
        assert_eq!(
            loading_words(Some("waiting for the program"), 240, Some(1_000)),
            "Another program has this conversation open. The agent lets only one write to it.",
            "the held session is what is waited for, not the count",
        );

        let mut replaying = log(vec![
            hello(false, Some("sess-1000")),
            Event::Loading { total: 1_000 },
            Event::User { text: "first".into(), queued: false, files: Vec::new() },
            Event::Said { text: "answer".into(), fresh: true },
        ]);
        assert_eq!(loading_counts(&replaying), (2, Some(1_000)));
        replaying.apply(hello(true, Some("sess-1000")));
        assert_eq!(loading_counts(&replaying), (2, None));
    }

    #[test]
    fn a_thread_that_wakes_counts_none_of_its_rows_as_loaded_because_they_were_there_before() {
        // The wake drops the replay of the session it loads, so the rows are in the window already: a count of them was no progress of anything and said `Loading 4` over the list that
        // had been drawn a moment before.
        let mut waking = log(vec![
            hello(true, Some("sess-1")),
            Event::User { text: "first".into(), queued: false, files: Vec::new() },
            Event::Said { text: "answer".into(), fresh: true },
            Event::Asleep { on: true },
            Event::Asleep { on: false },
            hello(false, Some("sess-1")),
        ]);
        assert!(waking.waking && !waking.ready);
        assert_eq!(loading_counts(&waking), (0, None));
        // MENDED where a Thread that wakes keeps its messages on screen (`wakes_over_its_rows`): the card of the load is no more over them, so this said `loading` and says `plain`; the
        // pill over the field says that the agent is on its way. The counts of what is loaded stand as they were.
        assert_eq!(describe(&state_of(&waking, None, false), "Claude Code"), "plain");
        waking.apply(Event::Loading { total: 50 });
        assert_eq!(loading_counts(&waking), (0, None), "the total of the replay that is dropped is no count either");
        // Up again, a Thread says what it holds, as it does for every Thread that is not waking.
        waking.apply(hello(true, Some("sess-1")));
        assert!(!waking.waking);
        assert_eq!(loading_counts(&waking), (2, None));
    }

    #[test]
    fn a_thread_that_wakes_keeps_its_messages_and_one_that_has_said_nothing_waits_on_the_card() {
        let slept = |rows: Vec<Event>| {
            let mut told = vec![hello(true, Some("sess-1"))];
            told.extend(rows);
            told.extend([Event::Asleep { on: true }, Event::Asleep { on: false }, hello(false, Some("sess-1"))]);
            log(told)
        };
        let with_rows = slept(vec![Event::User { text: "first".into(), queued: false, files: Vec::new() }, Event::Said { text: "answer".into(), fresh: true }]);
        assert!(wakes_over_its_rows(&with_rows));
        assert_eq!(state_of(&with_rows, None, false), State::Plain, "its messages stay on screen while the agent comes up");
        let nothing = slept(vec![note("a quiet word", false)]);
        assert!(!wakes_over_its_rows(&nothing), "notes are no messages");
        assert_eq!(state_of(&nothing, None, false), State::Loading { waiting: None }, "with nothing to keep the card is the room");
        // The same Thread when the wake is over: up, or ended before it was.
        let mut up = slept(vec![Event::User { text: "first".into(), queued: false, files: Vec::new() }]);
        up.apply(hello(true, Some("sess-1")));
        assert!(!wakes_over_its_rows(&up) && state_of(&up, None, false) == State::Plain);
        let mut failed = slept(vec![Event::User { text: "first".into(), queued: false, files: Vec::new() }]);
        failed.apply(Event::Over);
        assert!(!wakes_over_its_rows(&failed));
        assert!(matches!(state_of(&failed, None, false), State::Failed { .. }), "a wake that did not come up has the card of a Thread that did not open");
    }

    #[test]
    fn loading_words_says_a_held_session_in_one_sentence_and_does_not_put_the_engines_words_in_another() {
        let sentence = "Another program has this conversation open. The agent lets only one write to it.";
        assert_eq!(held_words("", None), sentence);
        // What the engine says is only what tells that the session is held, in the words of the program that has it (today's, an older
        // one's, or a bare prefix): the sentence is the window's own and has no brackets, no ellipsis and nothing in front of it.
        for engine in [
            "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}",
            "waiting for the program that has this session open to let go of it (it can take a minute)...",
            "waiting for the program",
        ] {
            for (loaded, total) in [(0, None), (240, Some(1_000))] {
                let said = loading_words(Some(engine), loaded, total);
                assert_eq!(said, sentence, "for {engine:?}");
                assert!(!said.contains(['(', ')', '\u{2026}']) && !said.contains("..."), "{said}");
            }
        }
        // A blank is nothing that is waited for: the count is what is said, or the plain wait.
        assert_eq!(loading_words(Some("  "), 0, None), "Loading Thread");
        assert_eq!(loading_words(Some(""), 240, None), "Loading 240");
        // A script reads the state in a line, and it names the agent and the tab when known.
        let held = log(vec![hello(false, Some("old-1")), note("waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}", false)]);
        assert_eq!(
            describe(&state_of(&held, None, false), "Codex"),
            "loading: Another program has this conversation open. Codex lets only one write to it."
        );
        assert_eq!(
            describe(&state_of(&held, None, false), "omp"),
            "loading: Another program has this conversation open. omp lets only one write to it."
        );
        assert_eq!(
            describe_with(&state_of(&held, None, false), "Codex", Some("codex \u{b7} 2")),
            "loading: This conversation is open in codex \u{b7} 2. Codex lets only one write to it."
        );
        let held_failed = State::Failed {
            words: "no session: Internal error (Conversation already has an active writer)".into(),
            details: vec!["x".into()],
        };
        assert_eq!(
            describe(&held_failed, "Codex"),
            // Mended to the new fact: the title of the card names the agent.
            "failed: Codex did not open this Thread: Another program has this conversation open. Codex lets only one write to it. [2 lines]"
        );
        assert_eq!(
            describe_with(&held_failed, "Codex", Some("Tab 1")),
            // Mended to the new fact: the title of the card names the agent.
            "failed: Codex did not open this Thread: This conversation is open in Tab 1. Codex lets only one write to it. [2 lines]"
        );
    }

    #[test]
    fn the_skeleton_is_in_the_wait_for_a_session_and_in_no_other_state() {
        // Asked for, and not up yet, with rows arriving or not: the skeleton stands until the list is drawn.
        let asked = log(vec![hello(false, Some("old-1"))]);
        assert!(has_skeleton(&state_of(&asked, None, false)));
        let replaying = log(vec![hello(false, Some("old-1")), Event::Loading { total: 20 }, said("first"), note("starting\u{2026}", false)]);
        assert!(has_skeleton(&state_of(&replaying, None, false)));
        // Up: the list is drawn, and the skeleton is not.
        let up = log(vec![hello(false, Some("old-1")), said("first"), hello(true, Some("old-1"))]);
        assert_eq!(state_of(&up, None, false), State::Plain);
        assert!(!has_skeleton(&state_of(&up, None, false)));
        // A failure keeps its words and its way out, and nothing in it moves.
        let failed = state_of(&log(vec![hello(false, Some("old-1")), note("the agent ended (exit code 1)", true), Event::Over]), None, false);
        assert!(matches!(failed, State::Failed { .. }));
        assert!(!has_skeleton(&failed));
        for other in [State::Plain, State::Anew, State::Silent { only_resumed: false }, State::Silent { only_resumed: true }] {
            assert!(!has_skeleton(&other), "{other:?}");
        }
    }

    fn said(text: &str) -> Event {
        Event::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_band_never_leaves_the_bar_is_lit_by_parts_of_one_and_only_goes_towards_the_end() {
        let mut last_middle: Option<f32> = None;
        let mut seen = 0;
        for step in 0..=200 {
            let phase = step as f32 / 200.0;
            let ramps = band(phase);
            for ramp in ramps.into_iter().flatten() {
                assert!(0.0 <= ramp.from && ramp.from < ramp.to && ramp.to <= 1.0, "{phase}: {ramp:?} is not on the bar");
                assert!((0.0..=1.0).contains(&ramp.lit_from) && (0.0..=1.0).contains(&ramp.lit_to), "{phase}: {ramp:?}");
            }
            if let [Some(up), Some(down)] = ramps {
                // The two halves meet at the middle of the band, where it is lit all the way, and the middle only goes right.
                assert!(near(up.to, down.from) && near(up.lit_to, 1.0) && near(down.lit_from, 1.0), "{phase}: {up:?} {down:?}");
                assert!(last_middle.is_none_or(|last| up.to >= last), "{phase}: the band went back");
                last_middle = Some(up.to);
                seen += 1;
            }
        }
        assert!(seen > 50, "the band is whole on the bar for most of the sweep, and it was for {seen} of 201 phases");
    }

    #[test]
    fn held_failure_offers_continue_in_a_copy_and_waiting_for_holder_is_detected() {
        let waiting = log(vec![
            hello(false, Some("sess-9")),
            note("waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}", false),
        ]);
        assert!(waiting_for_holder(&waiting));
        assert!(!waiting_for_holder(&log(vec![hello(false, Some("sess-9"))])));

        for phrase in crate::held_session_phrases!() {
            assert!(is_held_failure(&format!("no session: Internal error ({phrase})")), "{phrase}");
        }
        assert!(!is_held_failure("no session: Internal error (the session file is locked)"));
        assert!(!is_held_failure("no session: Internal error (session not found)"));

        assert_eq!(
            state_buttons_of(DeadEnd::DidNotOpen, "Codex", false, false, true, true),
            vec![DeadEndButton::TryAgain, DeadEndButton::ContinueInCopy, DeadEndButton::OpenInTerminal]
        );
        assert_eq!(
            state_buttons_of(DeadEnd::DidNotOpen, "Codex", false, false, false, true),
            vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal]
        );
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod failed_load_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod said_plain_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dead_ends_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dsh_dead_end_tests;
#[cfg(test)]
mod grok_sign_in_tests;
#[cfg(test)]
mod reach_door_tests;
#[cfg(all(test, feature = "offscreen"))]
mod carry_tests;
#[cfg(all(test, feature = "offscreen"))]
mod install_terminal_tests;
#[cfg(test)]
mod last_two_tests;
#[cfg(all(test, feature = "offscreen"))]
mod start_matrix_tests;
#[cfg(all(test, feature = "offscreen"))]
mod start_timeout_tests;
#[cfg(all(test, feature = "offscreen"))]
mod cold_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod skeleton_beat_tests;
#[cfg(test)]
mod switch_account_here_tests;
#[cfg(test)]
mod provider_said_tests;
#[cfg(test)]
mod restart_cards_tests;
#[cfg(test)]
mod node_words_tests;
#[cfg(all(test, feature = "offscreen"))]
mod node_words_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod primary_pill_tests;
// The first way of the card of a Thread that did not open rests as the bright pill that it is, and not as a fifth of it (his A1103).
#[cfg(all(test, feature = "offscreen"))]
mod failure_card_rest_tests;
// What a Thread says while the conversation of its screen is looked for, and why it began anew when the agent did not say which it was (his A1135b).
#[cfg(all(test, feature = "offscreen"))]
mod finding_tests;
// What a Thread that began anew says of the reason that the switch found (his A1137e).
#[cfg(all(test, feature = "offscreen"))]
mod anew_why_tests;
// What a Thread says when the adapter of its agent could not be put on the computer for a cause that `npx` would meet again (`adapters::Reason`).
#[cfg(test)]
mod adapter_words_tests;
#[cfg(all(test, feature = "offscreen"))]
mod adapter_words_window_tests;
// The way to the agent's own screen from a Thread that did not start, on a computer that has the agent and no Node.js (his A1223d).
#[cfg(test)]
mod screen_way_tests;
// The Thread of Codex on a computer with no Node.js says that Node.js was not found, and the tab has its way out (row 5 of the same).
#[cfg(all(test, feature = "offscreen"))]
mod codex_node_window_tests;
// The bad days of every card, worded alike: the agent named in a sign-in, the install first for a program that is not there, a version of the protocol said as older or newer.
#[cfg(all(test, feature = "offscreen"))]
mod bad_days_tests;
// A Thread whose start could not happen says why: the folder it was asked to start in is gone, or its pane could not be started.
#[cfg(all(test, feature = "offscreen"))]
mod not_started_window_tests;
// The page of Node.js as the way on of a Thread whose Node.js is missing where Homebrew is not: on its card and on its band, and for a Thread of this computer alone.
#[cfg(all(test, feature = "offscreen"))]
mod node_page_tests;
