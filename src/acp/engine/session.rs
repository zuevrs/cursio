use super::*;
use super::model_words::{Named, model_named, not_offered};

/// What a Thread says in `initialize` that it can do for an agent: little, besides asking the user. It depends on the agent's card (`card`), on whether a person is
/// at a terminal (`interactive`) and on whether the Thread runs commands for the agent (`terminals`), and on nothing else, so that a start made ahead of any Thread
/// (`acp::warm`) says the very same words as the Thread that takes it would (`first_request`).
fn capabilities_for(card: Option<&'static crate::vendors::VendorSpec>, interactive: bool, terminals: bool) -> Value {
    let mut capabilities = json!({
        "fs": {"readTextFile": false, "writeTextFile": false},
        "terminal": terminals,
        "session": {
            "configOptions": {"boolean": {}},
            "notices": {},
            "compaction": {},
        },
        "_meta": {
            "parameterizedModelPicker": true,
        },
    });
    // Said to every agent but one whose card keeps it back: Claude Code's adapter shows a helper in a form that is not read here when it is
    // told that the client takes subagents (`VendorAcpQuirks::says_subagents`).
    if card.is_none_or(|card| card.acp_quirks.says_subagents()) {
        capabilities["subagents"] = json!({});
        capabilities["_meta"]["subagents"] = json!(true);
    }
    // The plan as a document: an agent that is told so sends its plan in one typed update (`plan_update`), which the Thread draws
    // (`transcript::plan_document`). Said only to an agent whose card asks for it (`wants_plan_document`, b747): another that is told `plan` may
    // send what nothing here has read.
    if card.is_some_and(|card| card.acp_quirks.wants_plan_document()) {
        capabilities["plan"] = json!({});
    }
    // The AIR extensions of an agent whose bridge takes them (`VendorSpec::air`): exactly the capabilities that something in the Thread reads. An agent whose card
    // names none is told nothing of them, and its `initialize` is what it was.
    if let Some(card) = card.filter(|card| !card.air.is_empty()) {
        capabilities["_meta"]["jetbrains"] = air::client_meta(card.air);
    }
    // The output of a command as it is printed (`_meta.terminal_output_delta`), said only to an agent whose card asks for it (`VendorAcpQuirks::says_terminal_output_delta`): an adapter that is told the
    // extensions above and not this key sends the output of a command nowhere, and the row of the command has nothing to show.
    if card.is_some_and(|card| card.acp_quirks.says_terminal_output_delta()) {
        capabilities["_meta"]["terminal_output_delta"] = json!(true);
    }
    if interactive {
        // The agent may ask the user for words, and for choices, and to open a link (which the user is asked first).
        capabilities["elicitation"] = json!({"form": {}, "url": {}});
        // And name a way to sign in that is gone through at this terminal: `Out::Login` runs it there, and it is what a
        // person is for. An agent that is told so may offer one (pi's does whatever it is told; OpenCode checks `_meta["terminal-auth"]`).
        capabilities["auth"] = json!({"terminal": true});
        capabilities["_meta"]["terminal-auth"] = json!(true);
    }
    capabilities
}

/// The params of `initialize`: who this is, what it can do (`capabilities_for`) and the version of the protocol.
fn initialize_params(card: Option<&'static crate::vendors::VendorSpec>, interactive: bool, terminals: bool) -> Value {
    json!({
        "protocolVersion": PROTOCOL,
        "clientCapabilities": capabilities_for(card, interactive, terminals),
        "clientInfo": {
            "name": "cursio",
            "title": "Cursio",
            "version": env!("CARGO_PKG_VERSION"),
        },
    })
}

/// The options that the adapter of Claude Code hands the Claude Code SDK for a session (`_meta.claudeCode.options` of a request that begins one), made where the request has none yet, so that
/// each key that Cursio puts in is added to the others and never takes the place of them (the delivery of the servers and the settings, `with_argv_delivery`, and the summaries of thoughts,
/// `with_thinking_summaries`, both ask for them). None only where `params` is no object and cannot be made one, which a request of the engine never is: the callers then say nothing, and the
/// request goes as it was.
fn claude_options(params: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    // The adapter's own keys are put in as keys (`entry`), like the other words of its protocol: they are no text that a person reads.
    let code = nested(params, &["_meta"])?.entry("claudeCode".to_string()).or_insert(Value::Null);
    object(object(code)?.entry("options".to_string()).or_insert(Value::Null))
}

/// `slot` as the object it is, made one (empty) where it was none.
fn object(slot: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    if !slot.is_object() {
        *slot = Value::Object(serde_json::Map::new());
    }
    slot.as_object_mut()
}

/// The object that stands at `path` under the request's `params`, made (with the ones above it) where there is none: what one part of the engine puts in a request is put beside what another part put
/// already, never in its place. None under the same condition as `claude_options`.
fn nested<'a>(params: &'a mut Value, path: &[&str]) -> Option<&'a mut serde_json::Map<String, Value>> {
    let mut map = object(params)?;
    for key in path {
        map = object(map.entry(key.to_string()).or_insert(Value::Null))?;
    }
    Some(map)
}

/// The first message that a Thread was started with (`--prompt`, `--prompt-file`), when it has words to say: one of white space alone is none, as no turn begins with it. The program says it
/// as its Thread begins (`cli::launch_place`, which takes a place for a Thread that has words), and the engine as it tells the pane that the Thread is at work (`first_prompt_task`).
pub(crate) fn first_words(prompt: Option<&str>) -> Option<&str> {
    prompt.filter(|prompt| !prompt.trim().is_empty())
}

/// The first line that a Thread of this program says to its agent: `initialize`, with the number of a request that begins the count (`next_id`). A Thread that
/// is started with these words says exactly it, which is how an adapter that was started and asked ahead (`acp::warm`) can be handed to a Thread whose own first
/// line would have been the same: the holder says it, and the Thread that takes the adapter does not say it again. A test starts a real engine and compares
/// (`first_request_is_the_line_a_started_engine_says`), so a change to what `initialize` carries that is made in one place only fails there.
pub(crate) fn first_request(command: &[String], name: Option<&str>, omp_rpc: bool, interactive: bool, client_terminal: bool) -> String {
    let who = name.map(str::to_string).or_else(|| command.first().map(|program| base_name(program))).unwrap_or_default();
    let card = crate::vendors::acp_vendor(command, &who, omp_rpc);
    let terminals = client_terminal || card.is_some_and(|card| card.client_terminal);
    request(1, "initialize", initialize_params(card, interactive, terminals))
}

impl Engine {
    // ---- getting started

    pub(super) fn start(&mut self, out: &mut Vec<Out>) {
        let hello = chat::Event::Hello {
            who: self.who.clone(),
            cwd: tidy_home(&self.opts.cwd),
            ready: false,
            // A session that is gone back to is the one asked for, and is known from the start.
            session: self.opts.resume.clone(),
        };
        self.window(out, hello);
        // A folder that this program may not look into is said before anything is asked of the agent that is to work in it (`folder.rs`).
        self.say_unreadable_folder(out);
        // The first message that a helper was started with stands in its window now, as the row of a message that waits (`Event::Early`), and not only when the agent is up
        // and its turn says it (b1798).
        self.tell_first_prompt_early(out);
        self.initialize(out);
        let program = self.opts.command.first().cloned().unwrap_or_default();
        let note = self.look.dim(&format!("starting {}\u{2026}", base_name(&program)));
        self.note(out, &note);
        // A Thread that was given its name is told with it now; one that was not is told when the agent has said its own (`initialized`), so that the
        // name it is told with is the one it keeps.
        if self.opts.name.is_some() {
            self.tell_first_prompt(out);
        }
    }

    /// Tells the window the words that this Thread was started with as a message that waits for the agent (`Event::Early`): the first thing a helper's window shows is what
    /// it was asked to do, and the turn that says the same words is that row (`ChatLog::apply`). A Thread that goes back to a session, forks one or is a side has rows of its
    /// own to show first, and words too long for one event of the wire are told by the turn alone.
    fn tell_first_prompt_early(&mut self, out: &mut Vec<Out>) {
        if self.opts.resume.is_some() || self.opts.fork.is_some() || self.opts.side.is_some() {
            return;
        }
        if let Some(text) = self.first_prompt_task().filter(|text| !too_long(text)) {
            self.window(out, chat::Event::Early { text });
        }
    }

    /// The first message that this Thread holds and has not said yet, when it has words to say (`--prompt`, `--prompt-file`): what it is to do.
    pub(super) fn first_prompt_task(&self) -> Option<String> {
        first_words(self.opts.prompt.as_deref()).map(str::to_string)
    }

    /// A Thread that holds its first message is at work from its start: the message is the work, and only the turn that says it is still to come. Until
    /// that turn begins, neither the screen of a Thread that is ready (its box is a prompt) nor a state that was cleared may read as a helper that is done,
    /// which is what a wait for several helpers made of it (`control::classify_wait_state`).
    fn tell_first_prompt(&mut self, out: &mut Vec<Out>) {
        if let Some(task) = self.first_prompt_task() {
            // Under a limit on how many Threads work at once the Thread takes its place now, as it is at work from its start. Where there is none it is not at
            // work: it tells the pane no state (one that sits still while it is told Working reads as stalled to a Manager that waits for it), and its first
            // message waits for room when its turn is to begin (`room.rs`).
            if self.takes_a_place().is_err() {
                return;
            }
            self.tell(Told { state: Some(AgentState::Working), task: Some(task.clone()), ..Told::default() }, out);
            self.told_from_start = Some(task);
        }
    }

    /// Says who this is and what it can do for the agent, to a connection that is new.
    pub(super) fn initialize(&mut self, out: &mut Vec<Out>) {
        if (self.waking || self.recovery.reviewing || self.switching.is_some()) && self.profile_blocked(out) {
            return;
        }
        let id = self.next_id();
        self.reset_reply_turns();
        self.enter(Phase::Init(id));
        // A connection that is new has not been said not to read yet.
        self.not_read_said = false;
        // Nor has its agent said anything of itself: the window is told so, and what the connection before it said is gone from its view.
        self.tell_starting(out);
        // Nor has its agent said that it is getting itself ready (`preparing_tick`), nor printed a line that shows it alive (`start_goes_on`).
        self.preparing = None;
        self.printed_at = None;
        // A line of the program before it, which the line of the start still shows, is taken away: this one has printed none.
        if self.printing_told.take().is_some() {
            self.window(out, chat::Event::Printing { line: None });
        }
        // Nor has it the wakeups and the crons of the program before it: they lived in that program.
        self.wakeups.forget();
        out.push(Out::Agent(request(id, "initialize", initialize_params(self.vendor(), self.opts.interactive, self.serves_terminals()))));
    }

    /// What a failure before the agent was up is worded with: what the agent printed first, when it printed something. A stack trace
    /// says what went wrong in its first line, and the last lines that are told after it are its frames.
    pub(super) fn with_first_printed(&self, words: String) -> String {
        match self.first_printed.first().filter(|_| self.before_session()) {
            Some(first) => format!("{words}; the first it printed was: {}", cut(first.trim(), 200)),
            None => words,
        }
    }

    /// Whether the agent has not yet answered its first session request (`session/new`, `session/load`, or `session/resume`).
    pub(crate) fn before_session(&self) -> bool {
        matches!(self.phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login)
    }

    /// Whether omp, started in the session that this Thread was asked to go back to, has printed that it does not have it.
    pub(crate) fn omp_lacks_session(&self) -> bool {
        self.opts.omp_rpc
            && self.opts.resume.is_some()
            && self.before_session()
            && self.first_printed.iter().chain(self.log.iter()).any(|line| is_session_not_found_line(line))
    }

    /// What a Thread says of a session that the agent does not have: the words of every agent's failed `session/load`, which `chat_states` reads as `no session`.
    fn no_session_words(&self, asked: &str) -> String {
        let name = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        format!("no session: {name} does not have the session {asked}")
    }

    /// What the engine tells of a request for a session that the agent answered with an error: `no session: ` and the words of the answer. The window takes the first words off where it shows the rest
    /// (`thread_states::after_no_session`), and tells a start that was refused from a program that stopped by them.
    fn no_session_after(said: &str) -> String {
        format!("no session: {said}")
    }

    /// Whether a fork that the agent refused, or answered with no session, goes on as a new session that begins with the words the caller gave for it (`--prompt`: the brief of the session that was
    /// forked). It never does with none: Cursio has no words of its own to begin a session with, and a message that nobody wrote would be said to the agent as if the person had said it, in a session
    /// that holds nothing of the one forked. The fork then ends with the agent's own words (`no session: ...`), the session it came from is as it was, and trying again is the person's to ask. A side
    /// never begins another session: it would not read only, and it would be told words of a Thread that it is no part of.
    fn fork_may_begin_anew(&self) -> bool {
        self.opts.side.is_none() && self.opts.prompt.is_some()
    }

    /// The words that end a Thread whose omp said it does not have the session it was started in, and none where it did not say so.
    pub(super) fn session_missing_words(&self) -> Option<String> {
        let asked = self.opts.resume.as_deref().filter(|_| self.omp_lacks_session())?;
        Some(self.no_session_words(asked))
    }

    /// What the agent printed, before its session began, of a Bun that is older than the one it needs (`omp_bun::too_old`): omp 19.1.0 ends at once with that one line. It is the same for omp's own
    /// protocol and for `omp acp`, so it is asked of every start that ended, in whatever way it was begun.
    pub(crate) fn bun_too_old(&self) -> Option<omp_bun::TooOld> {
        if !self.before_session() {
            return None;
        }
        self.first_printed.iter().chain(self.log.iter()).find_map(|line| omp_bun::too_old(line))
    }

    /// The flag of the line `command` that the program named, in a parser's words and before its session began, as one that it does not know, where it is a flag that the card says an older program lacks
    /// (`VendorAcpQuirks::flags_an_older_program_lacks`). The start is then begun once more without it (`cli::unknown_flag_falls_back`), so a program that is older than the Thread's line opens as it did.
    /// None where the program said nothing of the kind, said it of another word (a word of the person's own line is theirs to mend), or where the card names none.
    pub(crate) fn unknown_flag_of(&self, command: &[String]) -> Option<String> {
        if !self.before_session() {
            return None;
        }
        let card = self.vendor()?;
        card.acp_quirks
            .flags_an_older_program_lacks()
            .iter()
            .find(|flag| command.iter().any(|word| word == *flag) && self.first_printed.iter().chain(self.log.iter()).any(|line| crate::acp::usage_words::names_an_unknown_flag(line, flag)))
            .map(|flag| (*flag).to_string())
    }

    /// `restart_start` for a program that is run from now on by `configured`, the line that the Thread was given without a flag that the program does not know (`unknown_flag_of`). Nothing is said of it:
    /// the older program has nothing that the flag was there to keep the Thread apart from.
    pub(crate) fn restart_without_flag(&mut self, configured: Vec<String>) -> Vec<Out> {
        self.opts.command = configured;
        self.restart_start()
    }

    /// The words that end a Thread whose agent said that the Bun that runs it is too old: the least version, the one that was found and the way. None where it did not say so.
    pub(super) fn bun_upgrade_words(&self) -> Option<String> {
        let old = self.bun_too_old()?;
        let name = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        Some(tr_f!(
            "{name} needs Bun {minimum} or newer, and this computer has {found}: run `{command}`, then start the Thread again",
            name = name,
            minimum = old.minimum,
            found = old.found,
            command = old.command
        ))
    }

    /// Switches an `omp --mode rpc` engine that ended before answering its first request onto the `omp acp`
    /// fallback command, preserving any messages the person already queued while the thread was starting,
    /// and starts the `initialize` handshake on the new child process.
    pub(crate) fn fallback_to_omp_acp(&mut self, acp_cmd: Vec<String>) -> Vec<Out> {
        self.opts.command = acp_cmd;
        self.opts.omp_rpc = false;
        self.fork_fallback_note = Some(
            tr!("omp ended before it answered. This Thread starts it again with omp acp.").to_string(),
        );
        self.restart_start()
    }

    /// Switches an engine whose omp ended before answering its first request in `--mode rpc-ui` onto the plain `--mode rpc` line
    /// (`omp_mode::next_after_ended`): what `fallback_to_omp_acp` does, one step less far down. The Thread says that omp cannot ask it questions there
    /// (fix187).
    pub(crate) fn fallback_to_omp_plain(&mut self, plain_cmd: Vec<String>) -> Vec<Out> {
        self.opts.command = plain_cmd;
        self.fork_fallback_note = Some(tr!("omp ended before it answered. This Thread starts it again in its plain mode, where omp cannot ask you questions.").to_string());
        self.restart_start()
    }

    /// Whether `initialize` was sent and has not been answered yet.
    pub(crate) fn initializing(&self) -> bool {
        matches!(self.phase, Phase::Init(_))
    }

    /// Begins the connection again on a new child process of the same agent: what the Thread has been told so far stays, and the handshake
    /// is sent anew. A direct start of an adapter that ended before it answered is made again this way, with the line that was given
    /// (`adapters`, fix105), and so is the fallback of `omp --mode rpc`.
    pub(crate) fn restart_start(&mut self) -> Vec<Out> {
        self.phase = Phase::Idle;
        self.session = None;
        // What was asked of the session that is left is not answered by the one that comes: nothing of it is taken back later.
        self.changes.clear();
        self.drop_waiting();
        self.last_usage = None;
        self.replaying = false;
        self.replayed = 0;
        self.forget_unread_lines();
        self.first_printed.clear();
        self.omp_went_to = None;
        self.log.clear();
        self.stays = false;
        self.retry_at = None;
        self.retries = 0;
        self.not_read_said = false;
        self.forked = None;
        // What the process that is left said of taking a message into the turn is not said by the one that comes, nor what it said of beginning turns by itself.
        self.steering = false;
        self.prompt_in_turn = false;
        self.starts_own_turns = false;
        self.own = None;
        self.late_over();
        self.held_apart.clear();
        self.background_pids.clear();
        // The summary that the process that is left was to give of its first exchange does not come from the one that begins again.
        self.note_summary = super::updates::NoteSummary::NotDue;
        self.last_turn_stopped = None;
        // Nor is what it said of asking its own questions.
        self.asks_itself = false;
        // The process that is left had a door of its own, and the one that comes asks for its own.
        self.doorway.shut();
        self.doorway.forget();
        let mut out = Vec::new();
        // What the tool that asks the person held for the process that is left is not held for the one that comes.
        self.end_held(false, &mut out);
        if self.chat.on {
            self.window(&mut out, chat::Event::Rewindable { can: false });
            self.window(&mut out, chat::Event::Steerable { can: false });
            self.tell_takes_in_turn(&mut out);
        }
        self.initialize(&mut out);
        out
    }

    /// Whether updates arriving now are replaying earlier session history rather than a live turn.
    pub(super) fn is_replaying(&self) -> bool {
        self.replaying || self.before_session()
    }

    pub(super) fn fatal(&mut self, words: String, out: &mut Vec<Out>) {
        self.fatal_saying(words, None, out);
    }

    /// `fatal`, with `unfinished` for what is offered under the words when the agent printed nothing before its session but its own log of what it was doing: that the start did not
    /// come to an end, in our own words, where a line of that log was read as the reason (`printed_with_failure`).
    pub(super) fn fatal_saying(&mut self, words: String, unfinished: Option<String>, out: &mut Vec<Out>) {
        self.fatal_offering(words, unfinished, true, out);
    }

    /// `fatal_saying`, with `offer_log` for whether the lines that the agent printed are offered under the words: a failure whose own words name the cause is said by those words alone
    /// (`names_the_cause`), and the lines stay where the agent's output is kept.
    pub(super) fn fatal_offering(&mut self, words: String, unfinished: Option<String>, offer_log: bool, out: &mut Vec<Out>) {
        // Once it is said that a session could not be gone back to, it is said.
        if self.stays {
            return;
        }
        // A failed start has no confirmed destination for unsent input.
        if matches!(self.phase, Phase::Session(_)) && self.switching.is_none() {
            self.return_pending(out);
        }
        // A window shows what went wrong, and the two ways out (the other form of the same session, a chat that is new): the
        // program stays for that, and ends when the window lets go of it (the pane is switched, or closed) or at Ctrl-C there.
        self.stays = self.chat.on && (self.opts.resume.is_some() || self.opts.fork.is_some() || self.waking) && self.before_session();
        let shown = format!("{} {}", self.look.red("\u{2717}"), words);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words.clone(), bad: true });
        let log = if offer_log { self.printed_with_failure(unfinished) } else { Vec::new() };
        if !log.is_empty() {
            let lines = log.iter().map(|line| cut(line, 200)).collect::<Vec<_>>().join("\n");
            self.window(out, chat::Event::Note { text: lines, bad: false });
        }
        for line in &log {
            let shown = self.look.dim(&format!("  {}", cut(line, self.room())));
            self.note(out, &shown);
        }
        // An agent that ends with the refusal of a closed folder that the start let by is told what to do about it, after its own words (`folder.rs`).
        let said: Vec<&str> = log.iter().map(String::as_str).chain([words.as_str()]).collect();
        self.say_closed_after(&said, out);
        self.tell(Told { state: Some(AgentState::Error), message: Some(words), ..Told::default() }, out);
        self.leave(1, out);
    }

    /// What the agent printed that a failure offers under its words: the last six lines of it. Before the session those are without the lines of the agent's own log of what it is doing (`is_chatter`),
    /// which say nothing of what went wrong and were read as the reason (Hermes Agent's first start: a plugin registering a web provider, under `no session: Internal error`); a line that is an error
    /// stays wherever it stands among them. Where the agent printed nothing else, `unfinished` is offered in their place.
    fn printed_with_failure(&self, unfinished: Option<String>) -> Vec<String> {
        if !self.before_session() {
            // omp's words about the file it went on in say nothing of what failed, and a path of its own folder is no first word of a card (`omp_redirect`).
            let said: Vec<&String> = self.log.iter().filter(|line| !omp_redirect::is_redirect_talk(line)).collect();
            return said[said.len().saturating_sub(6)..].iter().map(|line| (*line).clone()).collect();
        }
        let said: Vec<&String> = self.log.iter().filter(|line| !is_chatter(line)).collect();
        let mut lines: Vec<String> = said[said.len().saturating_sub(6)..].iter().map(|line| (*line).clone()).collect();
        if lines.is_empty() && !self.log.is_empty() {
            lines.extend(unfinished);
        }
        lines
    }

    /// What an agent that printed nothing but its own log of what it was doing, and gave no session, is told by: that it did not finish starting, and the one thing to press.
    fn did_not_finish_words(&self) -> String {
        let name = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        let name = if name.trim().is_empty() { tr!("The agent").to_string() } else { name };
        // Short enough for a terminal of eighty columns, where a line that is longer is cut at its end (`room`).
        tr_f!("{name} did not finish starting; press Resume Thread to try again", name = name)
    }

    pub(super) fn initialized(&mut self, result: Value, out: &mut Vec<Out>) {
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            let words = match version {
                // fix125: the name that a person looks up, and Cursio for `this`.
                Some(other) => format!("the agent speaks version {other} of the Agent Client Protocol; Cursio speaks {PROTOCOL}"),
                None => "the agent did not say which version of the Agent Client Protocol it speaks".to_string(),
            };
            self.fatal(words, out);
            return;
        }
        if let Some(info) = result.get("agentInfo") {
            let name = text(info, "title").or_else(|| text(info, "name"));
            if let Some(name) = name.filter(|name| !name.trim().is_empty() && self.opts.name.is_none()) {
                self.who = match text(info, "version") {
                    Some(version) if !name.contains(version) => format!("{name} {version}"),
                    _ => name.to_string(),
                };
            }
        }
        self.forget_older_build(&result);
        // What an adapter says of itself (`codex-acp 0.9.1`, `claude-agent-acp 0.99.1`) is not what a person calls the agent. Where a card knows the
        // agent by its command, the Thread says the card's name, whether or not `--name` carried it: the side of a Thread, and every other place
        // that shows who it is with, say the same words (`fix176_thread_across_agents`, t6). The adapter's own words stay in what the agent said.
        if self.opts.name.is_none()
            && let Some(card) = self.vendor()
        {
            self.who = card.display_name.to_string();
        }
        if self.opts.name.is_none() {
            self.tell_first_prompt(out);
        }
        // What the agent says of its AIR extensions (the goal and the actions it takes of it, the capabilities it has) is kept for the session.
        self.air = air::Said::of(&result);
        // What the table says of this agent, and over it what the agent says now (`vendors::thread_caps`): the controls that follow are drawn by that.
        self.caps = crate::vendors::thread_caps::Run::of_card(self.vendor().map(|card| card.id));
        self.caps.at_initialize(&result);
        // A doubt of an empty list is the program's that said it: the one that is begun again has said no list that was not believed yet, so its first empty one is held as any first one is (`list_holds`).
        self.list_doubts = list_holds::Doubts::default();
        let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
        self.can_load = can.get("loadSession").and_then(Value::as_bool).unwrap_or(false);
        self.can_resume = can.get("sessionCapabilities").and_then(|sessions| sessions.get("resume")).is_some_and(|resume| !resume.is_null());
        self.can_extra_dirs = can.get("sessionCapabilities").and_then(|sessions| sessions.get("additionalDirectories")).is_some_and(|dirs| !dirs.is_null());
        self.can_system_prompt = super::super::system_paragraph::advertised(can);
        let prompts = can.get("promptCapabilities").unwrap_or(&Value::Null);
        self.can_image = prompts.get("image").and_then(Value::as_bool).unwrap_or(false);
        self.can_embed = prompts.get("embeddedContext").and_then(Value::as_bool).unwrap_or(false);
        self.fork_method = fork_method_of(can);
        self.can_fork = self.fork_method.is_some();
        self.steering = super::super::negotiated::steering_said(&result);
        // Whether it takes a second prompt into the turn that runs: its card says where in this answer it says so (Droid and Devin do).
        self.prompt_in_turn = self.vendor().and_then(|card| card.acp_quirks.prompt_in_turn_flag()).is_some_and(|flag| result.pointer(flag).and_then(Value::as_bool) == Some(true));
        // Whether this agent begins turns by itself: its card tells it from what it answered (OpenCode 2 does, 1 never did). omp over rpc always may: when a helper of its has ended, it
        // hands the helper's words back as a run of its own, and the bridge (`omp_rpc.rs`) tells it as the plain words of a session with no prompt open.
        self.starts_own_turns = self.opts.omp_rpc || self.vendor().is_some_and(|card| card.acp_quirks.starts_own_turns(&result));
        // Whether it asks its own questions: OpenCode 2 does, with the protocol's own, and is given none of Cursio's (`thread_asker`, `say_no_address`, the briefing).
        self.asks_itself = self.vendor().is_some_and(|card| card.acp_quirks.asks_by_itself(&result));
        // How it takes tool servers, which with its card says how Cursio's tools are given (`door`).
        let card = self.vendor();
        self.doorway.learn(can, card);
        self.say_no_address(card);
        // A window that is told that it can makes a button of it; it is told once per connection, and again to a window that comes later.
        self.window(out, chat::Event::Forkable { can: self.can_fork });
        // And whether it takes a message into the turn that is at work, which is what its Send now does where its card has the request for it.
        self.tell_takes_in_turn(out);
        // And whether the card says that it keeps its helpers' words in a file that this program reads, which is what puts the chip on a finished helper's card.
        self.tell_reads_helpers(out);
        // And whether it takes pictures, so that one that it would not take is not offered to it.
        self.window(out, chat::Event::Takes { image: self.can_image });
        // And whether it can be let go of while the Thread is quiet and be brought back from its session (`asleep.rs`).
        self.tell_wakeable(out);
        // And all of what it said, as one piece, so that a window reads it as of this start and of no other.
        self.tell_spoke(&result, out);
        self.ways = auth_methods_of(&result, &self.opts.command);
        self.methods = self.ways.iter().map(|way| (way.id.clone(), way.name.clone())).collect();
        match self.opts.auth.clone() {
            // A way that was asked for is gone through once: the connection that is begun again after it is signed in.
            Some(id) if !self.signed_in => {
                let way = self.ways.iter().find(|way| way.id == id).cloned().unwrap_or_else(|| AuthMethod::agent(&id));
                self.sign_in(&way, out);
            }
            _ => self.new_session(out),
        }
    }

    /// What the rail is told while the agent signs in, and while it is connected again after the person is back from signing in at the terminal: at work, in these words.
    fn signing_in_told() -> Told {
        Told { state: Some(AgentState::Working), activity: Some(tr!("Signing in\u{2026}").to_string()), ..Told::default() }
    }

    /// Signs in to the agent by one of the ways it offers. What comes of it is waited for as long as it takes: a way
    /// may be one that is gone through in a browser, or at the terminal. Not for ever: a sign-in that shows no sign of life for
    /// `SIGN_IN_WITHIN` is given up on (the agent's own here, `sign_in_lapsed`; one at the terminal by `cli::run_login`).
    fn sign_in(&mut self, way: &AuthMethod, out: &mut Vec<Out>) {
        if self.profile_blocked(out) {
            return;
        }
        match &way.login {
            Login::Agent => {
                // A way that its card sends to the terminal (`SignInRoute::AtTerminal` names it): the page that the agent would drive ends in a code that a Thread has no place for, so the
                // way is run as the card's own line at the terminal of this pane, and the agent is never asked to `authenticate` for it. A way that the card does not name (a key of the
                // person's own, which has no page) is asked of the agent as it always was.
                if let Some((program, args)) = self.terminal_route(way) {
                    // What is said of it is the agent's name, not the way's (`Log in with browser`): the card's line is the agent's own sign-in, whichever way was chosen.
                    let who = self.who.clone();
                    return self.sign_in_at_terminal(&who, Some(program), args, Vec::new(), true, out);
                }
                self.tell(Self::signing_in_told(), out);
                let id = self.next_id();
                self.enter(Phase::Auth(id));
                out.push(Out::Agent(request(id, "authenticate", json!({"methodId": way.id}))));
                // The Thread says that the agent signs in, in the browser, and offers the terminal where the card has a line for it: the page may end in a code to paste.
                let escape = self.escape_line().is_some();
                self.window(out, chat::Event::SignInByAgent { on: true, escape });
            }
            // Not the agent's to do, and never given to `authenticate`: this runs the agent's own program where the person is.
            Login::Terminal { args, env, program } => self.sign_in_at_terminal(&way.name, program.clone(), args.clone(), env.clone(), false, out),
        }
    }

    /// The line that a card that sends this way to the terminal (`SignInRoute::AtTerminal` names its id) signs in by: its own `sign_in` line, at the terminal of this pane
    /// (`terminal_line`). None where the card leaves the way to the agent, has no line, or nobody is at a terminal (`how_to_sign_in` says how then, as it did).
    fn terminal_route(&self, way: &AuthMethod) -> Option<(String, Vec<String>)> {
        if !self.vendor()?.signs_in_at_terminal(&way.id) {
            return None;
        }
        self.escape_line()
    }

    /// The line that the card of this agent signs in by at the terminal of the pane, whatever its route: what the escape of a Thread that is signing in by the agent runs
    /// (`sign_in_escape`). None where nobody is at a terminal, where the agent has no card and where its card has no line.
    fn escape_line(&self) -> Option<(String, Vec<String>)> {
        if !self.opts.interactive {
            return None;
        }
        terminal_line(self.vendor()?, &self.opts.command)
    }

    /// Runs a program at the terminal of this pane for the person to sign in with, and waits for it (`login_over`): the agent's own way (`Login::Terminal`: the program its way names or the
    /// line it was started with, and what the way adds), or, with `by_card`, the card's own line. The pane shows its screen for it and the window says so. What a card's line prints is the
    /// only thing the person sees there, so the words of what to do stand on the screen too, over it.
    fn sign_in_at_terminal(&mut self, name: &str, program: Option<String>, args: Vec<String>, env: Vec<(String, String)>, by_card: bool, out: &mut Vec<Out>) {
        if !self.opts.interactive {
            let words = format!("{name} wants a person at a terminal; {}", how_to_sign_in(&self.ways, &self.opts.command));
            return self.fatal(format!("signing in failed: {words}"), out);
        }
        let first_screen = by_card && self.vendor().is_some_and(|card| card.sign_in_is_first_screen());
        self.signing = Some(Signing { name: name.to_string(), before: self.phase, first_screen, gave_up_agent: false });
        // The screen of the pane is what the person goes through it on: a window shows it for that, and says so.
        self.window(out, chat::Event::Login { on: true });
        // The way was chosen a moment ago: its name (which may be a command, `Launch pi in the terminal`) is not said again.
        let said = match (by_card, first_screen) {
            (false, _) => tr!("Signing in at the terminal of this pane (Ctrl-C there gives it up)").to_string(),
            (true, _) => signing_in_here(self.vendor(), first_screen).to_string(),
        };
        self.window(out, chat::Event::Note { text: said.clone(), bad: false });
        if by_card {
            let shown = self.look.dim(&said);
            self.note(out, &shown);
        }
        self.tell(Told { state: Some(AgentState::Waiting), message: Some(format!("Sign in: {name}")), ..Told::default() }, out);
        self.enter(Phase::Login);
        out.push(Out::Login { args, env, program });
    }

    /// `Sign in at the terminal` was pressed while the agent signed itself in (`Input::SignInAtTerminal`): the attempt in the browser is given up, and the card's own line is run at the
    /// terminal of this pane in its place, as a card that sends `Sign in` there does at once. What the agent says to the request that was left is not heard from now on (no request has the
    /// id 0, as for a sign-in that lapsed), and the connection that is begun again after the sign-in is the one that is signed in. Nothing happens in any other phase, or where the card
    /// has no line.
    pub(super) fn sign_in_escape(&mut self, out: &mut Vec<Out>) {
        if !matches!(self.phase, Phase::Auth(id) if id != 0) {
            return;
        }
        let Some((program, args)) = self.escape_line() else {
            return;
        };
        self.enter(Phase::Auth(0));
        self.window(out, chat::Event::SignInByAgent { on: false, escape: false });
        if self.profile_blocked(out) {
            return;
        }
        let name = self.who.clone();
        self.sign_in_at_terminal(&name, Some(program), args, Vec::new(), true, out);
        if let Some(signing) = self.signing.as_mut() {
            signing.gave_up_agent = true;
        }
    }

    /// What a window that is told the whole conversation again (`window_resend`) is told of the agent's own sign-in, when it goes on: that it does, and whether the terminal is offered, as it
    /// was said when it began. That word is of the moment and is kept for no window (`Engine::window`), but the telling again begins with `Reset`, which takes it away from the windows that
    /// heard it begin, so a window that came later would otherwise leave the one that was there with a Thread that no longer says it is waiting for the sign-in.
    pub(super) fn sign_in_by_agent_told(&self) -> Option<chat::Event> {
        matches!(self.phase, Phase::Auth(id) if id != 0).then(|| chat::Event::SignInByAgent { on: true, escape: self.escape_line().is_some() })
    }

    /// The agent's own sign-in (`authenticate`) failed, or was given up on (`sign_in_lapsed`). Where a way was chosen from a list,
    /// another may be: they are asked again, with what went wrong; where it was not, that is the end, and it is said how to sign in
    /// by hand.
    pub(super) fn sign_in_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
        // Where the agent signed itself in, the Thread was told, and is told that it does not any more: what comes after (the card again, or the end) says why.
        if matches!(self.phase, Phase::Auth(_)) {
            self.window(out, chat::Event::SignInByAgent { on: false, escape: false });
            // The attempt is over, and no request has the id 0 (as for one that lapsed): a window that asks for the Thread again while the ways are asked once more is not told that it
            // goes on (`sign_in_by_agent_told`), which would put every window back to waiting for a browser, with the question that is to be answered under it.
            self.enter(Phase::Auth(0));
        }
        if self.profile_blocked(out) {
            return;
        }
        // The sign-in went well and the provider refused the account all the same: another way in from the same list would meet the same words, so it is not asked for again.
        if failure.refuses_the_account() {
            return self.account_refused(&failure, out);
        }
        self.return_pending(out);
        let failure = Failure { code: failure.code, message: tr!("Sign-in failed. Try signing in again.").to_string(), data: None };
        if self.opts.auth.is_none() && self.opts.interactive && !self.methods.is_empty() {
            let ways: Vec<String> = self
                .methods
                .iter()
                .map(|(id, name)| if id == name { id.clone() } else { format!("{id} ({name})") })
                .collect();
            let words = format!("signing in failed: {}; sign in with --auth: {}", failure.said(), ways.join(", "));
            let shown = format!("{} signing in failed: {}", self.look.red("\u{2717}"), failure.said());
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: format!("signing in failed: {}", failure.said()), bad: true });
            return self.ask_to_sign_in(&failure.said(), words, out);
        }
        self.fatal(format!("signing in failed: {}", failure.said()), out);
    }

    /// The agent's provider refused the account (`Failure::refuses_the_account`), at the start of a session or at a sign-in: the start ends with the provider's own words, as one sentence said by it, and
    /// under them what still works (`firstrun::refused_ways`). No card that asks to be signed in is made of it (the person is signed in, and the same words would come back), the tools are not given up
    /// for it and it is not asked for again. The window reads the cause from these words (`errors_form`), and a Thread that did not open says it in a sentence of its own.
    fn account_refused(&mut self, _failure: &Failure, out: &mut Vec<Out>) {
        self.return_pending(out);
        let mut words = Self::no_session_after(tr!("This account cannot use the service. Check your account settings."));
        if let Some(ways) = self.vendor().and_then(crate::firstrun::refused_ways) {
            words = format!("{words}\n{ways}");
        }
        self.fatal_offering(words, None, false, out);
    }

    /// The agent's own sign-in has shown no sign of life for `SIGN_IN_WITHIN`: it is given up on as one that failed is, and what
    /// the person is told is to run it again. A person who walked away from a browser is not waited for for ever, and a chat that
    /// waits on a sign-in that nobody does is not left saying nothing of why it does not come up.
    pub(super) fn sign_in_lapsed(&mut self, out: &mut Vec<Out>) {
        // What the agent says to that request from now on is not heard: it was given up on, and the sign-in that the person
        // starts again must not be taken for it. No request has the id 0 (they count up from 1).
        self.enter(Phase::Auth(0));
        let failure = Failure { code: INTERNAL_ERROR, message: no_sign_of_it(SIGN_IN_WITHIN), data: None };
        self.sign_in_failed(failure, out);
    }

    /// The sign-in that was gone through at the terminal ended. Well: the agent is begun again, for it reads what the
    /// sign-in left (the connection that was is not the one that is signed in). Not well: that is said, and how to sign
    /// in by hand, and the ways are asked again, as for one the agent does itself.
    pub(super) fn login_over(&mut self, result: Result<(), String>, out: &mut Vec<Out>) {
        if self.phase != Phase::Login {
            return;
        }
        let Some(signing) = self.signing.take() else {
            return;
        };
        self.window(out, chat::Event::Login { on: false });
        if self.profile_blocked(out) {
            return;
        }
        // The line that was run is the agent's own first screen, and the person left it: it ended on its own, which says nothing of whether they were signed in, so it is not taken for it.
        // The agent is begun again and finds out (`session_failed` asks again, with the reason, where it is not). What could not be run, or was given up on for want of any sign of the
        // person, is a failure as ever.
        if signing.first_screen && result.as_ref().err().is_none_or(|why| program_ended(why)) {
            let shown = format!("  {}", self.look.dim(&format!("back from {}: connecting again", signing.name)));
            self.line(out, Block::Tool, &shown);
            self.tell(Self::signing_in_told(), out);
            // A way that was asked for by `--auth` is gone through once: the agent that is begun again is not sent back to its screen when it is still signed out.
            self.signed_in = self.opts.auth.is_some();
            self.back_from_screen = true;
            match result {
                // The loop began the agent again after a program that ended well (`Ev::LoginDone`).
                Ok(()) => self.initialize(out),
                // After one that ended in another way it did not: the engine asks for the agent to be begun again, as it does for another account.
                Err(_) => {
                    self.enter(Phase::Init(0));
                    out.push(Out::Restart);
                }
            }
            return;
        }
        match result {
            Ok(()) => {
                self.signed_in = true;
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&tr_f!("signed in: {}", signing.name)));
                self.line(out, Block::Tool, &shown);
                self.tell(Self::signing_in_told(), out);
                self.initialize(out);
            }
            Err(_) => {
                self.return_pending(out);
                let why = tr!("Sign-in failed. Try signing in again.").to_string();
                let by_hand = how_to_sign_in(&self.ways, &self.opts.command);
                let words = format!("signing in failed: {why}; {by_hand}");
                if self.opts.auth.is_some() {
                    return self.fatal(words, out);
                }
                let shown = format!("{} {words}", self.look.red("\u{2717}"));
                self.note(out, &shown);
                self.window(out, chat::Event::Note { text: words.clone(), bad: true });
                // The line was run in place of an attempt of the agent that was given up (`sign_in_escape`): that attempt still waits in the agent, with its page in the browser, so a way that
                // is chosen next would be a second request to an agent that is busy with the first. The agent is begun again, and the card comes back when it says that it wants signing in,
                // as it did the first time.
                if signing.gave_up_agent {
                    self.tell(Self::signing_in_told(), out);
                    self.enter(Phase::Init(0));
                    out.push(Out::Restart);
                    return;
                }
                // The ways were being asked when this began: what waited for the answer waits again.
                self.enter(signing.before);
                self.ask_to_sign_in(&why, words, out);
            }
        }
    }

    /// The person came back from the agent's own first screen (`login_over`) and the agent still wants signing in: the card that comes back is the same one that they left, so it is said, over it,
    /// that nothing came of the screen. The window's card adds what that screen printed where it was read (`sign_in_refused`).
    fn still_signed_out(&mut self, out: &mut Vec<Out>) {
        let words = tr_f!("{} is still not signed in after you came back from its own screen", self.who);
        let shown = format!("{} {words}", self.look.red("\u{2717}"));
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: true });
    }

    /// An agent that wants signing in, and a person who is there: the ways it offers are asked, as a question of the
    /// agent's would be, and what the agent said of why it wants it goes with it. (Where nobody is there, it is said
    /// how to sign in, and that is the end.)
    pub(super) fn ask_to_sign_in(&mut self, why: &str, words: String, out: &mut Vec<Out>) {
        // It is said as the fact it is, in the words of a person (`pi is not signed in`), and not as a question that the agent asks of the person
        // (`Sign in to pi?`, build240, his A712): what is asked is under it, in the card's own words, and the ways are what is chosen from.
        let words = if self.chat.on { tr!("Sign in again to continue.").to_string() } else { words };
        let question = sign_in_question(&self.who);
        let methods = self.ways.clone();
        let room = self.room();
        // The list on the screen has what the agent says of each way after its name; a window has it under the name. A way that the agent names as a
        // command to run is offered to a window as what the person does (`plain_names`): the screen's list is read by someone at a terminal already.
        let rows = methods.iter().map(|way| cut(&elicit::worded(&way.name, &way.about), room.saturating_sub(12))).collect();
        let names = plain_names(&methods);
        let notes = if methods.iter().any(|way| !way.about.is_empty()) { methods.iter().map(|way| way.about.clone()).collect() } else { Vec::new() };
        // What each way does, in step with the offers (`Shape::ways`, which a question has no other use for): the ones that the card runs at the terminal of the pane say so, and the card of
        // the Thread says what happens there under them and under no other (`ChatView::sign_in_opens`). A key has no page and is asked of the agent. Nothing is said where no way goes to
        // the terminal, which is every agent but four.
        let at_terminal: Vec<bool> = methods.iter().map(|way| matches!(way.login, Login::Agent) && self.terminal_route(way).is_some()).collect();
        let ways = if at_terminal.contains(&true) {
            at_terminal.iter().map(|at| (if *at { chat::WAY_AT_TERMINAL } else { chat::WAY_AUTHENTICATE }).to_string()).collect()
        } else {
            Vec::new()
        };
        let mut ask = standing_in("sign-in", &question);
        ask.details = vec![Detail::Output(why.to_string())];
        let chat_id = self.next_ask();
        self.asks.push_back(Pending {
            id: Value::Null,
            ask,
            choice: Choice::new(question, rows),
            what: What::SignIn { methods, words },
            chat_id,
            window: Some((names, chat::Shape { notes, sign_in: true, ways, ..chat::Shape::default() })),
        });
        if self.asks.len() == 1 {
            self.draw_ask(out);
        }
    }

    /// The user chose a way to sign in, or gave it up.
    pub(super) fn settle_sign_in(&mut self, pending: Pending, picked: Picked, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { what, chat_id, .. } = pending;
        let What::SignIn { methods, words } = what else {
            return;
        };
        match picked {
            Picked::Option(at) if at < methods.len() => {
                let way = methods[at].clone();
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(plain_names(&methods).swap_remove(at)), ok: true });
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&tr_f!("signing in: {}", way.name)));
                self.line(out, Block::Tool, &shown);
                self.sign_in(&way, out);
            }
            _ => {
                self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
                self.return_pending(out);
                self.fatal_offering(words, None, false, out);
            }
        }
    }

    /// The tool servers that the agent is asked to start for the session: Cursio's own, when the chat was given tools
    /// (`--tools`) and the agent has not said no to them; none otherwise. An agent that takes an address and no program is told the address of
    /// the door of this Thread in place of the program (`door`).
    fn mcp_servers(&mut self) -> Value {
        // An agent that starts only the servers of its own list takes the list of a request and uses none of it: it is given none (`ToolsDoor::File`).
        if self.servers_refused || self.tools_from_own_list_only() {
            self.doorway.shut();
            return json!([]);
        }
        if self.tools_by_door() {
            return self.door_servers();
        }
        Value::Array(self.opts.mcp_servers.iter().map(McpServerSpec::to_json).collect())
    }

    /// The one line that says an agent has none of Cursio's tools because it does not take any (the screen's: a Terminal form has no footer).
    fn no_tools_words(&self) -> String {
        tr_f!("{} does not take tools, so this Thread has none of Cursio's tools", self.who)
    }

    /// `pi` gets Cursio's tools from its `~/.pi/agent/extensions/cursio.ts` extension even though `pi-acp` refuses `mcpServers`
    /// in `session/new`, so its Thread has tools when tools are on and its footer does not say `No tools`.
    pub(super) fn pi_has_extension_tools(&self) -> bool {
        self.vendor().is_some_and(|v| v.id == crate::vendors::VendorId::Pi)
    }

    /// Gives the engine the gate of the preview that `cursio acp` is telling (`preview::begin`).
    pub(crate) fn holds_preview(&mut self, gate: std::sync::Arc<super::super::preview::Gate>) {
        self.preview = Some(gate);
    }

    /// The request with the folders that the agent is told are its to write besides the one it works in (`additionalDirectories`): the git folders of
    /// a Worktree, which lie outside it and which a commit writes (`git_roots`, b444), and the folders that the person added for this Thread (`--add-dir`). Only an agent that says it
    /// takes the field is told, and only when there is something to tell, so the request of every other folder is as it was.
    /// The four requests that begin a session or go back to one all pass here, so it is also where each is given the paragraph that tells the agent where it
    /// runs (`with_system_paragraph`, b1544).
    fn with_extra_dirs(&mut self, mut params: Value) -> Value {
        // The folders that the Thread asked for from the Projects that keep them, looked at for this request: what is told is what the file and the disk say now (`project_dirs_now`).
        let kept = self.project_dirs_now();
        if self.can_extra_dirs {
            let mut roots = super::super::git_roots::of(&self.opts.cwd);
            for dir in self.added_dirs.iter().chain(&kept) {
                // The folder it works in is its own already, and a folder that is named twice is told once.
                if *dir != self.opts.cwd && !roots.contains(dir) {
                    roots.push(dir.clone());
                }
            }
            if !roots.is_empty() {
                params["additionalDirectories"] = json!(roots.iter().map(|dir| dir.to_string_lossy()).collect::<Vec<_>>());
            }
        }
        self.with_system_paragraph(&mut params);
        self.with_argv_delivery(&mut params);
        self.with_thinking_summaries(&mut params);
        params
    }

    /// Where Cursio handed the adapter of Claude Code the person's own `claude` (`cli::own_program_env`), the request says that the adapter gives that program its MCP
    /// servers and its settings as flags, which every version of `claude` takes. The adapter's own rule from 0.114.0 is to send both to the program over stdin, which
    /// an older `claude` refuses (2.1.323 does not know `--initialize-fields=settings`), and the keys that a client sends win over the rule, so the move of the adapter
    /// changes nothing for the person. A program that the person named themselves (`CLAUDE_CODE_EXECUTABLE`) is theirs: nothing is said, and no other agent is told any of it.
    fn with_argv_delivery(&self, params: &mut Value) {
        if self.argv_delivery && self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Claude) {
            // Built key by key: these are the adapter's own protocol words, not text that a person reads.
            if let Some(options) = claude_options(params) {
                options.insert("mcpServersDelivery".to_string(), json!("argv"));
                options.insert("settingsDelivery".to_string(), json!("argv"));
            }
        }
    }

    /// While the switch `Thinking summaries` is on (`thinking_summaries.rs`), the request says that Claude Code is to think adaptively and send a summary of each thought, which the adapter
    /// then streams as the text of a `Thought` row; a client's option wins over what the adapter works out for itself. Only the adapter of Claude Code is told, and where the person set a word of
    /// their own about how it thinks nothing is said. Off, the request is as it was.
    fn with_thinking_summaries(&self, params: &mut Value) {
        if self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Claude)
            && (self.thinking_summaries)()
            && let Some(options) = claude_options(params)
        {
            options.insert("thinking".to_string(), super::super::thinking_summaries::option());
        }
    }

    /// The message that a fork is made at, in the words of the AIR bridges (`_meta.jetbrains.air.fork`, read from `session/fork` only): the bridge keeps the history up to that message. A client
    /// that kept no id of the message names it by the SHA-256 of its text and by how many messages before it have the same text, which the bridge uses when no message has the id; the object is read only
    /// with an id that is not blank, so the id is one that no message has (the real check of 2026-12-05 forked at the right message on both bridges so).
    fn with_fork_point(&self, params: &mut Value, method: &str) {
        let (Some(point), "session/fork") = (&self.opts.fork_at, method) else { return };
        let id = format!("text:{}", point.fingerprint.get(..16).unwrap_or(&point.fingerprint));
        // Built key by key, as the other words of the adapter's protocol are: they are no text that a person reads.
        let mut fork = serde_json::Map::new();
        fork.insert("version".to_string(), json!(1));
        fork.insert("messageId".to_string(), json!(id));
        fork.insert("messageFingerprint".to_string(), json!(format!("sha256:{}", point.fingerprint)));
        fork.insert("messageOccurrence".to_string(), json!(point.occurrence));
        if let Some(air) = nested(params, &["_meta", "jetbrains", "air"]) {
            air.insert("fork".to_string(), Value::Object(fork));
        }
    }

    /// Makes the requests that begin a session of Claude Code ask for summaries of its thoughts when `by` says the switch is on, asked at the same requests (the config's `thinking_summaries`).
    pub(crate) fn asks_thinking_summaries_by(&mut self, by: fn() -> bool) {
        self.thinking_summaries = by;
    }

    /// Asks the agent for a session of its own in the folder of this Thread, with the servers it was told of: the one request that every way of beginning afresh sends (`new_session`).
    fn ask_for_a_session_of_its_own(&mut self, id: u64, cwd: &str, servers: &Value, out: &mut Vec<Out>) {
        self.enter(Phase::Session(id));
        out.push(Out::Agent(request(id, "session/new", self.with_extra_dirs(json!({"cwd": cwd, "mcpServers": servers})))));
    }

    fn assistant_home(&self) -> bool {
        self.opts.cwd.to_str().and_then(crate::assistants::store::owner_of_home).is_some()
    }

    // A replacement session would be an ordinary Thread with the assistant's draft but without its binding.
    // Consult the local store only on the fallback path. A deliberate new conversation still goes through the window.
    fn returning_to_assistant(&self) -> bool {
        let requested = if self.waking { self.session.as_deref() } else { self.opts.resume.as_deref() };
        let Some(id) = requested else { return false };
        if self.assistant_home() {
            return true;
        }
        let project = crate::assistants::id::ProjectId::of("", &self.opts.cwd);
        let saved = crate::assistants::store::Store::here().read();
        saved.active().any(|one| one.bindings.iter().any(|b| b.is_active() && b.project == project && b.conversation.as_deref() == Some(id)))
    }

    pub(super) fn new_session(&mut self, out: &mut Vec<Out>) {
        if self.profile_blocked(out) {
            return;
        }
        // The agent that signed itself in did: the Thread is told that it is not signing in any more.
        if matches!(self.phase, Phase::Auth(_)) {
            self.window(out, chat::Event::SignInByAgent { on: false, escape: false });
        }
        let id = self.next_id();
        let cwd = self.opts.cwd.to_string_lossy().into_owned();
        let servers = self.mcp_servers();
        // A session that was made by `session/fork` is gone back to as one that was asked for: that is how what was said in it is told.
        // A Thread that wakes goes back to the session it has now, which is the one it began with unless the agent made another since.
        let Some(earlier) = self.session.clone().filter(|_| self.waking).or_else(|| self.opts.resume.clone()).or_else(|| self.forked.clone()) else {
            if let Some(source) = self.opts.fork.clone() {
                if !self.can_fork {
                    if self.fork_may_begin_anew() {
                        self.opts.fork = None;
                        let words = tr_f!("{} cannot fork a session. Cursio starts a new session with what was said before\u{2026}", self.who);
                        out.push(Out::Screen(format!("{}\r\n", self.look.dim(&words))));
                        self.fork_fallback_note = Some(words);
                        self.ask_for_a_session_of_its_own(id, &cwd, &servers, out);
                        return;
                    }
                    return self.fatal(tr_f!("{} cannot fork a session", self.who), out);
                }
                let method = self.fork_method.unwrap_or("session/fork");
                let params = if method == "unstable_forkSession" && self.opts.mcp_servers.is_empty() && !self.servers_refused {
                    json!({"sessionId": source, "cwd": cwd})
                } else {
                    json!({"sessionId": source, "cwd": cwd, "mcpServers": servers})
                };
                let mut params = self.with_extra_dirs(params);
                self.with_fork_point(&mut params, method);
                self.enter(Phase::Session(id));
                out.push(Out::Agent(request(id, method, params)));
                return;
            }
            self.ask_for_a_session_of_its_own(id, &cwd, &servers, out);
            return;
        };
        // Going back to a session: the agent tells what was said in it (`session/load`) where it can, and where it
        // cannot, only goes on from it (`session/resume`), and what was said is not shown. Where the window holds every row of it already (`rows_held`) and the agent can do either, it is asked to
        // go on from it: there is nothing to tell again.
        let method = if self.can_load && !(self.rows_held && self.can_resume) {
            "session/load"
        } else if self.can_resume {
            "session/resume"
        } else if self.chat.on && !self.waking && !self.recovery.reviewing && self.opts.resume.is_some() {
            if self.returning_to_assistant() {
                return self.fatal(crate::acp::ASSISTANT_RESUME_UNAVAILABLE.to_string(), out);
            }
            // An agent that can neither load a session nor go on from one cannot be gone back to after the app was closed. A Thread that a window shows begins a new session and says so,
            // quietly, in the place of the rows it could not be told of: the rows that the window already holds stay (`Event::PreviewKept`, as for an agent that could not tell the
            // session). It never begins a new one without saying; a program with no window to say it to ends, as it did. A return that the window holds the rows of says nothing here: the window
            // finds that the session it asked for is not the one it has, and says so itself. What the Thread had in the session it asked for is what the new one is judged by (`scope.rs`), and the
            // messages that waited in it come back in the new one, except for a return that the window holds the rows of (`refused.rs`).
            let asked = self.opts.resume.take();
            self.queue_gives_up(asked.clone(), self.rows_held);
            self.scope_gives_up(asked);
            if !std::mem::take(&mut self.rows_held) {
                self.replay_failed = Some(tr_f!("Started a new session: {} cannot go back to an earlier one", self.who));
            }
            self.ask_for_a_session_of_its_own(id, &cwd, &servers, out);
            return;
        } else {
            self.fatal("this agent cannot go back to a session of an earlier time".to_string(), out);
            return;
        };
        self.session = Some(earlier.clone());
        // Even a resume-only adapter can stream old turns before its reply.
        // Remember their ids while the window keeps the original rows.
        self.replaying = method == "session/load" || self.rows_held;
        self.replay_failed = None;
        self.transcript.record_missing = None;
        // An agent that can only go on from the session tells none of it: the preview that was told would stand over nothing, and goes. Not where the card tells the session itself from the agent's own
        // log once the agent is up (`local_history`, dsh): the preview was read from that log, and the replay of it takes its place when the Thread is ready.
        if method == "session/resume"
            && !self.waking
            && !crate::vendors::replays_local_history(self.vendor())
            && self.preview.take().is_some_and(|gate| gate.withdraw())
        {
            self.window(out, chat::Event::Preview { rows: Vec::new() });
        }
        self.enter(Phase::Session(id));
        let mut params = self.with_extra_dirs(json!({"sessionId": earlier, "cwd": cwd, "mcpServers": servers}));
        // A place in the session's tree that a move of the Thread asked for (`Input::GoToTurn`): told with the load, which is of the session the Thread is in, so that omp
        // stands there before it tells what was said. It is looked at, not taken: a session that is waited for is asked for again with it.
        if method == "session/load"
            && let Some(leaf) = &self.leaf
        {
            params["leaf"] = json!(leaf);
        }
        out.push(Out::Agent(request(id, method, params)));
    }

    /// The agent made a session of the one it was asked to fork. What was said in it is shown by going back to it (`session/load`) where
    /// the agent can, and where it cannot (or can only resume), the chat is up in it at once with nothing above: the agent has it all.
    /// An answer whose id is empty names no session (an agent that finds nothing to fork may answer so): it is met as an answer with no id.
    fn fork_made(&mut self, result: Value, out: &mut Vec<Out>) {
        let Some(made) = text(&result, "sessionId").filter(|made| !made.is_empty()).map(str::to_string) else {
            // A new session is begun in the fork's place only with the words that the caller gave for it (`fork_may_begin_anew`), and then says so. Without them the fork ends and says so: nothing is
            // begun and nothing is said to the agent, and the session that was to be forked is left as it was.
            if self.fork_may_begin_anew() {
                self.opts.fork = None;
                let words = tr!("The agent made no fork. Cursio starts a new session with what was said before\u{2026}").to_string();
                out.push(Out::Screen(format!("{}\r\n", self.look.dim(&words))));
                self.fork_fallback_note = Some(words);
                return self.new_session(out);
            }
            self.fatal(Self::no_session_after("the agent made no session of the one it was asked to fork"), out);
            return;
        };
        self.totals.learn(&result);
        self.learn_settings(&result, out);
        self.forked_answer = Some(result.clone());
        self.forked = Some(made);
        // A side is not shown what was said in the session it was forked from: the agent has all of it, and the replay would be told to a card that
        // shows only what is asked on the side.
        // A fork at a message is told no history either: the window put the rows up to that message in the Thread before the program started (`workspace::handoff`), and a replay would put them twice.
        if self.can_load && self.opts.side.is_none() && self.opts.fork_at.is_none() {
            return self.new_session(out);
        }
        // The window says of a session that is not shown what the agent remembers of it (`chat_states`): nothing to add here.
        self.session_ready(result, out);
    }

    /// The session that `--resume` asked for, when omp's own protocol (`omp_rpc`) answered the resume with a session of ANOTHER id. omp does
    /// not refuse an id it does not have: it begins a new session of its own and says nothing, so the Thread looked like the old one and was a
    /// new one (the real check of 2026-10-29, C14: `hello ready`, then `resumed loaded`, and no word of it). Every other agent answers an id it
    /// does not have with an error, which `session_failed` words as `no session: ...` (their six real answers are the table of
    /// `chat_states/failed_load_tests.rs`), and so does `omp acp`. That is why only this dialect is looked at: the cards of the others
    /// (`vendors/*.rs`: `acp_quirks`, `wake`, `session_exists`; read for this) say nothing of an agent that answers a resume with a new id on
    /// purpose, and one that did would have to say it in its card, so their answers stay as they were. omp names a session by its file or by
    /// the id inside the file's name and answers with the id, so an id that holds the other is the same session. A fork is made of a new id by
    /// design, and a swap (`swap.rs`) has its own way back when omp cannot open the session.
    fn resume_began_another(&self, result: &Value) -> Option<String> {
        let asked = self.opts.resume.as_deref().filter(|asked| {
            !asked.is_empty() && self.opts.omp_rpc && self.swap.is_none() && self.opts.fork.is_none() && self.forked.is_none()
        })?;
        let made = text(result, "sessionId").filter(|made| !made.is_empty())?;
        // omp 19 opens the file with the newest turn of the conversation when the one it was asked for went on in another, and says so on its error
        // output first (`omp_redirect`). That is the same conversation under the id of its newest file, which the Thread takes as its own: an answer that
        // omp did not explain stays what it was (a session that is not the one that was asked for), and so does an answer that names another file than
        // the one omp said it went to.
        if self.omp_went_to.as_deref().is_some_and(|went| went.eq_ignore_ascii_case(made)) {
            return None;
        }
        (!asked.contains(made) && !made.contains(asked)).then(|| asked.to_string())
    }

    pub(super) fn session_ready(&mut self, result: Value, out: &mut Vec<Out>) {
        if (self.signed_in || self.waking || self.recovery.reviewing || self.switching.is_some() || self.opts.resume.is_some()) && self.profile_blocked(out) {
            return;
        }
        if self.wrong_return(&result) {
            self.return_pending(out);
            return self.fatal_offering(tr!("The original session did not open. Resume this Thread again.").to_string(), None, false, out);
        }
        // The anti-loop flag belongs to the opening attempt. A later wake
        // can require another user-approved sign-in after this one expires.
        if self.opts.auth.is_none() {
            self.signed_in = false;
        }
        self.again.session_opened(self.waking || self.opts.resume.is_some());
        self.recovered_login(out);
        // A session is up: whoever came back from the agent's own screen is signed in (`still_signed_out`).
        self.back_from_screen = false;
        // What the request that began it carried of the folders that the Thread asked for is told now that the agent has taken it (`tell_folders`).
        self.tell_folders(out);
        // The words of an agent that could not tell the session (`omp_replay_failed`): taken here, so that they are of this load and no other.
        let replay_failed = self.replay_failed.take();
        // The agent that was let go of loaded the session of the Thread: the window has the rows, and is only told that it is up.
        if self.waking {
            self.forget_unread_lines();
            return self.woke(result, out);
        }
        // The answer to `session/fork` is the new session itself, which is not up yet.
        if self.opts.fork.is_some() && self.forked.is_none() {
            return self.fork_made(result, out);
        }
        // A session that was gone back to is not told of again: it is the one that was asked for.
        let session = match result.get("sessionId") {
            Some(id) => id.as_str().map(str::to_string),
            None => self.opts.resume.clone().or_else(|| self.forked.clone()),
        };
        let Some(session) = session.filter(|id| !id.trim().is_empty()) else {
            self.fatal("the agent began no session".to_string(), out);
            return;
        };
        if let Some(asked) = self.resume_began_another(&result) {
            let words = self.no_session_words(&asked);
            return self.fatal(words, out);
        }
        if let Err(error) = self.check_replacement_queue(&session, out) {
            // Stop before Hello, before merging either list and before sending the held turn.
            self.held = None;
            self.queue_paused = true;
            let words = tr_f!("The queue for this Thread did not open. No messages were sent. {why}", why = crate::io_words::why(&error));
            return self.fatal(words, out);
        }
        // The last of what the user said that was told again is whole now.
        for draw in self.transcript.whole_asked() {
            self.show(draw, out);
        }
        if (self.opts.resume.is_some() || self.forked.is_some())
            && self.opts.side.is_none()
            && !self.rows_held
            && self.replayed == 0
            && let Some(updates) = crate::vendors::local_history(self.vendor(), &session, &self.opts.cwd)
        {
            self.replaying = true;
            self.session = Some(session.clone());
            for update in updates {
                self.updated(&json!({"sessionId": session, "update": update}), out);
            }
            for draw in self.transcript.whole_asked() {
                self.show(draw, out);
            }
        }
        // Whether the agent told what was said in the session: it did where it was asked to load it.
        let loaded = std::mem::replace(&mut self.replaying, false);
        // A session that was gone back to by a load, told no message of the person and was not one that failed to tell, was made and never spoken to: it has had no first turn, so the note of the
        // first turn is still owed to it (`with_instructions_note`). A fork, and a session that is only gone on from (`session/resume`: it tells none of what was said), has had its turns.
        // An agent that only resumes tells nothing of what was said, so the wire cannot say that nothing was: the Thread's own record does (`Options::unspoken`), and a person's message that the agent did tell outweighs it.
        // A return that the window holds the rows of tells none of the session either (`rows_held`): the silence says nothing of it, and it has had its turns.
        self.resumed_unprompted = (loaded && !self.rows_held && self.opts.resume.is_some() && self.opts.fork.is_none() && replay_failed.is_none() && !self.replay_told_person)
            || (self.opts.unspoken && self.opts.resume.is_some() && self.opts.fork.is_none() && !self.replay_told_person);
        // What could not be read of the history is said once, after its rows (`waits.rs`).
        if loaded {
            self.tell_unread_lines(out);
        }
        // A helper that a turn of the history launched is not at work now, and nothing in the history says that it ended (`held_helpers.rs`).
        if loaded {
            self.close_held_helpers(false, out);
        }
        self.session = Some(session);
        // What the chips of the session that was left showed (`account.rs`) is what the Thread shows, and the new session says its own: it is asked for again below.
        let shown: Vec<(String, String)> = if self.switching.is_some() {
            self.carried_chips()
        } else {
            self.carried = None;
            Vec::new()
        };
        // What the Thread may do is what it had before this session says its own (`scope.rs`); it is judged when what the chips showed has been asked again.
        self.scope_begin(self.switching.is_some());
        // The window of each model that the agent lists, for the ring of an agent that says only the count of tokens (`total_tokens.rs`).
        self.totals.learn(&result);
        self.models_pending = false;
        self.learn_settings(&result, out);
        // What the adapter tells of its start is said again as a chunk a moment after this answer: that chunk is a note (`failed.rs`, b745).
        self.adapter.startup = self.vendor().and_then(|card| card.acp_quirks.startup_info(&result));
        if !self.apply_initial_model(out) {
            return;
        }
        // A profile's effort and mode (`cursio acp --effort E --mode D`), after the model and before anything is said.
        let (effort, mut mode) = super::options::take_parsed_choices();
        // An automatic edit in a Worktree may have a different preset id on this adapter. Require both exact ids on its card, at the same level,
        // and the new id among the actual choices. A missing preset still stops the start before any prompt.
        let task_edit = super::options::take_task_edit() && self.opts.side.is_none() && self.opts.resume.is_none() && self.opts.fork.is_none();
        if task_edit && let Some(requested) = mode.as_deref()
            && let Some(card) = self.vendor()
            && let Some(alias) = card.acp_quirks.task_edit_alias(requested)
            && [requested, alias].iter().all(|id| crate::vendors::power::mode_row(card, id).is_some_and(|row| row.level == crate::vendors::power::Level::Edits))
            && let Some(setting) = self.settings.iter().find(|setting| setting.id == "mode" || setting.category == "mode")
            && !setting.choices.iter().any(|choice| choice.value == requested)
            && setting.choices.iter().any(|choice| choice.value == alias)
        {
            mode = Some(alias.to_string());
        }
        let edit_change = mode.as_ref().filter(|_| task_edit).and_then(|value| {
            let setting = self.settings.iter().find(|setting| setting.id == "mode" || setting.category == "mode")?;
            (setting.current != *value).then(|| (setting.id.clone(), value.clone()))
        });
        if !self.apply_initial_choice(effort, "effort", false, model_wait::is_effort, out)
            || !self.apply_initial_choice(mode, "mode", true, |setting| setting.id == "mode" || setting.category == "mode", out)
        {
            return;
        }
        let folder = tidy_home(&self.opts.cwd);
        let known = self.session.clone();
        if let Some((id, value)) = edit_change {
            let pending = self.changes.iter().find(|(_, change)| change.id == id && change.value == value && !change.taken_back);
            let (Some((&call, _)), Some(owner)) = (pending, known.as_ref()) else {
                return self.edit_mode_refused(out);
            };
            self.task_edit_wait = Some((call, owner.clone()));
        }
        // The agent could not tell the session, and told nothing of it: the rows that the preview shows stay (the `Hello` takes the preview's
        // rows away for the replay that was to take their place), and the note that says why comes after the `Hello`, as a note that stays.
        if replay_failed.is_some() && self.replayed == 0 {
            self.window(out, chat::Event::PreviewKept);
        }
        if self.task_edit_wait.is_none() {
            self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: folder.clone(), ready: true, session: known });
        }
        self.keep_warms();
        if self.opts.resume.is_some() || self.forked.is_some() {
            self.window(out, chat::Event::Resumed { loaded, told: self.replayed });
        }
        if let Some(words) = replay_failed.filter(|words| !words.trim().is_empty()) {
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
        // The writes of the session that were told as a file's name and no lines, because the agent's own record of them cannot be read on this computer (`VendorAcpQuirks::replayed_record_missing`): said
        // once, here, for a note that is told while the rows are loading is taken back by the `Hello` as a word of the start.
        if let Some(words) = self.transcript.record_missing.take() {
            let words = tr!(words);
            let shown = self.look.dim(words);
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
        }
        // After that, not before: a chat takes back what it was told while it started, and this is for good.
        // That is how the agent works, a state of the thread and no event of it: the footer says it as a word, and the conversation has no row.
        if let Some((key, quiet)) = self.tools_quiet() {
            self.set_quiet(out, key, Some(quiet));
        }
        if self.door_is_news() {
            let shown = self.look.dim(&self.door_words());
            self.note(out, &shown);
        }
        if let Some(words) = self.fork_fallback_note.take() {
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
        // An effort that the agent does not offer was left out and it began at its own level: one quiet line says so, here and not before the `Hello`, which takes back a quiet note.
        self.tell_effort_note(out);
        // Where the agent was begun again on another account, the Thread says so here, above the turn that is the first of the new session.
        self.say_switched(out);
        // And what the chips showed is asked of it, where it offers that (an account that has not the model of the other keeps its own, with no note of a choice made now), as a Thread
        // that wakes is asked for what it was (`woke`); the turn that waited begins after that.
        for (id, value) in shown {
            self.change_shown(&id, &value, out);
        }
        for words in std::mem::take(&mut self.skipped_mcp_notes) {
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
        // What was said of it while it signed in (at work, on that) is not to be said of it for good: an agent that is
        // up waits to be talked to. One that holds its first message does not wait: it is at work until that turn is over (`tell_first_prompt`).
        if self.told.as_ref().is_some_and(|told| told.state.is_some()) && self.first_prompt_task().is_none() {
            self.tell(Told::default(), out);
        }
        let banner = format!("{} {}", self.look.bold(&self.who), self.look.dim(&format!("\u{b7} {folder}")));
        self.note(out, &banner);
        if self.opts.interactive {
            let hint = self.look.dim("Ctrl-C stops what it is doing \u{b7} Ctrl-D leaves");
            self.note(out, &hint);
        }
        // The access that the session came up with is judged against the one the Thread had, before the messages that wait are shown or begin (`scope.rs`).
        self.scope_end(out);
        self.restore_queue(out);
        // The files that the agent reads when a session begins are as it has read them now. A session opened in a Thread that is up (`swap`) keeps what the
        // program began with.
        if self.swap.is_none() {
            self.instructions_begin();
        }
        self.enter(Phase::Idle);
        if self.hold_for_side(out) {
            return;
        }
        self.next(out);
    }

    /// A side begins by reading only: the setting that it was given (`Options::side`) is changed to the value in which the agent changes nothing, and
    /// nothing is sent to the agent until it has answered that (`changed`; `next` and `said` wait while `side_wait` is up). An agent that has no such
    /// value, or does not take it, ends the chat with the reason: a side that could edit would change the files of the Thread it was asked beside.
    /// Whether the engine now waits (or has ended).
    fn hold_for_side(&mut self, out: &mut Vec<Out>) -> bool {
        let Some((id, value)) = self.opts.side.clone() else {
            return false;
        };
        let (has_value, is_current, offered) = match self.settings.iter().find(|setting| setting.id == id) {
            Some(setting) => (
                setting.choices.iter().any(|choice| choice.value == value),
                setting.current == value,
                setting.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>().join(", "),
            ),
            None => (false, false, String::new()),
        };
        if has_value && is_current {
            return false;
        }
        if has_value {
            self.side_wait = true;
            self.change(&id, &value, out);
            // A change that was not asked leaves nothing to wait for, and no way to know that the agent reads only.
            if self.changes.values().any(|change| change.id == id && change.value == value && !change.taken_back) {
                return true;
            }
            self.side_wait = false;
        }
        let said = if offered.is_empty() { "says no such setting".to_string() } else { format!("offers {offered}") };
        self.fatal(format!("{} {said}, and not `{value}` for its `{id}`: it cannot be asked on the side, which only reads", self.who), out);
        true
    }

    /// Whether a failed start is asked for again by itself, and the ask is put off by a short pause (b888): a NEW session that the agent answered with the failure of
    /// its own services (the words of its card: `VendorAcpQuirks::start_failed_for_services`; an agent whose card says none is never asked again by them), the first time
    /// it is said since the program was started. Nothing is told to a window and nothing is shown, so the Thread
    /// goes on saying that it starts; the second failure is not asked for again and goes on to be said as any failure of a start is. A session that is gone back to
    /// (`session/load`, a resume, a fork, a Thread that wakes) is not made new by this: it has its own failures and its own ways.
    fn starts_again_after(&mut self, failure: &Failure) -> bool {
        let new = self.opts.resume.is_none() && self.opts.fork.is_none() && self.forked.is_none() && !self.waking;
        if !new || self.retries >= SERVICES_RETRIES || !self.vendor().is_some_and(|card| card.acp_quirks.start_failed_for_services(&failure.said())) {
            return false;
        }
        self.retries += 1;
        self.retry_at = Some(self.now + SERVICES_RETRY_AFTER);
        true
    }

    /// Whether the card of the agent that is here reads the refusal of a NEW session as "this agent was never set up" (`VendorAcpQuirks::start_means_setup`), by the code, the details and the ways to
    /// sign in that `initialize` listed. A session that is gone back to (`session/load`, a resume, a fork, a Thread that wakes) was set up when it began, so it has no such reading.
    fn start_means_setup(&self, failure: &Failure) -> bool {
        let new = self.opts.resume.is_none() && self.opts.fork.is_none() && self.forked.is_none() && !self.waking;
        if !new {
            return false;
        }
        let ways: Vec<(&str, bool)> = self.ways.iter().map(|way| (way.id.as_str(), matches!(way.login, Login::Terminal { .. }))).collect();
        self.vendor().is_some_and(|card| card.acp_quirks.start_means_setup(failure.code, failure.data.as_ref(), &ways))
    }

    pub(super) fn session_failed(&mut self, mut failure: Failure, out: &mut Vec<Out>) {
        self.forget_unread_lines();
        if (self.signed_in || self.recovery.reviewing || self.waking) && self.profile_blocked(out) {
            return;
        }
        // The fork was made and only going back to it failed: the chat is up in it all the same, with nothing of what was said shown.
        if let Some(made) = self.forked.clone().filter(|_| self.opts.fork.is_some() && !self.expired_login(&failure)) {
            self.replaying = false;
            let words = tr_f!("Forked, but the agent would not show what was said in the new session: {}", failure.said());
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.fork_fallback_note = Some(words);
            // With what the agent said when it made the fork: a bare session id would be taken for an agent that has no settings, and the model's chip would open nothing.
            let answer = self.forked_answer.take().unwrap_or_else(|| json!({"sessionId": made}));
            return self.session_ready(answer, out);
        }
        // The agent's provider refuses this kind of account, under the code of a want of sign-in (Google, on Gemini CLI): the Thread ends with the provider's words and with what still works, once. It is read
        // before every way below, for none of them is for it: the person is signed in (a card would send them round again), and the tools and the door are not at fault.
        if failure.refuses_the_account() {
            return self.account_refused(&failure, out);
        }
        // A start that its card reads as "never set up" is the refusal that asks to be signed in, whatever code the agent worded it under: it is taken for the protocol's own here, once, so that every
        // way below that tells a want of sign-in from a fault of the tools or of the door reads it so too (an agent that has no provider is not one that is asked again without its tools).
        if self.start_means_setup(&failure) {
            failure.code = AUTH_REQUIRED;
        }
        if self.expired_login(&failure) {
            self.login_required(out);
            failure = Failure { code: AUTH_REQUIRED, message: tr!("Sign in again to continue.").to_string(), data: None };
        }
        // A start that failed for want of the agent's own services is asked for again once, in silence (b888): before the ways below, which take a failure of a
        // start for the tool servers' or the door's and would give the person's tools up for what the machine did.
        if !failure.wants_signing_in() && self.starts_again_after(&failure) {
            return;
        }
        // A refusal for a settings file of the agent's own that is invalid (`data.settingsErrors`) says what to mend: the file, the key and the fix are in the agent's sentence, and it is none of the tools'
        // or of the door's. It is not asked for again with fewer tool servers (the same words after the same wait, and the person's servers given up for nothing): the Thread ends with that sentence.
        if let Some(words) = super::door::settings_refusal(&failure) {
            return self.fatal_offering(words, None, false, out);
        }
        // A session that another program holds is let go of in a moment when that program is on its way out: it was in
        // this pane a moment ago (the agent was switched to its other form), or it is being quit. It is asked for
        // again a few times before it is said that there is none.
        if (self.opts.resume.is_some() || self.opts.fork.is_some() || self.waking) && held_by_another(&failure) && self.retries < HELD_RETRIES {
            self.retries += 1;
            self.retry_at = Some(self.now + HELD_RETRY_AFTER);
            if self.retries == 1 {
                let words = "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}";
                let shown = self.look.dim(words);
                self.note(out, &shown);
                // A window shows it too: what it would have is a chat that is starting, and nothing to say why while it asks again.
                self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
            }
            return;
        }
        // A failed Codex open does not establish that MCP is unsupported. Retrying
        // without the local server can leave a bound assistant permanently tool-less.
        if !failure.wants_signing_in()
            && self.vendor().is_some_and(|vendor| vendor.id == crate::vendors::VendorId::Codex)
            && self.opts.mcp_servers.iter().any(|server| server.name == crate::mcp_setup::NAME && crate::acp::cli::assistant_catalog(&server.args))
            && (self.assistant_home() || self.returning_to_assistant())
        {
            return self.fatal_offering(Self::no_session_after(&failure.said()), None, false, out);
        }
        // An agent that has no tools to give (pi-acp says so) is asked again without them, once: the chat is the same, and it is
        // said, quietly, that it has none. What fails again is a failure like any other. A window is told when the session
        // is up (`session_ready`): a chat takes back what it was told while it started.
        if !self.opts.mcp_servers.is_empty() && !self.servers_refused && names_servers(&failure) {
            // An agent that said it takes a tool server at an address is asked again that way, once, before it is taken to have none.
            if self.door_instead() {
                return self.new_session(out);
            }
            self.servers_refused = true;
            if !self.pi_has_extension_tools() {
                let shown = self.look.dim(&self.no_tools_words());
                self.note(out, &shown);
            }
            return self.new_session(out);
        }
        // An agent that was given the door and could not take it (it could not reach the address, so it refused the request in words that name no
        // tool server) is asked again with none: the Thread starts without Cursio's tools, says so, and does not end for it (build90 q5).
        if self.door_unreached(&failure) {
            return self.new_session(out);
        }
        if !self.servers_refused
            && !failure.wants_signing_in()
            && !held_by_another(&failure)
            && self.opts.mcp_servers.iter().any(|s| s.name != crate::mcp_setup::NAME)
        {
            let said = failure.said();
            let named_any = self.opts.mcp_servers.iter().any(|s| {
                s.name != crate::mcp_setup::NAME && (said.contains(&s.name) || (!s.command.is_empty() && said.contains(&s.command)))
            });
            let mut kept = Vec::with_capacity(self.opts.mcp_servers.len());
            for spec in self.opts.mcp_servers.drain(..) {
                let drop_it = spec.name != crate::mcp_setup::NAME
                    && (!named_any || said.contains(&spec.name) || (!spec.command.is_empty() && said.contains(&spec.command)));
                if drop_it {
                    self.skipped_mcp_notes.push(format!("MCP server {} could not start and was left out.", spec.name));
                } else {
                    kept.push(spec);
                }
            }
            self.opts.mcp_servers = kept;
            return self.new_session(out);
        }
        // A return to a session of which the window holds every row (`rows_held`) that the agent would not open is no end of the Thread: a new session is begun in its place, and nothing is said here. The window
        // knows it from the session that it is told it has (`Event::Hello` names another than the one that it asked for), and says so in its own words, and tells the new session all that was said.
        // A return to a session that nobody ever spoke in (`Options::unspoken`) is no more the end of the Thread: the agent has not filed what it was never told (most agents write a session at the
        // first message, and a server that was restarted has lost the one that an agent of the person's own kept in its memory), and a new session loses nothing. What the Thread may do is not lost with it:
        // the new session is judged by what was kept for the one that was asked for (`scope.rs`), as it is for a Thread that is opened again, and the messages that waited in it come back, except for a
        // return that the window holds the rows of (`refused.rs`).
        if !self.recovery.reviewing && (self.rows_held || self.opts.unspoken) && self.opts.resume.is_some() && self.opts.fork.is_none() && !self.waking && !failure.wants_signing_in()
            && !self.returning_to_assistant()
        {
            let rows_held = std::mem::take(&mut self.rows_held);
            self.replaying = false;
            self.opts.unspoken = false;
            let asked = self.opts.resume.take();
            self.queue_gives_up(asked.clone(), rows_held);
            self.scope_gives_up(asked);
            return self.new_session(out);
        }
        // The agent has no such method as the fork that it said it has: the window is told once, so that what it offers of a fork is what the agent does (`Said::refuses`), whatever the fork becomes below.
        if self.opts.fork.is_some() && self.forked.is_none() && failure.code == crate::acp::wire::NO_SUCH_METHOD {
            self.tell_refused(crate::vendors::session_actions::Action::Fork, out);
        }
        // A fork at a message that the bridge could not place (no message has that text, or not so many of them) is never made into a fork of the whole session, which would keep what the person
        // cut away, nor into a new session that knows nothing of it: the Thread ends and says so, and the session it came from is as it was.
        if self.opts.fork_at.is_some() && self.opts.fork.is_some() && self.forked.is_none() {
            let words = tr_f!("{} could not branch the session at that message: {}", self.who, failure.said());
            return self.fatal(words, out);
        }
        // A fork that the agent refused goes on as a new session that begins with the brief that came along (`--prompt`), and says so. With none it ends below, with the agent's own words: no message of
        // Cursio's own is said in its place, and no session is begun that the person did not ask for (`fork_may_begin_anew`).
        if self.opts.fork.is_some() && self.forked.is_none() && self.fork_may_begin_anew() {
            self.opts.fork = None;
            let words = tr_f!("The fork failed ({}). Cursio starts a new session with what was said before\u{2026}", failure.said());
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.fork_fallback_note = Some(words);
            return self.new_session(out);
        }
        // A fork that the agent has no method for says what was asked: `Method not found` alone names no fork to the person who reads it behind `Details`. The agent's words stand first, as the table of
        // causes reads a code's name and the reason after it (`without_code_name`), and `session` is never followed by `not found` in them: that is read as a session that is gone.
        let said = match failure.said() {
            said if self.opts.fork.is_some() && self.forked.is_none() && failure.code == crate::acp::wire::NO_SUCH_METHOD => {
                format!("{said}: the agent has no way to fork a session")
            }
            said => said,
        };
        let mut words = Self::no_session_after(&said);
        let wants_signing_in = failure.wants_signing_in();
        if wants_signing_in {
            if self.ways.is_empty() {
                words.push_str(&format!("; {} wants you signed in and offers no way: start it by hand", self.who));
            } else {
                words.push_str(&format!("; {}", how_to_sign_in(&self.ways, &self.opts.command)));
            }
        }
        // A person is there, and the agent offers ways to sign in: they are asked, and one answer does it (not twice:
        // an agent that wants it again after a way it took has more wrong than that).
        if wants_signing_in && !self.methods.is_empty() && self.opts.interactive && self.opts.auth.is_none() && !self.signed_in {
            if std::mem::take(&mut self.back_from_screen) {
                self.still_signed_out(out);
            }
            return self.ask_to_sign_in(&failure.said(), words, out);
        }
        // The agent's own sentence about what went wrong (pi-acp: `Could not start pi: executable not found (command: pi). Pi needs to be installed ...`) is all that is said: what the agent printed
        // beside it is the dump of the request and of the error (`params: { cwd: ..., mcpServers: [] }`, `code: -32603`) and says it again in code, so it is not a second note under the first.
        if wants_signing_in {
            self.return_pending(out);
            return self.fatal_offering(words, None, false, out);
        }
        if names_the_cause(&failure.said()) {
            return self.fatal_offering(words, None, false, out);
        }
        // What an agent printed that is only its own log of what it was doing is not offered as the reason: the start is said not to have finished (`printed_with_failure`).
        let unfinished = self.did_not_finish_words();
        self.fatal_saying(words, Some(unfinished), out);
    }

    // ---- what can be changed in the session

    /// A program that is begun again as another build than the one that said the settings the Thread holds (it was updated while the Thread slept, or between a stop and a restart) lists its own. What the
    /// build before it said the older way (`modes`, `models`) is carried over by `learn_settings` only for an update of the same program's options, never to a build that does not say it: the mode
    /// chip, and the Plan that goes with it, stay for the one that has modes and go when the new build has none. The same build begun again keeps what it said, as it did. A start that names no
    /// build (no `agentInfo`) is not told apart from the one before it.
    fn forget_older_build(&mut self, result: &Value) {
        let Some(info) = result.get("agentInfo") else {
            return;
        };
        let (name, version) = (text(info, "name"), text(info, "version"));
        if name.is_none() && version.is_none() {
            return;
        }
        let build = format!("{} {}", name.unwrap_or_default(), version.unwrap_or_default());
        if self.built_as.as_ref().is_some_and(|before| *before != build) {
            self.older.clear();
            self.mode_lines.clear();
        }
        self.built_as = Some(build);
    }

    /// What the agent says can be changed: the options of its configuration (`configOptions`), or, in the
    /// older way of saying it, its modes and its models. A window is told all of it each time it changes.
    pub(super) fn learn_settings(&mut self, said: &Value, out: &mut Vec<Out>) {
        let fresh = self.scope_fresh();
        self.learn_models_flags(said);
        // What this agent's card reads of the window of each model, kept for the answers of the turns to come; a later word that lists none leaves what was kept.
        if let Some(windows) = self.vendor().map(|card| card.acp_quirks.model_windows(said)).filter(|windows| !windows.is_empty()) {
            self.model_windows = windows;
        }
        let mut settings = thread_settings_of(said.get("configOptions"));
        let mut older = Vec::new();
        if let Some(options) = said.get("configOptions").and_then(Value::as_array) {
            for option in options {
                if text(option, "type") == Some("boolean")
                    && let Some(id) = text(option, "id")
                {
                    older.push((id.to_string(), "session/set_config_option:bool"));
                }
            }
        }
        if !settings.iter().any(|s| s.id == "mode" || s.category == "mode") {
            if let Some(modes) = said.get("modes") {
                let choices = modes
                    .get("availableModes")
                    .and_then(Value::as_array)
                    .map(|modes| modes.iter().filter_map(|mode| choose_of(mode, "id", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
                let choices = few_choices(choices, text(modes, "currentModeId").unwrap_or_default());
                let thinking = settings.iter().find(|s| s.category == "thought_level" || s.id == "thought_level");
                if let (Some(current), false, false) = (
                    text(modes, "currentModeId"),
                    choices.is_empty(),
                    crate::chat_options::modes_repeat_thinking(&choices, thinking),
                ) {
                    settings.insert(
                        0,
                        chat::Setting {
                            id: "mode".into(),
                            name: "Mode".into(),
                            category: "mode".into(),
                            current: current.to_string(),
                            choices,
                            note: String::new(),
                        },
                    );
                    older.push(("mode".to_string(), "session/set_mode"));
                }
            } else if self.older.iter().any(|(own, m)| own == "mode" && *m == "session/set_mode")
                && let Some(mut prev) = self.settings.iter().find(|s| s.id == "mode").cloned()
            {
                // An update that lists no modes leaves the mode as it was. A session that was made again and lists none does not say that it is in the mode that the session before it was in: the list
                // stays, to pick from and to ask again, and what is on is not said (`scope.rs`).
                if fresh {
                    prev.current.clear();
                }
                settings.insert(0, prev);
                older.push(("mode".to_string(), "session/set_mode"));
            }
        } else {
            // A mode that is an option and is also listed in the older way keeps the older list's lines for its rows (`mode_notes`): the list comes with the session, the option with every change.
            if let Some(lines) = mode_notes::listed(said) {
                self.mode_lines = lines;
            }
            mode_notes::borrow_lines(&mut settings, &self.mode_lines);
        }
        if !settings.iter().any(|s| s.id == "model" || s.category == "model") {
            if let Some(models) = said.get("models") {
                let choices = models
                    .get("availableModels")
                    .and_then(Value::as_array)
                    .map(|models| models.iter().filter_map(|model| choose_of(model, "modelId", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
                let choices = few_choices(choices, text(models, "currentModelId").unwrap_or_default());
                if let (Some(current), false) = (text(models, "currentModelId"), choices.is_empty()) {
                    settings.push(chat::Setting {
                        id: "model".into(),
                        name: "Model".into(),
                        category: "model".into(),
                        current: current.to_string(),
                        choices,
                        note: String::new(),
                    });
                    older.push(("model".to_string(), "session/set_model"));
                }
            } else if self.older.iter().any(|(own, m)| own == "model" && *m == "session/set_model")
                && let Some(prev) = self.settings.iter().find(|s| s.id == "model").cloned()
            {
                settings.push(prev);
                older.push(("model".to_string(), "session/set_model"));
            }
        }
        // Before the card looks at the settings: what it works out from the model (omp's preset) is worked out from the model that is held.
        self.keep_change_holds(&mut settings);
        // What the person chose is theirs until the agent answers the change: a word that still says what it was before is not the agent undoing it.
        self.keep_waiting_changes(&mut settings);
        if let Some(vendor) = self.vendor() {
            let mut cmds = self.commands.clone();
            if vendor.acp_quirks.learn_vendor_settings(&mut settings, &mut cmds) && cmds != self.commands {
                self.commands = cmds.clone();
                self.window(out, chat::Event::Commands { items: cmds });
            }
        }
        if settings.is_empty() && self.settings.is_empty() {
            return;
        }
        if !older.is_empty() || said.get("configOptions").is_some() {
            self.older = older;
        }
        self.caps.at_settings(&settings);
        self.settings = settings;
        self.air_recommended(said, out);
        self.air_efforts(said, out);
        self.told_settings(out);
    }

    fn told_settings(&mut self, out: &mut Vec<Out>) {
        self.plan_file_mode_seen();
        // What the agent says its access is now: kept, or judged against what the Thread had where a session was made again (`scope.rs`). A hold that is let go of lets what waited go.
        self.scope_followed(out);
        // What the agent says of its models is kept for the Computer that is asked whether work that names one fits here (`models_kept.rs`).
        self.keep_models();
        // A window draws a control for what it is told, so what the agent cannot do is not told (`thread_caps::Run::drawn`).
        let items = self.caps.drawn(&self.settings);
        let event = chat::Event::Settings { items };
        // The chips are told whole each time, and an agent says them again as they were (Hermes Agent, two or three times in a turn): what the window holds already is no news.
        if self.chat.settings.as_ref() == Some(&ask_fit::fit_list(event.clone())) {
            return;
        }
        self.window(out, event);
    }

    /// An update of the options that lists none, over chips that stand, is not read until the agent says it twice in a row (`list_holds`); true where this one is held. An update that
    /// names options, or the older modes and models, is the list.
    pub(super) fn holds_back_empty_options(&mut self, update: &Value) -> bool {
        let said = !thread_settings_of(update.get("configOptions")).is_empty() || update.get("modes").is_some() || update.get("models").is_some();
        let (verdict, doubted) = list_holds::judge(!self.settings.is_empty(), said, self.list_doubts.options);
        self.list_doubts.options = doubted;
        verdict == list_holds::Verdict::Hold
    }
}

/// What the footer of a thread says when its agent has none of Cursio's tools because it takes none: the word, why, and that there is
/// nothing to do about it (it is how the agent works). The same words as the table of `keep::undo_state` is written in.
pub(super) fn tools_state(who: &str) -> chat::Quiet {
    chat::Quiet {
        word: tr!("No tools").to_string(),
        reason: tr_f!("{who} does not take tools from other programs, so this Thread has none of Cursio's.", who = who),
        what_to_do: tr!("Nothing to do: this is how this agent works.").to_string(),
        details: String::new(),
    }
}

#[cfg(test)]
pub(crate) fn learned_settings(said: &Value) -> Vec<chat::Setting> {
    let mut engine = Engine::new(Options {
        command: vec!["/opt/fake/agent".into(), "--acp".into()],
        cwd: PathBuf::from("/work/project"),
        approve: Approve::Ask,
        prompt: None,
        once: false,
        auth: None,
        name: None,
        thoughts: false,
        interactive: true,
        color: false,
        width: 80,
        chat: true,
        resume: None,
        fork: None,
        fork_at: None,
        side: None,
        client_terminal: false,
        start_factor: 1,
        unspoken: false,
        list: false,
        tools: crate::config::ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
    });
    let mut out = Vec::new();
    engine.learn_settings(said, &mut out);
    engine.settings
}

impl Engine {
    pub(super) fn apply_initial_model(&mut self, out: &mut Vec<Out>) -> bool {
        let Some(requested) = super::options::take_parsed_model() else {
            return true;
        };
        self.choose_initial_model(requested.trim(), out)
    }

    /// The model that was asked for at the start is chosen out of the settings that the session has, or it is waited for (`model_wait`: omp lists its
    /// models after it has opened the session), or the Thread ends saying that it is not offered. Whether the Thread goes on.
    pub(super) fn choose_initial_model(&mut self, requested: &str, out: &mut Vec<Out>) -> bool {
        let Some(setting) = self
            .settings
            .iter()
            .find(|s| s.id == "model" || s.category == "model")
        else {
            if self.wait_for_models(requested) {
                return true;
            }
            self.fatal(
                format!("model `{requested}` is not offered by {} (no models offered)", self.who),
                out,
            );
            return false;
        };
        let named = model_named(&setting.choices, requested);
        if matches!(named, Named::Many) {
            if self.wait_for_models(requested) {
                return true;
            }
            self.fatal(not_offered(requested, true, &self.who), out);
            return false;
        }
        if let Named::One(chosen) = named {
            let setting_id = setting.id.clone();
            let before = setting.current.clone();
            if let Some(session) = self.session.clone() {
                let call = self.next_id();
                let (method, params) = match self.older.iter().find(|(own, _)| own == &setting_id) {
                    Some((_, "session/set_model")) => {
                        ("session/set_model", json!({"sessionId": session, "modelId": chosen}))
                    }
                    _ => (
                        "session/set_config_option",
                        json!({"sessionId": session, "configId": setting_id, "value": chosen}),
                    ),
                };
                out.push(Out::Agent(request(call, method, params)));
                self.remember_change(call, &setting_id, before, &chosen);
                self.set_current(&setting_id, &chosen, out);
            }
            true
        } else {
            let offered: Vec<String> = setting.choices.iter().map(|c| c.value.clone()).collect();
            if self.wait_for_models(requested) {
                return true;
            }
            self.fatal(
                format!(
                    "model `{requested}` is not offered by {} (offered: {})",
                    self.who,
                    offered.join(", ")
                ),
                out,
            );
            false
        }
    }

    /// What `--effort` or `--mode` asked for (a start by a profile), asked of the agent as a person's own pick is, once its session is up and after the
    /// model: `what` is the word for it in the refusal, `is_it` says which of the agent's settings it is. A mode that the agent does not offer ends the
    /// start with the list that it does offer, as a model does, and nothing is said to the agent: a Thread that was asked to be in `plan` is not left to its
    /// work. An effort never changes what the agent may do, so one that it does not offer (a level it does not list, or no effort at all) is left out: the
    /// agent begins at its own level and `effort_note` says so once the Thread is up. False when the start ended. `exact` is for the word that the
    /// power of a start is read from (the mode): it is the agent's own id word for word, never a name or another case, because `vendors::power` reads
    /// the very same word in its card and a looser match here would start in a mode that the reading did not see.
    pub(super) fn apply_initial_choice(&mut self, requested: Option<String>, what: &str, exact: bool, is_it: impl Fn(&chat::Setting) -> bool, out: &mut Vec<Out>) -> bool {
        let Some(requested) = requested else {
            return true;
        };
        let requested = requested.as_str();
        // A switch can reset even an effort that is already current on the old model.
        if what == "effort" && (self.model_answer_awaited() || self.model_list_awaited()) {
            self.defer_for_model(model_wait::Later::Effort(requested.to_string()));
            return true;
        }
        let Some(setting) = self.settings.iter().find(|setting| is_it(setting)) else {
            // The word for the setting is part of whole sentences, one for each, and never a noun put into one: a language that inflects it needs each whole.
            if what == "effort" {
                self.effort_note = Some(tr_f!("{who} offers no effort, so `{requested}` was not asked for", who = self.who, requested = requested));
                return true;
            }
            let words = tr_f!("mode `{requested}` is not offered by {} (it offers no mode)", self.who, requested = requested);
            self.fatal(words, out);
            return false;
        };
        let chosen = setting
            .choices
            .iter()
            .find(|choice| choice.value == requested || (!exact && choice.name == requested))
            .or_else(|| {
                setting.choices.iter().find(|choice| !exact && (choice.value.eq_ignore_ascii_case(requested) || choice.name.eq_ignore_ascii_case(requested)))
            })
            .map(|choice| choice.value.clone());
        match chosen {
            Some(value) => {
                let id = setting.id.clone();
                self.change(&id, &value, out);
                true
            }
            None => {
                let offered: Vec<&str> = setting.choices.iter().map(|choice| choice.value.as_str()).collect();
                if what == "effort" {
                    self.effort_note = Some(tr_f!(
                        "{who} does not offer the effort `{requested}` (offered: {offered}), so it started at its own level",
                        who = self.who,
                        requested = requested,
                        offered = offered.join(", ")
                    ));
                    return true;
                }
                let words = tr_f!("mode `{requested}` is not offered by {} (offered: {})", self.who, offered.join(", "), requested = requested);
                self.fatal(words, out);
                false
            }
        }
    }

    pub(super) fn vendor(&self) -> Option<&'static crate::vendors::VendorSpec> {
        crate::vendors::acp_vendor(&self.opts.command, &self.who, self.opts.omp_rpc)
    }

    /// Whether a line that the agent printed is an event of its own protocol that the Thread has no word for, which its card names
    /// (`VendorAcpQuirks::unworded_events`). Such a line is no talk: it is left out of what is kept of the agent's words, for at the end of a
    /// run that went wrong the last of them are shown, and a person would read `{"type":"advisor_cost_changed"}` under the failure (b412).
    /// Only a line that is a JSON object whose `type` is in the list; any other line, JSON or not, is kept as it was.
    pub(super) fn is_unworded_event(&self, line: &str) -> bool {
        let line = line.trim();
        if !line.starts_with('{') || line.len() > crate::acp::omp_rpc::MAX_RPC_LINE_BYTES {
            return false;
        }
        let Some(card) = self.vendor() else { return false };
        let names = card.acp_quirks.unworded_events();
        !names.is_empty()
            && serde_json::from_str::<Value>(line).ok().is_some_and(|event| event.get("type").and_then(Value::as_str).is_some_and(|kind| names.contains(&kind)))
    }

    /// The commands of its own that the agent says it has (`/compact`, `/review`): a window offers them when a
    /// message begins with `/`. They are said again whenever they change, and told to the window when they do.
    pub(super) fn learn_commands(&mut self, update: &Value, out: &mut Vec<Out>) {
        let mut items = commands_of(update);
        if !items.is_empty()
            && let Some(vendor) = self.vendor()
        {
            vendor.acp_quirks.learn_vendor_commands(&mut items);
        }
        // A list with nothing in it, over a whole one, is believed when it is said twice in a row (`list_holds`): the menu does not go empty for a reload.
        let (verdict, doubted) = list_holds::judge(!self.commands.is_empty(), !items.is_empty(), self.list_doubts.commands);
        self.list_doubts.commands = doubted;
        if verdict == list_holds::Verdict::Hold || items == self.commands {
            return;
        }
        self.commands = items.clone();
        self.window(out, chat::Event::Commands { items });
    }

    /// How much of its context the session uses and what it cost so far (`usage_update`): a window shows it by the field. What
    /// is said again as it was is no news, and an agent that never says it has nothing shown.
    pub(super) fn learn_usage(&mut self, update: &Value, out: &mut Vec<Out>) {
        self.learn_allowance(update);
        let Some(usage) = Transcript::usage_of(update) else {
            return;
        };
        // An agent that says its usage has said it in the way the ring is made for: the count that some say with each update is not read besides (`total_tokens.rs`).
        self.totals.said_usage();
        let usage = self.with_own_window(usage);
        if self.is_replaying() {
            self.last_usage = crate::thread_usage::parse_usage_update(update);
        } else if let Some(vendor) = self.vendor()
            && let Ok(product) = crate::sessions::Product::try_from(vendor.id)
            && let Some(session) = self.session.clone()
        {
            let model = self
                .settings
                .iter()
                .find(|s| s.id == "model" || s.category == "model")
                .map(|s| s.current.as_str())
                .filter(|m| !m.is_empty());
            crate::thread_usage::record_update(
                product,
                &session,
                &self.opts.cwd,
                model,
                update,
                &mut self.last_usage,
                crate::sessions::wall_now(),
            );
        }
        self.show_usage(usage, out);
    }

    /// Tells the window how full the context is, when that is not what it was told last.
    fn show_usage(&mut self, usage: chat::Event, out: &mut Vec<Out>) {
        if self.chat.usage.as_ref() != Some(&usage) {
            self.window(out, usage);
        }
    }

    /// How full the context is after a turn, for the agent whose card reads it from the answer that ends the turn (`VendorAcpQuirks::context_reading`; the unified Cursor Agent says no
    /// `usage_update`). It is told to the window as `learn_usage` tells one and goes no further: a figure of how much the context holds is no count of what was spent, and `learn_usage`
    /// would keep each rise of it as tokens spent. An answer that gives none, or none that the card can place against a window, leaves the ring as it was.
    pub(super) fn learn_context(&mut self, result: Option<&Value>, out: &mut Vec<Out>) {
        let Some(answer) = result else { return };
        let model = self.settings.iter().find(|setting| setting.id == "model" || setting.category == "model").map(|setting| setting.current.as_str()).filter(|current| !current.is_empty());
        let Some(update) = self.vendor().and_then(|card| card.acp_quirks.context_reading(answer, &self.model_windows, model)) else {
            return;
        };
        if let Some(usage) = Transcript::usage_of(&update) {
            self.show_usage(usage, out);
        }
    }

    /// What the answer that ends a turn says of the prompt cache that the turn used, told to the window before the turn's end so that the Thread has it when it sees the turn over
    /// (`chat_ui::cache_hint`). Only for Claude Code, whose cache the Thread speaks of, and for each of its turns: an answer that says nothing (a turn that failed, an answer with no
    /// `usage`) tells an empty one, so that the numbers of the turn before are not read as this turn's.
    pub(super) fn learn_cache(&mut self, result: Option<&Value>, out: &mut Vec<Out>) {
        if !self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Claude) {
            return;
        }
        let used = result.map(chat::CacheUsed::of_answer).unwrap_or_default();
        self.window(out, chat::Event::Cache { read: used.read, written: used.written, input: used.input, kept_secs: used.kept_secs });
    }

    /// What the agent's own `usage_update` says of the person's allowance (Claude Code's `_meta["_claude/rateLimit"]`, read by its card) is kept in
    /// the file that `cursio statusline` keeps, which the chip over the field reads every minute: a Thread shows the 5-hour window and the week of a
    /// subscriber with no hook installed (`fix185` t3, b742), and the file says whose reading it is (`keep_allowance`). What a loaded session tells again is the past and is not kept, and a
    /// run that has no folder of its own for what it learns (`thread_usage::state_dir`, none in a test that did not make one) keeps nothing.
    fn learn_allowance(&mut self, update: &Value) {
        if self.is_replaying() {
            return;
        }
        let now = crate::limits::now();
        let Some(told) = self.vendor().and_then(|card| card.acp_quirks.allowance_of(update, now)) else {
            return;
        };
        // Kept as the reading of the login that this Thread's process was begun with, in the file that the chip reads and in the folder of that account (`account.rs`).
        self.keep_allowance(&told, now);
    }

    /// The value of a setting is what the agent says now.
    pub(super) fn set_current(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        self.drop_change_hold(id);
        let Some(setting) = self.settings.iter_mut().find(|setting| setting.id == id) else {
            return;
        };
        if setting.current == value {
            return;
        }
        setting.current = value.to_string();
        self.told_settings(out);
    }

    /// The agent says it is in `mode` now (`current_mode_update`): the setting that holds its mode takes it. That is the one called `mode`; where the agent calls its mode by another id of the category `mode`
    /// (Droid's `autonomy_level`, Hermes Agent's `edit_approval_policy`), it is the one that lists that name, since a name that no mode of the agent lists is no mode of this Thread.
    pub(super) fn mode_is(&mut self, mode: &str, out: &mut Vec<Out>) {
        let id = if self.settings.iter().any(|setting| setting.id == "mode") {
            "mode".to_string()
        } else if let Some(setting) = self.settings.iter().find(|setting| setting.category == "mode" && setting.choices.iter().any(|choice| choice.value == mode)) {
            setting.id.clone()
        } else {
            return;
        };
        // The mode that the person moved off, said again while their change waits for its answer, is what the agent knew before it took the change: the pick stays (`kept_for`).
        if self.kept_for(&id, mode).is_some() {
            return;
        }
        self.set_current(&id, mode, out);
    }

    /// The user changes a setting: the agent is asked to, and what it will say is what it is; until it says, the
    /// window is told that it is.
    pub(super) fn change(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        let Some(setting) = self.settings.iter().find(|setting| setting.id == id) else {
            return;
        };
        // A model is asked of the agent by the id that its list gives it and by no other word: OpenCode refuses any other in its own sentence (`OpenCode models use provider/model ids`),
        // which a Thread showed as the agent's answer (b2375). A model said by the name that the list shows is looked up there and the id is what is sent; one that the list does not
        // hold, or whose name is the name of two, is said so in the Thread and nothing is sent. What is not a model is asked only for a value that the list has, as it always was.
        let listed: String = if setting.choices.iter().any(|choice| choice.value == value) {
            value.to_string()
        } else if setting.id == "model" || setting.category == "model" {
            match model_named(&setting.choices, value) {
                Named::One(listed) => listed,
                Named::Many => return self.model_not_asked(value, true, out),
                Named::None => return self.model_not_asked(value, false, out),
            }
        } else {
            return;
        };
        let value = listed.as_str();
        if setting.current == value {
            return;
        }
        // What the agent said it has no method for is not asked of it again in this run: no control is drawn for it, and a request that comes by another way is let go (`vendors::thread_caps`).
        if crate::vendors::thread_caps::Which::of_change(setting, value).is_some_and(|which| self.caps.get(which).is_no()) {
            return;
        }
        // The agent is let go of or not up yet (`asleep.rs`), or is begun again for another account (`account.rs`): the chip shows what was chosen, and the agent is asked when it has
        // loaded the session.
        if self.phase == Phase::Asleep || self.waking || self.switching.is_some() {
            self.set_current(id, value, out);
            self.carry_choice(id, value);
            return;
        }
        let before = setting.current.clone();
        if let Some(vendor) = self.vendor()
            && let Some(outcome) = vendor.acp_quirks.change_vendor_setting(id, value)
        {
            self.apply_vendor_slash_outcome(outcome, out);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let call = self.next_id();
        let (method, params) = match self.older.iter().find(|(own, _)| own == id) {
            Some((_, "session/set_mode")) => ("session/set_mode", json!({"sessionId": session, "modeId": value})),
            Some((_, "session/set_model")) => ("session/set_model", json!({"sessionId": session, "modelId": value})),
            // The schema's boolean variant of the request has BOTH `type` and `value` as required (`SetSessionConfigOptionRequest` in the ACP v1 schema),
            // and the other variant takes a string only: a bare `true` fits neither, so an agent that reads the request by the schema has nothing to read
            // (fix130, g4: Claude Code's `ultracode` and Codex's `fast-mode` are switches that a person turns). A reader that takes `value` alone ignores `type`.
            Some((_, "session/set_config_option:bool")) => {
                ("session/set_config_option", json!({"sessionId": session, "configId": id, "type": "boolean", "value": value == "true"}))
            }
            _ => ("session/set_config_option", json!({"sessionId": session, "configId": id, "value": value})),
        };
        out.push(Out::Agent(request(call, method, params)));
        self.remember_change(call, id, before, value);
        self.set_current(id, value, out);
    }

    /// A model that was asked for by a word that the list of models does not give an id for is said so in the Thread (a note, red, in the words that the window reads as a model that
    /// is not there: `model `x` is not offered by A`) and in the screen of the program, and nothing is sent to the agent. `several` is for a name that two models of the list have.
    pub(super) fn model_not_asked(&mut self, word: &str, several: bool, out: &mut Vec<Out>) {
        let note = not_offered(word, several, &self.who);
        self.line(out, Block::Tool, &format!("{} {note}", self.look.red("\u{2717}")));
        self.window(out, chat::Event::Note { text: note, bad: true });
    }

    pub(super) fn apply_vendor_slash_outcome(&mut self, outcome: crate::vendors::VendorSlashOutcome, out: &mut Vec<Out>) {
        let mut settings_changed = false;
        if let Some(default_model) = outcome.set_model {
            if let Some(session) = self.session.clone() {
                let before_model = self
                    .settings
                    .iter()
                    .find(|s| s.id == "model")
                    .map(|s| s.current.clone())
                    .unwrap_or_default();
                let call = self.next_id();
                let (method, params) = match self.older.iter().find(|(own, _)| own == "model") {
                    Some((_, "session/set_model")) => {
                        ("session/set_model", json!({"sessionId": session, "modelId": default_model}))
                    }
                    _ => (
                        "session/set_config_option",
                        json!({"sessionId": session, "configId": "model", "value": default_model}),
                    ),
                };
                out.push(Out::Agent(request(call, method, params)));
                self.remember_change(call, "model", before_model, &default_model);
            }
            if let Some(m) = self.settings.iter_mut().find(|s| s.id == "model")
                && m.current != default_model
            {
                m.current = default_model;
                settings_changed = true;
            }
        }
        if let Some(preset_name) = outcome.set_preset
            && let Some(p) = self.settings.iter_mut().find(|s| s.id == "omp_preset")
            && p.current != preset_name
        {
            p.current = preset_name;
            settings_changed = true;
        }
        if (settings_changed || outcome.force_tell_settings) && !self.settings.is_empty() {
            self.told_settings(out);
        }
        let note = outcome.note;
        if outcome.bad {
            self.line(out, Block::Tool, &format!("{} {note}", self.look.red("\u{2717}")));
        } else {
            self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
        }
        self.window(out, chat::Event::Note { text: note, bad: outcome.bad });
    }

    pub(super) fn edit_mode_refused(&mut self, out: &mut Vec<Out>) {
        self.fatal(tr_f!("{} did not confirm the requested access. The task was not sent.", self.who), out);
    }

    /// The agent answered a change: what it says is what the settings are, or it did not, and they are what they were.
    pub(super) fn changed(&mut self, id: &str, before: &str, value: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let for_side = self.side_wait && self.opts.side.as_ref().is_some_and(|(side_id, side_value)| side_id == id && side_value == value);
        // The list that comes with an answer says what the setting is now (the card of omp says that its answers hold the old value: `hold_if_stale`). A side whose agent lists
        // another value than the one asked has not got the mode that only reads, whatever else the answer said.
        let listed_other = for_side
            && self.vendor().and_then(|card| card.acp_quirks.old_value_in_change_answer()).is_none()
            && result.as_ref().is_ok_and(|answer| settings_of(answer.get("configOptions")).iter().any(|setting| setting.id == id && setting.current != value));
        let taken = result.is_ok() && !listed_other;
        self.changed_told(id, before, value, result, out);
        // What waited for the answer to a change of the model is judged by the list that this answer, or its refusal, leaves (`model_wait.rs`).
        self.after_model_answered(id, out);
        // An answer that lists no settings leaves them as they were, and what the agent holds is judged where this was the last change of the access that waited (`scope.rs`).
        self.scope_followed(out);
        if for_side {
            self.side_wait = false;
            if taken {
                self.next(out);
            } else {
                self.fatal(format!("{} did not take `{value}` for its `{id}`: it cannot be asked on the side, which only reads", self.who), out);
            }
        }
    }

    /// Where a setting goes back to when the agent refuses its change: what it was before the change. Except where the list that the agent says now has no such value (a change of the
    /// model, taken in between, moved the effort and took levels away), and the chip shows another value that the list has and the agent did not refuse: that is what the agent holds,
    /// and a chip that went back to a level that the list does not have would show a choice that is not there.
    fn refused_back_to(&self, id: &str, before: &str, refused: &str) -> String {
        let Some(setting) = self.settings.iter().find(|setting| setting.id == id) else {
            return before.to_string();
        };
        let listed = |value: &str| setting.choices.iter().any(|choice| choice.value == value);
        if setting.choices.is_empty() || listed(before) || setting.current == refused || !listed(&setting.current) {
            return before.to_string();
        }
        setting.current.clone()
    }

    /// What is told of an answer to a change: the setting is what the agent says, or what it was before.
    fn changed_told(&mut self, id: &str, before: &str, value: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        match result {
            Ok(result) => {
                if names_options(&result) {
                    self.learn_settings(&result, out);
                }
                let name = self
                    .settings
                    .iter()
                    .find(|setting| setting.id == id)
                    .map(|setting| format!("{}: {}", setting.name.to_lowercase(), setting.current_name()))
                    .unwrap_or_else(|| format!("{id}: {value}"));
                let shown = self.look.dim(&format!("\u{b7} {name}"));
                self.line(out, Block::Tool, &shown);
            }
            Err(failure) => {
                let back = self.refused_back_to(id, before, value);
                self.set_current(id, &back, out);
                // An agent that has no such method is said to have none, once, and is not asked for it again in this run (`vendors::thread_caps`); the control goes with it.
                let gone = failure.code == crate::acp::wire::NO_SUCH_METHOD
                    && self.settings.iter().find(|setting| setting.id == id).and_then(|setting| crate::vendors::thread_caps::Which::of_change(setting, value)).is_some_and(|which| self.caps.learn_no(which));
                let words = if gone { tr_f!("{} does not support this", self.who) } else { format!("{id} did not change to {value}: {}", failure.said()) };
                let shown = format!("{} {}", self.look.red("\u{2717}"), words);
                self.line(out, Block::Tool, &shown);
                self.window(out, chat::Event::Note { text: words, bad: true });
                if gone {
                    self.told_settings(out);
                }
            }
        }
    }

    /// A change is asked of the agent and waits for its answer (or for `CHANGE_WITHIN`).
    fn remember_change(&mut self, call: u64, id: &str, before: String, value: &str) {
        let change = Change { id: id.to_string(), before, value: value.to_string(), asked: self.now, taken_back: false };
        self.changes.insert(call, change);
    }

    /// A change that the agent has not answered in `CHANGE_WITHIN` is taken back, by the road a refused one goes: the chip returns to what the
    /// setting was and the Thread says that it did not change, for the reason `no answer`. The entry stays, marked, so that an answer that comes
    /// late is told apart from one that never does (`changed_late`); it goes when that answer comes, so nothing grows from this.
    pub(super) fn take_back_unanswered(&mut self, out: &mut Vec<Out>) {
        let now = self.now;
        let mut due: Vec<u64> = self
            .changes
            .iter()
            .filter(|(_, change)| !change.taken_back && now.saturating_sub(change.asked) >= CHANGE_WITHIN)
            .map(|(call, _)| *call)
            .collect();
        // The oldest first, as the changes were asked.
        due.sort_unstable();
        for call in due {
            self.take_back_change(call, out);
        }
    }

    /// The change that was asked in request `call` is taken back as one that no answer came for: the chip goes back to what it showed before the change, unless a newer change of the setting still waits,
    /// and the Thread says that it did not change. The entry stays, marked, so that an answer that comes late is told apart (`changed_late`).
    pub(super) fn take_back_change(&mut self, call: u64, out: &mut Vec<Out>) {
        let Some(change) = self.changes.get_mut(&call) else {
            return;
        };
        change.taken_back = true;
        if self.task_edit_wait.as_ref().is_some_and(|(id, _)| *id == call) {
            return self.edit_mode_refused(out);
        }
        let (id, before, value) = (change.id.clone(), change.before.clone(), change.value.clone());
        let chip = self.give_way_to_newer_changes(call, &id, &before, &value).unwrap_or_else(|| before.clone());
        let failure = Failure { code: INTERNAL_ERROR, message: tr!("no answer").to_string(), data: None };
        self.changed(&id, &chip, &value, Err(failure), out);
    }

    /// A change of a setting did not happen (the agent refused it, or no answer came for it in time; `call` is the number of its request). A change of the same
    /// setting asked on top of it was to go back to what this one was asked to be, which was never the agent's: it goes back to what this one went back to, and
    /// only that one does (the changes asked on top of it go back to it, as it went back to this one). Where one of them still waits, it is what the person chose
    /// last: the chip stays on what it shows, which is returned; None where nothing newer waits, and the chip goes back.
    pub(super) fn give_way_to_newer_changes(&mut self, call: u64, id: &str, before: &str, value: &str) -> Option<String> {
        let mut waits = false;
        for (_, newer) in self.changes.iter_mut().filter(|(other_call, other)| **other_call > call && other.id == id && !other.taken_back) {
            waits = true;
            if newer.before == value {
                newer.before = before.to_string();
            }
        }
        waits.then(|| self.settings.iter().find(|setting| setting.id == id).map(|setting| setting.current.clone())).flatten()
    }

    /// A change of a setting that the agent took (`call` is the number of its request) leaves the older changes of it that still wait, for an agent that answers
    /// out of order: the setting is what it said last, and a refusal of one of them puts the chip back on that, not on what the setting was before the older choice.
    pub(super) fn older_changes_follow(&mut self, call: u64, id: &str) {
        let Some(now) = self.settings.iter().find(|setting| setting.id == id).map(|setting| setting.current.clone()) else {
            return;
        };
        for (_, older) in self.changes.iter_mut().filter(|(other_call, other)| **other_call < call && other.id == id && !other.taken_back) {
            older.before.clone_from(&now);
        }
    }

    /// The agent answered, late, a change that was taken back. An answer that says it was done is the agent's truth, and the setting is what it
    /// says as it is for one that came in time; nothing more is told of it (the Thread was told that it did not change, and a second note would
    /// say the opposite). An answer that refuses says nothing more: the setting is already what it was.
    pub(super) fn changed_late(&mut self, change: &Change, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let Ok(result) = result else {
            return;
        };
        // A newer change of the setting that waits for its answer is what says what the setting is.
        let newer = self.changes.values().any(|other| other.id == change.id && !other.taken_back);
        if !newer && !names_options(&result) {
            self.set_current(&change.id, &change.value, out);
        }
        self.changed(&change.id, &change.before, &change.value, Ok(result), out);
    }
}

/// Whether an agent's answer to a change names the options of its configuration: a list that has an option the window can use. An answer that has the
/// word as `null`, as a text or an object, as an empty list or as a list of nothing that is an option says nothing of them, and the window keeps the
/// settings that it has (the agent that does not take a change is told by its refusal, not by a list that has taken every chip away).
fn names_options(result: &Value) -> bool {
    !settings_of(result.get("configOptions")).is_empty()
}

/// omp's own line for a session it does not have, as the engine keeps it (`Ev::Log`: inert, redacted, cut): `Error: Session "ID" not found. Run ...`.
/// Any other line that begins `Error:` (a model that is not there, a file that cannot be read) is not it.
fn is_session_not_found_line(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("Error: Session \"") && line.contains("\" not found")
}

/// Whether the words of a failure are the agent's own sentence about what went wrong, and not only the name of the code that it failed with. Once the generic lead of a JSON-RPC error (`Internal error`)
/// is taken off, a sentence has words left (`Could not start pi: executable not found (command: pi)`); `Internal error (storage_unavailable)` has the one word of a code, and the lines that the agent printed
/// are still what there is to say more.
fn names_the_cause(said: &str) -> bool {
    let lower = said.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("internal error")
        .or_else(|| lower.strip_prefix("invalid request"))
        .or_else(|| lower.strip_prefix("invalid params"))
        .or_else(|| lower.strip_prefix("parse error"))
        .or_else(|| lower.strip_prefix("server error"))
        .unwrap_or(&lower);
    rest.split_whitespace().filter(|word| word.chars().any(char::is_alphabetic)).count() >= 4
}

/// Whether a line that the agent printed is its own log of what it is doing and not a word of what went wrong: it begins with the tag of a level that is no error (`[INFO]`, `[DEBUG]`,
/// `[WARNING]`), or with a date (`2026-11-22 10:00:01,123 ...`, as a logging library writes it) and does not name an error level. A line that names one (`[ERROR]`, `CRITICAL`, `level=error`)
/// is not it, dated or not, and nor is a line that begins otherwise (the frames of a trace and its last line, `Error: ...`, `npm WARN ...`). omp's word that it
/// went on in another file than the one it was given is chatter too (`omp_redirect`): it is what omp says of a start that went well.
fn is_chatter(line: &str) -> bool {
    let line = line.trim();
    let upper = line.to_ascii_uppercase();
    let tagged = upper.starts_with("[INFO]") || upper.starts_with("[DEBUG]") || upper.starts_with("[WARNING]");
    tagged || (begins_with_date(line) && !names_an_error_level(line)) || omp_redirect::is_redirect_talk(line)
}

/// Whether `line` begins with a date as year, month and day (`2026-11-22`, or with slashes), in brackets or not.
fn begins_with_date(line: &str) -> bool {
    let bytes = line.strip_prefix('[').unwrap_or(line).as_bytes();
    bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && matches!(bytes[4], b'-' | b'/')
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == bytes[4]
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

/// Whether one of the first words of a line is the name of an error level (`ERROR`, `CRITICAL`, `FATAL`, in any bracket, or `level=error` as a line of key and value has it).
fn names_an_error_level(line: &str) -> bool {
    line.split_whitespace().take(6).any(|word| {
        let word = word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
        matches!(word, "ERROR" | "CRITICAL" | "FATAL") || ["level=error", "level=critical", "level=fatal"].iter().any(|level| word.eq_ignore_ascii_case(level))
    })
}

#[cfg(test)]
mod chatter_tests;
