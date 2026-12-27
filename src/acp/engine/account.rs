//! Which account the agent's process runs on, and beginning it again when the account in use is another.
//!
//! What account an agent works on is in its environment (`CLAUDE_CONFIG_DIR`, `CODEX_HOME` ...), and an environment is fixed when a
//! process starts (`cli::start_agent_in`). `Switch account` on a Thread that hit a rate limit, `cursio account use` and the rotation of
//! `accounts::on_rate_limit_in` all do one thing: they write the store of the account profiles, which no process that runs reads
//! again. So the engine looks at the store itself when a turn is about to begin, and when the account in use is not the one the process
//! was begun with it asks for the process to be begun again (`Out::Restart`), in a new session, and the turn goes when that is up.
//! The doors are many (a message, a retry, a turn that waited, a report of a helper); the one look is in `begin_turn`, so none is missed.

use super::*;
use crate::agents::recovery::login::installation::Profile;

pub(super) mod identity;
mod authentication;
mod destination;
use destination::Destination;

/// Starting the new process reads the store a second time. Compare full directories,
/// not display names. Keep the queue recoverable while there is no session.
pub(super) struct Switch {
    target: Destination,
    pub(super) waiting: Vec<String>,
    source: Option<String>,
}

/// Until the new session exists, only a deliberate return to the same Thread on
/// the chosen profile may offer these messages. The previous profile's list stays separate.
pub(super) struct Transfer {
    target: Destination,
    pub(super) key: String,
}

impl Watch {
    pub(super) fn matches_selection(&self, expected: Option<&Path>) -> bool {
        crate::accounts::profile_matches(&self.base, self.product, self.folder.as_deref(), expected)
    }

    pub(super) fn verified_selection(&self) -> Option<Option<&Path>> {
        let original = self.began_with.as_deref();
        (self.profile_id.matches(original) && self.matches_selection(original)).then_some(original)
    }
}

impl Engine {
    pub(super) fn expired_session_message(&self, failure: &Failure) -> bool {
        use crate::vendors::VendorId;
        use crate::accounts::login_failure::{expired, expired_code};
        let vendor = self.vendor().map(|card| card.id);
        if !matches!(vendor, Some(VendorId::Codex | VendorId::Claude | VendorId::OpenCode)) {
            return false;
        }
        if expired(&failure.said()) {
            return true;
        }
        let Some(data) = &failure.data else { return false };
        let codes = [data.get("error"), data.pointer("/error/code"), data.get("code")];
        let mut codes = codes.into_iter().flatten().filter_map(Value::as_str);
        if vendor != Some(VendorId::Codex) {
            return codes.any(expired_code);
        }
        // Codex prefers the issuer's OAuth error over the envelope code.
        // Some bridges preserve only the issuer's diagnostic and a retry hint.
        if let Some(code) = codes.find(|code| !code.trim().is_empty()) {
            return expired_code(code);
        }
        data.get("error_description").and_then(Value::as_str)
            .filter(|detail| !detail.trim().is_empty())
            .or_else(|| data.pointer("/error/message").and_then(Value::as_str))
            .is_some_and(expired)
    }
}

impl Switch {
    fn name(&self) -> String {
        self.target.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// What the engine looks at to see that the account moved.
pub(super) struct Watch {
    /// Where the profiles are (`accounts::accounts_dir`, or a folder of a test).
    base: PathBuf,
    /// The agent whose profiles they are.
    product: crate::sessions::Product,
    /// The folder that was put in the environment of the process that runs, as `cli::start_agent_in` told it; none when no profile was in
    /// use when it began.
    began_with: Option<PathBuf>,
    profile_id: Profile,
    /// The folder the agent works in, which its account is asked with: a project may have an account of its own (`accounts::use_for_project_in`). None asks for the one in use alone.
    folder: Option<PathBuf>,
}

/// That the first of what waits in the queue is the turn that was held back for the agent to be begun again (`hold_for_account`), and how it
/// was said: it begins as it would have, after the last check of the destination.
pub(super) struct Held {
    echo: bool,
    target: PathBuf,
}

/// What the Thread says, once, where the agent was begun again on another account.
pub(super) fn switched_words(name: &str) -> String {
    format!("Switched to the account {name}. The agent starts a new session here: it does not remember the turns above.")
}

impl Engine {
    /// Tells the engine where the account profiles are, which agent they are for and what the process that runs was begun with: an agent
    /// that has no profiles, or whose account the person set in the environment of their own, is not watched and is never begun again.
    pub(crate) fn watch_account(&mut self, base: PathBuf, product: crate::sessions::Product, began_with: Option<PathBuf>) {
        let profile_id = Profile::at(began_with.as_deref());
        self.account = Some(Watch { base, product, began_with, folder: None, profile_id });
    }

    /// Tells the engine the folder the agent works in, so that the account it looks for when a turn begins is the one that the project of that folder works on, where it has an account of its own.
    pub(crate) fn watches_folder(&mut self, folder: PathBuf) {
        if let Some(watch) = self.account.as_mut() {
            watch.folder = Some(folder);
        }
    }

    /// The folder the agent works in, as it was told (`watches_folder`): what a limit is asked with, since the account that ran into it is the one of the project that holds the folder.
    pub(super) fn watched_folder(&self) -> Option<&Path> {
        self.account.as_ref()?.folder.as_deref()
    }

    /// Record the actual launch directory after the switch has been checked.
    pub(crate) fn began_with(&mut self, dir: Option<PathBuf>) {
        if let Some(watch) = self.account.as_mut() {
            self.recovery.replacement(watch.began_with.as_deref(), dir.as_deref());
            // Keep the mismatch latched for the pending login, but identify the
            // running process by its own profile for all subsequent work.
            if watch.began_with != dir {
                watch.profile_id = Profile::at(dir.as_deref());
            }
            watch.began_with = dir;
        }
    }

    /// The folder of the account that the process runs on, as it was begun: what `cli::start_agent_in` put in its environment. None for an agent that is not watched and for one that
    /// began with no account in use, which keeps its own login's.
    pub(super) fn account_folder(&self) -> Option<PathBuf> {
        self.account.as_ref()?.began_with.clone()
    }

    /// Keeps what the agent told of the person's allowance (`learn_allowance`) as the reading of the login that told it: the one the process was BEGUN with (`began_with`), which is not the one that
    /// the store says is in use now when the person moved it since (the process goes on with its own until a turn begins it again), and which is the person's own login (`limits::OWN_LOGIN`) where
    /// the process began with no account. It is kept in the file that the chip reads, which says whose it is (`limits::save_claude_on`), and in the folder of that account, which the page of the accounts
    /// reads. An agent that is not looked at (`watch_account` was not told) has no login to name: its reading is kept without a name and joins only what the file does not name (`limits::save_claude_as`).
    ///
    /// Nothing is kept while the agent is being begun again for another account (`switching`): the process that told is on its way out, and what it says reaches this engine before and after the new one
    /// is begun, at a time when the account in use here is already the new one's. Which login told it can no longer be said, so it is let go of, and what was kept before stays as it was.
    pub(super) fn keep_allowance(&self, told: &crate::limits::Limits, now: i64) {
        if !self.accepts_usage() {
            return;
        }
        if let Some(folder) = self.account_folder() {
            let _ = crate::limits::save_claude(&folder, told, now);
        }
        let Some(data) = crate::thread_usage::state_dir() else {
            return;
        };
        let usage = crate::limits::usage_dir_in(&data);
        let _ = match &self.account {
            Some(watch) => crate::limits::save_claude_on(&usage, told, watch.began_with.as_deref(), now),
            None => crate::limits::save_claude(&usage, told, now),
        };
    }

    /// Where the profiles are that the engine looks at: the folder it was told (`watch_account`), and for an agent that is not looked at, the person's own.
    pub(super) fn accounts_base(&self) -> PathBuf {
        self.account.as_ref().map_or_else(crate::accounts::accounts_dir, |watch| watch.base.clone())
    }

    /// The folder of the account that is in use now, when the process that runs was begun with another. Where the store says none (it has
    /// no profile in use, or no store) the process stays as it is: nothing was switched to.
    pub(super) fn account_moved(&self) -> Option<PathBuf> {
        let watch = self.account.as_ref()?;
        let (_, now) = crate::accounts::active_env_for_in(&watch.base, watch.product, watch.folder.as_deref(), 0)?;
        (watch.began_with.as_ref() != Some(&now)).then_some(now)
    }

    /// The startup profile, the current folder's choice and the actual server must all still agree.
    /// The actual login is the server's alone. This read does not authorize an action or a microphone.
    pub(crate) fn codex_thread_for(
        &self, run: u32, profile: Option<&Path>, read: impl FnOnce() -> Option<crate::codex_bridge::ConfirmedThread>,
    ) -> Option<crate::codex_bridge::ConfirmedThread> {
        let watch = self.account.as_ref()?;
        if watch.product != crate::sessions::Product::Codex || watch.began_with.as_deref() != profile
            || self.switching.is_some() || self.runs != run || self.opts.side.is_some()
            || !matches!(self.phase, Phase::Idle | Phase::Turn(_))
        {
            return None;
        }
        let Some(chat::Event::Hello { ready: true, session: Some(session), .. }) = &self.chat.hello else { return None };
        if self.session.as_ref() != Some(session) {
            return None;
        }
        let current = || crate::accounts::codex_profile_matches(&watch.base, watch.folder.as_deref(), profile);
        destination::read_current(watch.profile_id, profile, current, read).filter(|owner| owner.thread_id == *session)
    }

    pub(super) fn replacement(&self) -> Option<PathBuf> {
        self.switching.as_ref().map(|switch| switch.target.path.clone()).or_else(|| self.account_moved())
    }

    pub(super) fn transfer_changed(&self, to: Option<&Path>) -> bool {
        self.transfer.as_ref().is_some_and(|transfer| !transfer.target.accepts(to))
            && self.queue.iter().any(|message| message.for_replacement)
    }

    pub(super) fn reserve_transfer(&mut self, to: &Path) -> std::io::Result<bool> {
        if !self.chat.on {
            return Ok(false);
        }
        if self.transfer.is_some() && self.queue.iter().any(|message| message.for_replacement) {
            return Ok(true);
        }
        let Some(session) = self.switching.as_ref().and_then(|switch| switch.source.as_deref())
            .or(self.session.as_deref()).or(self.opts.resume.as_deref()).filter(|id| !id.is_empty())
        else { return Ok(false) };
        let key = self.queue_key_on(session, Some(to));
        // A previous interruption or a separate session on this profile can have its own
        // unsent words. Never replace that file with a new list the person has not reviewed.
        if crate::scrollsave::queue_path(&self.queue_home(), &key).try_exists()? {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        let target = self.switching.as_ref().map(|switch| switch.target.clone()).unwrap_or_else(|| Destination::capture(to));
        if !target.accepts(Some(to)) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        self.transfer = Some(Transfer { target, key });
        Ok(true)
    }

    /// A retry of the same session must use exactly its original process profile.
    /// Only an explicit switch may replace it and start a different session.
    pub(crate) fn same_process_profile(&self, actual: Option<&Path>) -> bool {
        self.account.as_ref().is_none_or(|watch| identity::same_profile(watch.began_with.as_deref(), actual) && watch.profile_id.matches(actual))
    }

    /// A late usage update belongs to the running directory even after a
    /// selection change, but never to its successor at the same path.
    pub(super) fn accepts_usage(&self) -> bool {
        self.switching.is_none() && self.running_profile_intact()
    }

    pub(super) fn running_profile_intact(&self) -> bool {
        self.account.as_ref().is_none_or(|watch| watch.profile_id.matches(watch.began_with.as_deref()))
    }

    fn selected_process(&self, target: &Path) -> bool {
        let Some(watch) = &self.account else { return false };
        if !self.same_process_profile(Some(target)) {
            return false;
        }
        watch.matches_selection(Some(target))
    }

    /// The replacement may name a session other than the one the queue was held under.
    /// Its own waiting list was never loaded. Only our exact transfer may occupy that file.
    pub(super) fn check_replacement_queue(&mut self, session: &str, out: &mut Vec<Out>) -> std::io::Result<()> {
        // Check before moving the queue or replaying settings into a replacement.
        if self.switching.as_ref().is_some_and(|switch| !self.selected_process(&switch.target.path)) {
            self.window(out, chat::Event::Note { text: tr!("The account changed during startup. No messages were sent.").to_string(), bad: true });
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if self.switching.is_none() || !self.chat.on {
            return Ok(());
        }
        let key = self.queue_key(session);
        let home = self.queue_home();
        if !crate::scrollsave::queue_path(&home, &key).try_exists()? {
            return Ok(());
        }
        if self.transfer.as_ref().is_some_and(|transfer| transfer.key == key) {
            let saved = crate::scrollsave::read_queue_in(&home, std::slice::from_ref(&key));
            let pending = self.queue.iter().filter(|item| item.for_replacement && !item.wake).map(Saying::queued_line);
            if !saved.is_empty() && saved.into_iter().eq(pending) {
                return Ok(());
            }
            // A second writer replaced our file. Return only the missing messages
            // to the field without clearing the file that now belongs to that writer.
            self.transfer = None;
            let mut rows = Vec::new();
            let mut row = 0;
            self.queue.retain(|item| {
                if item.for_replacement {
                    rows.push((row, item.text.clone(), item.files.clone()));
                    return false;
                }
                if !item.wake {
                    row += 1;
                }
                true
            });
            let (texts, files) = rows.into_iter().map(|(at, text, files)| {
                self.window(out, chat::Event::Unqueued { at });
                (text, files)
            }).unzip();
            self.window(out, dropped_event(texts, files));
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }

    /// Holds a turn back, and asks for the agent to be begun again on the account that is in use (`restart_for_account`). The turn goes
    /// first in the queue of what waits, so that it is what the window shows waiting, in its place, and what a Stop, a remove or a send now
    /// finds there; it is the first of the new session and begins when that is up (`begin_held`).
    pub(super) fn hold_for_account(&mut self, prompt: Saying, echo: bool, announce: bool, to: &Path, out: &mut Vec<Out>) {
        // Words that were not told to a window as they were said (a first message, a line typed at the screen) are told as waiting.
        if announce {
            self.window(out, chat::Event::User { text: prompt.text.clone(), queued: true, files: prompt.files.clone() });
        }
        // The queue follows the switch only after checking which account actually started.
        self.queue.push_front(prompt);
        self.held = Some(Held { echo, target: to.to_owned() });
        self.restart_for_account(to, out);
    }

    /// Begins what is first in the queue, now that the agent is up on the account that is in use, when a turn was held back for it. It does
    /// not follow a second switch automatically. False where nothing was held back, or where what
    /// was has been given up since (a Stop, a remove): the next turn then goes the usual way.
    pub(super) fn begin_held(&mut self, out: &mut Vec<Out>) -> bool {
        let Some(Held { echo, target }) = self.held.take() else {
            return false;
        };
        // Browser authentication or a permission prompt can outlive the selection.
        // Leave the durable queue intact until the person sends it again.
        if !self.queue.is_empty() && !self.selected_process(&target) {
            self.queue_paused = true;
            self.enter(Phase::Idle);
            self.window(out, chat::Event::Note { text: tr!("The account changed during startup. No messages were sent.").to_string(), bad: true });
            return true;
        }
        let Some(prompt) = self.queue.pop_front() else {
            return false;
        };
        self.save_queue();
        self.start_turn(prompt, echo, false, out);
        true
    }

    /// Asks for the agent to be begun again, in a new session, on the account `to`. What belongs to the session that is left is let go of
    /// (as for the omp that falls back: `fallback_to_omp_acp`), and what the Thread shows is kept: the rows, the queue of what waits and the
    /// draft are not touched, and the window is told nothing of it until the new session is up (a `Hello` that is not ready would take back
    /// the quiet notes of the rows above). The chips keep what they show, and what is chosen on them while the agent comes up: the new session is
    /// asked for it when it is up (`session.rs`), except a wider access that was picked and that nobody answered, which is not what the Thread had and is taken back (`scope_drops_unanswered_pick`). The helpers that ran apart
    /// in the process that is left, and the questions that it asked and nobody has answered, are what is told at once: they ended with it, and no frame will say so.
    fn restart_for_account(&mut self, to: &Path, out: &mut Vec<Out>) {
        let target = self.transfer.as_ref().filter(|_| self.queue.iter().any(|message| message.for_replacement))
            .map(|transfer| transfer.target.clone()).unwrap_or_else(|| Destination::capture(to));
        self.switching = Some(Switch { target, waiting: self.queue_keys(), source: self.session.clone() });
        // next() removed the first turn from the file before discovering the switch.
        // Include it again with its attachments until the right process accepts it.
        self.save_queue();
        // A wider access that was picked and that the agent never answered goes back before the chips are kept, so that the session of the other account is not asked for it, and cannot grant it, any more than a
        // session that the same agent is begun again in is (`wake`, `scope.rs`).
        self.scope_drops_unanswered_pick(out);
        // What the chips show now is what the Thread had: the new session says its own options, and may say them before it answers (`carry_chips`).
        self.carry_chips();
        // Only the process we are leaving had a copy. Removing or promoting a
        // queue entry by its text would disclose it to the replacement.
        for waiting in &mut self.queue {
            waiting.owned = false;
            waiting.listed = false;
        }
        self.session = None;
        // A helper that runs apart from its turn and that nothing says the end of (`held_helpers.rs`) is closed as stopped, as a replay and a Stop close it: left at work it would turn on the roster through the
        // first turn of the new session, and the Manager would wait for a report that the new process cannot send.
        self.close_held_helpers(false, out);
        // A question of the process that is left, asked while no turn was at work (a helper that runs apart asks leave for a call), is not one of the new process: it counts its own requests from the first,
        // and an answer that went on to it would be heard as the answer to whatever it asks under that number.
        self.give_up_asks(out);
        // The new session is a new one, not the one that was gone back to or forked at the start.
        self.opts.resume = None;
        self.opts.fork = None;
        self.forked = None;
        // What was asked of the session that is left is not answered by the one that comes: nothing of it is taken back later.
        self.changes.clear();
        self.drop_waiting();
        self.last_usage = None;
        self.replaying = false;
        self.replayed = 0;
        self.first_printed.clear();
        self.log.clear();
        self.stays = false;
        self.retry_at = None;
        self.retries = 0;
        // Another account is another sign-in: one that is not made is asked for, as at a first start.
        self.signed_in = false;
        self.fetching_said = false;
        // The context that the ring shows is the old session's: it says nothing until the new session says, for a report of nothing is that there is no reading (`chat::readout`). Not kept for a
        // window that comes later (`chat.usage` is none), so that what the end of a turn says of the usage is still learned.
        let void = chat::Event::Usage { used: 0, size: 0, cost: None };
        self.chat.readout.watch(&void);
        if self.chat.usage.take().is_some() {
            out.push(Out::Chat(void));
        }
        self.tell(
            Told { state: Some(AgentState::Working), activity: Some("Switching account\u{2026}".to_string()), ..Told::default() },
            out,
        );
        // No request has the id 0: the one that is made when the new agent is there (`initialize`) takes its place.
        self.enter(Phase::Init(0));
        out.push(Out::Restart);
    }

    /// The questions that wait for the person are given up as the end of a turn gives them up (`turns.rs`): the agent is answered that the question was let go of, which the process that is still there
    /// for a moment can hear, and the window is told that each card is over.
    fn give_up_asks(&mut self, out: &mut Vec<Out>) {
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            // The way to sign in is the engine's own question, and there is no request of the agent's to answer.
            if !matches!(pending.what, What::SignIn { .. }) {
                out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            }
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
    }

    /// The agent was begun again, or could not be run. Where it was, `initialize` goes to the new one: what is asked of an agent is asked
    /// of each connection again. Where it was not, there is no way on: the account that was asked for is not the one that the old process
    /// runs on, and the turn is not run on it in silence.
    pub(super) fn restarted(&mut self, result: Result<Option<PathBuf>, String>, out: &mut Vec<Out>) {
        if self.phase != Phase::Init(0) {
            return;
        }
        match result {
            Ok(began_with) if self.switching.as_ref().is_some_and(|switch| !switch.target.accepts(began_with.as_deref())) => {
                // Even an omp queue removal contains the text of the message. Give it
                // only to the window and stop before sending anything to this process.
                self.return_pending(out);
                self.switching = None;
                self.fatal(tr!("The account changed during startup. No messages were sent.").to_string(), out);
            }
            Ok(began_with) => {
                if let (Some(watch), Some(switch)) = (self.account.as_mut(), self.switching.as_ref()) {
                    // The explicit handover above verified this exact target.
                    watch.profile_id = switch.target.profile;
                    watch.began_with = began_with;
                } else {
                    self.began_with(began_with);
                }
                self.initialize(out);
            }
            Err(why) => {
                let name = self.switching.take().map(|switch| switch.name()).unwrap_or_default();
                self.return_pending(out);
                self.fatal(format!("switching to the account {name} failed: {why}"), out);
            }
        }
    }

    /// Says, once the new session is up, that the agent was begun again on another account. After the `Hello`, not before: a Thread takes
    /// back the quiet notes that it was told while it started, and this is for good.
    pub(super) fn say_switched(&mut self, out: &mut Vec<Out>) {
        let Some(mut switch) = self.switching.take() else {
            return;
        };
        if let Some(transfer) = self.transfer.take() {
            switch.waiting.push(transfer.key);
            for item in &mut self.queue {
                item.for_replacement = false;
            }
        }
        // A queue left under the first profile could be offered there a second time.
        // Retire that file only after the new session has its own durable copy.
        if self.chat.on && !self.queue_unread() {
            let now = self.queue_keys();
            if !now.is_empty() && self.write_waiting(self.queue.iter()).is_ok() {
                let old: Vec<_> = switch.waiting.iter().filter(|key| !now.contains(key)).cloned().collect();
                crate::scrollsave::clear_queue_in(&self.queue_home(), &old);
            }
        }
        let words = switched_words(&switch.name());
        let shown = self.look.dim(&words);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: false });
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn another_selection_while_signing_in_keeps_the_held_turn_private() {
        use crate::sessions::Product;
        let scratch = crate::testkit::scratch::Scratch::new("held-selection");
        let base = scratch.create().join("profiles");
        for name in ["alpha", "work"] {
            crate::accounts::add_in(&base, Product::Claude, name, 0).unwrap();
        }
        let target = crate::accounts::profile_dir_in(&base, Product::Claude, "work");
        let mut engine = Engine::new(crate::acp::tests::chatty());
        engine.watch_account(base.clone(), Product::Claude, Some(target.clone()));
        crate::accounts::use_profile_in(&base, Product::Claude, "work", 0).unwrap();
        assert!(engine.selected_process(&target));
        engine.held = Some(Held { echo: true, target });
        engine.queue.push_back(Saying::words("pending".into()));
        crate::accounts::use_profile_in(&base, Product::Claude, "alpha", 0).unwrap();
        let mut out = Vec::new();
        assert!(engine.begin_held(&mut out));
        assert!(engine.queue_paused);
        assert_eq!(engine.queue.len(), 1);
        assert!(!out.iter().any(|event| matches!(event, Out::Agent(_))));
    }

    #[test]
    fn replacing_the_destination_before_initialize_returns_the_turn_to_its_pane() {
        use crate::acp::tests::{Talk, chatty};
        use crate::sessions::Product;
        let scratch = crate::testkit::scratch::Scratch::new("restart-reused");
        let base = scratch.create().join("profiles");
        let product = Product::Claude;
        for name in ["personal", "shared"] {
            crate::accounts::add_in(&base, product, name, 0).unwrap();
        }
        let source = crate::accounts::profile_dir_in(&base, product, "personal");
        let target = crate::accounts::profile_dir_in(&base, product, "shared");
        let mut pane = Talk::new(chatty());
        pane.engine.watch_account(base.clone(), product, Some(source));
        pane.up();
        crate::accounts::use_profile_in(&base, product, "shared", 0).unwrap();
        pane.says(chat::Input::Say { text: "private draft".into(), files: Vec::new() });
        assert!(pane.engine.switching.is_some());
        let before = pane.sent.len();
        std::fs::rename(&target, base.join("archived")).unwrap();
        std::fs::create_dir(&target).unwrap();
        pane.ev(Ev::Restarted(Ok(Some(target.clone()))));
        assert_eq!(pane.sent.len(), before);
        assert!(pane.heard().iter().any(|event| matches!(event,
            chat::Event::QueueDropped { texts, .. } if texts == &["private draft"]
        )));
        let mut fresh = Talk::new(chatty());
        fresh.engine.watch_account(base, product, Some(target.clone()));
        fresh.up();
        assert!(fresh.engine.selected_process(&target));
        assert!(fresh.engine.accepts_usage());
        std::fs::rename(&target, scratch.create().join("retired")).unwrap();
        std::fs::create_dir(&target).unwrap();
        assert!(!fresh.engine.accepts_usage());
        assert!(!fresh.engine.same_process_profile(Some(&target)));
        let sent = fresh.sent.len();
        fresh.says(chat::Input::Say { text: "next draft".into(), files: Vec::new() });
        assert_eq!(fresh.sent.len(), sent);
        assert!(fresh.heard().iter().any(|event| matches!(event,
            chat::Event::QueueDropped { texts, .. } if texts == &["next draft"]
        )));
    }

    #[test]
    fn failed_restart_returns_each_draft_once_without_contacting_the_replacement() {
        let scratch = crate::testkit::scratch::Scratch::new("restart-failure");
        let base = scratch.create().join("profiles");
        for started in [Err(String::from("offline")), Ok(None), Ok(Some(base.join("other")))] {
            let mut engine = Engine::new(crate::acp::tests::chatty());
            let target = base.join("work");
            engine.watch_account(base.clone(), crate::sessions::Product::Codex, Some(target.clone()));
            engine.phase = Phase::Init(0);
            engine.switching = Some(Switch { target: Destination::capture(&target), waiting: Vec::new(), source: None });
            engine.queue.push_back(Saying::words("first".into()));
            engine.queue.push_back(Saying::words("second".into()));
            let mut out = Vec::new();
            engine.restarted(started, &mut out);
            engine.return_pending(&mut out);
            assert!(engine.queue.is_empty());
            assert!(!out.iter().any(|event| matches!(event, Out::Agent(_))));
            let drafts: Vec<_> = out.iter().filter_map(|event| match event {
                Out::Chat(chat::Event::QueueDropped { texts, .. }) => Some(texts.clone()),
                _ => None,
            }).collect();
            assert_eq!(drafts, vec![vec![String::from("first"), String::from("second")]]);
        }
    }

    #[test]
    fn unreadable_selection_is_never_an_own_login_and_recovers_per_agent() {
        use crate::sessions::Product;
        let scratch = crate::testkit::scratch::Scratch::new("selection-recovery");
        let base = scratch.create().join("profiles");
        std::fs::create_dir_all(&base).unwrap();
        let state = base.join("accounts.json");
        for product in [Product::Claude, Product::Codex, Product::OpenCode] {
            let watch = Watch { base: base.clone(), product, began_with: None, folder: None, profile_id: Profile::default() };
            std::fs::write(&state, b"{").unwrap();
            assert!(watch.verified_selection().is_none());
            std::fs::write(&state, b"{}").unwrap();
            assert_eq!(watch.verified_selection(), Some(None));
            crate::accounts::add_in(&base, product, "work", 0).unwrap();
            crate::accounts::use_profile_in(&base, product, "work", 0).unwrap();
            let target = crate::accounts::profile_dir_in(&base, product, "work");
            assert!(watch.verified_selection().is_none());
            assert!(watch.matches_selection(Some(&target)));
            let other = if product == Product::Claude { Product::Codex } else { Product::Claude };
            assert!(!watch.matches_selection(Some(&crate::accounts::profile_dir_in(&base, other, "work"))));
        }
    }

    #[test]
    fn authentication_cannot_rebind_an_existing_thread() {
        let mut engine = Engine::new(crate::acp::tests::chatty());
        let scratch = crate::testkit::scratch::Scratch::new("profile-root");
        let base = scratch.create();
        let folder = base.join("work");
        std::fs::create_dir(&folder).unwrap();
        let work = folder.as_path();
        engine.watch_account(base.to_owned(), crate::sessions::Product::Codex, Some(work.into()));
        assert!(engine.same_process_profile(Some(work)));
        assert!(!engine.same_process_profile(Some(Path::new("two/work"))));
        assert!(!engine.same_process_profile(None));
        engine.began_with(None);
        assert!(engine.same_process_profile(None));
        assert!(!engine.same_process_profile(Some(work)));
    }
}

#[cfg(test)]
mod login_boundary_tests {
    use super::*;
    use crate::acp::tests::{Talk, ask_of, chatty, last_id, last_prompt, prompts_sent};

    fn send(talk: &mut Talk, text: &str) {
        talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
        talk.settle();
    }

    fn deny(talk: &mut Talk, id: u64) {
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "error":{
            "code":-32603, "message":"503 retry later",
            "data":{"error":{"code":"refresh_token_reused"}}
        }}));
    }

    #[test]
    fn refused_attempt_can_be_retried_without_accepting_a_late_success() {
        let mut talk = Talk::new(chatty());
        talk.ev(Ev::Start);
        let init = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":init,"result":{
            "protocolVersion":1, "agentInfo":{"name":"fixture"},
            "authMethods":[{"id":"key","name":"Key"}]
        }}));
        let session = last_id(&talk);
        send(&mut talk, "pending");
        talk.hears(json!({"jsonrpc":"2.0","id":session,"error":{"code":-32000,"message":"Authentication required"}}));
        let events = talk.heard();
        assert!(events.iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, .. } if texts.iter().any(|t| t == "pending"))));
        let (ask, ..) = ask_of(&events);
        talk.hears(json!({"jsonrpc":"2.0","id":0,"result":{}}));
        talk.hears(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"late"}}));
        assert_eq!(last_id(&talk), session);
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        let first = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":first,"error":{"code":-32603,"message":"cancelled"}}));
        let (retry, ..) = ask_of(&talk.heard());
        assert_ne!(retry, ask);
        talk.says(chat::Input::Answer { ask: retry, choice: Some(0) });
        let second = last_id(&talk);
        assert_ne!(first, second);
        talk.hears(json!({"jsonrpc":"2.0","id":first,"result":{}}));
        assert_eq!(last_id(&talk), second);
        talk.hears(json!({"jsonrpc":"2.0","id":second,"result":{}}));
        let ready = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":ready,"result":{"sessionId":"review"}}));
        assert!(prompts_sent(&talk).is_empty());
        send(&mut talk, "confirmed");
        assert_eq!(prompts_sent(&talk), ["confirmed"]);
    }

    #[test]
    fn replies_after_a_profile_switch_cannot_start_the_other_session() {
        for success in [true, false] {
            finish_after_switch(success);
        }
    }

    fn finish_after_switch(success: bool) {
        use crate::sessions::Product;
        let scratch = crate::testkit::scratch::Scratch::new("auth-selection");
        let base = scratch.create().join("profiles");
        for name in ["alpha", "work"] {
            crate::accounts::add_in(&base, Product::Claude, name, 0).unwrap();
        }
        let target = crate::accounts::profile_dir_in(&base, Product::Claude, "work");
        crate::accounts::use_profile_in(&base, Product::Claude, "work", 0).unwrap();
        let mut talk = Talk::new(chatty());
        talk.engine.watch_account(base.clone(), Product::Claude, Some(target));
        talk.ev(Ev::Start);
        let init = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":init,"result":{
            "protocolVersion":1, "agentInfo":{"name":"fixture"},
            "authMethods":[{"id":"key","name":"Key"}]
        }}));
        let session = last_id(&talk);
        send(&mut talk, "pending");
        talk.hears(json!({"jsonrpc":"2.0","id":session,"error":{"code":-32000,"message":"Authentication required"}}));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        let auth = last_id(&talk);
        assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
        crate::accounts::use_profile_in(&base, Product::Claude, "alpha", 0).unwrap();
        let before = talk.sent.len();
        if success {
            talk.hears(json!({"jsonrpc":"2.0","id":auth,"result":{}}));
        } else {
            deny(&mut talk, auth);
            assert!(talk.engine.asks.is_empty());
            assert!(talk.exit.is_some());
        }
        assert_eq!(talk.sent.len(), before);
        assert!(!talk.engine.signed_in);
        assert!(prompts_sent(&talk).is_empty());
    }

    #[test]
    fn issuer_details_stop_retry_only_for_the_reporting_adapter() {
        let mut codex = Talk::new(Options { command: vec!["codex-acp".into()], ..chatty() });
        let other = Talk::new(Options { command: vec!["claude-agent-acp".into()], ..chatty() });
        let diagnostic = json!({"error":{"message":"refresh_token_invalidated"}});
        let refusal = |data| Failure { code: -32603, message: "503 retry later".into(), data: Some(data) };
        assert!(!other.engine.expired_session_message(&refusal(diagnostic.clone())));
        for data in [
            json!({"error":"temporarily_unavailable","code":"invalid_grant"}),
            json!({"error":{"code":"server_error","message":"invalid_grant"}}),
            json!({"error_description":"token refresh timed out"}),
            json!({"details":{"error":{"message":"expired_token"}}}),
            json!({"error":{"message":["invalid_grant"]}}),
        ] {
            assert!(!codex.engine.expired_session_message(&refusal(data)));
        }

        codex.engine.tries_again_by(|| true, None);
        codex.up();
        codex.heard();
        for data in [diagnostic, json!({"error_description":"invalid_grant"})] {
            send(&mut codex, "reviewed");
            send(&mut codex, "pending");
            let id = last_prompt(&codex);
            codex.hears(json!({"jsonrpc":"2.0","id":id,"error":{
                "code":-32603,"message":"503 retry later","data":data
            }}));
            assert!(codex.heard().iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. }
                if texts.iter().any(|text| text == "pending"))));
        }
        assert_eq!(prompts_sent(&codex), ["reviewed", "reviewed"]);
    }

    #[test]
    fn profile_changes_block_both_omp_lists_and_late_replies() {
        use crate::sessions::Product;
        let scratch = crate::testkit::scratch::Scratch::new("omp-selection");
        let base = scratch.create().join("profiles");
        for name in ["first", "second"] {
            crate::accounts::add_in(&base, Product::Claude, name, 0).unwrap();
        }
        let folder = crate::accounts::profile_dir_in(&base, Product::Claude, "first");
        for kind in ["read_login", "read_logout", "omp_login_providers", "omp_logout_accounts", "omp_logout_done"] {
            crate::accounts::use_profile_in(&base, Product::Claude, "first", 0).unwrap();
            let mut talk = crate::acp::tests::omp_thread();
            talk.engine.watch_account(base.clone(), Product::Claude, Some(folder.clone()));
            let initial = talk.sent.len();
            talk.says(chat::Input::ReadLoginProviders);
            talk.says(chat::Input::ReadLogoutAccounts);
            assert_eq!(talk.sent.len(), initial + 2);
            talk.heard();
            let before = talk.sent.len();
            crate::accounts::use_profile_in(&base, Product::Claude, "second", 0).unwrap();
            match kind {
                "read_login" => talk.says(chat::Input::ReadLoginProviders),
                "read_logout" => talk.says(chat::Input::ReadLogoutAccounts),
                _ => talk.update(json!({"sessionUpdate":kind,"providerId":"remote","label":"private",
                    "providers":[{"id":"remote"}],"accounts":[{"providerId":"remote","credentialId":91}]})),
            }
            assert!(talk.exit.is_some());
            assert_eq!(talk.sent.len(), before);
            assert!(!talk.heard().iter().any(|event| matches!(event,
                chat::Event::LoginProviders { .. } | chat::Event::LogoutAccounts { .. } | chat::Event::OpenUrl { .. }
                | chat::Event::Note { bad: false, .. })));
        }
    }

    #[test]
    fn structured_expiry_requires_explicit_authentication_and_review() {
        let mut talk = Talk::new(Options { command: vec!["claude-agent-acp".into()], ..chatty() });
        talk.ev(Ev::Start);
        let init = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":init,"result":{
            "protocolVersion":1, "agentInfo":{"name":"Claude Code"},
            "authMethods":[{"id":"fixture","name":"Fixture"}]
        }}));
        let new = last_id(&talk);
        send(&mut talk, "draft");
        deny(&mut talk, new);
        let (ask, ..) = ask_of(&talk.heard());
        assert!(prompts_sent(&talk).is_empty());
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
        let auth = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":auth,"result":{}}));
        let current = last_id(&talk);
        assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
        talk.hears(json!({"jsonrpc":"2.0","id":new,"result":{"sessionId":"stale"}}));
        talk.hears(json!({"jsonrpc":"2.0","id":current,"result":{"sessionId":"current"}}));
        assert!(prompts_sent(&talk).is_empty());
        send(&mut talk, "reviewed");
        send(&mut talk, "follow-up");
        let prompt = last_prompt(&talk);
        deny(&mut talk, prompt);
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts.iter().any(|text| text == "follow-up"))));
        assert_eq!(prompts_sent(&talk), ["reviewed"]);
        assert_eq!(talk.sent.iter().find(|row| row["id"] == prompt).unwrap()["params"]["sessionId"], "current");
    }
}
