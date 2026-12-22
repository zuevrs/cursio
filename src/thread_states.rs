//! What a conversation says while it goes back to a session of an earlier time, when it cannot, and when its agent has ended, as words and facts with no
//! drawing in them: the state it is in (`state_of`, from what the program told: `chat::ChatLog`), the line for each state and for each failure
//! (`describe`, `plain_error`), the ways on from a dead end (`ended`) and how a failure is worded (`errors_form`).
//!
//! No window is named here, so the session server and the tests of the engine read these words as they are. `chat_states` draws them over the list of
//! messages and re-exports every name of this file, so what calls them by that path does not change.

use crate::chat::{ChatLog, Item};
use crate::sessions::Product;

pub(crate) mod adapter_words;
pub(crate) mod ended;
// The rest of what `ended` and `errors_form` offer is named by the window's `chat_states`, which draws it, so that a build with no window carries no name that it has no use for.
pub use ended::{DeadEnd, DeadEndButton, Ended, ended_reason, install_line_of, NOT_RESUMED_BUSY, NOT_RESUMED_RECONNECTING, NOT_RESUMED_UNKNOWN};
// Only a test of the window asks for this one, through `chat_states`, so a build that has no tests does not use it.
#[allow(unused_imports)]
pub use ended::state_buttons_of;
pub(crate) mod errors_form;
pub(crate) mod reach;
// How a Thread is coming up, worked out once for the room and for the field (`Start::of`).
pub(crate) mod start;

/// How many lines of what the program printed the fold of a failure holds.
pub(crate) const MOST_DETAILS: usize = 8;

/// How long a line of it is, in characters.
pub(crate) const DETAIL_LINE: usize = 200;

/// The words a window is told while a session is waited for, by which they are known.
pub(crate) const WAITING: &str = "waiting for the program";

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
    /// The word of every door that gives a start up (`wait_ladder::Way::StopWaiting`): the line under the field, the pill over it, the line over the rows and the page of a session that opens say it
    /// with this one constant, so that one act has one word. `Stop` is the word of what ends a turn that runs, at the field and on a key.
    pub const STOP_WAITING: &str = tr_const!("Stop waiting");
    /// The button on the last `Stopped` line, beside `Try again`: the agent goes on from where it stopped (`continue_where::press_words`).
    pub const CONTINUE: &str = tr_const!("Continue");
    pub const SWITCH_MODEL: &str = tr_const!("Switch model");
    pub const SWITCH_ACCOUNT: &str = tr_const!("Switch account");
    pub const SIGN_IN: &str = tr_const!("Sign in");
    pub const COPY_REQUEST_ID: &str = tr_const!("Copy request ID");
    /// The quiet word that stands in the place of `Copy request ID` where the service gave no id: the same copy (`chat_msgs::failure_copy`), which has the secrets taken out.
    pub const COPY_DETAILS: &str = tr_const!("Copy details");
    pub const MORE: &str = tr_const!("more");
    pub const LESS: &str = tr_const!("less");

    // A session that another program has open: what the room says while it is waited for, or when it failed for that reason.
    // words-allow: The owner's held-session sentence (2026-10-20d) names the agent's conversation on disk, shared across apps
    pub(crate) const HELD_OPEN_IN: &str = tr_const!("This conversation is open in"); pub(crate) const HELD_ANOTHER: &str = tr_const!("Another program has this conversation open");

    // The agent was given up on for taking too long to start (`is_start_timeout`, build240, his A710): "The agent" is the agent's name where the line is drawn.
    pub const DID_NOT_START: &str = tr_const!("The agent did not start in time");

    // A Thread that did not open: what the card says, and its buttons.
    /// The title of that card: "The agent" is the agent's name where the card is drawn (`did_not_open_line`), and the reason stands under it.
    pub const DID_NOT_OPEN: &str = tr_const!("The agent did not open this Thread");
    pub const CONTINUE_IN_COPY: &str = tr_const!("Continue in a copy");
    pub const OPEN_IN_TERMINAL: &str = tr_const!("Open in Terminal");
    /// The button that goes to the Agents page of Settings from a start that went wrong for want of the right program (b2232).
    pub const OPEN_AGENTS: &str = tr_const!("Open Agents");
    /// The button of a failure that is mended on the page of the agent in Settings, Agents (dsh that has to sign in: its Thread has no screen to do it on).
    pub const OPEN_SETTINGS_AGENTS: &str = tr_const!("Open Settings, Agents");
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

    /// The line of a limit that is one model's, as the agent worded it (`Opus limit reached`): the model, and when it lifts where the program said. The account is not out, so there is
    /// no plan to check: where it did not say, the person tries again later, or asks another model.
    pub fn model_limit(model: &str, wait: Option<&str>) -> String {
        let head = tr_f!("{model} limit reached", model = model);
        let then = match wait {
            Some(wait) => tr_f!("Try again in {wait}", wait = wait),
            None => tr!(TRY_AGAIN_LATER).to_string(),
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
pub(crate) fn said_nothing(log: &ChatLog) -> bool {
    log.items.iter().all(|item| matches!(item, Item::Note { .. }))
}

/// Whether nothing was said in the conversation and nothing went wrong in it: it has no item, or only what the start puts there by itself
/// (`by_the_start`): quiet notes (`bad` is false) and the notices of an extension of omp. A plain start puts such rows into the log with no
/// word from the person (an omp that fell back from its RPC to ACP, an MCP server that could not start, a status that an extension
/// sets); they say how the start went and end nothing. A note that says something failed (`bad`) is something that happened in the room, and
/// ends it. The agent's refusal of a change that a press on a chip asked for (`setting_notes::refused_setting`) is not: the agent kept what it
/// held and nothing was said, and the page that the person was looking at stays where it was, with the refusal in a line of its own.
pub(crate) fn untouched(log: &ChatLog) -> bool {
    log.items.iter().all(by_the_start)
}

/// A row that the start of a conversation puts into the log by itself, with no word from the person and none from the agent.
pub(crate) fn by_the_start(item: &Item) -> bool {
    match item {
        Item::Note { bad, text } => !bad || crate::chat::setting_notes::refused_setting(text).is_some(),
        Item::Thought(text) => is_notice(text),
        _ => false,
    }
}

/// A thought that is a notice of omp and not the agent's thinking. An extension of omp that notifies, sets a status or sets a widget sends
/// `extension_ui_request`, the bridge words it as a thought of one bracketed line (`omp_rpc::translate_event_to_acp`: `\n[words]\n`, the
/// engine tells it as `Event::Thought` outside a turn as well) and the log keeps it as a thought row. A thought that is wholly in brackets
/// and comes before any word of the person (see `untouched`) can only be one: the agent has been asked nothing to think about.
pub(crate) fn is_notice(text: &str) -> bool {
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

/// Whether the Thread is being brought back from sleep and has messages in the window: they are the Thread, the window keeps them while the agent comes up (`ChatLog::waking`),
/// and what the agent tells of the session it loads is not shown again. The card of the load would put the whole conversation away and draw it again a moment later, so the
/// messages stay and the pill over the field says that the agent is on its way (`view_strips`). A Thread that has said nothing has nothing to keep and waits on the card.
pub fn wakes_over_its_rows(log: &ChatLog) -> bool {
    log.waking && !said_nothing(log)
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
        // program holds is the one thing that still covers it, for the wait is then of that program's, and says whose. A Thread that is brought
        // back from sleep with its messages in the window keeps them, as a preview does (`wakes_over_its_rows`).
        if waiting.is_some() || !(log.previewing() || wakes_over_its_rows(log)) {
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

/// What went wrong, in words, and the lines the program printed with it: the last failure that was told, and the quiet note that
/// follows it (the program tells both, one after the other, when it could not come up).
pub(crate) fn failure_of(log: &ChatLog) -> (String, Vec<String>) {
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

/// The words after what the engine puts in front of the agent's own words when the agent would not give a session, a new one or the one that was asked for; none where `text` does not
/// begin so. The prefix is the engine's, read as it wrote it, and is English in every language (`language_tests::READ_BACK`). It is cut off here and kept in no name of its own: held in a
/// constant it would count as a sentence of the window outside `tr!` (`words_test`), and it is a mark.
pub(crate) fn after_no_session(text: &str) -> Option<&str> {
    text.strip_prefix("no session: ")
}

/// What a failure says, as a person reads it: without the program's own prefix, and without the id of the session, which what
/// is drawn is about already. `Internal error (the reason)` is the name of a code and then the reason: the reason is what is said. So is
/// each of the five names that JSON-RPC gives its codes, in the two shapes that the agents use (`Invalid params (the reason)`, which is
/// what the message and its details make, and `Invalid params: the reason`, which an agent writes as its message): the real words of the
/// six agents that were asked for a session that is not there are in `failed_load_tests`.
pub fn failure_words(raw: &str, session: Option<&str>) -> String {
    let text = raw.trim();
    let text = after_no_session(text).unwrap_or(text);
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
pub(crate) const CODE_NAMES: [&str; 5] = ["Parse error", "Invalid request", "Method not found", "Invalid params", "Internal error"];

/// `text` without the name of a code at its front, in either shape: `Name (the reason)` and `Name: the reason`. A name that stands alone (or with
/// nothing after the colon) is all that was said, and stays.
pub(crate) fn without_code_name(text: &str) -> &str {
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
pub(crate) fn is_noise(line: &str) -> bool {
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
pub(crate) fn refusal_of(log: &ChatLog) -> Option<String> {
    log.items.iter().rev().find_map(|item| match item {
        Item::Note { text, bad: true } if is_refusal(text) => Some(text.clone()),
        _ => None,
    })
}

/// What marks a line as one that carries a path of the person's own folders or of an agent's own sessions (his A1103): the home folder, the two folders that homes live in,
/// and the file that an agent keeps a session in.
pub(crate) const PATH_MARKS: [&str; 4] = ["~/", "/Users/", "/home/", ".jsonl"];

/// Whether a line carries a path (`PATH_MARKS`). A path is what a person meets first behind `Details` and can do nothing with, and the lines of words beside it say the same.
pub(crate) fn carries_a_path(line: &str) -> bool {
    PATH_MARKS.iter().any(|mark| line.contains(mark))
}

/// What the card of a Thread that did not open lists behind `Details`: what the program said as it said it, where the line leaves some of it
/// out, and then what it printed. No line twice, none that is noise (`is_noise`), none that carries a path (`carries_a_path`), and not more than `MOST_DETAILS` of them.
pub(crate) fn detail_lines(words: &str, printed: &[String]) -> Vec<String> {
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

/// What `Copy details` puts on the clipboard from the card of a Thread that did not open: the reason as the card says it, then the lines that stand behind `Details` as they stand there
/// (`detail_lines`: none that carries a path of the person's own). The line that started the program is not in it, for a person's own line may carry a key, and what a program printed may too:
/// the secrets are taken out of the whole and the home folder is written `~`, as `chat_msgs::failure_copy` does for the copy of a failed turn, for what is copied is pasted into a report sent to somebody else.
pub(crate) fn details_to_copy(reason: &str, lines: &[String]) -> String {
    let (reason, said) = (reason.trim(), lines.join("\n"));
    let text = if said.trim().is_empty() {
        reason.to_string()
    } else if reason.is_empty() {
        said
    } else {
        format!("{reason}\n\n{said}")
    };
    crate::report::shareable(&text)
}

/// The words that say the agent shows nothing of the session, which it remembers.
pub fn silent_line(who: &str) -> String {
    let who = if who.is_empty() { tr!("The agent") } else { who };
    tr_f!("{who} does not show the earlier messages, but it remembers them", who = who)
}

/// Whether anything was asked in this Thread, queued or sent: a Thread with no message has nothing of the agent's to go back to, whichever way it is
/// left, and it is the one fact that tells it from a Thread whose session the agent could not be found to hold.
pub fn something_was_asked(log: &ChatLog) -> bool {
    log.items.has_user()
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
pub(crate) fn reason_line(who: &str, words: &str) -> String {
    if words == crate::acp::ASSISTANT_RESUME_UNAVAILABLE {
        return tr!("This agent cannot resume the assistant’s Thread").to_string();
    }
    // The adapter of the agent could not be put on the computer, and the start ended at once with the reason (`adapters::reason_in_note`): the reason in plain words, and what to do.
    if let Some(reason) = crate::adapters::reason_in_note(words) {
        return adapter_words::line(who, reason);
    }
    // The program answered with another version of the protocol than Cursio's, or with none: the fact in the words of a person (`program_version_line`).
    if let Some(line) = program_version_line(who, words) {
        return line;
    }
    // Cursor Agent, whose program is now Grok Build, and wants the sign-in of Grok: the one sentence that names the program and says what to press.
    if let Some(line) = grok_build_sign_in_line(who, words) {
        return line;
    }
    // A failure of the road to the servers of an agent that has servers of its own to name says which servers and whose side it is (`reach`).
    let line = reach::named_plain(plain_error(words), who.trim()).line;
    let who = who.trim();
    if !who.is_empty()
        && (line == tr!(words::SESSION_GONE) || line == tr!(words::NOT_LOADED) || line == tr!(words::DID_NOT_START) || line.starts_with(tr!(errors_form::say::NO_ALLOWED_MODEL)))
    {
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
    grok_build.then(|| grok_build_words(who.trim()))
}

/// The sentence of that failure. The card has the button that goes on beside it, so the sentence does not say what to press.
pub(crate) fn grok_build_words(agent: &str) -> String {
    tr_f!("{agent} now runs Grok Build, so it needs your Grok sign-in", agent = agent)
}

/// `line`, a sentence that begins with the words for `The agent`, with the agent's name (`who`) in their place. The sentence is the table's, so the
/// words it begins with are the table's too (`tr!("The agent")`); one that does not begin with them is left as it is, with the agent unnamed.
pub(crate) fn with_agent(who: &str, line: &str) -> String {
    match line.strip_prefix(tr!("The agent")) {
        Some(rest) => format!("{who}{rest}"),
        None => line.to_string(),
    }
}

/// What was being done when the Thread did not open, in plain words: the first thing under `Details` (b2587), above what the program printed, which begins with a
/// path of its own folder as often as not and is no first word for a person. A session that was asked for again is gone back to; with none, a Thread is started.
pub(crate) fn doing_line(resuming: bool) -> String {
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

/// How many conversation items have arrived so far during a session replay, and the total expected when known. A Thread that wakes from sleep counts none: the
/// engine drops the replay of the session it loads (`Event::Asleep`) and the rows are in the window already, so a count of them would say `Loading 4` over rows that
/// were drawn a moment ago, as if they were arriving.
pub fn loading_counts(log: &ChatLog) -> (usize, Option<u64>) {
    if log.waking {
        return (0, None);
    }
    let loaded = log.items.iter().filter(|item| !matches!(item, Item::Note { .. })).count();
    (loaded, log.loading_total)
}

pub(crate) fn held_agent_name(who: &str) -> &str {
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
        // A count names what it counts, and the noun takes the form of the number it stands by: the total when there is one (`1 of 2 messages`, `Загружаем 1 из 2 сообщений`).
        _ if loaded > 0 => match total.filter(|&total| total >= loaded as u64) {
            Some(total) => tr_n!(
                total,
                "Loading {loaded} of {n} message",
                "Loading {loaded} of {n} messages",
                loaded = crate::diff::thousands(loaded),
                n = crate::diff::thousands(total as usize)
            ),
            None => tr_n!(loaded, "Loading {n} message", "Loading {n} messages", n = crate::diff::thousands(loaded)),
        },
        _ => opening_words(who),
    }
}

/// What the page says while the agent is opened for a session that has no rows yet: that it is being opened, by its name where the Thread has one. This is the one line of the
/// wait (`chat_states::opening::page_at` says when and how it ages); a count of rows replaces it once rows have come.
pub fn opening_words(who: &str) -> String {
    let who = who.trim();
    if who.is_empty() { tr!("Opening the agent\u{2026}").to_string() } else { tr_f!("Opening {who}\u{2026}", who = who) }
}

/// What a state is, in a line, for a test to read.
#[cfg(test)]
pub fn describe(state: &State, who: &str) -> String {
    describe_with(state, who, None)
}

/// Like `describe`, with the name of the tab in this window (`holder_tab`) that holds the same session when there is one.
#[cfg(test)]
pub fn describe_with(state: &State, who: &str, holder_tab: Option<&str>) -> String {
    describe_with_command(state, who, holder_tab, None, &[])
}

/// `describe_with` for a Thread that was started with `command` (what the pane was started with, which says where it is Node.js that is missing: `ended_reason`) and whose
/// program, when it ended, printed `details` (`ended_details_in`: a launcher that found no Node.js says so there).
/// The heads of its lines (`loading:`, `failed:`, `silent:`, `new:`) are a script's dump and are English whatever the window speaks; the sentences after them are the
/// window's own and are in its language.
pub fn describe_with_command(state: &State, who: &str, holder_tab: Option<&str>, command: Option<&str>, details: &[String]) -> String {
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
            format!("failed: {}: {} [{} lines]", did_not_open_line(who), reason, detail_lines(words, details).len())
        }
        State::Silent { .. } => format!("silent: {}", silent_line(who)),
        State::Anew => format!("new: {}", anew_line(who)),
        State::Ended(ended) => ended_state(&ended_reason(who, ended, command, details)),
    }
}

/// An ended Thread in a line, for a test to read: `ended:` and the first line of its band.
pub(crate) fn ended_state(first: &str) -> String {
    format!("ended: {first}")
}

// ---- the empty conversation ------------------------------------------------------------------------------------------

/// Whether the room above the field has nothing in it yet and nothing else is told of it: the conversation is up, and nothing was
/// said in it. That is what `chat_ui` greets. A quiet note that the start put there
/// by itself, and the notice of an extension of omp that the bridge words as a thought in brackets, are not something said (`untouched`):
/// the field stands in the middle of the room, and a row that nobody asked for must not be what sends it down to the foot while no word
/// was typed (a new Thread whose field went down by itself was reported on 2026-10-23, and for omp again that night).
/// A note of a failure or of a refusal of the window still ends the room; the agent's refusal of a chip that was pressed (`setting_notes::refused_setting`) does not.
pub fn is_fresh(log: &ChatLog, state: &State) -> bool {
    matches!(state, State::Plain | State::Anew) && log.ready && !log.over && untouched(log)
}

/// A sentence that begins with a capital, for what the program said in the middle of its own words.
pub(crate) fn capitalised(text: &str) -> String {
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
    /// The page of this agent in Settings, Agents opens over the Thread: where the sign-in of an agent whose own screen the Thread cannot open is done (dsh, `action_here`), in place of a retry
    /// that cannot pass until it is.
    AgentSettings(crate::vendors::VendorId),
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
            Action::AgentSettings(_) => Borrowed(tr!(words::OPEN_SETTINGS_AGENTS)),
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
    /// has no screen to sign in on, b4743), or where to look when the cause is the clock of the computer (a certificate that is out of its dates). It is a sentence of its own, never the end of the
    /// line, which is the title of the card and is read as one. None for every failure that `plain_error_for` tells.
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
pub(crate) const MOST_PROVIDER_LINE: usize = 260;

/// The line of a refusal of the agent's provider (`engine::own_log`): what the engine said as it said it, the lead-in that names whose it is and
/// the agent's own sentence after it, with a capital in front and no full stop at its end, cut at a word where it runs on.
pub(crate) fn provider_line(said: &str) -> String {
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
/// for a launcher that fetches what it runs, and what the card of an agent says whose first start is long): the words of what it printed first, of a launcher that printed nothing, of the question that is true of every
/// agent, or of a slow start (`Engine::slow_start_words`). The Thread says one sentence of its own for all of them (`words::DID_NOT_START`: `Claude Code did not start in time`, build240, his A710) and keeps
/// what the agent itself printed behind `Details`; what the engine guessed of the cause (a slow network) stays on the screen of the Terminal, where it was said.
pub(crate) fn is_start_timeout(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("the agent did not answer when Cursio started it") || (text.starts_with('`') && text.contains(" did not start the agent in "))
}

/// Whether `text` is what the engine says when the agent has said nothing for as long as a session may take to open (`Engine::session_lapsed_words`): not a start that was given up on (the program was
/// there, and answered `initialize`), and no stop with an error either, so the Thread says that the agent did not answer in time.
pub(crate) fn is_session_timeout(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("the agent said nothing for ") && text.contains(" after it was asked for a session")
}

/// The thing the agent printed, as the engine's words of a start that was given up on carry it: the first line of it (`the first it printed was: ...`), or, for an agent whose card says that its
/// first start is long and that was still there (`Engine::slow_start_words`), the last (`the last it printed was: ...`); nothing where the words say none.
pub(crate) fn printed_first_of(said: &str) -> String {
    said.split_once("the first it printed was: ").or_else(|| said.split_once("the last it printed was: ")).map(|(_, printed)| printed.trim().to_string()).unwrap_or_default()
}

/// The sentence of a start that was given up on, with the agent's name in the place of "The agent".
pub fn did_not_start_line(who: &str) -> String {
    let who = who.trim();
    if who.is_empty() { tr!(words::DID_NOT_START).to_string() } else { with_agent(who, tr!(words::DID_NOT_START)) }
}

/// The title of the card of a Thread that did not open, with the agent's name in the place of "The agent": which agent it was is the first thing a person asks of it, and the reason that the
/// card gives (`reason_line`) stands under it.
pub fn did_not_open_line(who: &str) -> String {
    let who = who.trim();
    if who.is_empty() { tr!(words::DID_NOT_OPEN).to_string() } else { with_agent(who, tr!(words::DID_NOT_OPEN)) }
}

/// How long the one line of a failure may be, in characters: more than that is cut at a word, and the whole is behind `more`.
pub(crate) const MOST_LINE: usize = 84;

/// `text` cut to `most` characters at the last word that fits (not where that loses more than a third of it), with an ellipsis.
pub(crate) fn cut_at_word(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let head = crate::graphemes::head(text, most.saturating_sub(1));
    let keep = head.rfind(' ').filter(|&at| at * 3 >= head.len() * 2).unwrap_or(head.len());
    format!("{}\u{2026}", head[..keep].trim_end_matches([',', ';', ':', '.', ' ']))
}

/// Whether another program has the session: the agent refuses a session that one other is working in.
pub(crate) fn is_in_use(lower: &str) -> bool {
    crate::acp::HELD_SESSION_PHRASES.iter().any(|phrase| lower.contains(phrase))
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

/// What the card of a Thread that did not open says when the program answered `initialize` with another version of the Agent Client Protocol than Cursio's, or with none (`says_too_old_program`): in the
/// words of a person, the program is older than Cursio can talk to, or newer than this Cursio knows, and the name of the protocol stays behind `Details`. The engine's sentence carries the number of
/// the program's version (`speaks version 2 of ...`), which is what tells the two apart; a program that said none is told as the older, for the page of Agents says what the program must be either way.
/// None for any other words.
pub(crate) fn program_version_line(who: &str, words: &str) -> Option<String> {
    if !says_too_old_program(words) {
        return None;
    }
    let agent = match who.trim() {
        "" => tr!("The agent"),
        named => named,
    };
    let lower = words.to_ascii_lowercase();
    let theirs = lower
        .split_once("speaks version ")
        .and_then(|(_, after)| after.split(|ch: char| !ch.is_ascii_digit()).next())
        .and_then(|number| number.parse::<u64>().ok());
    Some(if theirs.is_some_and(|theirs| theirs > crate::acp::PROTOCOL) {
        tr_f!("{agent} is newer than this Cursio knows", agent = agent)
    } else {
        tr_f!("{agent} is too old for Cursio", agent = agent)
    })
}

/// Whether the agent no longer has the session that was asked for, or could not read it.
pub(crate) fn is_session_gone(lower: &str) -> bool {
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

pub(crate) fn format_reset_wait(secs: i64) -> String {
    crate::elapsed::span_fine(secs.max(1))
}

/// Formats the single quiet line shown when a turn was stopped (`How::Stopped`): never silence. `"You stopped this"` where the agent ended the
/// turn as `cancelled`, which is its answer to the person's Stop (the row of a command that the Stop met says `Stopped` beside it, and a line that
/// only said `Stopped` left the person to guess who had done it); `"Stopped"` where the words are empty or say no more; or
/// `"Stopped · <reason>"` when the agent gave a specific stop reason. The words of a Stop that left a command running
/// (`chat::STOPPED_MAY_RUN`, `Stopped, may still be running`) are kept whole: the agent's card said them, and a person must not read `Stopped` of
/// a command that goes on.
pub fn stopped_line_words(raw_words: &str) -> String {
    let trimmed = raw_words.trim();
    if trimmed == crate::chat::STOPPED_MAY_RUN {
        return trimmed.to_string();
    }
    if stopped_by_you(trimmed) {
        return tr!("You stopped this").to_string();
    }
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("stopped") {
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

/// Whether the words of a stopped turn are the agent's `cancelled`: the turn ended at the person's own Stop.
fn stopped_by_you(trimmed: &str) -> bool {
    trimmed.eq_ignore_ascii_case("cancelled")
}

/// `stopped_line_words`, with the time that the turn ran after its first word: `Stopped after 3m 12s`, `Stopped after 3m 12s · out of output tokens`,
/// `Stopped after 3m 12s, may still be running`; the time of `You stopped this` comes at its end, as the sentence it is. A turn with no known time says
/// the words of `stopped_line_words`, as it did.
pub fn stopped_line_words_after(raw_words: &str, secs: u64) -> String {
    let plain = stopped_line_words(raw_words);
    let Some(after) = after_words(secs) else {
        return plain;
    };
    if stopped_by_you(raw_words.trim()) {
        return format!("{plain} {after}");
    }
    // The first word is what ends at the first thing that is no letter (the comma of `Stopped, may still be running`, the space before a reason).
    let (head, tail) = plain.split_at(plain.find(|ch: char| !ch.is_alphabetic()).unwrap_or(plain.len()));
    format!("{head} {after}{tail}")
}

// ---- the conversation that the screen was in ---------------------------------------------------------------------------

/// The one quiet line of a Thread that is held while its agent is asked which conversation the screen it came from was in (`Terminal::finds_the_conversation`): the agent may need
/// several seconds to answer (`asked::WITHIN_SWITCH`), and a pane that draws nothing for that long looks frozen.
pub fn finding_line() -> String {
    tr!("Finding the earlier messages…").to_string()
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
        Cause::Rival => Some(tr_f!("{who} has another screen open in this folder and cannot tell which earlier messages were this one's, so this Thread starts a new one.", who = who)),
        Cause::FileMissing | Cause::Other => Some(anew_line(who)),
    }
}
