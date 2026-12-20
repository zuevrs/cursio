//! The window's side of the warm adapter (`build226`): the facts that `warm::plan` is given, the holders that it has started and lets go of, and the word
//! that makes the line of a Thread take one. It also remembers the Thread that was opened last (`note_thread_opened`), the one fact that the panes cannot give: a
//! Thread that took its holder, and the Thread after it, leave no screen behind to ask for another.
//!
//! A holder is `cursio acp --warm ... -- AGENT`, started in the person's login shell as a pane's program is, so that the files of their shell have set its
//! environment (`acp::warm`; on Windows the program is run as it is, there being no login shell, with the environment of this window). It watches the window that
//! started it and ends the adapter and itself when that window is gone. It is a child of this window
//! and not of the session server that the panes are children of: the window is what knows that a screen has been quiet and that a Thread is about to be asked
//! for, and a request of the server's own, which the wire between them has no word for, is not needed for a process that nothing else reads.
//!
//! Time is the window's own clock (`widgets::clock_elapsed`), as in `asleep_watch`, and the look is made by the timer that looks for quiet agents
//! (`look_for_quiet`, at most once a second), so a test that moves the clock never waits for the seconds of the rule.
//!
//! No holder is held for an agent that a person may lend a window to, and no Thread takes one (`lends_a_window`). The programs that a taken adapter starts run under its holder,
//! which is a child of this window and not of any pane, so the relay that answers the agent's calls for the window finds no Thread above them and refuses every one
//! (`screen::attended_host::relay::identity`). A Thread of such an agent starts its own adapter, before its first use, as every Thread does that takes none: the half second that
//! Claude Code's adapter takes to answer `initialize` is paid after the press, and the person's yes lends the window as it does in any Thread that began cold.

use super::kept_stamp::kept_stamp;
use super::warm::{self, Action, First, Front, Held, Last, Pane as Shown, Shows, State, Why, World};
use super::*;
use crate::acp::warm as hold;
use crate::sessions::Product;
use std::process::Child;

/// How long a holder that a Thread was told to take may keep its socket before it is taken to be one that nobody took (the Thread's `cursio acp` takes it within a
/// second or two of its line being typed; a line that never ran, or a shell that was slow, leaves it standing).
const LENT_FOR: Duration = Duration::from_secs(30);

/// What the window keeps of its warm adapters.
#[derive(Default)]
pub(super) struct Warm {
    /// The holders that wait to be taken, and the ones that are being started.
    slots: Vec<Slot>,
    /// The holders a Thread was told to take: they are the Thread's now, and are looked at only to read how they ended and to let go of one that nobody took.
    lent: Vec<Lent>,
    /// The agents whose last holder did not work, until when (`Why::cools`, `acp::warm::code::cools`).
    cooling: Vec<(Product, Duration)>,
    /// When the window left the front, while it is away.
    away: Option<Duration>,
    /// A script (`warm yes`) or a test asked for warm adapters in a run that has none unless it asks.
    asked: bool,
    /// The Thread that was opened last in this window, while it is known which agent and folder it was (`note_thread_opened`).
    last: Option<Opened>,
    /// How far this window is on the way to its first Thread: the time from when it is first in front is what an adapter is held for the first press of New Thread in.
    opening: Opening,
    /// What the system last said of the machine's memory (`read_machine`), and when it was asked, by the window's clock: it is asked at most once in `warm::READ_EVERY` (`machine_at`).
    machine: warm::Machine,
    read_at: Option<Duration>,
    /// What a test says of the strip of window control (`strip_is_joined`): the one controller of a process is shared by every test, and what another test left in it must not change what a
    /// warm test sees.
    #[cfg(test)]
    strip_joined: bool,
}

/// Where the window is on the way to its first Thread (`warm::First`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Opening {
    /// The window has not been in front yet, in a look that a held adapter is wanted in.
    #[default]
    NotInFront,
    /// It has been in front since this moment of the window's clock, and has opened no Thread.
    Since(Duration),
    /// A Thread was opened in it: the first press of New Thread is past, and the Thread opened last (`Warm::last`) is what the next is waited for from.
    Opened,
}

/// The Thread opened last, as the window remembers it.
struct Opened {
    /// What the rule is told of it: the agent, the folder and the time.
    last: Last,
    /// The line that started it, as it was given (it may go back to a session): the holder for the Thread after it is started from this line, with no session in it.
    line: String,
}

/// One holder that waits.
struct Slot {
    product: Product,
    folder: PathBuf,
    /// It was started for the next Thread of the agent used last, and not for a screen (`Held::for_last`).
    for_last: bool,
    /// The line that a Thread of this agent in this folder would be typed with, with no session in it (`thread_line`): a line is the same if it comes to this.
    line: String,
    began: Duration,
    /// When its socket was first seen: the adapter has answered `initialize`.
    ready: Option<Duration>,
    /// What the adapter, the agent's program and its sign-in were when it was started (`stamp_of`).
    stamp: u64,
    socket: PathBuf,
    /// None for a slot that a test made: nothing runs.
    child: Option<Child>,
}

/// A holder that a Thread was told to take.
struct Lent {
    product: Product,
    socket: PathBuf,
    at: Duration,
    child: Option<Child>,
}

impl Slot {
    /// Ends the holder: asked to end, which ends the adapter and the program with it, and waited for off this thread.
    fn let_go(mut self) {
        if let Some(child) = self.child.take() {
            end_child(child);
        }
        let _ = std::fs::remove_file(&self.socket);
    }

    fn alive(&mut self) -> bool {
        match self.child.as_mut() {
            Some(child) => child.try_wait().is_ok_and(|status| status.is_none()),
            None => true,
        }
    }
}

/// Asks a holder to end (it ends the adapter's group as it goes) and waits for it off the thread of the window, ending it outright if it has not gone in a
/// few seconds.
fn end_child(mut child: Child) {
    let _ = crate::os_process::terminate_child(&mut child);
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            if child.try_wait().is_ok_and(|status| status.is_some()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

/// Waits for a holder that a Thread has, off the thread of the window, so that it is no zombie when it ends.
fn reap(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

// ---- the words of a line

/// The words of a line, where each is plain: letters, digits and the few marks that a path or a flag has, or a double-quoted run of anything but what a shell
/// would read (`$`, a backtick, a backslash). None for a line with any other word: it is not told word by word here, and no adapter is held for it.
pub(super) fn plain_words(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if quoted && matches!(c, '$' | '`' | '\\') => return None,
            c if quoted => word.push(c),
            c if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '@' | '=' | '+' | ',' | '%') => {
                word.push(c);
                started = true;
            }
            _ => return None,
        }
    }
    if quoted {
        return None;
    }
    if started {
        words.push(word);
    }
    Some(words)
}

/// The line that starts a Thread, as the holder of the same Thread would say it: with Cursio's tools as the settings give them, and no session in it
/// (`--resume` and `--fork` name the session that a Thread goes back to, which a holder never asks for and a Thread that takes one asks for itself). None for
/// a line that does not start a Thread.
pub(super) fn thread_line(line: &str, tools: crate::config::ChatTools) -> Option<String> {
    let line = line.trim();
    agents::acp_command_of(line)?;
    agents::fresh_chat_command(&agents::with_chat_tools(line, tools))
}

/// What a holder is started with after `cursio`: `acp --warm --cwd FOLDER` and the words of `line` after its own `acp`. The program word of the line is the
/// window's own (`"$CURSIO_BIN"`, which only a shell can read) and is not looked at; None where what follows is not told word by word (`plain_words`).
pub(super) fn holder_args(line: &str, folder: &Path) -> Option<Vec<String>> {
    let after = &line[line.find(" acp ")? + " acp ".len()..];
    let mut args = vec!["acp".to_string(), "--warm".to_string(), "--cwd".to_string(), folder.to_string_lossy().into_owned()];
    args.extend(plain_words(after)?);
    Some(args)
}

/// The line that a Thread types, with the word that makes its `cursio acp` take the adapter held at `socket`: put among Cursio's own words, before the `--`.
/// A socket that the line cannot name in one word every shell reads alike (`acp::warm::take_word`: a path with a quote in it on a Unix, one that is not in the folder of
/// the holders on Windows) is left out (the line is as it was).
pub(super) fn with_warm_take(line: &str, socket: &Path) -> String {
    let Some((at, word)) = line.find(" -- ").zip(hold::take_word(socket)) else { return line.to_string() };
    format!("{} --warm-take {}{}", &line[..at], word, &line[at..])
}

/// What the agent's own command is (what follows the `--`), as words.
fn agent_words(line: &str) -> Vec<String> {
    agents::acp_command_of(line).map(|command| command.split_whitespace().map(str::to_string).collect()).unwrap_or_default()
}

// ---- what a holder was started from

fn touch(hasher: &mut impl std::hash::Hasher, path: &Path) {
    use std::hash::Hash;
    path.hash(hasher);
    // Only the size and the time: a file that a person signs in with is never opened for this.
    let seen = std::fs::metadata(path).ok().map(|meta| (meta.len(), meta.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map(|since| since.as_nanos())));
    seen.hash(hasher);
}

/// What the adapter of `product`, the agent's own program, its sign-in (the account the agent works on in `folder`, where the project of that folder has one of its own) and the tools that a Thread
/// is given are, as one number: a holder whose number is no longer the one it was started with is let go of (`Why::Changed`). Only the existence, the size and the time of a file are read, and whether
/// a variable is set: nothing of a session, and nothing a sign-in keeps.
pub(super) fn stamp_of(product: Product, agent: &[String], tools: &str, folder: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    tools.hash(&mut hasher);
    // The folders that the programs are looked for in are asked together for a moment at most: a timer of the window is no place to wait for a share that is gone (`agents::search_dirs_within`).
    let dirs = crate::agents::search_dirs_within();
    let on_path = |name: &str| crate::agents::find(name, &dirs).unwrap_or_else(|| PathBuf::from(name));
    match crate::adapters::start_of(agent) {
        crate::adapters::Start::Direct { in_use, argv, .. } => {
            in_use.folder.hash(&mut hasher);
            for word in &argv {
                touch(&mut hasher, Path::new(word));
            }
        }
        crate::adapters::Start::AsGiven { .. } => {
            if let Some(program) = agent.first() {
                touch(&mut hasher, &on_path(program));
            }
        }
    }
    let card = product.spec();
    for binary in card.binaries {
        touch(&mut hasher, &on_path(binary));
    }
    let signed_in = card.first_screen.signed_in;
    if let Some(home) = crate::procinfo::home() {
        for file in signed_in.files {
            touch(&mut hasher, &home.join(file));
        }
    }
    for name in signed_in.vars {
        std::env::var_os(name).is_some_and(|value| !value.is_empty()).hash(&mut hasher);
    }
    crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, Some(folder)).hash(&mut hasher);
    hasher.finish()
}

/// What the holder of `product` in `folder` would be started against now, as the timer of the window reads it: the number that `kept_stamp` last heard of it, and where none has come in yet, the
/// number that the holder was started against. Nobody having looked is no change: a holder is let go of when its number is another, and a number that is not known is none. A product that no
/// holder is kept for and no number is known of has none.
pub(super) fn stamp_now_of(stamps: &[(Product, PathBuf, Option<u64>)], held: &[Held], product: Product, folder: &Path) -> u64 {
    let known = stamps.iter().find(|(p, f, _)| *p == product && f == folder).and_then(|(_, _, stamp)| *stamp);
    known.or_else(|| held.iter().find(|one| one.product == product && one.folder == folder).map(|one| one.stamp)).unwrap_or(0)
}

/// Starts the program that holds the adapter: the person's login shell runs `cursio` with `args` in `folder` (on Windows `cursio` itself is run, as a pane's program is run
/// there, with no console window of its own, `acp::warm::login_command`). A test starts nothing (`Ok(None)`): a slot that it
/// seeds has no process, and no test starts a program of its own making. It runs at the priority of the window and not at a lower one (`adapters::lower_priority`, which an
/// install that nobody waits for is given): a nice value cannot be taken back, and the holder that a Thread takes is that Thread's agent from then on, with every program the
/// agent starts, so a lower priority given here would stay with the Thread for as long as it lives.
#[cfg(not(test))]
fn spawn_holder(args: &[String], folder: &Path) -> Result<Option<Child>, ()> {
    let program = std::env::current_exe().map_err(|_| ())?;
    let mut command = hold::login_command(&program, args, folder).ok_or(())?;
    crate::catalogue::spawn_until(&mut command, Instant::now() + Duration::from_millis(500)).map(Some).map_err(|_| ())
}

#[cfg(test)]
fn spawn_holder(_args: &[String], _folder: &Path) -> Result<Option<Child>, ()> {
    Ok(None)
}

/// Whether an agent's adapter may be held at all, asked of what is installed (`acp::warm::never_warm`); a test is told yes, for it has no install to ask.
#[cfg(not(test))]
fn may_hold(agent: &[String]) -> bool {
    hold::never_warm(agent, false).is_none()
}

#[cfg(test)]
fn may_hold(_agent: &[String]) -> bool {
    true
}

/// Whether a Thread of `product` that this window starts may be lent a window by its person: window control is offered to its agent on this computer (`attended_agent::capabilities::offered_here`)
/// and the strip is joined, so that the screen button is in its Threads. Where it may, no holder is held for the agent and none is lent to its Thread. The programs that a taken adapter starts
/// run under its holder, which this window started and no pane did, so the relay finds no Thread above them and refuses every call that they make for the window (`relay::identity`); an
/// adapter that the Thread's own engine starts runs under the Thread's pane, and its calls are answered.
fn lends_a_window(product: Product, strip_joined: bool) -> bool {
    strip_joined && crate::screen::attended_agent::capabilities::offered_here(product.spec().id)
}

impl Warm {
    /// Whether the strip of window control is joined to this process (`screen::attended_ui::connected`), which the app does at its start where the door for the tool's calls stands: not in a
    /// run that a script drives, and not in a second copy of the app beside one that answers already.
    #[cfg(not(test))]
    fn strip_is_joined(&self) -> bool {
        crate::screen::attended_ui::connected()
    }

    #[cfg(test)]
    fn strip_is_joined(&self) -> bool {
        self.strip_joined
    }

    /// Whether this window keeps a held adapter at all, as the holders and the lent ones say: the look has nothing to do where neither is there and the setting is off.
    fn is_quiet(&self) -> bool {
        self.slots.is_empty() && self.lent.is_empty()
    }

    /// Cools `product`: it is not tried again until `COOL_FOR` has gone by.
    fn cool(&mut self, product: Product, now: Duration) {
        self.cooling.retain(|(cooled, _)| *cooled != product);
        self.cooling.push((product, now + warm::COOL_FOR));
    }

    /// What the system says of the machine at `now`, by the window's clock: `read` is called the first time and then once `warm::READ_EVERY` has gone by since the last (`warm::reading_is_due`);
    /// the look is made every second, and in between the last answer stands.
    pub(super) fn machine_at(&mut self, now: Duration, read: impl FnOnce() -> warm::Machine) -> warm::Machine {
        if warm::reading_is_due(self.read_at, now) {
            self.machine = read();
            self.read_at = Some(now);
        }
        self.machine
    }
}

/// What the system says of the machine's memory now: how short of it the machine is (`memory::pressure::now`, one call of the system) and how much it has in all (asked once). Where the system
/// says nothing there is room, and where the amount cannot be had it is 0. A test hears none of it: how short of memory the computer that runs it is must not change what a test shows, so a
/// test is told what the system says (`Warm::machine_at`).
#[cfg(not(test))]
fn read_machine() -> warm::Machine {
    warm::Machine { pressure: crate::memory::pressure::now(), memory: crate::memory::pressure::total_memory().unwrap_or(0) }
}

#[cfg(test)]
fn read_machine() -> warm::Machine {
    warm::Machine::default()
}

impl Workspace {
    /// Whether warm adapters are held at all: the setting (`warm_adapters`, on unless it says no), on this computer, and not in
    /// a run that a script or a test drives unless it asked for them (`warm yes`): a scripted window measures what a start costs, and a test must never start the
    /// program that runs it. Every system holds them: a Windows has the same socket under the name that `os_socket` gives it.
    pub(super) fn warm_on(&self) -> bool {
        let driven = cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some();
        self.machine.is_none() && self.config.warm_adapters() && (self.warm.asked || !driven)
    }

    /// A scripted run says (`warm yes`) that it wants warm adapters, which it has none of unless it asks.
    pub(crate) fn ask_for_warm_adapters(&mut self, yes: bool) {
        self.warm.asked = yes;
    }

    /// What the window shows of each pane that is an agent that has two forms: the product, the folder, whether it is the screen or the Thread, and how long the
    /// screen has been quiet.
    fn warm_panes(&self, cx: &gpui_kit::App) -> Vec<(Shown, Option<String>)> {
        let focused = self.tabs.get(self.active).map(|tab| tab.focused);
        let mut shown = Vec::new();
        for (id, pane) in &self.panes {
            // A pane that is mid-switch is not where an adapter is wanted: its other form is on its way.
            if pane.switching.is_some() {
                continue;
            }
            let Some(switch) = self.switch_of(*id, cx) else { continue };
            let Some(folder) = switch.cwd.clone() else { continue };
            let shows = match switch.from {
                Form::Terminal => Shows::Screen { quiet: pane.terminal.read(cx).silent_for() },
                Form::Chat => Shows::Thread,
            };
            // The line the pane remembers of its Thread, which is what a switch back to one would be typed from (`chat_command_for`).
            let recorded = pane.terminal.read(cx).chat_command().map(str::to_string);
            shown.push((Shown { product: switch.product, folder, shows, focused: focused == Some(*id) }, recorded));
        }
        shown
    }

    /// One look, made by the timer that looks for quiet agents: lets go of what the rule says, starts what it says.
    pub(super) fn look_after_warm_adapters(&mut self, window: &Window, cx: &mut Context<Self>) {
        let now = widgets::clock_elapsed();
        let on = self.warm_on();
        if !on && self.warm.is_quiet() {
            return;
        }
        let here = notify::window_active(window) && self.in_front;
        self.warm.away = if here { None } else { Some(self.warm.away.unwrap_or(now)) };
        // The first Thread of the window is waited for from the moment the window is first in front: one that was opened behind another program is not about to be asked for one.
        if on && here && self.warm.opening == Opening::NotInFront {
            self.warm.opening = Opening::Since(now);
        }
        self.look_at_lent(now);
        self.warm.cooling.retain(|(_, until)| *until > now);
        // How short of memory the machine is: asked of the system at most once in ten seconds, and only while adapters are held at all.
        let machine = if on { self.warm.machine_at(now, read_machine) } else { warm::Machine::default() };
        let seen = if on { self.warm_panes(cx) } else { Vec::new() };
        let panes: Vec<Shown> = seen.iter().map(|(pane, _)| pane.clone()).collect();
        // What each holder would be started against now, as the window last heard of it (`kept_stamp`): a look at the program and the sign-in files is made off this thread, and a number that has not
        // come yet is none.
        let stamps: Vec<(Product, PathBuf, Option<u64>)> = self
            .warm
            .slots
            .iter()
            .map(|slot| {
                let tools = self.tools_for_line(Some(&slot.folder), &slot.line);
                (slot.product, slot.folder.clone(), kept_stamp(slot.product, &agent_words(&slot.line), tools.word(), &slot.folder))
            })
            .collect();
        let held: Vec<Held> = self
            .warm
            .slots
            .iter_mut()
            .map(|slot| {
                if slot.ready.is_none() && slot.socket.exists() {
                    slot.ready = Some(now);
                }
                Held {
                    product: slot.product,
                    folder: slot.folder.clone(),
                    began: slot.began,
                    state: match slot.ready {
                        Some(since) => State::Ready { since },
                        None => State::Starting,
                    },
                    stamp: slot.stamp,
                    alive: slot.alive(),
                    for_last: slot.for_last,
                }
            })
            .collect();
        // An agent that a person may lend a window to has no card to be held by (`lends_a_window`): none is started for a screen, for the Thread after the last or for the first Thread.
        let strip_joined = self.warm.strip_is_joined();
        let card = |product: Product| if lends_a_window(product, strip_joined) { None } else { product.spec().acp_quirks.warm_initialize() };
        let on_screen = |product: Product| product.spec().acp_quirks.warm_on_screen();
        let stamp_now = |product: Product, folder: &Path| stamp_now_of(&stamps, &held, product, folder);
        let front = match self.warm.away {
            Some(since) => Front::Away { since },
            None => Front::Here,
        };
        let last = self.warm.last.as_ref().map(|opened| &opened.last);
        // What a press of New Thread would be now, while the window waits for its first Thread and for as long as an adapter is held for it: looked at only then, for the
        // choice of the agent is a look at each program of the catalogue.
        let first = match self.warm.opening {
            Opening::Since(at) if on && now.saturating_sub(at) <= warm::UNUSED_AFTER => self.first_new_thread(at, cx),
            _ => None,
        };
        let world = World {
            now,
            on,
            front,
            panes: &panes,
            held: &held,
            card: &card,
            on_screen: &on_screen,
            stamp_now: &stamp_now,
            cool_until: &self.warm.cooling,
            last,
            first: first.as_ref().map(|(first, _)| first),
            machine,
        };
        for action in warm::plan(&world) {
            match action {
                Action::Drop { product, why } => self.drop_warm(product, why, now),
                Action::Start { product, folder, for_last } => {
                    // For the Thread opened last, the line that Thread was started with; for the first Thread of the window, the line that a press of New Thread types.
                    // For a screen, the screen that the rule chose, which is one of those of this agent in this folder: the one with the keyboard, else the first that
                    // remembers a line.
                    let recorded = if for_last {
                        let of_last = self.warm.last.as_ref().filter(|opened| opened.last.product == product && opened.last.folder == folder).map(|opened| opened.line.clone());
                        of_last.or_else(|| first.as_ref().filter(|(first, _)| first.product == product && first.folder == folder).map(|(_, line)| line.clone()))
                    } else {
                        seen.iter()
                            .filter(|(pane, _)| pane.product == product && pane.folder == folder && matches!(pane.shows, Shows::Screen { .. }))
                            .max_by_key(|(pane, recorded)| (pane.focused, recorded.is_some()))
                            .and_then(|(_, recorded)| recorded.clone())
                    };
                    self.start_warm(product, folder, recorded, for_last, now)
                }
            }
        }
    }

    /// Lets go of the holder of `product` (at most one is held for each), and keeps the agent from being tried again for a while where it did not work.
    fn drop_warm(&mut self, product: Product, why: Why, now: Duration) {
        if let Some(at) = self.warm.slots.iter().position(|slot| slot.product == product) {
            self.warm.slots.remove(at).let_go();
        }
        if why.cools() {
            self.warm.cool(product, now);
        }
    }

    /// Reads how the holders that Threads took ended, and lets go of one that was told to a Thread and was never taken. A holder that did not work cools its
    /// agent. A holder that is taken and goes on is the Thread's: it is left to a thread that waits for it.
    pub(super) fn look_at_lent(&mut self, now: Duration) {
        let mut cool = Vec::new();
        self.warm.lent.retain_mut(|lent| {
            let ended = lent.child.as_mut().and_then(|child| child.try_wait().ok().flatten());
            if let Some(status) = ended {
                if status.code().is_some_and(hold::code::cools) {
                    cool.push(lent.product);
                }
                let _ = std::fs::remove_file(&lent.socket);
                return false;
            }
            if now.saturating_sub(lent.at) >= LENT_FOR {
                // Its socket goes when it is taken; one that stands after `LENT_FOR` was not taken, and the holder is let go of. One that was taken has been the Thread's
                // for as long, and its end is nothing the window reads any more.
                if let Some(child) = lent.child.take() {
                    if lent.socket.exists() {
                        end_child(child);
                        let _ = std::fs::remove_file(&lent.socket);
                    } else {
                        reap(child);
                    }
                }
                return false;
            }
            true
        });
        for product in cool {
            self.warm.cool(product, now);
        }
    }

    /// Starts the holder for `product` in `folder`: the line a Thread of the agent would type, with `--warm` among Cursio's words, run by the person's login shell.
    /// `for_last`: it is held for the next Thread of the agent used last, and not for a screen.
    fn start_warm(&mut self, product: Product, folder: PathBuf, recorded: Option<String>, for_last: bool, now: Duration) {
        let plain = self.chat_command_for(product, recorded.as_deref(), None);
        // The level of tools is the one that a Thread of this agent is given, so that the holder is started for the very line the Thread will be typed with.
        let tools = plain.as_deref().map_or_else(|| self.settings_in(Some(&folder)).chat_tools, |plain| self.tools_for_line(Some(&folder), plain));
        let Some(line) = plain.and_then(|line| thread_line(&line, tools)) else {
            self.warm.cool(product, now);
            return;
        };
        let agent = agent_words(&line);
        // A line that is not told word by word, or an adapter that is never held (one that would be fetched, or is not installed), is left cold for a while: asking
        // again at once would ask the same.
        let Some(args) = holder_args(&line, &folder).filter(|_| may_hold(&agent)) else {
            self.warm.cool(product, now);
            return;
        };
        // What it is started against is read as the timer reads it (`kept_stamp`), never from the disk here. A number that has not come yet is no reason to cool the agent: nothing is started
        // now, and the next look (a second on) finds the number, or asks again.
        let Some(stamp) = kept_stamp(product, &agent, tools.word(), &folder) else { return };
        let Ok(child) = spawn_holder(&args, &folder) else {
            self.warm.cool(product, now);
            return;
        };
        let pid = child.as_ref().map_or(0, Child::id);
        let socket = hold::socket_for(product.spec().key, pid);
        self.warm.slots.push(Slot { product, folder, for_last, line, began: now, ready: None, stamp, socket, child });
    }

    /// What a press of New Thread would be now, for the adapter that is held before it: the agent that it takes in the folder it starts in (`agent_for_a_new_thread_in`, the very
    /// choice that the press makes: the one the person used last, as the window remembers it) with the line it types, and `at`, when the window was first in front. None where
    /// the pane in front has no folder, no agent can be started, or the line is not one that a holder can be started from (the agent's own program is not told, or it is
    /// no Thread).
    fn first_new_thread(&self, at: Duration, cx: &gpui_kit::App) -> Option<(First, String)> {
        let folder = self.current_directory(cx)?;
        // A New Thread there starts in a folder of its own (`scratch_threads`), which is made when it starts: no adapter can be held in it before.
        if self.scratch_wanted_for(Some(&folder)) {
            return None;
        }
        let entry = self.agent_for_a_new_thread_in(Some(&folder), cx)?;
        // An agent that opens in its own screen by its person's choice has no adapter held before a press: the page of a new tab is cold for it (`Workspace::open_page_tab_in`), and a
        // New Thread of it, which does start the adapter, is the rarer door.
        if self.opens_in_terminal(&entry.name) {
            return None;
        }
        let line = entry.start_line();
        let tools = self.tools_for_line(Some(&folder), &line);
        let product = crate::accounts::product_for_command(&agent_words(&thread_line(&line, tools)?), "")?;
        Some((First { product, folder, at }, line))
    }

    /// Remembers the Thread that a new pane is made for as the Thread opened last: the agent, the folder it is started in, the line that starts it and the time. A
    /// holder is then kept for the next Thread of that agent in that folder (`warm::Last`), where one would otherwise be wanted only for a screen of the agent. A line
    /// that starts no Thread (the agent's own screen, a shell command) changes nothing. A Thread of no known folder or of an agent that cannot be told is the last one
    /// too, and there is nothing to hold an adapter for: none is remembered.
    pub(super) fn note_thread_opened(&mut self, input: &str, cwd: Option<&Path>, tools: crate::config::ChatTools) {
        if !self.warm_on() {
            return;
        }
        let Some(line) = thread_line(input, tools) else { return };
        // The folder made for a Thread with no project is its own and no other Thread starts in it: nothing is held for it (`scratch_threads`).
        let cwd = cwd.filter(|dir| crate::thread_scratch::folder_of(&crate::thread_scratch::root(), dir).is_none());
        // The first Thread of the window is this one, or an earlier one: what is waited for from here on is the Thread after the Thread opened last.
        self.warm.opening = Opening::Opened;
        let product = crate::accounts::product_for_command(&agent_words(&line), "");
        self.warm.last = product.zip(cwd).map(|(product, folder)| Opened {
            last: Last { product, folder: folder.to_path_buf(), at: widgets::clock_elapsed() },
            line: input.trim().to_string(),
        });
    }

    /// The line that starts a Thread, for a pane that is made for it by a switch: where a holder of the same agent in the same folder is ready and the line is the one
    /// it was started for (the same but for the session), the line says to take it. The holder is the Thread's from then on. Any other line is as it was, and so is the line of a Thread that
    /// may be lent a window (`lends_a_window`): it starts its own adapter, and a holder that stands for its agent is left to go as the rule lets it.
    pub(super) fn warm_take(&mut self, input: String, cwd: Option<&Path>) -> String {
        if !self.warm_on() {
            return input;
        }
        let Some(cwd) = cwd else { return input };
        let tools = self.tools_for_line(Some(cwd), &input);
        let Some(wanted) = thread_line(&input, tools) else { return input };
        let Some(at) = self.warm.slots.iter().position(|slot| slot.ready.is_some() && slot.folder == cwd && slot.line == wanted) else { return input };
        if lends_a_window(self.warm.slots[at].product, self.warm.strip_is_joined()) {
            return input;
        }
        let said = with_warm_take(&input, &self.warm.slots[at].socket);
        if said == input {
            return input;
        }
        let mut slot = self.warm.slots.remove(at);
        self.warm.lent.push(Lent { product: slot.product, socket: slot.socket.clone(), at: widgets::clock_elapsed(), child: slot.child.take() });
        said
    }
}

#[cfg(test)]
impl Warm {
    /// A holder as a test sees one: no process, and a socket that a test makes (or does not) to say it answered.
    pub(super) fn seed(&mut self, product: Product, folder: &Path, line: &str, socket: &Path, began: Duration, ready: Option<Duration>) {
        self.slots.push(Slot {
            product,
            folder: folder.to_path_buf(),
            for_last: false,
            line: line.to_string(),
            began,
            ready,
            stamp: stamp_of(product, &agent_words(line), crate::config::Config::default().chat_tools().word(), folder),
            socket: socket.to_path_buf(),
            child: None,
        });
    }

    /// What is held and what a Thread was told to take, as `(product, ready)` and `product`.
    pub(super) fn held_and_lent(&self) -> (Vec<(Product, bool)>, Vec<Product>) {
        (self.slots.iter().map(|slot| (slot.product, slot.ready.is_some())).collect(), self.lent.iter().map(|lent| lent.product).collect())
    }

    /// What each holder was started for, as `(product, folder, line, for_last)`. Asked by the tests of the window's side (`warm_first_watch_tests.rs`), which are for Unix.
    #[cfg(unix)]
    pub(super) fn held_for(&self) -> Vec<(Product, PathBuf, String, bool)> {
        self.slots.iter().map(|slot| (slot.product, slot.folder.clone(), slot.line.clone(), slot.for_last)).collect()
    }

    /// No first Thread is waited for in this window, as when one was opened (`Opening::Opened`). A test that is about the screens and the Threads of a window says so, so that
    /// the agent that a press of New Thread would take, which is whichever agent this computer has, does not make its window hold one adapter more.
    pub(super) fn settle_first_thread(&mut self) {
        self.opening = Opening::Opened;
    }
}

// The six below are used by the tests that lend a holder to a Thread, end one, cool an agent, mark a holder as answered, run a program for one and ask which Thread was opened last, and those
// are for Unix (`warm_watch_tests.rs`: they end a holder with a program of the shell, `sh`, and read Unix paths), so a build for a test on Windows has no use for them.
#[cfg(all(test, unix))]
impl Warm {
    /// The holder of `product` has answered `initialize`, as its socket appearing would say (a test has no process to make one).
    pub(super) fn answered(&mut self, product: Product) {
        let now = widgets::clock_elapsed();
        for slot in self.slots.iter_mut().filter(|slot| slot.product == product && slot.ready.is_none()) {
            slot.ready = Some(now);
        }
    }

    /// A program that runs for the holder that was seeded last, for the tests that count a process: it is gone when the holder is.
    pub(super) fn run_last_as(&mut self, child: Child) {
        if let Some(slot) = self.slots.last_mut() {
            slot.child = Some(child);
        }
    }

    /// The agent and the folder of the Thread opened last, as the window remembers them.
    pub(super) fn last_agent(&self) -> Option<(Product, PathBuf)> {
        self.last.as_ref().map(|opened| (opened.last.product, opened.last.folder.clone()))
    }

    /// A holder that a Thread was told to take, as a test makes one: `child` is what runs for it, or nothing.
    pub(super) fn lend(&mut self, product: Product, socket: &Path, at: Duration, child: Option<Child>) {
        self.lent.push(Lent { product, socket: socket.to_path_buf(), at, child });
    }

    /// Takes the cooling of every agent away.
    pub(super) fn uncool(&mut self) {
        self.cooling.clear();
    }

    pub(super) fn is_cool(&self, product: Product) -> bool {
        self.cooling.iter().any(|(cooled, _)| *cooled == product)
    }

    /// The strip of window control is joined to the process, or it is not, as far as this window's warm adapters are told (`strip_is_joined`): not, in a window that no test has said anything of.
    pub(super) fn join_strip(&mut self, joined: bool) {
        self.strip_joined = joined;
    }
}
