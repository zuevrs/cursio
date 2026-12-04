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

use crate::chat::{ChatLog, Item};
use crate::design::{self, Surface as _, Tone};
use crate::probe::{forget_named, named};
use crate::sessions::{self, Product};
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
};

mod adapter_words;
mod details_trigger;
pub(crate) use details_trigger::{CHEVRON as DETAILS_CHEVRON, details_trigger};
mod ended;
pub use ended::{
    DeadEnd, DeadEndButton, Ended, NotBroughtBack, Why, action_here, plain_here, ended_from_log, ended_reason, end_thread, install_line_of, install_note_of, install_probe_of, install_words_of,
    dead_end_buttons, is_ended_item, is_ended_note, keep_last_two, node_is_missing, not_brought_back_events, not_installed_reason, screen_program_missing, who_of_command,
    NOT_RESUMED_BUSY, NOT_RESUMED_RECONNECTING, NOT_RESUMED_UNKNOWN,
};
use crate::design::{Form, Shaped};
#[cfg(test)]
pub use ended::{ended_details_in, state_buttons_of};
mod errors_form;
pub use errors_form::request_id_of as extract_request_id;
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
/// How many lines of what the program printed the fold of a failure holds.
const MOST_DETAILS: usize = 8;
/// How long a line of it is, in characters.
const DETAIL_LINE: usize = 200;
/// The words a window is told while a session is waited for, by which they are known.
const WAITING: &str = "waiting for the program";

/// Every word that the error rows, the card of a Thread that did not open and the wait for a held session say, in one place: the sweep of the
/// window's vocabulary edits this section and nothing round it. A line says what happened, in sentence case and with no full stop at its
/// end; a button says what to do about it. A line is in the words of the person and not of the program: the program's own words are one
/// press away (`more` on a row, `Details` on the card). This is the one pattern of an error anywhere in the window, chosen because what
/// happened is what a person reads first and what to do is a button they can press: the words test fails an error that opens with a
/// code, or with `Could not` or `Couldn't` (`The files did not load`, `Cursor did not start`: the thing is the subject).
pub(crate) mod words {
    use super::LimitKind;

    // What happened.
    // Each of these is the English key of a text of the table of a language, and is asked for where it is said: `tr!(words::TRY_AGAIN)`.
    pub const RATE_LIMIT: &str = tr_const!("Rate limit reached");
    pub const PLAN_LIMIT: &str = tr_const!("Plan limit reached");
    pub const CHECK_PLAN: &str = tr_const!("Check your plan");
    pub const TRY_AGAIN_LATER: &str = tr_const!("Try again later");
    pub const MODEL_NOT_AVAILABLE: &str = tr_const!("This model is not available");
    pub const NO_BALANCE: &str = tr_const!("The model's provider has no balance left");
    pub const NOT_SIGNED_IN: &str = tr_const!("You are not signed in");
    pub const SIGN_IN_FAILED: &str = tr_const!("Signing in failed");
    pub const CONNECTION_LOST: &str = tr_const!("The connection was lost");
    pub const SERVICE_BUSY: &str = tr_const!("The service is busy");
    pub const IN_USE: &str = tr_const!("Another program has this Thread open");
    // Both are said of the messages of the agent's own Thread, in the window's words for them (a person reads Thread and messages; "session" is the program's
    // word). The card names the agent in the place of "The agent" (`reason_line`), which a table's words for them must therefore begin with, as the English does.
    pub const SESSION_GONE: &str = tr_const!("The agent no longer has the earlier messages");
    pub const NOT_LOADED: &str = tr_const!("The agent could not load the earlier messages");
    pub const REFUSED: &str = tr_const!("The agent declined to answer");
    // The agent's error had no message, or no sentence in it (`errors_form`, `says_nothing`): the line says that the agent gave none.
    pub const NO_REASON: &str = tr_const!("The agent gave no reason");

    // What can be done.
    pub const TRY_AGAIN: &str = tr_const!("Try again");
    /// The button on the last `Stopped` line, beside `Try again`: the agent goes on from where it stopped (`continue_where::press_words`).
    pub const CONTINUE: &str = tr_const!("Continue");
    pub const SWITCH_MODEL: &str = tr_const!("Switch model");
    pub const SWITCH_ACCOUNT: &str = tr_const!("Switch account");
    pub const SIGN_IN: &str = tr_const!("Sign in");
    pub const COPY_REQUEST_ID: &str = tr_const!("Copy request ID");
    pub const MORE: &str = tr_const!("more");
    pub const LESS: &str = tr_const!("less");

    // A session that another program has open: what the room says while it is waited for, or when it failed for that reason.
    // words-allow: The owner's held-session sentence (2026-10-20d) names the agent's conversation on disk, shared across apps
    pub(super) const HELD_OPEN_IN: &str = tr_const!("This conversation is open in"); pub(super) const HELD_ANOTHER: &str = tr_const!("Another program has this conversation open");

    // The agent was given up on for taking too long to start (`is_start_timeout`, build240, his A710): "The agent" is the agent's name where the line is drawn.
    pub const DID_NOT_START: &str = tr_const!("The agent did not start in time");

    // A Thread that did not open: what the card says, and its buttons.
    pub const DID_NOT_OPEN: &str = tr_const!("This Thread did not open");
    pub const CONTINUE_IN_COPY: &str = tr_const!("Continue in a copy");
    pub const OPEN_IN_TERMINAL: &str = tr_const!("Open in Terminal");
    /// The button that goes to the Agents page of Settings from a start that went wrong for want of the right program (b2232).
    pub const OPEN_AGENTS: &str = tr_const!("Open Agents");
    pub const CONTINUE_FROM_SUMMARY: &str = tr_const!("Continue from a summary");
    pub const DETAILS: &str = tr_const!("Details");

    // A resume of a Claude session that has been quiet for an hour (`cold.rs`, b1425): one clause, in the tip of its row in the Sessions panel and under the
    // words of the wait while the Thread loads.
    pub const COLD_RESUME: &str = tr_const!("Resuming reads the whole session again");

    /// The line of a limit: which one it is, and when it lifts where the program said (`wait` is how long: `2h`, `45m`). Where it did
    /// not say, a rate limit lifts soon enough to try again later, and a plan limit is for the person's plan to settle. It is two whole sentences
    /// joined by a full stop, each with its own words in a table.
    pub fn limit(kind: LimitKind, wait: Option<&str>) -> String {
        let head = match kind {
            LimitKind::Rate => tr!(RATE_LIMIT),
            LimitKind::Plan => tr!(PLAN_LIMIT),
        };
        let then = match (wait, kind) {
            (Some(wait), _) => tr_f!("Try again in {wait}", wait = wait),
            (None, LimitKind::Plan) => tr!(CHECK_PLAN).to_string(),
            (None, LimitKind::Rate) => tr!(TRY_AGAIN_LATER).to_string(),
        };
        format!("{head}. {then}")
    }

    /// The one quiet line under the message of a person whose turn the agent ended with nothing said: no words, no thought, no call, no plan
    /// (`fix193`, b820). The name is the agent's, as its card names it (`ChatLog::author_of`), and never the model's; a turn of no known
    /// agent says `The agent`.
    pub fn ended_empty(who: &str) -> String {
        let who = who.trim();
        tr_f!("{} ended the turn without saying anything.", if who.is_empty() { tr!("The agent") } else { who })
    }

    /// The one line that stands for the tries that failed before the one that goes on under it (see `chat::Fold`): the newest error is
    /// not in it, it has its own line below.
    pub fn failed_times(times: usize) -> String {
        // Once has its own words; the rest is a counted noun with `{n}` in both forms, because a form that lacks the hole cannot
        // carry the number, and the one-form of a language like Russian is also 21 and 101.
        if times == 1 {
            return tr!("Failed once").to_string();
        }
        tr_n!(times, "Failed {n} time", "Failed {n} times")
    }
}

/// What the conversation is in, as far as going back to a session goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing to say: the conversation as it is, or the greeting of a new one.
    Plain,
    /// The agent is being asked for the session; what it waits for, when it says (the program that has it open).
    Loading { waiting: Option<String> },
    /// The agent could not go back to it: what went wrong, in words, and what the program printed besides.
    Failed { words: String, details: Vec<String> },
    /// The agent went back to it and does not show what was said in it. `only_resumed`: it can only go on from a session, never
    /// tell what was said (it takes `session/resume` and not `session/load`).
    Silent { only_resumed: bool },
    /// A conversation that was to go back to a session and began a new one, because the id of the old one was not known: nothing
    /// is covered, and one quiet line says why it is empty.
    Anew,
    /// The program behind the conversation ended: what was said stays, read-only, and a band in the place of the field says how it
    /// ended (see `ended`). Nothing is covered.
    Ended(Ended),
}

/// Whether anything of the conversation itself is there: a note is not.
fn said_nothing(log: &ChatLog) -> bool {
    log.items.iter().all(|item| matches!(item, Item::Note { .. }))
}

/// Whether nothing was said in the conversation and nothing went wrong in it: it has no item, or only what the start puts there by itself
/// (`by_the_start`): quiet notes (`bad` is false) and the notices of an extension of omp. A plain start puts such rows into the log with no
/// word from the person (an omp that fell back from its RPC to ACP, an MCP server that could not start, a status that an extension
/// sets); they say how the start went and end nothing. A note that says something failed or a press was refused (`bad`) is something that
/// happened in the room, and ends it.
fn untouched(log: &ChatLog) -> bool {
    log.items.iter().all(by_the_start)
}

/// A row that the start of a conversation puts into the log by itself, with no word from the person and none from the agent.
fn by_the_start(item: &Item) -> bool {
    match item {
        Item::Note { bad, .. } => !bad,
        Item::Thought(text) => is_notice(text),
        _ => false,
    }
}

/// A thought that is a notice of omp and not the agent's thinking. An extension of omp that notifies, sets a status or sets a widget sends
/// `extension_ui_request`, the bridge words it as a thought of one bracketed line (`omp_rpc::translate_event_to_acp`: `\n[words]\n`, the
/// engine tells it as `Event::Thought` outside a turn as well) and the log keeps it as a thought row. A thought that is wholly in brackets
/// and comes before any word of the person (see `untouched`) can only be one: the agent has been asked nothing to think about.
fn is_notice(text: &str) -> bool {
    text.trim().strip_prefix('[').and_then(|rest| rest.strip_suffix(']')).is_some_and(|inner| !inner.trim().is_empty())
}

/// Whether the agent is starting and nothing was said in the Thread: it is not up, not over and asks for nothing, and the log has no row but
/// what the start puts there by itself (`untouched`). The field stands in the middle through such a start, whatever the start says of itself
/// (`field_wants_middle`).
pub fn starts_quietly(log: &ChatLog) -> bool {
    !log.ready && !log.over && log.asked().is_none() && untouched(log)
}

/// Whether the room asks for the field to stand in the middle of the pane: the empty room that is the plain one (`plain_fresh`), or the start of
/// a Thread in which nothing was said (`starting`: `starts_quietly`) that no state covers (`covered`). A Thread that began anew (`anew`) is
/// not new: it is the room that it always had, with the field at the foot, and it has it there from its first frame, so that the field is not
/// in the middle while the agent starts and down at the foot once it is up. Nor is a Thread that was asked to go back to a session and is in it
/// still (`went_back`, `States::went_back`): the wait for the session had its field at the foot, and a session that loads with nothing in it (the
/// plain room) is held there until the Thread has rows, and does not send it up to the middle for nothing (`b51`). The field of a Thread in which
/// nothing was said stays where it first stood.
pub fn field_wants_middle(plain_fresh: bool, starting: bool, covered: bool, anew: bool, went_back: bool) -> bool {
    (plain_fresh && !went_back) || (starting && !covered && !anew)
}

/// Whether a Thread is at the start of its first room: its agent is on its way and takes words meanwhile (`takes_words_while_starting`: not up, not
/// over, not asking to be signed in, and an agent at all) and nothing was said in it (`starts_quietly`). It is the start that `room_is_alive` speaks of.
pub fn starts_empty(log: &ChatLog) -> bool {
    takes_words_while_starting(log) && starts_quietly(log)
}

/// Whether the room of a Thread has its animation: the field of glyphs behind it. The plain empty room has it
/// (`plain_fresh`), and so does the start of a Thread in which nothing was said (`starting`: `starts_empty`) that no state covers (`covered`) and
/// that did not begin anew (`anew`: that room has its field at the foot and no animation of this kind, whether the agent is up or not). Until this
/// the room of a start was bare for as long as the agent took to come up (dsh needs 5 to 10 s) and the animation came with everything else; now
/// it is there from the first frame, and what the agent's coming up adds is only the footer's words (nothing hangs under the field of an empty Thread: fix394).
pub fn room_is_alive(plain_fresh: bool, starting: bool, covered: bool, anew: bool) -> bool {
    plain_fresh || (starting && !covered && !anew)
}

/// Whether the pill on the top edge of the field says `Starting NAME...` in a Thread that has no row yet and whose agent is not up (b50).
/// Where the field stands in the middle (`wants_middle`) the empty room says it, in the same words, and where a state covers the room
/// (`covered`: the session is asked for, the program could not start) that state says what is going on. Where neither does, the Thread says
/// nothing at all until the agent is up: it is the Thread that began anew, whose field is at the foot from its first frame
/// (`field_wants_middle`) and whose room draws no line. The pill is the line that every other start has once it has a row.
pub fn pill_says_start(covered: bool, wants_middle: bool) -> bool {
    !covered && !wants_middle
}

/// Whether the field takes words now though the agent is not up (build81, `b2`): its agent is on its way. The Thread is not over, the agent does
/// not ask to be signed in first (that card is the person's own to answer, `login`), and it is a Thread that has an agent at all (`agentless`
/// is the room that offers the list of agents). What is said then waits in the window and goes the frame the agent is up (`held`); a person is
/// never refused for the time the agent takes to start, and the field's grey words are the ordinary ones.
pub fn takes_words_while_starting(log: &ChatLog) -> bool {
    log.is_starting()
}

/// Whether the Thread was asked to go back to a session and could not come up: its program is over and it was never ready (a Thread that was
/// up and then ended is another thing, which `ended` says). The card in the room is what says it (`State::Failed`), and what the pane round
/// the card leaves to the card: the red note of the head, the band over the field, and the refusal of a press that would end the pane.
pub fn did_not_open(log: &ChatLog) -> bool {
    !log.ready && log.session.is_some() && !log.login && log.over
}

/// Whether the Thread is waiting for another program to let go of the session it was asked for (`State::Loading { waiting: Some(_) }`).
/// Like `did_not_open`, a press on `Try again` or `Continue in a copy` while waiting replaces the pane's own `cursio acp` in place.
pub fn waiting_for_holder(log: &ChatLog) -> bool {
    matches!(state_of(log, None, false), State::Loading { waiting: Some(waiting) } if !waiting.trim().is_empty())
}

/// Whether the failure words of a Thread that did not open say that another program holds the session.
pub fn is_held_failure(words: &str) -> bool {
    is_in_use(&clean_error_words(words).to_ascii_lowercase())
}

/// What the conversation is in. `content` is whether the session is known to have something in it, where that could be found out
/// (its file, on this computer): without it, an agent that told nothing of a session may have had nothing to tell. `anew` is
/// whether the pane was switched to a conversation that begins anew, for want of a session to go back to.
pub fn state_of(log: &ChatLog, content: Option<bool>, anew: bool) -> State {
    // Asked for a session, and not up yet: the first thing the program says carries the session that was asked for, and a new
    // session is not known until the agent has begun it.
    if did_not_open(log) {
        let (words, details) = failure_of(log);
        return State::Failed { words, details };
    }
    if !log.ready && log.session.is_some() && !log.login {
        // The rows of a preview (`ChatLog::preview`) come before the notes of the start: the wait for a program that holds the session is
        // what is said among the rows that the program told.
        let waiting = log
            .items
            .iter()
            .skip(log.preview_rows())
            .take_while(|item| matches!(item, Item::Note { .. }))
            .filter_map(|item| match item {
                Item::Note { text, bad: false } if text.contains(WAITING) => Some(text.clone()),
                _ => None,
            })
            .last();
        // A preview is the room: the card that says the session loads is for a Thread that has nothing to show yet. A session that another
        // program holds is the one thing that still covers it, for the wait is then of that program's, and says whose.
        if waiting.is_some() || !log.previewing() {
            return State::Loading { waiting };
        }
    }
    if let Some((loaded, told)) = log.resumed
        && log.ready
        && !log.over
        && said_nothing(log)
    {
        // An agent that only goes on from a session shows nothing of it, whatever it had; one that loads it and tells nothing is
        // taken at its word where the session had nothing in it.
        if !loaded || (told == 0 && content == Some(true)) {
            return State::Silent { only_resumed: !loaded };
        }
    }
    if anew && log.ready && !log.over && untouched(log) {
        return State::Anew;
    }
    State::Plain
}

/// Whether the room waits for the lookup into the files of the agent (`States::find_out`) to say which room it is: the agent went back to the
/// session, loaded it and told nothing (`state_of` gives `Silent` for that where the session has something in it, and the plain room where it
/// has not), and nothing was said in the Thread since. Said by the log alone; the lookup being out is what `States` adds (b207).
pub fn awaits_the_look(log: &ChatLog) -> bool {
    log.ready && !log.over && log.resumed == Some((true, 0)) && said_nothing(log)
}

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

/// What went wrong, in words, and the lines the program printed with it: the last failure that was told, and the quiet note that
/// follows it (the program tells both, one after the other, when it could not come up).
fn failure_of(log: &ChatLog) -> (String, Vec<String>) {
    // What the window said since, of a press that it could not carry out, is not what went wrong.
    let Some(at) = log.items.iter().rposition(|item| matches!(item, Item::Note { bad: true, text } if !is_refusal(text))) else {
        return ("it stopped before it was up".to_string(), Vec::new());
    };
    let words = match &log.items[at] {
        Item::Note { text, .. } => failure_words(text, log.session.as_deref()),
        _ => String::new(),
    };
    let details = match log.items.get(at + 1) {
        Some(Item::Note { text, bad: false }) if !is_refusal(text) => text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !is_noise(line))
            .take(MOST_DETAILS)
            .map(|line| crate::graphemes::head(line, DETAIL_LINE).to_string())
            .collect(),
        _ => Vec::new(),
    };
    (words, details)
}

/// What a failure says, as a person reads it: without the program's own prefix, and without the id of the session, which what
/// is drawn is about already. `Internal error (the reason)` is the name of a code and then the reason: the reason is what is said. So is
/// each of the five names that JSON-RPC gives its codes, in the two shapes that the agents use (`Invalid params (the reason)`, which is
/// what the message and its details make, and `Invalid params: the reason`, which an agent writes as its message): the real words of the
/// six agents that were asked for a session that is not there are in `failed_load_tests`.
pub fn failure_words(raw: &str, session: Option<&str>) -> String {
    let text = raw.trim();
    let text = text.strip_prefix("no session: ").unwrap_or(text);
    let text = without_code_name(text);
    let mut text = text.trim().to_string();
    if let Some(id) = session.filter(|id| !id.is_empty()) {
        // The id in quotes, wherever it stands (`Session "ID" not found`, Cursor Agent's words): what is drawn is about that session already.
        for quoted in [format!("\"{id}\""), format!("'{id}'"), format!("`{id}`")] {
            text = text.replace(&format!(" {quoted}"), "").replace(&quoted, "").trim().to_string();
        }
        for tail in [format!(": {id}"), format!(" ({id})"), format!(" {id}")] {
            if let Some(shorter) = text.strip_suffix(&tail) {
                text = shorter.trim_end().to_string();
            }
        }
    }
    text
}

/// The names that JSON-RPC gives its own codes (`-32700` to `-32603`): an agent puts one in front of what happened, and it says nothing to a person.
const CODE_NAMES: [&str; 5] = ["Parse error", "Invalid request", "Method not found", "Invalid params", "Internal error"];

/// `text` without the name of a code at its front, in either shape: `Name (the reason)` and `Name: the reason`. A name that stands alone (or with
/// nothing after the colon) is all that was said, and stays.
fn without_code_name(text: &str) -> &str {
    for name in CODE_NAMES {
        let Some(head) = text.get(..name.len()).filter(|head| head.eq_ignore_ascii_case(name)) else { continue };
        let rest = &text[head.len()..];
        if let Some(reason) = rest.strip_prefix(" (").and_then(|inner| inner.strip_suffix(')')) {
            return reason.trim();
        }
        if let Some(reason) = rest.strip_prefix(':').map(str::trim).filter(|reason| !reason.is_empty()) {
            return reason;
        }
    }
    text
}

/// Whether a line that the program printed with its failure is noise that no person can use, and does not stand behind `Details`: the end of
/// a dump that was printed in the middle (`}`, `} {`, `},`: a line of nothing but brackets), a line of an adapter's own debug log (`[session/create]
/// sessionId=... durationMs=12`), and the first fields of an error object that was dumped as it came (`code: -32602,`, `data: {`). What is left
/// of such a dump (`message: 'Invalid params',`) is the program's own words, and stays.
fn is_noise(line: &str) -> bool {
    let line = line.trim();
    let only_brackets = line.chars().all(|ch| ch.is_whitespace() || matches!(ch, '{' | '}' | '[' | ']' | '(' | ')' | ',' | ';'));
    let code = line.strip_prefix("code:").is_some_and(|rest| rest.trim_start().starts_with("-32"));
    let data = line.strip_prefix("data:").is_some_and(|rest| rest.trim_start().starts_with('{'));
    only_brackets || code || data || line.starts_with("[session/")
}

/// What the window says under the buttons of the card of a Thread that did not open when Enter was pressed with something written in the
/// field: the field takes typing (as the field of a Thread that is still coming does), and the press would go nowhere and say nothing.
pub const NOT_SENT_NOT_OPEN: &str = tr_const!("The Thread is not open: use Try again above.");

/// Whether a note is what the window said of a press that it could not carry out (`Terminal::resume_refusal`, `NOT_SENT_NOT_OPEN`), and not
/// what the program said. The note is the words of the table where whoever made it asked for them (`tr!`) and the English text that is their key
/// where it did not, so both are known by it.
pub(crate) fn is_refusal(text: &str) -> bool {
    [NOT_RESUMED_BUSY, NOT_RESUMED_RECONNECTING, NOT_RESUMED_UNKNOWN, NOT_SENT_NOT_OPEN].into_iter().any(|key| text == key || text == tr!(key))
}

/// The last press that the window could not carry out, in its words: what is said under the buttons of the card, where the press was.
fn refusal_of(log: &ChatLog) -> Option<String> {
    log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } if is_refusal(text) => Some(text.clone()),
        _ => None,
    })
}

/// What marks a line as one that carries a path of the person's own folders or of an agent's own sessions (his A1103): the home folder, the two folders that homes live in,
/// and the file that an agent keeps a session in.
const PATH_MARKS: [&str; 4] = ["~/", "/Users/", "/home/", ".jsonl"];

/// Whether a line carries a path (`PATH_MARKS`). A path is what a person meets first behind `Details` and can do nothing with, and the lines of words beside it say the same.
fn carries_a_path(line: &str) -> bool {
    PATH_MARKS.iter().any(|mark| line.contains(mark))
}

/// What the card of a Thread that did not open lists behind `Details`: what the program said as it said it, where the line leaves some of it
/// out, and then what it printed. No line twice, none that is noise (`is_noise`), none that carries a path (`carries_a_path`), and not more than `MOST_DETAILS` of them.
fn detail_lines(words: &str, printed: &[String]) -> Vec<String> {
    let said = plain_error(words).details;
    let mut lines: Vec<String> = Vec::new();
    for line in said.lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| crate::graphemes::head(line, DETAIL_LINE).to_string()).chain(printed.iter().cloned()) {
        // The note that tells the reason is Cursio's own and says the line above it in plain words: it is not what the program printed.
        if !is_noise(&line) && !carries_a_path(&line) && !lines.contains(&line) && crate::adapters::reason_in_note(&line).is_none() {
            lines.push(line);
        }
    }
    lines.truncate(MOST_DETAILS);
    lines
}

/// The words that say the agent shows nothing of the session, which it remembers.
pub fn silent_line(who: &str) -> String {
    let who = if who.is_empty() { tr!("The agent") } else { who };
    tr_f!("{who} does not show the earlier messages, but it remembers them", who = who)
}

/// Whether anything was asked in this Thread, queued or sent: a Thread with no message has nothing of the agent's to go back to, whichever way it is
/// left, and it is the one fact that tells it from a Thread whose session the agent could not be found to hold.
pub fn something_was_asked(log: &ChatLog) -> bool {
    log.items.iter().any(|item| matches!(item, Item::User { .. }))
}

/// The one quiet line of a thread that began anew, for want of the id of the session it came from: the agent's own screen did not say which
/// session it was in and no file of the agent showed one, or the Thread that ended had written nothing to go on from. It says only what is true of
/// both, and it is the sentence of the other way's note with the noun of the form that begins anew (`Workspace::begins_anew_words`): the agent, that it
/// could not find the earlier messages, and which form starts a new one. A person reads Thread and screen; the word "session" is the program's.
pub fn anew_line(who: &str) -> String {
    let who = if who.is_empty() { tr!("The agent") } else { who };
    tr_f!("{who} could not find the earlier messages, so this Thread starts a new one.", who = who)
}

/// The reason that the card of a Thread that did not open gives: the plain line of `plain_error`, and where that line is the agent's of its own Thread
/// (`SESSION_GONE`, `NOT_LOADED`) or of its start (`DID_NOT_START`) the agent's name in the place of "The agent", as every line of a switch names the agent
/// it is about.
fn reason_line(who: &str, words: &str) -> String {
    // The adapter of the agent could not be put on the computer, and the start ended at once with the reason (`adapters::reason_in_note`): the reason in plain words, and what to do.
    if let Some(reason) = crate::adapters::reason_in_note(words) {
        return adapter_words::line(who, reason);
    }
    // Cursor Agent, whose program is now Grok Build, and wants the sign-in of Grok: the one sentence that names the program and says what to press.
    if let Some(line) = grok_build_sign_in_line(who, words) {
        return line;
    }
    let line = plain_error(words).line;
    let who = who.trim();
    if !who.is_empty() && (line == tr!(words::SESSION_GONE) || line == tr!(words::NOT_LOADED) || line == tr!(words::DID_NOT_START)) {
        return with_agent(who, &line);
    }
    line
}

/// What the card of a Thread that did not open says for Cursor Agent when the program behind that name is Grok Build (`vendors::cursor::kind`) and wants its sign-in: the program that is there, and the
/// button that goes on (`Open in Terminal` opens the program's own screen, which asks). The program is known by the line of its version, or, where that is not read yet, by the sign-in line that it names
/// itself (`grok login`) in what it said; an agent that is not Cursor Agent, a failure that is not a missing sign-in and a Cursor Agent that is not known to be Grok Build get none and are told as ever.
fn grok_build_sign_in_line(who: &str, words: &str) -> Option<String> {
    if crate::vendors::by_name(who) != Some(crate::vendors::VendorId::Cursor) || plain_error(words).line != tr!(words::NOT_SIGNED_IN) {
        return None;
    }
    let grok_build = crate::vendors::cursor::kind::here().is_unified() || words.contains("grok login");
    grok_build.then(|| tr_f!("{agent} now runs Grok Build, so it needs your Grok sign-in. Press Open in Terminal and sign in there.", agent = who.trim()))
}

/// `line`, a sentence that begins with the words for `The agent`, with the agent's name (`who`) in their place. The sentence is the table's, so the
/// words it begins with are the table's too (`tr!("The agent")`); one that does not begin with them is left as it is, with the agent unnamed.
fn with_agent(who: &str, line: &str) -> String {
    match line.strip_prefix(tr!("The agent")) {
        Some(rest) => format!("{who}{rest}"),
        None => line.to_string(),
    }
}

/// What a pill of the card is filled with when it is no more than a tone: the tone's fill at rest, pointed at and pressed, and the text's own ink on it.
fn tone_fills(theme: &Theme, tone: Tone) -> design::Fills {
    design::Fills { fill: design::fill(theme, tone), hover: design::hover(theme, tone), pressed: design::pressed(theme, tone), ink: theme.text }
}

/// What was being done when the Thread did not open, in plain words: the first thing under `Details` (b2587), above what the program printed, which begins with a
/// path of its own folder as often as not and is no first word for a person. A session that was asked for again is gone back to; with none, a Thread is started.
fn doing_line(resuming: bool) -> String {
    if resuming { tr!("Going back to this Thread").to_string() } else { tr!("Starting a new Thread").to_string() }
}

/// Whether `text`, what a program or a service said of a failure, is a sentence and not a dump: one line of three words or more that ends as a sentence does and has
/// nothing in it that is copied rather than read (a bracket, a brace, a bar, a slash, a backquote). The card of a failed turn draws such a line in the window's own face, as
/// Cursor's card has its second line as plain words (b2587), and everything else in the mono one.
pub fn reads_as_a_sentence(text: &str) -> bool {
    let text = text.trim();
    text.lines().count() == 1
        && text.ends_with(['.', '!', '?'])
        && text.split_whitespace().count() >= 3
        && !text.contains(['{', '}', '[', ']', '<', '>', '|', '\\', '/', '`', '=', '~'])
}

/// How many conversation items have arrived so far during a session replay, and the total expected when known.
pub fn loading_counts(log: &ChatLog) -> (usize, Option<u64>) {
    let loaded = log.items.iter().filter(|item| !matches!(item, Item::Note { .. })).count();
    (loaded, log.loading_total)
}

fn held_agent_name(who: &str) -> &str {
    match who.trim() {
        "" => tr!("The agent"),
        named => named,
    }
}

/// What a held-session state (waiting or failed) says: if another pane of this window has the same session id (`holder_tab`), it names
/// that tab; otherwise it says another program has the conversation open, and names the agent (`who`) that lets only one write to it.
pub fn held_words(who: &str, holder_tab: Option<&str>) -> String {
    let agent = held_agent_name(who);
    // The lead is the one that the card puts before the button of the tab, so the tab's name follows it here as it does there.
    let held = match holder_tab.map(str::trim).filter(|tab| !tab.is_empty()) {
        Some(tab) => format!("{} {tab}", tr!(words::HELD_OPEN_IN)),
        None => tr!(words::HELD_ANOTHER).to_string(),
    };
    format!("{held}. {}", tr_f!("{agent} lets only one write to it.", agent = agent))
}

/// The words shown on the loading screen while a session is being replayed. A session that another program has open is waited for in one
/// sentence of the window's own: what the engine said of it (`waiting`) is only what tells that it is held, in whichever words that
/// program has, and is not put in a sentence of ours again (that was a line in brackets, ending in a second ellipsis).
pub fn loading_words(waiting: Option<&str>, loaded: usize, total: Option<u64>) -> String {
    loading_words_for("", None, waiting, loaded, total)
}

/// Like `loading_words`, naming the agent (`who`) and the tab in this window (`holder_tab`) that holds the session when known.
pub fn loading_words_for(who: &str, holder_tab: Option<&str>, waiting: Option<&str>, loaded: usize, total: Option<u64>) -> String {
    match waiting {
        Some(waiting) if !waiting.trim().is_empty() => held_words(who, holder_tab),
        _ if loaded > 0 => match total.filter(|&total| total >= loaded as u64) {
            Some(total) => tr_f!("Loading {} of {}", crate::diff::thousands(loaded), crate::diff::thousands(total as usize)),
            None => tr_f!("Loading {}", crate::diff::thousands(loaded)),
        },
        _ => tr!("Loading Thread").to_string(),
    }
}

/// What a state is, in a line, for a test to read.
#[cfg(test)]
pub fn describe(state: &State, who: &str) -> String {
    describe_with(state, who, None)
}

/// Like `describe`, with the name of the tab in this window (`holder_tab`) that holds the same session when there is one.
#[cfg(test)]
pub fn describe_with(state: &State, who: &str, holder_tab: Option<&str>) -> String {
    describe_with_command(state, who, holder_tab, None)
}

/// `describe_with` for a Thread that was started with `command` (what the pane was started with, which says where it is Node.js that is missing: `ended_reason`).
/// The heads of its lines (`loading:`, `failed:`, `silent:`, `new:`) are a script's dump and are English whatever the window speaks; the sentences after them are the
/// window's own and are in its language.
pub fn describe_with_command(state: &State, who: &str, holder_tab: Option<&str>, command: Option<&str>) -> String {
    match state {
        State::Plain => "plain".to_string(),
        State::Loading { waiting: Some(waiting) } => format!("loading: {}", loading_words_for(who, holder_tab, Some(waiting), 0, None)),
        State::Loading { waiting: None } => "loading".to_string(),
        State::Failed { words, details } => {
            if is_start_timeout(words) {
                return format!("failed: {} [{} lines]", did_not_start_line(who), detail_lines(words, details).len());
            }
            let reason = if is_held_failure(words) {
                held_words(who, holder_tab)
            } else {
                reason_line(who, words)
            };
            format!("failed: {}: {} [{} lines]", words::DID_NOT_OPEN, reason, detail_lines(words, details).len())
        }
        State::Silent { .. } => format!("silent: {}", silent_line(who)),
        State::Anew => format!("new: {}", anew_line(who)),
        State::Ended(ended) => ended_state(&ended_reason(who, ended, command)),
    }
}

/// An ended Thread in a line, for a test to read: `ended:` and the first line of its band.
fn ended_state(first: &str) -> String {
    format!("ended: {first}")
}

// ---- the empty conversation ------------------------------------------------------------------------------------------

/// Whether the room above the field has nothing in it yet and nothing else is told of it: the conversation is up, and nothing was
/// said in it. That is what `chat_ui` greets. A quiet note that the start put there
/// by itself, and the notice of an extension of omp that the bridge words as a thought in brackets, are not something said (`untouched`):
/// the field stands in the middle of the room, and a row that nobody asked for must not be what sends it down to the foot while no word
/// was typed (a new Thread whose field went down by itself was reported on 2026-10-23, and for omp again that night).
/// A note of a failure or of a refusal still ends the room.
pub fn is_fresh(log: &ChatLog, state: &State) -> bool {
    matches!(state, State::Plain | State::Anew) && log.ready && !log.over && untouched(log)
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
                    && !log.previewing() =>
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
        !matches!(self.state(cx), State::Plain | State::Anew | State::Ended(Ended { why: Why::Stopped | Why::TimedOut | Why::NotReady(_), .. })) || self.fresh(cx)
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
        if let Some(line) = self.lookup_line(&state, &who, cx) {
            return line;
        }
        let holder = self.holder_in_window(cx);
        let command = self.terminal.read(cx).chat_command().map(str::to_string);
        describe_with_command(&state, &who, holder.as_ref().map(|h| h.tab.as_str()), command.as_deref())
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
        let (session, refusal, command) = {
            let terminal = self.terminal.read(cx);
            (
                terminal.session().map(str::to_string),
                terminal.chat().and_then(refusal_of),
                terminal.chat_command().map(str::to_string),
            )
        };
        // Where it is Node.js that is not there (the launcher `npx`) and the card says so, the agent's own install line is no way on and is not offered, nor is the page of Agents: the agent
        // may well be installed, and neither of them gives a person Node.js.
        let node_missing = kind == DeadEnd::NotInstalled && node_is_missing(command.as_deref());
        let install = (kind == DeadEnd::NotInstalled && !node_missing).then(|| install_line_of(who, command.as_deref())).flatten();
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
        let title = if timed_out { did_not_start_line(who) } else { tr!(words::DID_NOT_OPEN).to_string() };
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
        for button in dead_end_buttons(kind, who, words, install.is_some() || look_at.is_some(), missing, held, self.local) {
            if node_missing && button == DeadEndButton::OpenAgents {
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
                    // The first line of the agent's card is typed into a new tab of the window and not run (`Way::TypeInstall`); words that say where to look are not typed.
                    if let (Some(line), Some(name)) = (install, install_probe_of(who, command.as_deref())) {
                        buttons.push(self.button_as(fills_of(buttons.len()), name, tr!(crate::firstrun::INSTALL_IN_A_TERMINAL), Way::TypeInstall(line.to_string()), cx));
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
            .when(!lines.is_empty(), |card| card.child(toggle).children(doing).children(shown));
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

/// A sentence that begins with a capital, for what the program said in the middle of its own words.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Which kind of rate or plan limit ended a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKind {
    Rate,
    Plan,
}

/// The one thing that can be done about a turn that failed, as the button on its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The same message is said to the agent again.
    TryAgain,
    /// The menu of the models that the agent has opens, for another to be picked: the one that was asked for is not to be had.
    SwitchModel,
    /// Another account of the agent that is ready takes the message (see `accounts`), and it is said again.
    SwitchAccount { profile: String },
    /// The agent is gone to in its own screen, where it signs in.
    SignIn,
    /// A new session of the agent in this pane, with a summary of this Thread in its field: what was said is longer than the model takes, and the same would be
    /// refused again (`ChatView::new_thread_with_summary`).
    NewThread,
    /// A limit that no account of the agent gets round: the Thread goes on with this other agent that is ready, in the same pane, with the
    /// old messages above the note `Continued with ...` (`continue_with::next_ready_agent`, `Workspace::pick_agent`).
    ContinueWith(crate::vendors::VendorId),
}

impl Action {
    /// What the button says. Words that are the same for every line are borrowed; `Continue with Codex` has the name of the agent in it.
    pub fn label(&self) -> std::borrow::Cow<'static, str> {
        use std::borrow::Cow::{Borrowed, Owned};
        match self {
            Action::TryAgain => Borrowed(tr!(words::TRY_AGAIN)),
            Action::SwitchModel => Borrowed(tr!(words::SWITCH_MODEL)),
            Action::SwitchAccount { .. } => Borrowed(tr!(words::SWITCH_ACCOUNT)),
            Action::SignIn => Borrowed(tr!(words::SIGN_IN)),
            Action::NewThread => Borrowed(tr!(errors_form::say::NEW_THREAD_WITH_SUMMARY)),
            Action::ContinueWith(agent) => Owned(tr_f!("Continue with {agent}", agent = agent.spec().display_name)),
        }
    }
}

/// A failure as a person is told of it: one line of plain words, the one thing to do about it where there is something, and what the
/// program said, for the person who wants to read it (what the line leaves out, or nothing where the line says all of it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plain {
    pub line: String,
    pub action: Option<Action>,
    /// A second way out, beside the first (`fix182`, b721): only a refusal of the agent's provider has one, another agent where one is ready,
    /// for the first is another model. None for every other failure, which has the one thing to do that it always had.
    pub also: Option<Action>,
    pub details: String,
    /// A sentence of Cursio's own that the card sets under the line, for what the line cannot carry: why the one thing it would offer is not there (`plain_here`: dsh
    /// has no screen to sign in on, b4743). It is a sentence of its own, never the end of the line, which is the title of the card and is read as one. None for every failure that `plain_error_for` tells.
    pub note: Option<String>,
}

/// What a failure says in plain words, with the time of day it is read at (a limit that lifts at a time says how long that is).
pub fn plain_error(raw: &str) -> Plain {
    plain_error_with(raw, None, crate::limits::now())
}

/// The same at `now`, and with the profile of another account of the agent that is ready (`next_profile`), where there is one: a limit
/// that one account ran into is got round with another, which is then the one thing the line offers.
///
/// Every failure is one calm sentence, whatever agent or provider said it and in whatever shape (a body of JSON, a status of HTTP, a word of a
/// socket, a sentence): `errors_form` decides by the form of the text, and its table says what each cause is. What is said is whole behind `details`.
/// Where no row of the table says what happened, the line says that the agent stopped with an error, and nothing else.
pub fn plain_error_with(raw: &str, next_profile: Option<&str>, now: i64) -> Plain {
    plain_error_for(raw, next_profile, None, now)
}

/// The same, and with the agent that a limit can be got round with where no account of the same agent is ready (`next_agent`, from
/// `continue_with::next_ready_agent`): the limit line then offers `Continue with Codex` in the place of the retry. `Switch account` stays
/// first where it is possible, and a limit that the words say has lifted (a time of its own that is past) offers the retry again: the agent
/// that stopped has room.
pub fn plain_error_for(raw: &str, next_profile: Option<&str>, next_agent: Option<crate::vendors::VendorId>, now: i64) -> Plain {
    let said = clean_error_words(raw);
    let (line, action, also) = errors_form::tell(said, next_profile, next_agent, now);
    // The line says all of it when it is the program's own words as they were (a capital in front, a full stop gone): nothing is behind `more`. A start
    // that was given up on has only what the agent printed first behind it: the rest of the engine's words are its guess of the cause, and are not the agent's.
    let details = if is_start_timeout(said) {
        printed_first_of(said)
    } else if line.eq_ignore_ascii_case(said.trim_end_matches('.')) {
        String::new()
    } else {
        said.to_string()
    };
    Plain { line, action, also, details, note: None }
}

/// The line of a failure that the table of `errors_form` has a sentence for, and none where it has not (the line is then only that the agent stopped with an
/// error): a card that has nowhere to keep what the agent said behind `more` (the review that another agent makes) says our sentence for what the table knows,
/// and the agent's own words as it said them for what it does not.
pub(crate) fn known_failure_line(raw: &str) -> Option<String> {
    let line = plain_error(raw).line;
    (line != *tr!(errors_form::say::STOPPED)).then_some(line)
}

/// How long the line of a provider's refusal may be, in characters: it is the agent's whole sentence and its link, which wraps in the card
/// (the line of every other failure is cut at `MOST_LINE`), so more than a few lines is cut at a word and the rest is behind `more`.
const MOST_PROVIDER_LINE: usize = 260;

/// The line of a refusal of the agent's provider (`engine::own_log`): what the engine said as it said it, the lead-in that names whose it is and
/// the agent's own sentence after it, with a capital in front and no full stop at its end, cut at a word where it runs on.
fn provider_line(said: &str) -> String {
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    cut_at_word(&capitalised(said.trim_end_matches('.')), MOST_PROVIDER_LINE)
}

/// What the program said, without the words that the engine put in front of it (`it failed:`). Nothing, where it said nothing. The prefixes are the
/// engine's own words, matched as it wrote them, and are not a text of the window's: they stay as they are in every language.
pub fn clean_error_words(raw: &str) -> &str {
    let trimmed = raw.trim();
    ["it failed:", "It failed:", "Failed:", "failed:"].into_iter().find_map(|prefix| trimmed.strip_prefix(prefix)).map_or(trimmed, str::trim)
}

/// Whether `text` is what the engine says when it gives up on an agent that took too long to start (`Engine::tick`: 30 seconds for a program on the disk, 120
/// for a launcher that fetches what it runs): the words of what it printed first, of a launcher that printed nothing, or of the question that is true of every
/// agent. The Thread says one sentence of its own for all three (`words::DID_NOT_START`: `Claude Code did not start in time`, build240, his A710) and keeps
/// what the agent itself printed behind `Details`; what the engine guessed of the cause (a slow network) stays on the screen of the Terminal, where it was said.
pub(crate) fn is_start_timeout(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("the agent did not answer when Cursio started it") || (text.starts_with('`') && text.contains(" did not start the agent in "))
}

/// The first thing the agent printed, as the engine's words of a start that was given up on carry it (`the first it printed was: ...`): nothing where
/// the words say none.
fn printed_first_of(said: &str) -> String {
    said.split_once("the first it printed was: ").map(|(_, first)| first.trim().to_string()).unwrap_or_default()
}

/// The sentence of a start that was given up on, with the agent's name in the place of "The agent".
pub fn did_not_start_line(who: &str) -> String {
    let who = who.trim();
    if who.is_empty() { tr!(words::DID_NOT_START).to_string() } else { with_agent(who, tr!(words::DID_NOT_START)) }
}

/// How long the one line of a failure may be, in characters: more than that is cut at a word, and the whole is behind `more`.
const MOST_LINE: usize = 84;

/// `text` cut to `most` characters at the last word that fits (not where that loses more than a third of it), with an ellipsis.
fn cut_at_word(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let head = crate::graphemes::head(text, most.saturating_sub(1));
    let keep = head.rfind(' ').filter(|&at| at * 3 >= head.len() * 2).unwrap_or(head.len());
    format!("{}\u{2026}", head[..keep].trim_end_matches([',', ';', ':', '.', ' ']))
}

/// Whether another program has the session: the agent refuses a session that one other is working in.
fn is_in_use(lower: &str) -> bool {
    crate::held_session_phrases!().iter().any(|phrase| lower.contains(phrase))
}

/// Whether what a start says is that the agent no longer has the session that was asked for: the cause that the card says in the words `SESSION_GONE`, whichever way the
/// agent put it (`reason_line` reads the same).
pub(crate) fn says_session_gone(words: &str) -> bool {
    plain_error(words).line == tr!(words::SESSION_GONE)
}

/// Whether what a start says is that the program speaks another version of the Agent Client Protocol than Cursio does, or none (`Engine::initialized`): it is too old, or no agent
/// of this protocol, and what to do is on the Agents page.
pub(crate) fn says_too_old_program(words: &str) -> bool {
    let lower = words.to_ascii_lowercase();
    lower.contains("of the agent client protocol; cursio speaks") || lower.contains("which version of the agent client protocol it speaks")
}

/// Whether the agent no longer has the session that was asked for, or could not read it.
fn is_session_gone(lower: &str) -> bool {
    [
        "no such session",
        "session not found",
        "session does not exist",
        "unknown session",
        "invalid session",
        "could not find session",
        "no conversation found",
        // omp's own protocol begins a new session for an id it does not have, and the engine says so in these words (fix131 r2).
        "does not have the session",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

fn format_reset_wait(secs: i64) -> String {
    crate::elapsed::span_fine(secs.max(1))
}

/// Formats the single quiet line shown when a turn was stopped by the person (`How::Stopped`):
/// always `"Stopped"` (never silence, even when `words` is empty or `"cancelled"`), or
/// `"Stopped · <reason>"` when the agent gave a specific stop reason. The words of a Stop that left a command running
/// (`chat::STOPPED_MAY_RUN`, `Stopped, may still be running`) are kept whole: the agent's card said them, and a person must not read `Stopped` of
/// a command that goes on.
pub fn stopped_line_words(raw_words: &str) -> String {
    let trimmed = raw_words.trim();
    if trimmed == crate::chat::STOPPED_MAY_RUN {
        return trimmed.to_string();
    }
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("cancelled") || trimmed.eq_ignore_ascii_case("stopped") {
        return tr!("Stopped").to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("stopped:").or_else(|| trimmed.strip_prefix("Stopped:")) {
        let rest = rest.trim();
        if !rest.is_empty() {
            return tr_f!("Stopped \u{b7} {rest}", rest = rest);
        }
    }
    tr!("Stopped").to_string()
}

/// What an end of a turn says of how long the turn ran, after its first words: `after 3m 12s` (b2035: every end of a turn carries
/// its duration, as Orca's `Interrupted after ...` and `Failed after ...` do). It is the turn's own time, told with the end (`Event::Done`), and no clock is read
/// here. None where that time is not known: a turn that was told again from a history has none, and a turn that ran less than a second says nothing of it.
pub fn after_words(secs: u64) -> Option<String> {
    (secs > 0).then(|| tr_f!("after {took}", took = crate::elapsed::took_secs(secs)))
}

/// `stopped_line_words`, with the time that the turn ran after its first word: `Stopped after 3m 12s`, `Stopped after 3m 12s · out of output tokens`,
/// `Stopped after 3m 12s, may still be running`. A turn with no known time says the words of `stopped_line_words`, as it did.
pub fn stopped_line_words_after(raw_words: &str, secs: u64) -> String {
    let plain = stopped_line_words(raw_words);
    let Some(after) = after_words(secs) else {
        return plain;
    };
    // The first word is what ends at the first thing that is no letter (the comma of `Stopped, may still be running`, the space before a reason).
    let (head, tail) = plain.split_at(plain.find(|ch: char| !ch.is_alphabetic()).unwrap_or(plain.len()));
    format!("{head} {after}{tail}")
}

impl Render for States {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The controls of a state that was left are not there any more.
        forget_named("chat-state-");
        forget_named("chat-ended-install");
        let state = self.state(cx);
        let (who, cwd, loaded, total) = {
            let terminal = self.terminal.read(cx);
            let (who, cwd, loaded, total) = terminal
                .chat()
                .map(|log| {
                    let (loaded, total) = loading_counts(log);
                    (log.who.trim().to_string(), log.cwd.clone(), loaded, total)
                })
                .unwrap_or_default();
            let who = if who.is_empty() {
                terminal.chat_command().and_then(who_of_command).unwrap_or_default()
            } else {
                who
            };
            (who, cwd, loaded, total)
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
            State::Loading { waiting } => self.loading(&who, &cwd, waiting, loaded, total, cx),
            State::Failed { words, details } => self.failed(DeadEnd::DidNotOpen, &who, &words, &details, cx),
            State::Ended(Ended { why: Why::NotInstalled, code }) => {
                let command = self.terminal.read(cx).chat_command().map(str::to_string);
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

// ---- the conversation that the screen was in ---------------------------------------------------------------------------

/// The one quiet line of a Thread that is held while its agent is asked which conversation the screen it came from was in (`Terminal::finds_the_conversation`): the agent may need
/// several seconds to answer (`asked::WITHIN_SWITCH`), and a pane that draws nothing for that long looks frozen.
pub fn finding_line() -> String {
    tr!("Finding the earlier messages…").to_string()
}

/// Whether the Thread says that it looks for the conversation of its screen: it is held while the agent is asked (`Terminal::finding_the_conversation`) and has nothing else to show. A screen
/// that was used is a Thread that begins anew where nothing is found, with its field at the foot and an empty room (`began_anew`); a screen that nothing was sent into is a plain new Thread
/// that shows the start that every new Thread shows, and is not told twice.
fn says_it_looks(terminal: &Terminal) -> bool {
    terminal.finding_the_conversation() && terminal.began_anew()
}

/// What a Thread that began anew says of why. Where the agent was asked which conversation the screen was in and did not say (it ended, or the time ran out: `unanswered`),
/// that it did not say in time; where it answered and named none, that it could not find the earlier messages (`anew_line`).
pub fn anew_words(who: &str, unanswered: bool) -> String {
    if !unanswered {
        return anew_line(who);
    }
    let who = if who.is_empty() { tr!("The agent") } else { who };
    tr_f!("{who} did not say in time which earlier messages this screen had, so this Thread starts a new one.", who = who)
}

/// What a Thread that began anew says of WHY, for the reason that the switch found (`switch_timeline::Why`, read from `Terminal::why_anew`): one plain sentence for each reason that can make a
/// Thread begin anew, in the voice of `anew_line`. None where the Thread says nothing of a reason: the earlier messages were found (it is no new Thread), or nothing was sent into the screen, so
/// the Thread is a plain new one that shows the start every new Thread shows (A619). The reasons that the list does not tell apart (`FileMissing`, `Other`) are said as the line was before it did.
pub fn anew_because(who: &str, why: crate::switch_timeline::Why) -> Option<String> {
    use crate::switch_timeline::Why as Cause;
    let who = if who.is_empty() { tr!("The agent") } else { who };
    match why {
        Cause::Found | Cause::NothingAsked => None,
        Cause::NoAnswerInTime => Some(anew_words(who, true)),
        Cause::AgentSaidNone => Some(tr_f!("{who} named no earlier messages for this screen, so this Thread starts a new one.", who = who)),
        Cause::Rival => Some(tr_f!("{who} has another screen open in this folder, so it cannot tell which earlier messages were this screen's, and this Thread starts a new one.", who = who)),
        Cause::FileMissing | Cause::Other => Some(anew_line(who)),
    }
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
        assert_eq!(describe(&state_of(&failed, None, false), "Claude Code"), "failed: This Thread did not open: Claude Code could not load the earlier messages [4 lines]");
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
        assert_eq!(describe(&State::Failed { words: "boom".into(), details: vec!["x".into()] }, "A"), "failed: This Thread did not open: The agent stopped with an error [2 lines]");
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
            "failed: This Thread did not open: The agent gave no reason [0 lines]"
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
        // The line of a stopped turn: always "Stopped", and the reason where the agent gave one.
        assert_eq!(stopped_line_words(""), "Stopped");
        assert_eq!(stopped_line_words("cancelled"), "Stopped");
        assert_eq!(stopped_line_words("stopped"), "Stopped");
        assert_eq!(stopped_line_words("stopped: out of output tokens"), "Stopped \u{b7} out of output tokens");
        // The words of a Stop that left a command running are kept whole (`fix192` t4): they are the one thing here that is not `Stopped` alone.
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
            "failed: This Thread did not open: Another program has this conversation open. Codex lets only one write to it. [2 lines]"
        );
        assert_eq!(
            describe_with(&held_failed, "Codex", Some("Tab 1")),
            "failed: This Thread did not open: This conversation is open in Tab 1. Codex lets only one write to it. [2 lines]"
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
    fn the_band_is_off_the_bar_at_both_ends_of_the_sweep_and_whole_on_it_in_the_middle() {
        // The rest of the cycle, and the instant that it starts again, are bars as they rest.
        assert_eq!(band(0.0), [None, None]);
        assert_eq!(band(1.0), [None, None]);
        // In the middle the whole band is on the bar: the ramp up to its middle and the ramp down from it, as wide as the text's.
        let [Some(up), Some(down)] = band(0.5) else { panic!("the band is on the bar at the middle of the sweep") };
        assert!(near(up.from, 0.5 - widgets::SHIMMER_SPREAD) && near(up.to, 0.5), "{up:?}");
        assert!(near(down.from, 0.5) && near(down.to, 0.5 + widgets::SHIMMER_SPREAD), "{down:?}");
        assert!(near(up.lit_from, 0.0) && near(up.lit_to, 1.0) && near(down.lit_from, 1.0) && near(down.lit_to, 0.0), "{up:?} {down:?}");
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
    fn the_band_follows_the_shimmer_of_the_text_one_second_at_a_time() {
        let at = |ms: u64| widgets::shimmer_phase(std::time::Duration::from_millis(ms));
        // 0, 500 and 1000 ms are a start, the middle of the sweep, and a start again: the first two pictures differ, the last is the first.
        assert_eq!(band(at(0)), [None, None]);
        assert!(band(at(500)).iter().all(Option::is_some));
        assert_ne!(band(at(0)), band(at(500)));
        assert_ne!(band(at(500)), band(at(1_000)));
        assert_eq!(band(at(0)), band(at(1_000)));
        // The last tenth of the cycle rests, and a band that was on the bar is gone.
        assert_eq!(band(at(950)), [None, None]);
        assert_ne!(band(at(300)), band(at(600)));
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
