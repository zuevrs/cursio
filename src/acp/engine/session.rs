use super::*;

impl Engine {
    // ---- getting started

    /// What this can do for an agent: little, besides asking the user.
    fn capabilities(&self) -> Value {
        let mut capabilities = json!({
            "fs": {"readTextFile": false, "writeTextFile": false},
            "terminal": false,
            "subagents": {},
            "session": {
                "configOptions": {"boolean": {}},
                "notices": {},
                "compaction": {},
            },
            "_meta": {
                "subagents": true,
                "parameterizedModelPicker": true,
            },
        });
        if self.opts.interactive {
            // The agent may ask the user for words, and for choices, and to open a link (which the user is asked first).
            capabilities["elicitation"] = json!({"form": {}, "url": {}});
            // And name a way to sign in that is gone through at this terminal: `Out::Login` runs it there, and it is what a
            // person is for. An agent that is told so may offer one (pi's does whatever it is told; OpenCode checks `_meta["terminal-auth"]`).
            capabilities["auth"] = json!({"terminal": true});
            capabilities["_meta"]["terminal-auth"] = json!(true);
        }
        capabilities
    }

    pub(super) fn start(&mut self, out: &mut Vec<Out>) {
        let hello = chat::Event::Hello {
            who: self.who.clone(),
            cwd: tidy_home(&self.opts.cwd),
            ready: false,
            // A session that is gone back to is the one asked for, and is known from the start.
            session: self.opts.resume.clone(),
        };
        self.window(out, hello);
        self.initialize(out);
        let program = self.opts.command.first().cloned().unwrap_or_default();
        let note = self.look.dim(&format!("starting {}\u{2026}", base_name(&program)));
        self.note(out, &note);
    }

    /// Says who this is and what it can do for the agent, to a connection that is new.
    fn initialize(&mut self, out: &mut Vec<Out>) {
        let id = self.next_id();
        self.enter(Phase::Init(id));
        // A connection that is new has not been said not to read yet.
        self.not_read_said = false;
        out.push(Out::Agent(request(
            id,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": self.capabilities(),
                "clientInfo": {
                    "name": "cursio",
                    "title": "Cursio",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }),
        )));
    }

    /// What a failure before the agent was up is worded with: what the agent printed first, when it printed something. A stack trace
    /// says what went wrong in its first line, and the last lines that are told after it are its frames.
    pub(super) fn with_first_printed(&self, words: String) -> String {
        match self.first_printed.first().filter(|_| self.before_session()) {
            Some(first) => format!("{words}; the first it printed was: {}", cut(first.trim(), 200)),
            None => words,
        }
    }

    /// The agent was asked for a session or to sign in, and has not been up yet.
    fn before_session(&self) -> bool {
        matches!(self.phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login)
    }

    pub(super) fn fatal(&mut self, words: String, out: &mut Vec<Out>) {
        // Once it is said that a session could not be gone back to, it is said.
        if self.stays {
            return;
        }
        // A window shows what went wrong, and the two ways out (the other form of the same session, a chat that is new): the
        // program stays for that, and ends when the window lets go of it (the pane is switched, or closed) or at Ctrl-C there.
        self.stays = self.chat.on && (self.opts.resume.is_some() || self.opts.fork.is_some()) && self.before_session();
        let shown = format!("{} {}", self.look.red("\u{2717}"), words);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words.clone(), bad: true });
        let log: Vec<String> = self.log.iter().rev().take(6).rev().cloned().collect();
        if !log.is_empty() {
            let lines = log.iter().map(|line| cut(line, 200)).collect::<Vec<_>>().join("\n");
            self.window(out, chat::Event::Note { text: lines, bad: false });
        }
        for line in log {
            let shown = self.look.dim(&format!("  {}", cut(&line, self.room())));
            self.note(out, &shown);
        }
        self.tell(Told { state: Some(AgentState::Error), message: Some(words), ..Told::default() }, out);
        self.leave(1, out);
    }

    pub(super) fn initialized(&mut self, result: Value, out: &mut Vec<Out>) {
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            let words = match version {
                Some(other) => format!("the agent speaks version {other} of the protocol; this speaks {PROTOCOL}"),
                None => "the agent did not say which version of the protocol it speaks".to_string(),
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
        let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
        self.can_load = can.get("loadSession").and_then(Value::as_bool).unwrap_or(false);
        self.can_resume = can.get("sessionCapabilities").and_then(|sessions| sessions.get("resume")).is_some_and(|resume| !resume.is_null());
        let prompts = can.get("promptCapabilities").unwrap_or(&Value::Null);
        self.can_image = prompts.get("image").and_then(Value::as_bool).unwrap_or(false);
        self.can_embed = prompts.get("embeddedContext").and_then(Value::as_bool).unwrap_or(false);
        self.fork_method = fork_method_of(can);
        self.can_fork = self.fork_method.is_some();
        // A window that is told that it can makes a button of it; it is told once per connection, and again to a window that comes later.
        self.window(out, chat::Event::Forkable { can: self.can_fork });
        // And whether it takes pictures, so that one that it would not take is not offered to it.
        self.window(out, chat::Event::Takes { image: self.can_image });
        self.ways = auth_methods_of(&result);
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

    /// Signs in to the agent by one of the ways it offers. What comes of it is waited for as long as it takes: a way
    /// may be one that is gone through in a browser, or at the terminal. Not for ever: a sign-in that shows no sign of life for
    /// `SIGN_IN_WITHIN` is given up on (the agent's own here, `sign_in_lapsed`; one at the terminal by `cli::run_login`).
    fn sign_in(&mut self, way: &AuthMethod, out: &mut Vec<Out>) {
        match &way.login {
            Login::Agent => {
                self.tell(
                    Told { state: Some(AgentState::Working), activity: Some("Signing in\u{2026}".to_string()), ..Told::default() },
                    out,
                );
                let id = self.next_id();
                self.enter(Phase::Auth(id));
                out.push(Out::Agent(request(id, "authenticate", json!({"methodId": way.id}))));
            }
            // Not the agent's to do, and never given to `authenticate`: this runs the agent's own program where the person is.
            Login::Terminal { args, env } => {
                if !self.opts.interactive {
                    let words = format!("{} wants a person at a terminal; {}", way.name, how_to_sign_in(&self.ways, &self.opts.command));
                    return self.fatal(format!("signing in failed: {words}"), out);
                }
                self.signing = Some(Signing { name: way.name.clone(), before: self.phase });
                // The screen of the pane is what the person goes through it on: a window shows it for that, and says so.
                self.window(out, chat::Event::Login { on: true });
                let said = format!("Signing in with {}, at the terminal of this pane (Ctrl-C there gives it up)", way.name);
                self.window(out, chat::Event::Note { text: said, bad: false });
                self.tell(Told { state: Some(AgentState::Waiting), message: Some(format!("Sign in: {}", way.name)), ..Told::default() }, out);
                self.enter(Phase::Login);
                out.push(Out::Login { args: args.clone(), env: env.clone() });
            }
        }
    }

    /// The agent's own sign-in (`authenticate`) failed, or was given up on (`sign_in_lapsed`). Where a way was chosen from a list,
    /// another may be: they are asked again, with what went wrong; where it was not, that is the end, and it is said how to sign in
    /// by hand.
    pub(super) fn sign_in_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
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
        match result {
            Ok(()) => {
                self.signed_in = true;
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&format!("signed in: {}", signing.name)));
                self.line(out, Block::Tool, &shown);
                self.tell(
                    Told { state: Some(AgentState::Working), activity: Some("Signing in\u{2026}".to_string()), ..Told::default() },
                    out,
                );
                self.initialize(out);
            }
            Err(why) => {
                let by_hand = how_to_sign_in(&self.ways, &self.opts.command);
                let words = format!("signing in failed: {why}; {by_hand}");
                if self.opts.auth.is_some() {
                    return self.fatal(words, out);
                }
                let shown = format!("{} {words}", self.look.red("\u{2717}"));
                self.note(out, &shown);
                self.window(out, chat::Event::Note { text: words.clone(), bad: true });
                // The ways were being asked when this began: what waited for the answer waits again.
                self.enter(signing.before);
                self.ask_to_sign_in(&why, words, out);
            }
        }
    }

    /// An agent that wants signing in, and a person who is there: the ways it offers are asked, as a question of the
    /// agent's would be, and what the agent said of why it wants it goes with it. (Where nobody is there, it is said
    /// how to sign in, and that is the end.)
    pub(super) fn ask_to_sign_in(&mut self, why: &str, words: String, out: &mut Vec<Out>) {
        let question = format!("Sign in to {}?", self.who);
        let methods = self.ways.clone();
        let room = self.room();
        // The list on the screen has what the agent says of each way after its name; a window has it under the name.
        let rows = methods.iter().map(|way| cut(&elicit::worded(&way.name, &way.about), room.saturating_sub(12))).collect();
        let names = methods.iter().map(|way| way.name.clone()).collect();
        let notes = if methods.iter().any(|way| !way.about.is_empty()) { methods.iter().map(|way| way.about.clone()).collect() } else { Vec::new() };
        let mut ask = standing_in("sign-in", &question);
        ask.details = vec![Detail::Output(why.to_string())];
        let chat_id = self.next_ask();
        self.asks.push_back(Pending {
            id: Value::Null,
            ask,
            choice: Choice::new(question, rows),
            what: What::SignIn { methods, words },
            chat_id,
            window: Some((names, chat::Shape { notes, ..chat::Shape::default() })),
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
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(way.name.clone()), ok: true });
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&format!("signing in: {}", way.name)));
                self.line(out, Block::Tool, &shown);
                self.sign_in(&way, out);
            }
            _ => {
                self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
                self.fatal(words, out);
            }
        }
    }

    /// The tool servers that the agent is asked to start for the session: Cursio's own, when the chat was given tools
    /// (`--tools`) and the agent has not said no to them; none otherwise.
    fn mcp_servers(&self) -> Value {
        if self.servers_refused {
            return json!([]);
        }
        Value::Array(self.opts.mcp_servers.iter().map(McpServerSpec::to_json).collect())
    }

    /// The one line that says an agent has none of Cursio's tools because it does not take any.
    fn no_tools_words(&self) -> String {
        format!("{} does not take tools, so this thread has none of Cursio's", self.who)
    }

    pub(super) fn new_session(&mut self, out: &mut Vec<Out>) {
        let id = self.next_id();
        let cwd = self.opts.cwd.to_string_lossy().into_owned();
        let servers = self.mcp_servers();
        // A session that was made by `session/fork` is gone back to as one that was asked for: that is how what was said in it is told.
        let Some(earlier) = self.opts.resume.clone().or_else(|| self.forked.clone()) else {
            if let Some(source) = self.opts.fork.clone() {
                if !self.can_fork {
                    if self.opts.prompt.is_some() {
                        self.opts.fork = None;
                        let words = format!("{} does not support native session fork; replaying transcript into a new session\u{2026}", self.who);
                        out.push(Out::Screen(format!("{}\r\n", self.look.dim(&words))));
                        self.fork_fallback_note = Some(words);
                        self.enter(Phase::Session(id));
                        out.push(Out::Agent(request(id, "session/new", json!({"cwd": cwd, "mcpServers": servers}))));
                        return;
                    }
                    return self.fatal(format!("{} cannot fork a session", self.who), out);
                }
                let method = self.fork_method.unwrap_or("session/fork");
                let params = if method == "unstable_forkSession" && self.opts.mcp_servers.is_empty() && !self.servers_refused {
                    json!({"sessionId": source, "cwd": cwd})
                } else {
                    json!({"sessionId": source, "cwd": cwd, "mcpServers": servers})
                };
                self.enter(Phase::Session(id));
                out.push(Out::Agent(request(id, method, params)));
                return;
            }
            self.enter(Phase::Session(id));
            out.push(Out::Agent(request(id, "session/new", json!({"cwd": cwd, "mcpServers": servers}))));
            return;
        };
        // Going back to a session: the agent tells what was said in it (`session/load`) where it can, and where it
        // cannot, only goes on from it (`session/resume`), and what was said is not shown.
        let method = if self.can_load {
            "session/load"
        } else if self.can_resume {
            "session/resume"
        } else {
            self.fatal("this agent cannot go back to a session of an earlier time".to_string(), out);
            return;
        };
        self.session = Some(earlier.clone());
        self.replaying = method == "session/load";
        self.enter(Phase::Session(id));
        out.push(Out::Agent(request(id, method, json!({"sessionId": earlier, "cwd": cwd, "mcpServers": servers}))));
    }

    /// The agent made a session of the one it was asked to fork. What was said in it is shown by going back to it (`session/load`) where
    /// the agent can, and where it cannot (or can only resume), the chat is up in it at once with nothing above: the agent has it all.
    fn fork_made(&mut self, result: Value, out: &mut Vec<Out>) {
        let Some(made) = text(&result, "sessionId").map(str::to_string) else {
            if self.fork_method == Some("unstable_forkSession") || self.opts.prompt.is_some() {
                let source = self.opts.fork.take().unwrap_or_default();
                if self.opts.prompt.is_none() && !source.is_empty() {
                    self.opts.prompt = Some(format!("Continue from session {source}."));
                }
                let words = "Native fork returned no sessionId; falling back to transcript-replay handoff in a new session\u{2026}".to_string();
                out.push(Out::Screen(format!("{}\r\n", self.look.dim(&words))));
                self.fork_fallback_note = Some(words);
                return self.new_session(out);
            }
            self.fatal("the agent made no session of the one it was asked to fork".to_string(), out);
            return;
        };
        self.learn_settings(&result, out);
        self.forked = Some(made);
        if self.can_load {
            return self.new_session(out);
        }
        // The window says of a session that is not shown what the agent remembers of it (`chat_states`): nothing to add here.
        self.session_ready(result, out);
    }

    pub(super) fn session_ready(&mut self, result: Value, out: &mut Vec<Out>) {
        // The answer to `session/fork` is the new session itself, which is not up yet.
        if self.opts.fork.is_some() && self.forked.is_none() {
            return self.fork_made(result, out);
        }
        // A session that was gone back to is not told of again: it is the one that was asked for.
        let Some(session) = text(&result, "sessionId").map(str::to_string).or_else(|| self.opts.resume.clone()).or_else(|| self.forked.clone()) else {
            self.fatal("the agent began no session".to_string(), out);
            return;
        };
        // The last of what the user said that was told again is whole now.
        for draw in self.transcript.whole_asked() {
            self.show(draw, out);
        }
        // `dsh --profile acp` opens an existing session with `session/resume` (`!can_load`) and sends no `session/update`
        // replay over the wire. When a resumed or forked session replayed nothing, read its local session log from disk if
        // present and feed the updates through `replaying = true` before emitting `Event::Resumed`.
        if (self.opts.resume.is_some() || self.forked.is_some())
            && self.replayed == 0
            && let Some(history) = super::super::dsh_history::load(&session, &self.opts.cwd)
        {
            self.replaying = true;
            self.session = Some(session.clone());
            for update in history.updates {
                self.updated(&json!({"sessionId": session, "update": update}), out);
            }
            for draw in self.transcript.whole_asked() {
                self.show(draw, out);
            }
        }
        // Whether the agent told what was said in the session: it did where it was asked to load it.
        let loaded = std::mem::replace(&mut self.replaying, false);
        self.session = Some(session);
        self.learn_settings(&result, out);
        let folder = tidy_home(&self.opts.cwd);
        let known = self.session.clone();
        self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: folder.clone(), ready: true, session: known });
        if self.opts.resume.is_some() || self.forked.is_some() {
            self.window(out, chat::Event::Resumed { loaded, told: self.replayed });
        }
        // After that, not before: a chat takes back what it was told while it started, and this is for good.
        if self.servers_refused {
            self.window(out, chat::Event::Note { text: self.no_tools_words(), bad: false });
        }
        if let Some(words) = self.fork_fallback_note.take() {
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
        // What was said of it while it signed in (at work, on that) is not to be said of it for good: an agent that is
        // up waits to be talked to.
        if self.told.as_ref().is_some_and(|told| told.state.is_some()) {
            self.tell(Told::default(), out);
        }
        let banner = format!("{} {}", self.look.bold(&self.who), self.look.dim(&format!("\u{b7} {folder}")));
        self.note(out, &banner);
        if self.opts.interactive {
            let hint = self.look.dim("Ctrl-C stops what it is doing \u{b7} Ctrl-D leaves");
            self.note(out, &hint);
        }
        self.restore_queue(out);
        self.enter(Phase::Idle);
        self.next(out);
    }

    pub(super) fn session_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
        // The fork was made and only going back to it failed: the chat is up in it all the same, with nothing of what was said shown.
        if let Some(made) = self.forked.clone().filter(|_| self.opts.fork.is_some()) {
            self.replaying = false;
            let words = format!("Forked, but the agent would not show what was said in the new session: {}", failure.said());
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.fork_fallback_note = Some(words);
            return self.session_ready(json!({"sessionId": made}), out);
        }
        // An agent that has no tools to give (pi-acp says so) is asked again without them, once: the chat is the same, and it is
        // said, quietly, that it has none. What fails again is a failure like any other. A window is told when the session
        // is up (`session_ready`): a chat takes back what it was told while it started.
        if !self.opts.mcp_servers.is_empty() && !self.servers_refused && names_servers(&failure) {
            self.servers_refused = true;
            let shown = self.look.dim(&self.no_tools_words());
            self.note(out, &shown);
            return self.new_session(out);
        }
        // A session that another program holds is let go of in a moment when that program is on its way out: it was in
        // this pane a moment ago (the agent was switched to its other form), or it is being quit. It is asked for
        // again a few times before it is said that there is none.
        if (self.opts.resume.is_some() || self.opts.fork.is_some()) && held_by_another(&failure) && self.retries < HELD_RETRIES {
            self.retries += 1;
            self.retry_at = Some(self.now + HELD_RETRY_AFTER);
            if self.retries == 1 {
                let words = "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}";
                let shown = self.look.dim(words);
                self.note(out, &shown);
                // A window shows it too: what it would have is a chat that is starting, and nothing to say why for a minute.
                self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
            }
            return;
        }
        // If `unstable_forkSession` (or a fork with a transcript-replay handoff prompt, or a method-not-found fork) fails,
        // fall back to starting a new session and replaying the handoff prompt.
        if self.opts.fork.is_some()
            && self.forked.is_none()
            && (self.fork_method == Some("unstable_forkSession") || failure.code == -32601 || self.opts.prompt.is_some())
        {
            let source = self.opts.fork.take().unwrap_or_default();
            if self.opts.prompt.is_none() && !source.is_empty() {
                self.opts.prompt = Some(format!("Continue from session {source}."));
            }
            let words = format!("Native session fork failed ({}); falling back to transcript-replay handoff\u{2026}", failure.said());
            let shown = self.look.dim(&words);
            self.note(out, &shown);
            self.fork_fallback_note = Some(words);
            return self.new_session(out);
        }
        let mut words = format!("no session: {}", failure.said());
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
            return self.ask_to_sign_in(&failure.said(), words, out);
        }
        self.fatal(words, out);
    }

    // ---- what can be changed in the session

    /// What the agent says can be changed: the options of its configuration (`configOptions`), or, in the
    /// older way of saying it, its modes and its models. A window is told all of it each time it changes.
    pub(super) fn learn_settings(&mut self, said: &Value, out: &mut Vec<Out>) {
        let mut settings = settings_of(said.get("configOptions"));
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
                && let Some(prev) = self.settings.iter().find(|s| s.id == "mode").cloned()
            {
                settings.insert(0, prev);
                older.push(("mode".to_string(), "session/set_mode"));
            }
        }
        if !settings.iter().any(|s| s.id == "model" || s.category == "model") {
            if let Some(models) = said.get("models") {
                let choices = models
                    .get("availableModels")
                    .and_then(Value::as_array)
                    .map(|models| models.iter().filter_map(|model| choose_of(model, "modelId", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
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
        if self.is_omp() {
            let omp_cfg = crate::acp::omp_rpc::OmpModelConfig::load();
            if omp_cfg.presets.len() >= 2 && !settings.iter().any(|s| s.id == "omp_preset") {
                let session_model = settings
                    .iter()
                    .find(|s| s.id == "model" || s.category == "model")
                    .map(|s| s.current.as_str());
                let current = omp_cfg
                    .active_preset(session_model)
                    .unwrap_or_else(|| omp_cfg.presets[0].name.as_str())
                    .to_string();
                let choices = omp_cfg
                    .presets
                    .iter()
                    .map(|p| chat::Choose {
                        value: p.name.clone(),
                        name: p.name.clone(),
                        note: p.summary(),
                        group: String::new(),
                    })
                    .collect();
                settings.push(chat::Setting {
                    id: "omp_preset".into(),
                    name: "Preset".into(),
                    category: "model_config".into(),
                    current,
                    choices,
                    note: String::new(),
                });
            }
            if omp_cfg.presets.len() >= 2 || !omp_cfg.roles.is_empty() {
                let mut cmds = self.commands.clone();
                Self::ensure_omp_role_commands(&mut cmds);
                if cmds != self.commands {
                    self.commands = cmds.clone();
                    self.window(out, chat::Event::Commands { items: cmds });
                }
            }
        }
        if settings.is_empty() && self.settings.is_empty() {
            return;
        }
        if !older.is_empty() || said.get("configOptions").is_some() {
            self.older = older;
        }
        self.settings = settings;
        self.told_settings(out);
    }

    fn told_settings(&mut self, out: &mut Vec<Out>) {
        let items = self.settings.clone();
        self.window(out, chat::Event::Settings { items });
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
    pub(super) fn is_omp(&self) -> bool {
        if self.opts.omp_rpc || self.who.eq_ignore_ascii_case("omp") || self.who.to_ascii_lowercase().starts_with("omp ") {
            return true;
        }
        self.opts
            .command
            .first()
            .and_then(|c| Path::new(c).file_name())
            .and_then(|s| s.to_str())
            .is_some_and(|b| b.eq_ignore_ascii_case("omp"))
    }

    fn ensure_omp_role_commands(items: &mut Vec<chat::Command>) {
        const OMP_ROLE_COMMANDS: &[(&str, &str, &str)] = &[
            ("modelpreset", "Switch model role preset", "preset"),
            ("smol", "Set smol (fast/cheap) model role", "model"),
            ("slow", "Set slow (deep reasoning) model role", "model"),
            ("role", "Set a model role (default, smol, slow, plan, commit)", "role model"),
        ];
        for &(name, about, hint) in OMP_ROLE_COMMANDS {
            if !items.iter().any(|c| c.name == name) {
                items.push(chat::Command {
                    name: name.to_string(),
                    about: about.to_string(),
                    hint: Some(hint.to_string()),
                });
            }
        }
    }

    /// The commands of its own that the agent says it has (`/compact`, `/review`): a window offers them when a
    /// message begins with `/`. They are said again whenever they change, and told to the window when they do.
    pub(super) fn learn_commands(&mut self, update: &Value, out: &mut Vec<Out>) {
        let mut items = commands_of(update);
        if self.is_omp() && !items.is_empty() {
            Self::ensure_omp_role_commands(&mut items);
        }
        if items == self.commands {
            return;
        }
        self.commands = items.clone();
        self.window(out, chat::Event::Commands { items });
    }

    /// How much of its context the session uses and what it cost so far (`usage_update`): a window shows it by the field. What
    /// is said again as it was is no news, and an agent that never says it has nothing shown.
    pub(super) fn learn_usage(&mut self, update: &Value, out: &mut Vec<Out>) {
        let Some(usage) = Transcript::usage_of(update) else {
            return;
        };
        if self.chat.usage.as_ref() != Some(&usage) {
            self.window(out, usage);
        }
    }

    /// The value of a setting is what the agent says now.
    pub(super) fn set_current(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        let Some(setting) = self.settings.iter_mut().find(|setting| setting.id == id) else {
            return;
        };
        if setting.current == value {
            return;
        }
        setting.current = value.to_string();
        self.told_settings(out);
    }

    /// The user changes a setting: the agent is asked to, and what it will say is what it is; until it says, the
    /// window is told that it is.
    pub(super) fn change(&mut self, id: &str, value: &str, out: &mut Vec<Out>) {
        let Some(setting) = self.settings.iter().find(|setting| setting.id == id) else {
            return;
        };
        if setting.current == value || !setting.choices.iter().any(|choice| choice.value == value) {
            return;
        }
        if id == "omp_preset" && self.is_omp() {
            self.apply_omp_preset(value, out);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let before = setting.current.clone();
        let call = self.next_id();
        let (method, params) = match self.older.iter().find(|(own, _)| own == id) {
            Some((_, "session/set_mode")) => ("session/set_mode", json!({"sessionId": session, "modeId": value})),
            Some((_, "session/set_model")) => ("session/set_model", json!({"sessionId": session, "modelId": value})),
            Some((_, "session/set_config_option:bool")) => {
                ("session/set_config_option", json!({"sessionId": session, "configId": id, "value": value == "true"}))
            }
            _ => ("session/set_config_option", json!({"sessionId": session, "configId": id, "value": value})),
        };
        out.push(Out::Agent(request(call, method, params)));
        self.changes.insert(call, (id.to_string(), before, value.to_string()));
        self.set_current(id, value, out);
    }

    pub(super) fn apply_omp_preset(&mut self, value: &str, out: &mut Vec<Out>) {
        match crate::acp::omp_rpc::OmpModelConfig::apply_preset(value) {
            Ok(Some(preset)) => {
                if let Some(default_model) = preset.default_model().map(str::to_string) {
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
                        self.changes.insert(call, ("model".to_string(), before_model, default_model.clone()));
                    }
                    if let Some(m) = self.settings.iter_mut().find(|s| s.id == "model") {
                        m.current = default_model;
                    }
                }
                if let Some(p) = self.settings.iter_mut().find(|s| s.id == "omp_preset") {
                    p.current = preset.name.clone();
                }
                if !self.settings.is_empty() {
                    self.told_settings(out);
                }
                let note = preset.note_summary();
                self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                self.window(out, chat::Event::Note { text: note, bad: false });
            }
            Ok(None) => {
                let text = format!("Unknown omp model preset: {value}");
                self.line(out, Block::Tool, &format!("{} {}", self.look.red("\u{2717}"), text));
                self.window(out, chat::Event::Note { text, bad: true });
            }
            Err(err) => {
                let text = format!("Could not update omp config.yml: {err}");
                self.line(out, Block::Tool, &format!("{} {}", self.look.red("\u{2717}"), text));
                self.window(out, chat::Event::Note { text, bad: true });
            }
        }
    }

    pub(super) fn apply_omp_role(&mut self, role: &str, model: &str, out: &mut Vec<Out>) {
        match crate::acp::omp_rpc::OmpModelConfig::set_role(role, model) {
            Ok(cfg) => {
                let mut settings_changed = false;
                if role == "default" {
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
                                ("session/set_model", json!({"sessionId": session, "modelId": model}))
                            }
                            _ => (
                                "session/set_config_option",
                                json!({"sessionId": session, "configId": "model", "value": model}),
                            ),
                        };
                        out.push(Out::Agent(request(call, method, params)));
                        self.changes.insert(call, ("model".to_string(), before_model, model.to_string()));
                    }
                    if let Some(m) = self.settings.iter_mut().find(|s| s.id == "model")
                        && m.current != model
                    {
                        m.current = model.to_string();
                        settings_changed = true;
                    }
                }
                if let Some(active) = cfg.active_preset(None)
                    && let Some(p) = self.settings.iter_mut().find(|s| s.id == "omp_preset")
                    && p.current != active
                {
                    p.current = active.to_string();
                    settings_changed = true;
                }
                if settings_changed {
                    self.told_settings(out);
                }
                let note = format!("Model role {role}: {model}");
                self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                self.window(out, chat::Event::Note { text: note, bad: false });
            }
            Err(err) => {
                let text = format!("Could not update omp role {role}: {err}");
                self.line(out, Block::Tool, &format!("{} {}", self.look.red("\u{2717}"), text));
                self.window(out, chat::Event::Note { text, bad: true });
            }
        }
    }

    pub(super) fn try_omp_role_slash(&mut self, line: &str, out: &mut Vec<Out>) -> bool {
        if !self.is_omp() {
            return false;
        }
        let trimmed = line.trim();
        if !trimmed.starts_with('/') {
            return false;
        }
        let (cmd, rest) = match trimmed.find(char::is_whitespace) {
            Some(idx) => (&trimmed[..idx], trimmed[idx..].trim()),
            None => (trimmed, ""),
        };
        match cmd {
            "/modelpreset" => {
                if rest.is_empty() {
                    let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                    let note = if cfg.presets.is_empty() {
                        "No omp modelPresets defined in config.yml.".to_string()
                    } else {
                        let names: Vec<&str> = cfg.presets.iter().map(|p| p.name.as_str()).collect();
                        let roles = crate::acp::omp_rpc::format_roles_map(&cfg.roles);
                        if roles.is_empty() {
                            format!("Available presets: {}", names.join(", "))
                        } else {
                            format!("Available presets: {} (current: {roles})", names.join(", "))
                        }
                    };
                    self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                    self.window(out, chat::Event::Note { text: note, bad: false });
                } else {
                    self.apply_omp_preset(rest, out);
                }
                true
            }
            "/smol" | "/slow" => {
                let role = &cmd[1..];
                if rest.is_empty() {
                    let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                    let current = cfg.roles.get(role).map(String::as_str).unwrap_or("unset");
                    let note = format!("Model role {role}: {current}");
                    self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                    self.window(out, chat::Event::Note { text: note, bad: false });
                } else {
                    self.apply_omp_role(role, rest, out);
                }
                true
            }
            "/role" => {
                if rest.is_empty() {
                    let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                    let roles = crate::acp::omp_rpc::format_roles_map(&cfg.roles);
                    let note = if roles.is_empty() {
                        "No omp modelRoles configured.".to_string()
                    } else {
                        format!("Model roles: {roles}")
                    };
                    self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                    self.window(out, chat::Event::Note { text: note, bad: false });
                } else {
                    let (role, model) = match rest.find(char::is_whitespace) {
                        Some(idx) => (&rest[..idx], rest[idx..].trim()),
                        None => (rest, ""),
                    };
                    if model.is_empty() {
                        let cfg = crate::acp::omp_rpc::OmpModelConfig::load();
                        let current = cfg.roles.get(role).map(String::as_str).unwrap_or("unset");
                        let note = format!("Model role {role}: {current}");
                        self.line(out, Block::Tool, &self.look.dim(&format!("\u{b7} {note}")));
                        self.window(out, chat::Event::Note { text: note, bad: false });
                    } else {
                        self.apply_omp_role(role, model, out);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The agent answered a change: what it says is what the settings are, or it did not, and they are what they were.
    pub(super) fn changed(&mut self, id: &str, before: &str, value: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        match result {
            Ok(result) => {
                if result.get("configOptions").is_some() {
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
                self.set_current(id, before, out);
                let words = format!("could not change {id} to {value}: {}", failure.said());
                let shown = format!("{} {}", self.look.red("\u{2717}"), words);
                self.line(out, Block::Tool, &shown);
                self.window(out, chat::Event::Note { text: words, bad: true });
            }
        }
    }
}
