//! The shell's side of watching computers (see `farwatch`): the loop that asks them when it is time, what the rail is
//! given of what they say, who is told of what they ask, and what the rail does to an agent of a computer that is not
//! open in a window of its own (its answers, replies and stops go over ssh, one command at a time, and the card says
//! so while they are on their way and says why when they did not get there).

use super::*;
use crate::farwatch::{self, Watch};
use crate::notify::address::Anchor;
use crate::rail::words::Typed;
use crate::remote;
use crate::waiting;
use std::collections::HashMap;
use std::sync::mpsc;

/// The longest an ask may take before it is given up on: ssh gives up on a computer that does not answer in about ten
/// seconds by itself, and on a connection that goes quiet in forty-five; a program there that hangs is not waited for
/// any longer.
const LIMIT: Duration = Duration::from_secs(50);

/// What the card of an agent of a computer that is not open asks, read over ssh when the card is open and once for each
/// thing the agent asks.
struct FarMenu {
    /// What the agent said it asked when this was read: another question is another reading.
    said: String,
    /// How many times the agent had spoken when this was read, as its computer said it (`farwatch::Row::said`). The same words are asked again of another thing (a permission for one
    /// command is worded as the permission for the next), and what was read for the one is not the other's: a count that has moved is another reading too, and a press that is made on this
    /// reading is held to the count it was read at (`Shell::hold_answer`).
    count: Option<u64>,
    menu: Option<menu::Menu>,
}

/// What can be sent to an agent over ssh, from the card.
pub(super) enum FarJob {
    /// An option of what it asks, pressed there only when it is the one that was picked (`cursio answer --label`). `said` is what a card of the Board saw of the agent when it was
    /// pressed: how many times the agent had said anything (`PaneStatus::serial`, none being 0). Cursio there presses only while that is still how many it has (`cursio answer --said`),
    /// so a command that was held up on the way is never the answer to a later question that offers the same things. The rail's press says it too where its computer said the count
    /// when the offers were read (`farwatch::Row::said`), and none where it did not (a Cursio there from before the count was told does not know the word): that press is checked by the label alone.
    Choose { option: usize, label: String, said: Option<u64> },
    /// Words typed to it, and Enter. `said` is set where the words answer what the agent asks: how many times the agent had spoken when the question was read (`farwatch::Row::said`). Cursio
    /// there then types them as the person's own words (`--force`: the agent waits for them) and only while that is still how many it has (`cursio send --said`), so that words written
    /// for one question are not typed in answer to the next, nor a second time once the first got there. Words that answer nothing (a message to an agent that asks nothing, or to a
    /// computer that does not say the count) go as they always did, and Cursio there refuses them where the agent waits.
    Text { text: String, said: Option<u64> },
    /// Esc: stop.
    Stop,
}

/// What an answer on its way to a computer was picked as, kept with the send until it ends. The shell's own slots for it (`rail_from_board`, `rail_asked`) are taken over by every
/// later press, and the news of a send can come long after (a connection that went quiet is given up on after 50 seconds): so what a send must know of itself is not read from them then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Origin {
    /// A card of the Board picked it: that card is told how it ended, and it is never kept to be sent when the computer is back.
    pub(super) board: bool,
    /// The ask of the queue that it answers, where it answers one: how the send ends is told to that ask and to no other (`waiting::Queue::delivered`, `waiting::Queue::unsent`).
    pub(super) ask: Option<waiting::Id>,
    /// How many times the agent had spoken when the press was picked, where its computer said it (`FarJob::Choose`): a press that did not get there and is kept is held to it
    /// when it goes again (`waiting::Kept::said`). For words (`FarJob::Text`), the count that they were sent at: words of which no word came back are held to it when they are sent again.
    pub(super) said: Option<u64>,
    /// Which press or reply this was, where it was sent with an intent (`cursio answer --intent`, `cursio send --intent`): the number that Cursio there carries it out once for. It is there only where the
    /// computer of the agent says that it can (`farwatch::Row::once`) and the press or the words are held to a count; it is new for every press and every reply that the person makes, and the same for the
    /// one that is sent again because no word of it came back (`waiting::Kept::intent`, `Watching::unsent_words`). What has none is never sent again of itself: nothing there could tell that it was sent before.
    pub(super) intent: Option<u64>,
}

/// What the shell keeps for the computers it watches.
pub(super) struct Watching {
    /// One for every computer of the config that has `watch = true`.
    pub(super) watches: Vec<Watch>,
    /// The loop that asks when it is time. It is there while something is waited for, and gone when nothing is: whatever
    /// can change that (a rail that is put in order, a config that is read) begins it again.
    task: Option<Task<()>>,
    /// Which of the watched computers were asked the last time the loop was begun: when that changes, it is begun again.
    asked_of: Vec<String>,
    /// The last time the window or the rail was on show: nothing is asked for long after that.
    shown: Instant,
    menus: HashMap<rail::Key, FarMenu>,
    /// The words of a reply that went to a computer and of which no word came back, for each agent they were sent to, with how many times it had spoken when they went and the intent they went with, where they
    /// had one. The command may have got there, and then the agent has gone on: the same words sent again are held to that count, and not to what the card was read at since, and go with the same intent, so that
    /// Cursio there types them once (`Shell::reply_far`). Words that the person sends again after the first were told to have got there are another reply, and have another intent.
    unsent_words: HashMap<rail::Key, (String, u64, Option<u64>)>,
    /// The number of the last press or reply that was sent with an intent (`Watching::fresh_intent`).
    intents: u64,
    /// A press waiting for a connection keeps the Thread as well as its last pane number.
    reveal: Option<(String, u32, Option<Anchor>)>,
    /// A start that waits for the Computer it names to be open (`Shell::start_on`).
    start: Option<(String, PageStart)>,
    /// How many asks were made, for tests.
    asks: u32,
}

/// What a Computer's window is asked to start when it is gone to for a start: what is chosen (`agent_list::NEW_THREAD`, `NEW_TAB`, an agent's id or the Terminal's), the folder for it (none:
/// where the shell begins) and the words that came with it.
pub(super) struct PageStart {
    pub(super) id: String,
    pub(super) folder: Option<std::path::PathBuf>,
    pub(super) words: String,
}

impl Watching {
    pub(super) fn new() -> Watching {
        Watching {
            watches: Vec::new(),
            task: None,
            asked_of: Vec::new(),
            shown: Instant::now(),
            menus: HashMap::new(),
            unsent_words: HashMap::new(),
            intents: intent_seed(),
            reveal: None,
            start: None,
            asks: 0,
        }
    }

    /// The choice that was waiting for its computer to be open, if it is on that one.
    pub(super) fn take_start(&mut self, machine: &str) -> Option<PageStart> {
        self.start.take_if(|pending| pending.0 == machine).map(|(_, start)| start)
    }

    pub(super) fn wait_to_start(&mut self, machine: &str, start: PageStart) {
        self.start = Some((machine.to_string(), start));
    }

    /// The pane that was waiting for its computer to be open, if it is on that one.
    pub(super) fn take_reveal(&mut self, machine: &str) -> Option<(u32, Option<Anchor>)> {
        self.reveal.take_if(|pending| pending.0 == machine).map(|(_, pane, anchor)| (pane, anchor))
    }

    pub(super) fn wait_to_reveal(&mut self, machine: &str, pane: u32, anchor: Option<&Anchor>) {
        self.reveal = Some((machine.to_string(), pane, anchor.cloned()));
    }

    /// What waited for the Computer called `machine` to be open is given up: it could not be reached, or the person closed it first. A choice or a press that is kept for the next time it is
    /// reached would start a tab, or take the front, long after the person moved on.
    pub(super) fn drop_waiting(&mut self, machine: &str) {
        let _ = self.take_start(machine);
        let _ = self.take_reveal(machine);
    }

    /// The intent of the next press or reply that is sent with one: a number that is not any that this window made before, for the press or the reply that the person makes now. It is not made from what is
    /// pressed or written, so that two presses or replies that are the same are still two, and it is kept to nothing but telling a send that is made again from one that is made new.
    pub(super) fn fresh_intent(&mut self) -> u64 {
        self.intents = self.intents.wrapping_add(1);
        self.intents
    }
}

/// Where the intents of this window begin: another number for each window, so that two windows that answer the same agent do not make the same one. In a test they begin at 0, so that what was sent can be told exactly.
fn intent_seed() -> u64 {
    if cfg!(test) {
        return 0;
    }
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

#[cfg(test)]
thread_local! {
    /// How long a test lets an ask take on its thread, where it cannot wait for `LIMIT`.
    static LIMIT_IN_TEST: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// Makes `limit()` say `within` on this thread until the guard is dropped (a pass or a panic alike).
#[cfg(all(test, unix))]
pub(super) fn limit_in_test(within: Duration) -> LimitInTest {
    LIMIT_IN_TEST.with(|limit| limit.set(Some(within)));
    LimitInTest
}

#[cfg(all(test, unix))]
pub(super) struct LimitInTest;

#[cfg(all(test, unix))]
impl Drop for LimitInTest {
    fn drop(&mut self) {
        LIMIT_IN_TEST.with(|limit| limit.set(None));
    }
}

/// How long an ask may take: `LIMIT`.
fn limit() -> Duration {
    #[cfg(test)]
    if let Some(within) = LIMIT_IN_TEST.with(std::cell::Cell::get) {
        return within;
    }
    LIMIT
}

/// Runs Cursio on a computer with `args`, for no longer than `LIMIT`: what it printed, or why it could not be run. An ask that is given up on is ended: the connection
/// goes with it, so that a command that was held up on the way cannot arrive after the person was told that it did not get there.
fn far_exec(spec: &MachineConfig, args: &[&str]) -> Result<remote::Executed, String> {
    let (spec, args) = (spec.clone(), args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>());
    // Which ssh it is, is found by the thread that runs it, under the time that it is given; a test says which one stands in for it on its own thread.
    let program = remote::program_for_thread();
    let given_up = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ended = given_up.clone();
    let (told, hear) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = told.send(remote::exec_until(&program(), &spec, &args, false, &ended));
    });
    match hear.recv_timeout(limit()) {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => {
            given_up.store(true, std::sync::atomic::Ordering::SeqCst);
            Err(tr_f!("no answer in {time}", time = crate::elapsed::span(limit().as_secs())))
        }
    }
}

/// The most letters of the one line that the card, the queue and a notice say of what a computer said. The watch keeps its own line of why a
/// computer was not heard from to the same number (`farwatch::MOST_WHY`), so that the line `why_of` makes, exit and all, is not cut again there.
const MOST_LINE: usize = farwatch::MOST_WHY;

/// The first line of what went wrong, whole: ssh's own words come first, and what to do about it after them.
fn line_of(said: &str) -> &str {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it failed without a word");
    // `ssh: connect to host box port 22: Connection refused` is "Connection refused" where the computer is named already. `remote::explain`
    // says it without ssh's own `ssh: ` (fix129, c6), and both are read.
    match line.strip_prefix("ssh: connect to host ").or_else(|| line.strip_prefix("connect to host ")) {
        Some(rest) => rest.rsplit_once(": ").map_or(rest, |(_, why)| why),
        None => line,
    }
}

/// The first line of what went wrong, for a place that has room for one, cut where a whole cluster ends.
fn first_line(said: &str) -> String {
    crate::graphemes::head(line_of(said), MOST_LINE).to_string()
}

/// What a command that ended badly said, in a line: the words of Cursio there, without its name in front of them, and the exit. The exit is
/// what a person looks for, so the words are cut to leave room for it, here and once: nothing cuts the line again after it is made.
fn why_of(done: &remote::Executed) -> String {
    let said = if done.stderr.trim().is_empty() { &done.stdout } else { &done.stderr };
    let line = line_of(said);
    let line = line.strip_prefix("cursio: ").unwrap_or(line);
    let exit = tr_f!(" (exit {code})", code = done.code);
    format!("{}{exit}", crate::graphemes::head(line, MOST_LINE - exit.chars().count()))
}

/// `cursio ps --json` there, as rows.
fn poll(spec: &MachineConfig) -> Result<Vec<farwatch::Row>, String> {
    let done = far_exec(spec, &["ps", "--json"])?;
    if done.code != 0 {
        return Err(why_of(&done));
    }
    farwatch::parse(&done.stdout)
}

/// An answer that did not get there.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NotSent {
    /// One line of at most `MOST_LINE` letters, cut where `away` and `why_of` made it: the card, the queue and a notice say it as it is.
    pub(super) why: String,
    /// No word came back from the computer: ssh could not connect, was refused, was not answered in time, or fell. Whether the command was run there is not known, for a
    /// connection that falls after it was run is told the same as one that fell before: the rail keeps a press for the next time the computer answers (a card of the Board never
    /// does, `sent_far`) and the Board says what is known, no more (`board_says`). False when Cursio there was reached and said no, which is for the person to see.
    pub(super) away: bool,
}

impl NotSent {
    /// What ssh said is the one thing here that is not a line yet: it is made into one, once.
    fn away(why: String) -> NotSent {
        NotSent { why: first_line(&why), away: true }
    }

    fn refused(why: impl Into<String>) -> NotSent {
        NotSent { why: why.into(), away: false }
    }
}

/// What the card of the Board says of a press that did not get its word back, in a line. Where the computer was reached and Cursio there said no, nothing was pressed and the
/// press was not sent. Where no word came back (`NotSent::away`) the command may have been run all the same, by a connection that fell after it was there, or one that was held
/// up on the way and let go: `not sent` would be false when it was, so what is said is what is known.
fn board_says(machine: &str, failed: &NotSent) -> String {
    if failed.away {
        tr_f!("No word back from {machine}; the answer may have got there: {why}", machine = machine, why = failed.why)
    } else {
        tr_f!("Not sent to {machine}: {why}", machine = machine, why = failed.why)
    }
}

/// What is said to an agent, and whether it got there. `intent` is the number that Cursio there carries a held reply or press out once for (`cursio send --intent`, `cursio answer --intent`).
fn send_with(spec: &MachineConfig, pane: u32, job: &FarJob, intent: Option<u64>) -> Result<(), NotSent> {
    send_by_with(&mut |args| far_exec(spec, args), pane, job, intent)
}

/// `send_with` for what has no intent: what the tests of the transport call.
#[cfg(test)]
fn send(spec: &MachineConfig, pane: u32, job: &FarJob) -> Result<(), NotSent> {
    send_with(spec, pane, job, None)
}

/// `send_by_with` for what has no intent: what the tests of the words of a command call.
#[cfg(test)]
fn send_by(there: &mut dyn FnMut(&[&str]) -> Result<remote::Executed, String>, pane: u32, job: &FarJob) -> Result<(), NotSent> {
    send_by_with(there, pane, job, None)
}

/// The same over whatever runs Cursio there, one command for each call: a test answers in the computer's place. An error of `there` is a
/// command that was not run there (`far_exec` says so for ssh's own failures); a command that ended badly is Cursio there saying no. The count that goes in `--said` is what the computer said, as it said it
/// (`farwatch::told`: the window may have made it another number for a link, and Cursio there is never given that). The `intent` goes only where a count does, in the same command: an intent is for what is
/// held to a count, and a Cursio from before it refuses the word and does nothing, which is told as an update (`update Cursio there`) and is not asked again without.
fn send_by_with(there: &mut dyn FnMut(&[&str]) -> Result<remote::Executed, String>, pane: u32, job: &FarJob, intent: Option<u64>) -> Result<(), NotSent> {
    let pane = pane.to_string();
    let mut ended = |args: &[&str]| {
        let done = there(args).map_err(NotSent::away)?;
        if done.code == 0 { Ok(()) } else { Err(NotSent::refused(why_of(&done))) }
    };
    match job {
        FarJob::Choose { option, label, said } => {
            // One call, which reads what it asks there and presses the option only when that option is `label`: it may have moved on,
            // or been answered at the keyboard, and keys for a question that is not there would be typed into whatever the agent shows
            // instead. A call to read it and another to press were two readings, with the question free to change between them. With `said` the
            // call is held to the question as the agent had it when the press was picked as well: one that is asked in the same words after it, by
            // the time a command that was held up on the way is there, has the agent's count moved on, and is refused with the offers the same.
            let (number, said_words) = ((option + 1).to_string(), said.map(|said| farwatch::told(said).to_string()));
            let intent_words = intent.map(|intent| intent.to_string());
            let mut args = vec!["answer", "--label", label.as_str()];
            if let Some(said_words) = &said_words {
                args.extend(["--said", said_words.as_str()]);
                if let Some(intent_words) = &intent_words {
                    args.extend(["--intent", intent_words.as_str()]);
                }
            }
            args.extend([pane.as_str(), number.as_str()]);
            let done = there(&args).map_err(NotSent::away)?;
            match done.code {
                0 => Ok(()),
                1 if done.stderr.contains("nothing is being asked") => Err(NotSent::refused(tr!("nothing is being asked there any more"))),
                1 => Err(NotSent::refused(tr!("it asks something else now"))),
                // A Cursio there from before `--label` (or `--said`) does not know the word, and presses nothing: it is not asked again as two calls.
                _ if done.stderr.contains("--label")
                    || (said.is_some() && done.stderr.contains("--said"))
                    || (said.is_some() && intent.is_some() && done.stderr.contains("--intent")) =>
                {
                    Err(NotSent::refused(tr!("update Cursio there")))
                }
                _ => Err(NotSent::refused(why_of(&done))),
            }
        }
        FarJob::Text { text, said } => {
            // Words that answer what the agent asks are typed as the person's own (an agent that waits refuses any others) and only while the agent has said as many times as it had when the
            // question was read: Cursio there checks it as it types, so a command that was held up on the way, or sent again after one whose word back was lost, never lands on the next
            // question or after the first was typed. Words that answer nothing go as plain words, which Cursio there refuses where the agent has come to wait.
            let said_words = said.map(|said| farwatch::told(said).to_string());
            let intent_words = intent.map(|intent| intent.to_string());
            let mut args = vec!["send"];
            if let Some(said_words) = &said_words {
                args.extend(["--force", "--said", said_words.as_str()]);
                if let Some(intent_words) = &intent_words {
                    args.extend(["--intent", intent_words.as_str()]);
                }
            }
            args.extend(["--", pane.as_str(), text.as_str()]);
            let done = there(&args).map_err(NotSent::away)?;
            match done.code {
                0 => Ok(()),
                1 if said.is_some() => Err(NotSent::refused(tr!("it asks something else now"))),
                // A Cursio there from before `--said` does not know the word, and types nothing.
                _ if said.is_some() && (done.stderr.contains("--said") || (intent.is_some() && done.stderr.contains("--intent"))) => {
                    Err(NotSent::refused(tr!("update Cursio there")))
                }
                _ => Err(NotSent::refused(why_of(&done))),
            }
        }
        FarJob::Stop => ended(&["keys", "--", &pane, "esc"]),
    }
}

impl Shell {
    // ---- which computers, and who has their agents ------------------------------------------------------------------

    /// Whether the window talks to the computer over its own session: its chip is there and ready. What it says of the
    /// agents is then the workspace's, and nothing is asked by this.
    fn linked(&self, name: &str, cx: &App) -> bool {
        self.machines.read(cx).chips.iter().any(|chip| chip.name.as_ref() == name && chip.status == Status::Ready)
    }

    /// Whether the agents of a computer are what it is asked, and not what its workspace says: it is watched, and the window
    /// has no session of its own with it (it is not open, or is being reached, or the link dropped).
    pub(super) fn is_polled(&self, name: &str, cx: &App) -> bool {
        self.far.watches.iter().any(|watch| watch.name == name) && !self.linked(name, cx)
    }

    /// The same for the agent a key names.
    pub(super) fn is_far(&self, key: &rail::Key, cx: &App) -> bool {
        key.0.as_deref().is_some_and(|name| self.is_polled(name, cx))
    }

    /// The computers that are asked about and cannot be reached now (the ones that the rail has one entry for, `far_agents`): what waits there is for nobody to answer from here.
    pub(super) fn computers_away(&self, cx: &App) -> Vec<&str> {
        self.far.watches.iter().filter(|watch| watch.unreachable() && !self.linked(&watch.name, cx)).map(|watch| watch.name.as_str()).collect()
    }

    /// What the rail has of the computers that are asked: their agents, and the entries of those that cannot be reached.
    pub(super) fn far_agents(&self, cx: &App) -> (Vec<rail::Agent>, Vec<rail::Agent>) {
        let now = Instant::now();
        let (mut agents, mut away) = (Vec::new(), Vec::new());
        for watch in &self.far.watches {
            if self.linked(&watch.name, cx) {
                continue;
            }
            agents.extend(watch.agents(now));
            away.extend(watch.gone(now));
        }
        (agents, away)
    }

    /// How many agents of the computers that are asked wait for the user.
    pub(super) fn far_waiting(&self, cx: &App) -> usize {
        self.far.watches.iter().filter(|watch| !self.linked(&watch.name, cx)).map(Watch::waiting).sum()
    }

    // ---- the config says which ---------------------------------------------------------------------------------------

    /// The computers whose agents the window asks about by itself: each that says `watch = true` in its entry, less the ones that were disconnected (`computers_disconnected`, b4147), of which
    /// nothing is asked.
    pub(super) fn wanted_watches(config: &crate::config::Config) -> Vec<String> {
        config
            .machines
            .iter()
            .filter(|machine| machine.watch && !crate::machines::presence::is_in(&config.computers_disconnected, &machine.name))
            .map(|machine| machine.name.clone())
            .collect()
    }

    /// Puts what is watched in order with the config: a computer that has `watch = true` is asked, and one that had it and has
    /// not any more is let go of.
    pub(super) fn sync_watches(&mut self, window: &Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let wanted = Self::wanted_watches(&self.config);
        self.far.watches.retain(|watch| wanted.contains(&watch.name));
        for name in wanted {
            if !self.far.watches.iter().any(|watch| watch.name == name) {
                self.far.watches.push(Watch::new(&name, now));
            }
        }
        self.far.menus.retain(|key, _| key.0.as_deref().is_some_and(|name| self.far.watches.iter().any(|watch| watch.name == name)));
        self.far.task = None;
        self.wake_watching(window, cx);
    }

    // ---- the loop that asks ----------------------------------------------------------------------------------------

    /// Begins the loop that asks, when there is something to wait for and it is not running. Cheap to call as often as the
    /// rail is put in order: all it does then is look. What is asked changes when a computer is opened or closed, or its link
    /// drops or comes back: the loop is begun again then, to ask what has to be asked now.
    pub(super) fn wake_watching(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.far.watches.is_empty() {
            self.far.task = None;
            return;
        }
        let now = Instant::now();
        if self.visible || self.rail.visible() {
            self.far.shown = now;
        }
        let asked_of: Vec<String> =
            self.far.watches.iter().filter(|watch| !self.linked(&watch.name, cx)).map(|watch| watch.name.clone()).collect();
        if asked_of != self.far.asked_of {
            self.far.asked_of = asked_of;
            self.far.task = None;
        }
        // Back after a long time away: what was left unasked is asked now.
        if now.saturating_duration_since(self.far.shown) < farwatch::AWAY {
            for watch in &mut self.far.watches {
                if watch.due.is_none() && !watch.asking && watch.stuck.is_none() {
                    watch.due = Some(now);
                }
            }
        }
        if self.far.task.is_some() {
            return;
        }
        // Nothing is to be asked, now or later: no loop. (An answer that is on its way, or a click on "Try again", begins it.)
        let to_ask = self.far.watches.iter().any(|watch| watch.due.is_some() && !watch.asking && !self.linked(&watch.name, cx));
        if !to_ask {
            return;
        }
        self.far.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                let wait = this.update_in(cx, |this, window, cx| this.ask_what_is_due(window, cx));
                match wait {
                    Ok(Some(wait)) => cx.background_executor().timer(wait).await,
                    _ => break,
                }
            }
        }));
    }

    /// Asks the computers that are due, and says how long to wait for the next; none when there is nothing to wait for.
    fn ask_what_is_due(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Duration> {
        let now = Instant::now();
        if self.visible || self.rail.visible() {
            self.far.shown = now;
        }
        let away = now.saturating_duration_since(self.far.shown);
        let mut next: Option<Instant> = None;
        let mut due = Vec::new();
        for (at, watch) in self.far.watches.iter().enumerate() {
            if watch.asking || self.linked(&watch.name, cx) {
                continue;
            }
            match watch.due {
                Some(when) if when <= now => due.push(at),
                Some(when) => next = Some(next.map_or(when, |soonest| soonest.min(when))),
                None => {}
            }
        }
        for at in due {
            if away >= farwatch::AWAY {
                // Nobody has looked at anything for an hour: not asked, until something is shown again.
                self.far.watches[at].due = None;
            } else {
                self.ask(at, window, cx);
            }
        }
        match next {
            Some(when) => Some(when.saturating_duration_since(now).max(Duration::from_millis(500))),
            None => {
                // Nothing is waited for; the answers that are on their way begin the loop again.
                if let Some(task) = self.far.task.take() {
                    task.detach();
                }
                None
            }
        }
    }

    /// Asks one computer what panes it has.
    fn ask(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        let name = self.far.watches[at].name.clone();
        let Some(spec) = self.config.machines.iter().find(|machine| machine.name == name).cloned() else {
            return;
        };
        self.far.watches[at].asking = true;
        self.far.watches[at].due = None;
        self.far.asks += 1;
        cx.spawn_in(window, async move |this, cx| {
            let said = cx.background_executor().spawn(async move { poll(&spec) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.heard(&name, said, window, cx));
        })
        .detach();
    }

    /// Whether the computer of the agent `key` says that it carries input out once for an intent, as the row of that agent in its last poll says it (`farwatch::Row::once`). The row that is read is the one of that
    /// computer and that pane: nothing that another computer said, or that it said of another pane, is read for it.
    pub(super) fn far_once(&self, key: &rail::Key) -> bool {
        self.far.watches.iter().find(|watch| key.0.as_deref() == Some(watch.name.as_str())).is_some_and(|watch| watch.once_of(key.1))
    }

    /// A computer answered, or could not: the rail follows, what asks is told once, and the next ask is put off as long as
    /// it takes.
    fn heard(&mut self, name: &str, said: Result<Vec<farwatch::Row>, String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.far.watches.iter().position(|watch| watch.name == name) else {
            return;
        };
        let now = Instant::now();
        let away = now.saturating_duration_since(self.far.shown);
        let before = self.far.watches[at].news();
        let reached = said.is_ok();
        let asks = self.far.watches[at].answered(said, now);
        self.far.watches[at].schedule(now, Some(away));
        let changed = !asks.is_empty() || self.far.watches[at].news() != before;
        for ask in &asks {
            let settings = &self.config.notifications;
            // What waits for the user is told by the queue (`sync_asks`, just below): once, under a name that can be taken away again.
            // What failed or finished there is told as the grid says: a banner by its cell, a tone by its own.
            if ask.kind != notify::Kind::Waiting && !notify::window_active(window) && !self.linked(name, cx) {
                let Some(state) = ask.kind.grid_state() else {
                    continue;
                };
                let note = farwatch::note_of(name, ask);
                if crate::config::grid::fires_in(state, crate::config::grid::Way::Banner, settings, self.config.dock()) {
                    self.notifier.deliver(note.clone(), cx);
                }
                if crate::config::grid::tone_in(state, settings, settings) {
                    self.play_tone(state, &note);
                }
            }
        }
        self.flash_if_asked(window);
        // The loop waits for what is next; this answer may have made that sooner.
        self.far.task = None;
        self.wake_watching(window, cx);
        // While agents work it is asked every few seconds: an answer that says what the last one said draws nothing.
        if changed {
            self.refresh_attention(window, cx);
            self.refresh_rail(window, cx);
            cx.notify();
        }
        // The computer is back: an answer that could not be sent to it goes now, if the ask is still what it was (see `waiting::Queue::retry`).
        if reached {
            self.send_kept(name, window, cx);
        }
    }

    /// Ask it again now (the entry of a computer that cannot be reached has a button for that, and so has an answer that was
    /// sent: what it did shows soon).
    pub(super) fn ask_soon(&mut self, name: &str, in_secs: u64, window: &Window, cx: &mut Context<Self>) {
        if let Some(watch) = self.far.watches.iter_mut().find(|watch| watch.name == name) {
            watch.stuck = None;
            if !watch.asking {
                watch.due = Some(Instant::now() + Duration::from_secs(in_secs));
            }
            self.far.task = None;
            self.wake_watching(window, cx);
        }
    }

    // ---- the card of an agent that is not open -------------------------------------------------------------------------

    /// What the card of a waiting agent of a computer that is not open asks: read there when the card is open, once for
    /// each thing it asks.
    pub(super) fn read_far_menu(&mut self, agents: &[rail::Agent], window: &Window, cx: &mut Context<Self>) {
        let Some(key) = self.rail_card.clone() else {
            return;
        };
        let Some(agent) = agents.iter().find(|agent| agent.key == key) else {
            return;
        };
        if agent.look != Look::Waiting || !self.is_far(&key, cx) {
            return;
        }
        let said = agent.message.clone().unwrap_or_default();
        // The words can be the same while the question is not: a count of what the agent has said that has moved since the offers were read is another question (`FarMenu::count`).
        let count = self.status_serial_of(&key, cx);
        if self.far.menus.get(&key).is_some_and(|have| have.said == said && have.count == count) {
            return;
        }
        let Some(spec) = key.0.as_deref().and_then(|name| self.config.machines.iter().find(|machine| machine.name == name)).cloned()
        else {
            return;
        };
        self.far.menus.insert(key.clone(), FarMenu { said: said.clone(), count, menu: None });
        cx.spawn_in(window, async move |this, cx| {
            let pane = key.1.to_string();
            let read = cx.background_executor().spawn(async move { far_exec(&spec, &["answer", &pane]) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(have) = this.far.menus.get_mut(&key)
                    && have.said == said
                    && have.count == count
                {
                    have.menu = read.ok().filter(|done| done.code == 0).and_then(|done| farwatch::menu_of(&done.stdout));
                }
                this.refresh_rail(window, cx);
            });
        })
        .detach();
    }

    /// What the card of an agent of a computer that is not open asks, as it was read.
    pub(super) fn far_menu_of(&self, key: &rail::Key) -> Option<menu::Menu> {
        self.far.menus.get(key).and_then(|have| have.menu.clone())
    }

    /// How many times the agent had spoken when what its card asks was read, as its computer said it: none where it did not say (`FarMenu::count`). What a press on the card is held to.
    pub(super) fn far_menu_count(&self, key: &rail::Key) -> Option<u64> {
        self.far.menus.get(key).and_then(|have| have.count)
    }

    // ---- what the card does to an agent of a computer that is not open -----------------------------------------------

    /// What is picked on the card, sent now over ssh. The card says that it is on its way, and when it did not get there it
    /// says why; it is never kept to be sent later, for a "yes" that arrives after the question changed is worse than none. `origin` is what the
    /// press was, as it is now: the send ends as that press and as that ask, whatever is picked meanwhile.
    pub(super) fn send_far(&mut self, held: rail::Pending, job: FarJob, close_card: bool, origin: Origin, window: &Window, cx: &mut Context<Self>) {
        let spec = held.key.0.as_deref().and_then(|name| self.config.machines.iter().find(|machine| machine.name == name)).cloned();
        let (key, serial, intent) = (held.key.clone(), held.serial, origin.intent);
        // Words are the person's own and the note on the card does not keep them: where they do not get there they are the agent's reply again (`words_back`).
        let words = match &job {
            FarJob::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        self.rail_pending_task = None;
        self.rail_pending = Some(pending_for_send_far(held, spec.is_some()));
        let Some(spec) = spec else {
            // The computer is not in the settings file any more: nothing is sent, and the ask that was taken for it is given back.
            if let Some(ask) = &origin.ask {
                self.asks.unsent(&key, ask, tr!("that computer is not in the settings file"), false);
            }
            self.refresh_rail(window, cx);
            // After the card has turned its field away to the note: it would else forget the words that are given back to it.
            if let Some(words) = &words {
                self.words_back(&key, words, window, cx);
            }
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let pane = key.1;
            let sent = cx.background_executor().spawn(async move { send_with(&spec, pane, &job, intent) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.sent_far(&key, serial, close_card, origin, words, sent, window, cx));
        })
        .detach();
    }

    /// What came of it. `words` are what the person wrote, when what was sent is words.
    #[allow(clippy::too_many_arguments)]
    fn sent_far(
        &mut self,
        key: &rail::Key,
        serial: u64,
        close_card: bool,
        origin: Origin,
        words: Option<String>,
        sent: Result<(), NotSent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mine = self.rail_pending.as_ref().is_some_and(|held| held.serial == serial);
        // An answer that a card of the Board picked is told to that card, which else says that it is sending it until its note is over; and it is never
        // kept to be sent when the computer answers again: a person who pressed it on the Board presses it again on the question that is there then.
        // What the press was is what the send was given (`origin`): the shell's slot is the latest press's, and this news may be of an earlier one.
        self.rail_from_board = self.rail_from_board.filter(|picked| *picked != serial);
        let from_board = origin.board;
        // Words that did not get there are the person's own, whatever card is open now: the note says that they did not go, and they are
        // the agent's reply again, once the card has been put in order with the note (`words_back`).
        let words = words.filter(|_| sent.is_err());
        match sent {
            Ok(()) => {
                if let Some(ask) = &origin.ask {
                    self.asks.delivered(key, ask, Instant::now());
                }
                if mine {
                    self.rail_pending = None;
                }
                self.far.menus.remove(key);
                // Words of which no word came back before are typed now, once: nothing is left to hold to the count that they were sent at.
                self.far.unsent_words.remove(key);
                if from_board {
                    self.told_the_board(key, &board_answer::Typed::Over, cx);
                }
                if close_card && self.rail_card.as_ref() == Some(key) {
                    self.rail_card = None;
                    self.move_on(key, cx);
                }
                // What it did shows soon: the computer is asked about its agents again.
                if let Some(name) = &key.0 {
                    self.ask_soon(name, 1, window, cx);
                }
            }
            Err(failed) => {
                // The ask is still asked, and it is the same one: it goes back to the queue as it was, which is what keeps it from being
                // told of again as a new one. When nothing came back from the computer and the press went with an intent, the answer of the rail stays with it, and the card says that it will be
                // sent again (it is drawn from the queue); the watcher goes on asking the computer, and the answer goes when it is back, with the same intent. A press of the
                // Board is not kept, and when no word came back it is not said to be unsent either: it may have got there, and then it is the person who
                // sees the agent go on, or ask again, and presses on what is there (the computer refuses a press for a question that is not the one that is asked, `FarJob::Choose`).
                if from_board {
                    let machine = key.0.as_deref().unwrap_or(tr!("this computer"));
                    self.told_the_board(key, &board_answer::Typed::Refused(board_says(machine, &failed)), cx);
                }
                let honest = board_says(key.0.as_deref().unwrap_or(tr!("this computer")), &failed);
                let away = failed.away;
                let why = failed.why;
                // Words of which no word came back may have got there, and then the agent goes on: the same words sent again are held to the count that these were sent at, and go with the intent that these had, so
                // that Cursio there types them once (`reply_far`).
                if away && let (Some(words), Some(said)) = (&words, origin.said) {
                    self.far.unsent_words.insert(key.clone(), (words.clone(), said, origin.intent));
                }
                // A press of the rail is kept to be sent again when the computer answers only where it was sent with an intent: Cursio there makes a press once for its intent, so the second send does not press
                // again if the first did get there and only its word back was lost. One that has none (the computer does not say that it carries input out once) may have been made, nothing there could tell, and it is
                // never sent again of itself: the person is told what is known, as the Board is, and presses it again on the question that is there then.
                let keep = away && !from_board && origin.intent.is_some();
                let given_back = origin.ask.as_ref().is_some_and(|ask| self.asks.unsent(key, ask, &why, keep));
                if given_back && keep {
                    // What it was picked for stays with it: when the computer is back, the answer goes only if the agent has said nothing since (`send_kept`), and with its intent.
                    self.asks.bind_kept(key, origin.said, origin.intent);
                    if mine {
                        self.rail_pending = None;
                    }
                } else if away && (from_board || (words.is_none() && origin.ask.is_some() && origin.intent.is_none())) {
                    // The card of the Board has said what is known. The rail's note would say `Not sent`, and it may have been: a press of the rail that is not kept says what is known in a line of the rail.
                    if mine {
                        self.rail_pending = None;
                    }
                    if !from_board {
                        self.voice.notice(honest, Instant::now());
                    }
                } else {
                    match self.rail_pending.as_mut().filter(|_| mine) {
                        Some(held) if away => held.stage = rail::Stage::Unconfirmed(why),
                        Some(held) => held.stage = rail::Stage::Failed(why),
                        // Another answer was picked meanwhile, and the card has nothing to show this on: it is said anyway.
                        None => {
                            self.notifier.announce(tr!("Cursio"), &honest, cx);
                        }
                    }
                }
            }
        }
        self.refresh_rail(window, cx);
        if let Some(words) = &words {
            self.words_back(key, words, window, cx);
        }
    }

    /// Words from the card to an agent of a computer that is not open. `typed` is what they are for the agent (`typed_on_card`): where they answer what it asks they are for the question that
    /// the card was read at, and go with how many times the agent had spoken then (`FarJob::Text`). The poll may have brought another count since, and the agent has gone on: what was written
    /// for the question before is not typed in answer to the one that is asked now, though it be asked in the same words, and the person has the words back to send when they have seen it.
    pub(super) fn reply_far(&mut self, key: &rail::Key, text: &str, typed: Typed, window: &mut Window, cx: &mut Context<Self>) {
        // The same words that were sent a moment ago and of which no word came back are for the question that they were sent to, whatever the card is read at now: the first may have got
        // there, and then the agent has gone on, and sent again they would be a line that nobody asked for, and the same line twice.
        let sent_before = match self.far.unsent_words.get(key) {
            Some((words, said, intent)) if words == text => Some((*said, *intent)),
            _ => None,
        };
        // It is held to once: a person who is told that the question is another sends the words again, knowing that, and that send is for the question that is asked now.
        if sent_before.is_some() {
            self.far.unsent_words.remove(key);
        }
        let said = match sent_before {
            Some((said, _)) => Some(said),
            None if typed == Typed::Answer => self.far_menu_count(key).or_else(|| self.status_serial_of(key, cx)),
            None => None,
        };
        if let Some(said) = said
            && self.status_serial_of(key, cx).is_some_and(|now| now != said)
        {
            self.give_words_back(key, text, tr!("it asks something else now").to_string(), window, cx);
            return;
        }
        // Words that answer a question go with an intent where the computer of that agent says that it carries input out once for one (`farwatch::Row::once`). Words that are sent again after no word came back
        // go with the intent that they had, and so are typed once; words that the person writes or sends anew are another reply, with another intent, though they be the same words for the same count.
        let intent = match sent_before {
            Some((_, Some(intent))) if self.far_once(key) => Some(intent),
            // They went with an intent to a computer that does not say now that it carries input out once: it is another server, or a build that went back, and nothing there could tell whether they were typed.
            Some((_, Some(_))) => {
                self.give_words_back(key, text, tr!("it asks something else now").to_string(), window, cx);
                return;
            }
            Some((_, None)) => None,
            None if said.is_some() && self.far_once(key) => Some(self.far.fresh_intent()),
            None => None,
        };
        self.rail_answers += 1;
        let title = self.rail.state.read(cx).agents.iter().find(|agent| &agent.key == key).map(|agent| agent.title().to_string());
        let held = rail::Pending {
            key: key.clone(),
            title: title.unwrap_or_else(|| tr!("the agent").to_string()),
            option: 0,
            label: text.to_string(),
            hold: 0.0,
            serial: self.rail_answers,
            stage: rail::Stage::Sending,
        };
        self.send_far(held, FarJob::Text { text: text.to_string(), said }, true, Origin { board: false, ask: None, said, intent }, window, cx);
    }

    /// Esc to an agent of a computer that is not open.
    pub(super) fn stop_far(&mut self, key: &rail::Key, window: &Window, cx: &mut Context<Self>) {
        self.rail_answers += 1;
        let title = self.rail.state.read(cx).agents.iter().find(|agent| &agent.key == key).map(|agent| agent.title().to_string());
        let held = rail::Pending {
            key: key.clone(),
            title: title.unwrap_or_else(|| tr!("the agent").to_string()),
            option: 0,
            label: tr!("Stop").to_string(),
            hold: 0.0,
            serial: self.rail_answers,
            stage: rail::Stage::Sending,
        };
        self.send_far(held, FarJob::Stop, false, Origin::default(), window, cx);
    }

    // ---- what a click does to an agent of a computer that is not open ----------------------------------------------

    /// Brings a pane of a computer to the front when the computer is not open: it is opened (the window connects, as it does
    /// for a chip) and the pane is shown once it is there.
    pub(super) fn reveal_when_open(&mut self, name: &str, pane: u32, anchor: Option<&Anchor>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.machines.iter().any(|machine| machine.name == name) {
            return;
        }
        // The entry of a computer that cannot be reached is no pane: it is only opened.
        if pane != rail::UNREACHABLE {
            self.far.wait_to_reveal(name, pane, anchor);
        }
        self.open_machine(name, true, window, cx);
        self.show(window, cx);
    }

    /// The Computer `name` is gone to for a start (`WorkspaceEvent::StartOnComputer`): that Computer comes to the front and what is chosen is
    /// started in its own window. One that is open starts it at once; one that is being reached or is not open is opened (the window connects, as it does for a chip) and the choice waits
    /// for it (`connected`); one that cannot be reached is shown as it is, and nothing is started. A name that is no Computer of the settings is no place to start in.
    pub(super) fn start_on(&mut self, name: &str, start: PageStart, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.list.iter().position(|machine| machine.name == name);
        if let Some(ix) = at
            && let Slot::Ready { workspace, .. } = &self.list[ix].slot
        {
            let workspace = workspace.clone();
            self.select(ix, window, cx);
            workspace.update(cx, |workspace, cx| workspace.start_choice(&start.id, start.folder, &start.words, window, cx));
            return;
        }
        if at.is_none() && !self.config.machines.iter().any(|machine| machine.name == name) {
            return;
        }
        self.far.wait_to_start(name, start);
        self.open_machine(name, true, window, cx);
    }

    // ---- for tests -------------------------------------------------------------------------------------------------------

    /// What is watched, for the report of the rail.
    pub(super) fn watching_report(&self, cx: &App) -> String {
        let mut out = String::new();
        let now = Instant::now();
        for watch in &self.far.watches {
            let when = match watch.due {
                Some(due) if due > now => format!("in {}", crate::elapsed::span(due.saturating_duration_since(now).as_secs())),
                Some(_) => "now".to_string(),
                None if watch.asking => "asking".to_string(),
                None => "never".to_string(),
            };
            out.push_str(&format!(
                "watching: {} | {} | {} | agents {} | errors {} | next {} | cadence {}s\n",
                watch.name,
                if self.linked(&watch.name, cx) {
                    "linked"
                } else if watch.unreachable() {
                    "unreachable"
                } else if watch.heard.is_some() {
                    "reachable"
                } else {
                    "unasked"
                },
                if watch.stuck.is_some() { "stuck" } else { "free" },
                watch.agents(now).len(),
                watch.errors,
                when,
                farwatch::next_poll(watch.busy(), None, 0).map_or(0, |pause| pause.as_secs()),
            ));
        }
        if !self.far.watches.is_empty() {
            out.push_str(&format!("asks: {}\n", self.far.asks));
        }
        out
    }
}

fn pending_for_send_far(held: rail::Pending, configured: bool) -> rail::Pending {
    let stage = if configured {
        rail::Stage::Sending
    } else {
        rail::Stage::Failed(tr!("that computer is not in the settings file").to_string())
    };
    rail::Pending { stage, ..held }
}

#[cfg(test)]
mod hostile_tests;
// What the card does with words that did not get to a computer, over stand-in Threads and the card as it is drawn.
#[cfg(all(test, feature = "offscreen"))]
mod words_back_tests;
// A far computer that is a folder of the test (a stand-in for ssh and for the Cursio there), what goes over the transport against it, and an answer from the Board over both.
#[cfg(all(test, unix))]
mod far_computer_tests;
#[cfg(all(test, unix))]
mod far_transport_tests;
#[cfg(all(test, feature = "offscreen", unix))]
mod remote_reply_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_went_wrong_is_said_in_a_line_and_ssh_does_not_name_the_computer_twice() {
        assert_eq!(first_line("ssh: connect to host box port 22: Connection refused\n\nme@box cannot be reached."), "Connection refused");
        // What `remote::explain` makes of that line (it takes ssh's own `ssh: ` off) is read the same way.
        assert_eq!(first_line(&remote::explain("ssh: connect to host box port 22: Connection refused", "me@box")), "Connection refused");
        assert_eq!(first_line("\n  me@box: Permission denied (publickey).\nmore"), "me@box: Permission denied (publickey).");
        assert_eq!(first_line(""), "it failed without a word");
        assert_eq!(first_line(&"x".repeat(300)).len(), 140);
        let done = remote::Executed { code: 1, stdout: String::new(), stderr: "cursio: there is no pane 3\n".to_string() };
        assert_eq!(why_of(&done), "there is no pane 3 (exit 1)");
        let said_on_stdout = remote::Executed { code: 2, stdout: "nothing is being asked\n".to_string(), stderr: String::new() };
        assert_eq!(why_of(&said_on_stdout), "nothing is being asked (exit 2)");
    }

    fn said(code: i32, stderr: &str) -> remote::Executed {
        remote::Executed { code, stdout: String::new(), stderr: stderr.to_string() }
    }

    #[test]
    fn an_option_is_chosen_on_another_computer_in_one_call_that_checks_and_presses_and_never_in_two() {
        let choose = FarJob::Choose { option: 1, label: "No, \"never\"".to_string(), said: None };
        // The same press of a card of the Board, held to the question as the agent had it when it was picked.
        let bound = FarJob::Choose { option: 1, label: "No, \"never\"".to_string(), said: Some(12) };
        let moved = "cursio: it asks something else now: option 2 of pane 7 is not the one that was picked\n";
        let nothing = "cursio: nothing is being asked in pane 7 (what it shows is in `cursio read 7`)\n";
        let said_something = "cursio: it asks something else now: pane 7 has said something since option 2 was picked\n";
        for (job, said_word, code, stderr, wanted) in [
            (&choose, None, 0, "", Ok(())),
            (&choose, None, 1, moved, Err("it asks something else now")),
            (&choose, None, 1, nothing, Err("nothing is being asked there any more")),
            // A Cursio from before `--label` refuses the word, and has pressed nothing: it is told to be updated, and not tried again.
            (&choose, None, 2, "cursio: --label is not an option of this command\n", Err("update Cursio there")),
            (&choose, None, 2, "cursio: there is no pane 7\n", Err("there is no pane 7 (exit 2)")),
            // The press that is held to a question says so in the same one call, between the label and the pane. Cursio there refuses it where the agent has said
            // more since, with the offers the same, and one from before `--said` has pressed nothing either: it is told to be updated, and not asked again without.
            (&bound, Some("12"), 0, "", Ok(())),
            (&bound, Some("12"), 1, said_something, Err("it asks something else now")),
            (&bound, Some("12"), 1, nothing, Err("nothing is being asked there any more")),
            (&bound, Some("12"), 2, "cursio: --said is not an option of this command\n", Err("update Cursio there")),
        ] {
            let calls = std::cell::RefCell::new(Vec::<Vec<String>>::new());
            let sent = send_by(
                &mut |args| {
                    calls.borrow_mut().push(args.iter().map(|arg| arg.to_string()).collect());
                    Ok(said(code, stderr))
                },
                7,
                job,
            );
            assert_eq!(sent.map_err(|failed| (failed.why, failed.away)), wanted.map_err(|why| (why.to_string(), false)), "exit {code}: {stderr}");
            let mut want: Vec<String> = ["answer", "--label", "No, \"never\""].map(str::to_string).to_vec();
            if let Some(said_word) = said_word {
                want.extend(["--said", said_word].map(str::to_string));
            }
            want.extend(["7", "2"].map(str::to_string));
            assert_eq!(*calls.borrow(), vec![want], "one call, with the words of the option in it, for exit {code}");
        }
        // A computer that cannot be reached is not asked a second time either, whichever press it is.
        for job in [&choose, &bound] {
            let mut asked = 0;
            let sent = send_by(&mut |_| { asked += 1; Err("no answer in 50 s".to_string()) }, 7, job);
            assert_eq!((sent, asked), (Err(NotSent { why: "no answer in 50 s".to_string(), away: true }), 1));
        }
        // Words and Esc that no word came back for are the same: `away`, and the computer is not asked a second time.
        let words = send_by(&mut |_| Err("Connection refused".to_string()), 7, &FarJob::Text { text: "hi".into(), said: None });
        assert_eq!(words, Err(NotSent { why: "Connection refused".to_string(), away: true }));
        let refused = send_by(&mut |_| Ok(said(2, "cursio: there is no pane 7\n")), 7, &FarJob::Stop);
        assert_eq!(refused, Err(NotSent { why: "there is no pane 7 (exit 2)".to_string(), away: false }));
    }

    #[test]
    fn a_press_that_got_no_word_back_is_not_said_to_be_unsent_and_one_that_was_refused_is() {
        // Cursio there was reached and said no: nothing was pressed, and it is not sent.
        let refused = board_says("box", &NotSent::refused("it asks something else now"));
        assert!(refused.contains("Not sent") && refused.contains("box") && refused.contains("it asks something else now"), "{refused}");
        // No word came back: the command may have been run there, so the Board does not say that it was not sent, and says what the connection said.
        let lost = board_says("box", &NotSent::away("Connection reset by peer".to_string()));
        assert!(!lost.contains("Not sent") && lost.contains("box") && lost.contains("Connection reset by peer"), "{lost}");
    }

    #[test]
    fn words_and_esc_are_sent_in_one_command_as_before() {
        let mut calls = Vec::<Vec<String>>::new();
        let mut record = |args: &[&str]| {
            calls.push(args.iter().map(|arg| arg.to_string()).collect());
            Ok(said(0, ""))
        };
        assert_eq!(send_by(&mut record, 3, &FarJob::Text { text: "yes, please".into(), said: None }), Ok(()));
        assert_eq!(send_by(&mut record, 3, &FarJob::Stop), Ok(()));
        assert_eq!(calls, [vec!["send", "--", "3", "yes, please"], vec!["keys", "--", "3", "esc"]]);
    }

    #[test]
    fn words_that_answer_a_question_are_sent_in_one_command_held_to_how_often_the_agent_had_spoken() {
        let held = FarJob::Text { text: "-1 is what I mean".into(), said: Some(12) };
        let moved = "cursio: it asks something else now: pane 7 has said something since the words were written\n";
        for (code, stderr, wanted) in [
            (0, "", Ok(())),
            // The agent has said more since: nothing was typed, and what was written is for the question before.
            (1, moved, Err("it asks something else now")),
            // A Cursio from before `--said` refuses the word and types nothing: it is told to be updated, and not asked again without the count.
            (2, "cursio: --said is not an option of this command\n", Err("update Cursio there")),
            (2, "cursio: there is no pane 7\n", Err("there is no pane 7 (exit 2)")),
            // What the typing there says of a pane that waits for someone else is its own word, as it always was.
            (2, "cursio: refused: the user is typing in that pane\n", Err("refused: the user is typing in that pane (exit 2)")),
        ] {
            let calls = std::cell::RefCell::new(Vec::<Vec<String>>::new());
            let sent = send_by(
                &mut |args| {
                    calls.borrow_mut().push(args.iter().map(|arg| arg.to_string()).collect());
                    Ok(said(code, stderr))
                },
                7,
                &held,
            );
            assert_eq!(sent.map_err(|failed| (failed.why, failed.away)), wanted.map_err(|why| (why.to_string(), false)), "exit {code}: {stderr}");
            // The words go as one word of the command after `--`, whatever they begin with, and the count and the force come before it.
            let want: Vec<String> = ["send", "--force", "--said", "12", "--", "7", "-1 is what I mean"].map(str::to_string).to_vec();
            assert_eq!(*calls.borrow(), vec![want], "one call, held to the count, for exit {code}");
        }
        // Words that were sent and of which no word came back are not sent a second time by this: the person has them back, and the same words go again held to the count that these went at.
        let mut asked = 0;
        let sent = send_by(&mut |_| { asked += 1; Err("no answer in 50 s".to_string()) }, 7, &held);
        assert_eq!((sent, asked), (Err(NotSent { why: "no answer in 50 s".to_string(), away: true }), 1));
    }

    #[test]
    fn a_press_or_a_reply_goes_with_its_intent_only_where_it_is_held_to_a_count() {
        let choose = FarJob::Choose { option: 0, label: "Yes".to_string(), said: Some(12) };
        let text = FarJob::Text { text: "go on".into(), said: Some(12) };
        let unheld = FarJob::Text { text: "hello".into(), said: None };
        let unheld_press = FarJob::Choose { option: 0, label: "Yes".to_string(), said: None };
        for (job, intent, wanted) in [
            (&choose, Some(5), vec!["answer", "--label", "Yes", "--said", "12", "--intent", "5", "7", "1"]),
            (&choose, None, vec!["answer", "--label", "Yes", "--said", "12", "7", "1"]),
            (&text, Some(5), vec!["send", "--force", "--said", "12", "--intent", "5", "--", "7", "go on"]),
            (&text, None, vec!["send", "--force", "--said", "12", "--", "7", "go on"]),
            // What is held to no count has no intent to go with: it is sent as it always was.
            (&unheld, Some(5), vec!["send", "--", "7", "hello"]),
            (&unheld_press, Some(5), vec!["answer", "--label", "Yes", "7", "1"]),
        ] {
            let mut calls = Vec::<Vec<String>>::new();
            let sent = send_by_with(
                &mut |args| {
                    calls.push(args.iter().map(|arg| arg.to_string()).collect());
                    Ok(said(0, ""))
                },
                7,
                job,
                intent,
            );
            assert_eq!(sent, Ok(()));
            assert_eq!(calls, [wanted.iter().map(|word| word.to_string()).collect::<Vec<String>>()], "intent {intent:?}");
        }
    }

    #[test]
    fn the_computer_is_given_the_count_it_said_and_never_the_number_that_the_window_made_of_it() {
        // The count of a computer that tells it bare is made another number for each link (`farwatch::linked`): what is compared in the window is that number, and what the computer is given is its own.
        let made = farwatch::linked(12, 3);
        assert_ne!(made, 12);
        let mut calls = Vec::<Vec<String>>::new();
        for job in [FarJob::Choose { option: 0, label: "Yes".to_string(), said: Some(made) }, FarJob::Text { text: "go on".into(), said: Some(made) }] {
            let sent = send_by_with(
                &mut |args| {
                    calls.push(args.iter().map(|arg| arg.to_string()).collect());
                    Ok(said(0, ""))
                },
                7,
                &job,
                Some(5),
            );
            assert_eq!(sent, Ok(()));
        }
        assert_eq!(calls[0], ["answer", "--label", "Yes", "--said", "12", "--intent", "5", "7", "1"]);
        assert_eq!(calls[1], ["send", "--force", "--said", "12", "--intent", "5", "--", "7", "go on"]);
        // A count with the number of its server above it is given as it is.
        let token = (5_u64 << 32) | 12;
        assert_eq!(farwatch::told(token), token);
    }

    #[test]
    fn a_cursio_that_does_not_know_the_intent_is_told_to_be_updated_and_is_not_asked_again_without_it() {
        let older = "cursio: --intent is not an option of this command\n";
        let server = "cursio: the session server here was started by an older Cursio that cannot carry out input once for the reply it was sent for (--intent), so nothing was typed. Quit and open it again\n";
        for job in [FarJob::Choose { option: 0, label: "Yes".to_string(), said: Some(12) }, FarJob::Text { text: "go on".into(), said: Some(12) }] {
            for stderr in [older, server] {
                let mut asked = 0;
                let sent = send_by_with(
                    &mut |_| {
                        asked += 1;
                        Ok(said(2, stderr))
                    },
                    7,
                    &job,
                    Some(5),
                );
                assert_eq!((sent, asked), (Err(NotSent { why: "update Cursio there".to_string(), away: false }), 1), "{stderr}");
            }
        }
    }

    #[test]
    fn send_far_pending_transitions_to_failed_when_machine_is_unconfigured() {
        let held = rail::Pending {
            key: (Some("box".to_string()), 7),
            title: "Claude Code".to_string(),
            option: 0,
            label: "Yes".to_string(),
            hold: 2.0,
            serial: 1,
            stage: rail::Stage::Held,
        };
        assert_eq!(pending_for_send_far(held.clone(), true).stage, rail::Stage::Sending);
        assert_eq!(
            pending_for_send_far(held, false).stage,
            // Mended to the new fact: the file is called the settings file in every sentence that names it.
            rail::Stage::Failed("that computer is not in the settings file".to_string())
        );
    }
}
