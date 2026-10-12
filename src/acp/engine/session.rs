use super::*;

impl Engine {
    // ---- getting started

    /// What this can do for an agent: little, besides asking the user.
    fn capabilities(&self) -> Value {
        let mut capabilities = json!({
            "fs": {"readTextFile": false, "writeTextFile": false},
            "terminal": false,
        });
        if self.opts.interactive {
            // The agent may ask the user for words, and for choices.
            capabilities["elicitation"] = json!({"form": {}});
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
        let id = self.next_id();
        self.enter(Phase::Init(id));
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
        let program = self.opts.command.first().cloned().unwrap_or_default();
        let note = self.look.dim(&format!("starting {}\u{2026}", base_name(&program)));
        self.note(out, &note);
    }

    pub(super) fn fatal(&mut self, words: String, out: &mut Vec<Out>) {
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
        self.can_image = can.get("promptCapabilities").and_then(|prompts| prompts.get("image")).and_then(Value::as_bool).unwrap_or(false);
        self.methods = result
            .get("authMethods")
            .and_then(Value::as_array)
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(|method| {
                        let id = text(method, "id")?;
                        Some((id.to_string(), text(method, "name").unwrap_or(id).to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        match self.opts.auth.clone() {
            Some(method) => self.sign_in(&method, out),
            None => self.new_session(out),
        }
    }

    /// Signs in to the agent by one of the ways it offers. What comes of it is waited for as long as it takes: a way
    /// may be one that is gone through in a browser.
    fn sign_in(&mut self, method: &str, out: &mut Vec<Out>) {
        let id = self.next_id();
        self.enter(Phase::Auth(id));
        out.push(Out::Agent(request(id, "authenticate", json!({"methodId": method}))));
    }

    /// An agent that wants signing in, and a person who is there: the ways it offers are asked, as a question of the
    /// agent's would be, and what the agent said of why it wants it goes with it. (Where nobody is there, it is said
    /// how to sign in, and that is the end.)
    pub(super) fn ask_to_sign_in(&mut self, why: &str, words: String, out: &mut Vec<Out>) {
        let question = format!("Sign in to {}?", self.who);
        let methods = self.methods.clone();
        let names = methods.iter().map(|(_, name)| name.clone()).collect();
        let mut ask = standing_in("sign-in", &question);
        ask.details = vec![Detail::Output(why.to_string())];
        let chat_id = self.next_ask();
        self.asks.push_back(Pending {
            id: Value::Null,
            ask,
            choice: Choice::new(question, names),
            what: What::SignIn { methods, words },
            chat_id,
            window: None,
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
                let (method, name) = methods[at].clone();
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(name.clone()), ok: true });
                let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&format!("signing in: {name}")));
                self.line(out, Block::Tool, &shown);
                self.tell(
                    Told { state: Some(AgentState::Working), activity: Some("Signing in\u{2026}".to_string()), ..Told::default() },
                    out,
                );
                self.sign_in(&method, out);
            }
            _ => {
                self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
                self.fatal(words, out);
            }
        }
    }

    pub(super) fn new_session(&mut self, out: &mut Vec<Out>) {
        let id = self.next_id();
        let cwd = self.opts.cwd.to_string_lossy().into_owned();
        let Some(earlier) = self.opts.resume.clone() else {
            self.enter(Phase::Session(id));
            out.push(Out::Agent(request(id, "session/new", json!({"cwd": cwd, "mcpServers": []}))));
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
        out.push(Out::Agent(request(id, method, json!({"sessionId": earlier, "cwd": cwd, "mcpServers": []}))));
    }

    pub(super) fn session_ready(&mut self, result: Value, out: &mut Vec<Out>) {
        // A session that was gone back to is not told of again: it is the one that was asked for.
        let Some(session) = text(&result, "sessionId").map(str::to_string).or_else(|| self.opts.resume.clone()) else {
            self.fatal("the agent began no session".to_string(), out);
            return;
        };
        // The last of what the user said that was told again is whole now.
        for draw in self.transcript.whole_asked() {
            self.show(draw, out);
        }
        self.replaying = false;
        self.session = Some(session);
        self.learn_settings(&result, out);
        let folder = tidy_home(&self.opts.cwd);
        let known = self.session.clone();
        self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: folder.clone(), ready: true, session: known });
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
        self.enter(Phase::Idle);
        self.next(out);
    }

    pub(super) fn session_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
        // A session that another program holds is let go of in a moment when that program is on its way out: it was in
        // this pane a moment ago (the agent was switched to its other form), or it is being quit. It is asked for
        // again a few times before it is said that there is none.
        if self.opts.resume.is_some() && held_by_another(&failure) && self.retries < HELD_RETRIES {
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
        let mut words = format!("no session: {}", failure.said());
        let wants_signing_in = failure.code == AUTH_REQUIRED || failure.message.to_lowercase().contains("auth");
        if wants_signing_in {
            if self.methods.is_empty() {
                words.push_str(" (it wants you signed in, and names no way to)");
            } else {
                let ways: Vec<String> = self
                    .methods
                    .iter()
                    .map(|(id, name)| if id == name { id.clone() } else { format!("{id} ({name})") })
                    .collect();
                words.push_str(&format!("; sign in with --auth: {}", ways.join(", ")));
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
        if settings.is_empty() {
            if let Some(modes) = said.get("modes") {
                let choices = modes
                    .get("availableModes")
                    .and_then(Value::as_array)
                    .map(|modes| modes.iter().filter_map(|mode| choose_of(mode, "id", "name")).collect::<Vec<_>>())
                    .unwrap_or_default();
                if let (Some(current), false) = (text(modes, "currentModeId"), choices.is_empty()) {
                    settings.push(chat::Setting {
                        id: "mode".into(),
                        name: "Mode".into(),
                        category: "mode".into(),
                        current: current.to_string(),
                        choices,
                    });
                    older.push(("mode".to_string(), "session/set_mode"));
                }
            }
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
                    });
                    older.push(("model".to_string(), "session/set_model"));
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

    /// The commands of its own that the agent says it has (`/compact`, `/review`): a window offers them when a
    /// message begins with `/`. They are said again whenever they change, and told to the window when they do.
    pub(super) fn learn_commands(&mut self, update: &Value, out: &mut Vec<Out>) {
        let items = commands_of(update);
        if items == self.commands {
            return;
        }
        self.commands = items.clone();
        self.window(out, chat::Event::Commands { items });
    }

    /// How much of its context the session uses and what it cost so far (`usage_update`): a window shows it by the field. What
    /// is said again as it was is no news, and an agent that never says it has nothing shown.
    pub(super) fn learn_usage(&mut self, update: &Value, out: &mut Vec<Out>) {
        let Some(usage) = usage_of(update) else {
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
        let Some(session) = self.session.clone() else {
            return;
        };
        let before = setting.current.clone();
        let call = self.next_id();
        let (method, params) = match self.older.iter().find(|(own, _)| own == id) {
            Some((_, "session/set_mode")) => ("session/set_mode", json!({"sessionId": session, "modeId": value})),
            Some((_, method)) => (*method, json!({"sessionId": session, "modelId": value})),
            None => ("session/set_config_option", json!({"sessionId": session, "configId": id, "value": value})),
        };
        out.push(Out::Agent(request(call, method, params)));
        self.changes.insert(call, (id.to_string(), before, value.to_string()));
        self.set_current(id, value, out);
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
