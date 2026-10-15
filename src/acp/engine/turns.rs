use super::*;

impl Engine {
    // ---- turns

    /// What is done next, when nothing is being done.
    pub(super) fn next(&mut self, out: &mut Vec<Out>) {
        if let Some(prompt) = self.opts.prompt.take() {
            return self.begin_turn(Saying::words(prompt), true, true, out);
        }
        // What waited was told of when it was said.
        if let Some(prompt) = self.queue.pop_front() {
            return self.begin_turn(prompt, true, false, out);
        }
        if self.input_ended && !self.opts.interactive {
            self.leave(0, out);
            return;
        }
        self.enter(Phase::Idle);
        if self.opts.interactive {
            self.draw_prompt(out);
        }
    }

    fn draw_prompt(&mut self, out: &mut Vec<Out>) {
        if self.page.fresh && self.page.last != Block::Nothing {
            // An empty line between what was said and what is to be.
            if self.page.last != Block::Prompt {
                self.put(out, "\n");
            }
        }
        let (shown, column) = self.line.view(self.width.saturating_sub(3));
        let drawn = format!("\r\x1b[K{}{}\r\x1b[{}C", self.look.bold("\u{203a} "), shown, column + 2);
        self.put(out, &drawn);
        self.page.fresh = false;
        self.page.last = Block::Prompt;
    }

    fn key_in_idle(&mut self, key: Key, out: &mut Vec<Out>) {
        match self.line.apply(&key) {
            Edit::Submit(prompt) => {
                // The line stays as it was typed, and what follows is below.
                self.put(out, "\n");
                self.begin_turn(Saying::words(prompt), false, true, out);
            }
            Edit::Changed => self.draw_prompt(out),
            Edit::End => self.leave(0, out),
            Edit::Interrupt | Edit::Same => {}
        }
    }

    /// `echo`: the prompt is written on the screen (it was not typed there).
    /// `announce`: a window is told what was said (it was not, as it was said).
    fn begin_turn(&mut self, prompt: Saying, echo: bool, announce: bool, out: &mut Vec<Out>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let id = self.next_id();
        self.enter(Phase::Turn(id));
        self.turn_began = self.now;
        if announce {
            self.window(out, chat::Event::User { text: prompt.text.clone(), queued: false, files: prompt.files.clone() });
        }
        self.window(out, chat::Event::Started);
        self.cancelling = None;
        self.cancel_said = false;
        self.thought_of = false;
        self.doing = None;
        self.steered.clear();
        self.transcript.began_turn();
        let attached = if prompt.files.is_empty() {
            String::new()
        } else {
            self.look.dim(&format!("  [{}]", file_names(&prompt.files)))
        };
        if echo {
            let shown = format!("{}{}{attached}", self.look.bold("\u{203a} "), prompt.text.replace('\n', " "));
            self.line(out, Block::Prompt, &shown);
        } else {
            self.page.last = Block::Prompt;
            if !attached.is_empty() {
                self.line(out, Block::Prompt, attached.trim_start());
            }
        }
        // The files are kept before the agent is told: what it does with them is what the checkpoint tells apart.
        self.keep_start(out);
        let content = self.prompt_of(&prompt);
        out.push(Out::Agent(request(id, "session/prompt", json!({"sessionId": session, "prompt": content}))));
        let task = if prompt.text.trim().is_empty() { file_names(&prompt.files) } else { prompt.text };
        self.tell(Told { state: Some(AgentState::Working), task: Some(task), ..Told::default() }, out);
    }

    pub(super) fn turn_over(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        // A question that was still asked is asked no more.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            // The agent asked it and may be waiting still: it is answered as when the user gives the question up. The way to
            // sign in is the engine's own question, and there is no request of the agent's to answer.
            if !matches!(pending.what, What::SignIn { .. }) {
                out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            }
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        let took = self.now.saturating_sub(self.turn_began);
        let (reason, good) = match &result {
            Ok(value) => {
                if self.chat.usage.is_none()
                    && (value.get("usage").is_some() || value.get("_meta").and_then(|meta| meta.get("usage")).is_some())
                {
                    self.learn_usage(value, out);
                }
                let reason = text(value, "stopReason").unwrap_or("end_turn").to_string();
                let good = reason == "end_turn";
                (reason, good)
            }
            Err(_) => ("error".to_string(), false),
        };
        let (mark, words, state, said) = match (&result, reason.as_str()) {
            // omp, with nothing signed in, says it in a few lines of its own: what to do about it is the line.
            (Err(failure), _) if dialect::signed_out(failure) => {
                let who = self.opts.command.first().map(|program| base_name(program)).unwrap_or_default();
                let line = format!("{who} is not signed in: start {who} in a pane and use /login, or set the provider's key");
                (self.look.red("\u{2717}"), line.clone(), AgentState::Error, line)
            }
            (Err(failure), _) => (
                self.look.red("\u{2717}"),
                format!("it failed: {}", failure.said()),
                AgentState::Error,
                failure.said(),
            ),
            (_, "end_turn") => {
                let answer = first_line(self.transcript.answer()).unwrap_or_else(|| "Done".to_string());
                let words = result
                    .as_ref()
                    .ok()
                    .and_then(|v| text(v, "words"))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("done")
                    .to_string();
                (self.look.green("\u{2713}"), words, AgentState::Done, answer)
            }
            (_, "cancelled") => (
                self.look.yellow("\u{25a0}"),
                "cancelled".to_string(),
                AgentState::Done,
                "Cancelled".to_string(),
            ),
            (_, "refusal") => (
                self.look.red("\u{2717}"),
                "it refused".to_string(),
                AgentState::Error,
                "It refused".to_string(),
            ),
            (_, "max_tokens") => (
                self.look.yellow("\u{2026}"),
                "stopped: out of tokens".to_string(),
                AgentState::Done,
                "Stopped: out of tokens".to_string(),
            ),
            (_, "max_turn_requests") => (
                self.look.yellow("\u{2026}"),
                "stopped: too many steps".to_string(),
                AgentState::Done,
                "Stopped: too many steps".to_string(),
            ),
            (_, other) => (
                self.look.yellow("\u{b7}"),
                format!("stopped: {other}"),
                AgentState::Done,
                format!("Stopped: {other}"),
            ),
        };
        let how = if good {
            chat::How::Fine
        } else if state == AgentState::Error {
            chat::How::Failed
        } else {
            chat::How::Stopped
        };
        if state == AgentState::Error && crate::accounts::is_rate_limit_error(&said) {
            self.note_rate_limit(&said, out);
        }
        self.window(out, chat::Event::Done { how, words: words.clone(), secs: took.as_secs() });
        // The line under the turn is told right after it, before what a turn that waited begins.
        self.keep_end(out);
        self.begin(out, Block::Footer, true);
        let footer = format!("{mark} {}", self.look.dim(&format!("{words} \u{b7} {}", took_words(took))));
        self.put(out, &format!("{footer}\n"));
        self.tell(Told { state: Some(state), message: Some(said), ..Told::default() }, out);
        self.doing = None;
        self.cancelling = None;
        if self.opts.once {
            self.leave(if good { 0 } else { 1 }, out);
            return;
        }
        self.next(out);
    }

    /// When a turn fails with a rate-limit or quota-exhaustion error, records the exhaustion against the
    /// active account profile, rotates the active profile when `auto_rotate` is enabled, and emits an
    /// actionable note naming the exhausted profile and the next ready profile.
    fn note_rate_limit(&mut self, error_text: &str, out: &mut Vec<Out>) {
        self.note_rate_limit_in(&crate::accounts::accounts_dir(), error_text, out);
    }

    pub(super) fn note_rate_limit_in(&mut self, base: &Path, error_text: &str, out: &mut Vec<Out>) {
        let now = crate::limits::now();
        let note = crate::accounts::product_for_command(&self.opts.command, &self.who)
            .and_then(|product| crate::accounts::on_rate_limit_in(base, product, error_text, now))
            .map(|outcome| outcome.note())
            .unwrap_or_else(|| {
                "Rate limit reached on profile default; next ready profile: none (add one with `cursio account add`)"
                    .to_string()
            });
        // The window shows the rate limit in `turn_error_line` (no second copy of the error as a Note row).
        let shown = self.look.yellow(&format!("  {note}"));
        self.note(out, &shown);
    }

    /// Ctrl-C: stop what is being done. A second time, leave.
    pub(super) fn cancel(&mut self, out: &mut Vec<Out>) {
        self.cancel_turn(true, out);
    }

    /// Stops the active turn. When `drop_waiting` is true (a normal Stop), drops all queued follow-ups;
    /// when false (`Send Now` steer), preserves the queue so `next()` immediately begins the front item.
    pub(super) fn cancel_turn(&mut self, drop_waiting: bool, out: &mut Vec<Out>) {
        // The way to sign in that is asked is no work of the agent's to stop: it is given up.
        if self.asks.front().is_some_and(|pending| matches!(pending.what, What::SignIn { .. })) {
            return self.settle(Picked::Dismissed, out);
        }
        let Phase::Turn(_) = self.phase else {
            return;
        };
        if self.cancelling.is_some() {
            if drop_waiting {
                self.leave(130, out);
            }
            return;
        }
        self.cancelling = Some(self.now);
        // What waited for its turn is not wanted after a Stop: the turn that ends is not followed by the next at once.
        let dropped = if drop_waiting { self.drop_queue(out) } else { 0 };
        // What was asked of the user is answered: with nothing.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        for draw in self.transcript.cancel_all() {
            self.window_draws(&draw, true, out);
        }
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        self.window_works(out, Some("cancelling\u{2026}".to_string()));
        let shown = self.look.dim("\u{25a0} cancelling\u{2026}");
        self.line(out, Block::Tool, &shown);
        if dropped > 0 {
            let words = if dropped == 1 { "1 message that waited was dropped".to_string() } else { format!("{dropped} messages that waited were dropped") };
            let shown = self.look.dim(&format!("  {words}"));
            self.note(out, &shown);
        }
    }

    /// Promotes the queued message at `place` to the front of `self.queue` and either steers the running
    /// `omp --mode rpc` turn directly (`promote_queued_message` / `steer`) or cancels the active turn
    /// without dropping the remaining waiting messages (`Send Now`).
    pub(super) fn steer(&mut self, place: usize, out: &mut Vec<Out>) {
        if place >= self.queue.len() {
            return;
        }
        for i in (1..=place).rev() {
            self.queue.swap(i, i - 1);
            self.window(out, chat::Event::QueueMoved { from: i, to: i - 1 });
        }
        if matches!(self.phase, Phase::Turn(_)) {
            if self.opts.omp_rpc
                && let Some(saying) = self.queue.pop_front()
            {
                if !saying.text.trim().is_empty() {
                    self.steered.push(saying.text.clone());
                    out.push(Out::Agent(notice("omp/promote_queued_message", json!({"message": saying.text}))));
                }
                self.window(out, chat::Event::Started);
                self.window_works(out, self.doing.clone());
                return;
            }
            self.cancel_turn(false, out);
        } else if self.phase == Phase::Idle {
            self.next(out);
        }
    }

    /// Handles a wake event from a child subagent pane (`Waiting` / `Done` / `Error`), surfacing any
    /// child ask on the parent's `asked` entry and emitting a structured note to the parent conversation.
    pub(super) fn on_subagent_wake(&mut self, wake: crate::wire::SubagentWake, out: &mut Vec<Out>) {
        crate::asked::record_subagent_wake(&wake);
        let who = wake.child_name.as_deref().unwrap_or("subagent");
        let (note, bad) = match wake.state {
            AgentState::Waiting => {
                let ask = wake.ask.as_deref().or(wake.message.as_deref()).unwrap_or("Needs input");
                (format!("Subagent pane {} ({who}) needs input: {ask}", wake.child_pane), false)
            }
            AgentState::Done => {
                let msg = wake.message.as_deref().unwrap_or("Done");
                (format!("Subagent pane {} ({who}) finished: {msg}", wake.child_pane), false)
            }
            AgentState::Error => {
                let msg = wake.message.as_deref().unwrap_or("Failed");
                (format!("Subagent pane {} ({who}) failed: {msg}", wake.child_pane), true)
            }
            _ => return,
        };
        let note = cut(note.trim(), 300);
        self.window(out, chat::Event::Note { text: note.clone(), bad });
        let shown = if bad {
            self.look.red(&format!("  {note}"))
        } else if wake.state == AgentState::Waiting {
            self.look.yellow(&format!("  {note}"))
        } else {
            self.look.dim(&format!("  {note}"))
        };
        self.note(out, &shown);
        if wake.state == AgentState::Waiting && self.phase == Phase::Idle {
            self.tell(
                Told {
                    state: Some(AgentState::Waiting),
                    message: Some(note),
                    ..Told::default()
                },
                out,
            );
        }
    }

    // ---- the user

    pub(super) fn key(&mut self, key: Key, out: &mut Vec<Out>) {
        // What a window says is not a key: it does not wait for the list to be
        // looked at, and is not taken for an answer by being there.
        if let Key::Chat(json) = &key {
            return self.window_says(json, out);
        }
        if !self.asks.is_empty() {
            return self.key_in_ask(key, out);
        }
        match self.phase {
            Phase::Idle => self.key_in_idle(key, out),
            Phase::Turn(_) => {
                if key == Key::Ctrl('c') {
                    self.cancel(out);
                }
            }
            Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login => {
                if matches!(key, Key::Ctrl('c') | Key::Ctrl('d')) {
                    // The keys let go of a program that stays to show why a session could not be gone back to (see `fatal`).
                    self.stays = false;
                    self.leave(130, out);
                }
            }
        }
    }

    pub(super) fn said(&mut self, line: String, files: Vec<String>, out: &mut Vec<Out>) {
        if line.trim().is_empty() && files.is_empty() {
            return;
        }
        // A window is told of it as it is said: what has to wait is shown waiting.
        let waits = self.phase != Phase::Idle;
        self.window(out, chat::Event::User { text: line.clone(), queued: waits, files: files.clone() });
        let message = Saying { text: line, files };
        if !waits {
            self.begin_turn(message, true, false, out);
        } else {
            if self.opts.omp_rpc && matches!(self.phase, Phase::Turn(_)) && !message.text.trim().is_empty() {
                out.push(Out::Agent(notice("omp/follow_up", json!({"message": message.text}))));
            }
            self.queue.push_back(message);
        }
    }

    /// What goes to the agent of what the user said: the words, and each file as the agent can take it. A picture
    /// goes in itself where the agent takes pictures; any other file, and a picture that is too large, goes as a
    /// link to it, which every agent takes, and the agent opens as it opens any file.
    fn prompt_of(&self, message: &Saying) -> Value {
        let mut blocks = Vec::new();
        if !message.text.trim().is_empty() {
            blocks.push(json!({"type": "text", "text": message.text}));
        }
        for path in &message.files {
            blocks.extend(self.file_block(path));
        }
        if blocks.is_empty() {
            blocks.push(json!({"type": "text", "text": message.text}));
        }
        Value::Array(blocks)
    }

    fn file_block(&self, path: &str) -> Option<Value> {
        let file = Path::new(path);
        let name = file.file_name()?.to_string_lossy().into_owned();
        let size = std::fs::metadata(file).ok().filter(|meta| meta.is_file())?.len();
        let mime = mime_of(&name);
        if let Some(mime) = mime.filter(|mime| mime.starts_with("image/") && self.can_image && size <= MOST_IMAGE)
            && let Ok(bytes) = std::fs::read(file)
        {
            return Some(json!({"type": "image", "data": crate::mcp::base64(&bytes), "mimeType": mime}));
        }
        let mut link = json!({"type": "resource_link", "uri": file_uri(file), "name": name, "size": size});
        if let Some(mime) = mime {
            link["mimeType"] = json!(mime);
        }
        Some(link)
    }

    // ---- time

    pub(super) fn tick(&mut self, out: &mut Vec<Out>) {
        if let Some(at) = self.retry_at
            && self.now >= at
        {
            self.retry_at = None;
            self.new_session(out);
        }
        // Nothing is written while the terminal is somebody else's: not even what a window does not show.
        if self.chat.on && self.phase != Phase::Login && self.now.saturating_sub(self.chat.beat) >= BEAT {
            self.chat.beat = self.now;
            // Not kept: it is not of the conversation.
            out.push(Out::Chat(chat::Event::Beat));
        }
        match self.phase {
            Phase::Init(_) if self.now.saturating_sub(self.since) > START_WITHIN => {
                // What it printed first says why better than a question does: that it died on a stack trace, say.
                let words = match self.first_printed.first() {
                    Some(first) => format!("the agent did not answer `initialize`; the first it printed was: {}", cut(first.trim(), 200)),
                    None => "the agent did not answer `initialize`: does it speak the Agent Client Protocol?".to_string(),
                };
                self.fatal(words, out);
            }
            // Nobody is waited for, and the agent is silent: not a person who is choosing a way to sign in, and not an agent that
            // goes on saying things (loading a session tells all of it). The agent's own sign-in (`Phase::Auth`) is waited for
            // by a rule of its own: it may be one that is gone through in a browser.
            Phase::Session(_) if self.asks.is_empty() && self.now.saturating_sub(self.since) > SESSION_WITHIN => {
                self.fatal(
                    format!("the agent said nothing for {} seconds after it was asked for a session", SESSION_WITHIN.as_secs()),
                    out,
                );
            }
            // For as long as there are signs of life of it (see `Engine::on`), and not while the person is asked which way.
            Phase::Auth(_) if self.asks.is_empty() && self.now.saturating_sub(self.since) > SIGN_IN_WITHIN => self.sign_in_lapsed(out),
            Phase::Turn(_) => {
                if let Some(since) = self.cancelling
                    && !self.cancel_said && self.now.saturating_sub(since) > CANCEL_TAKES {
                        self.cancel_said = true;
                        let shown = self.look.dim("  it is not stopping: Ctrl-C again leaves");
                        self.note(out, &shown);
                    }
                if self.opts.interactive && self.asks.is_empty() && self.page.fresh {
                    let frame = SPIN[(self.now.as_millis() / 120) as usize % SPIN.len()];
                    let doing = self
                        .doing
                        .as_deref()
                        .map(|doing| cut(doing, self.room().saturating_sub(16)))
                        .unwrap_or_else(|| "working".to_string());
                    let secs = took_words(self.now.saturating_sub(self.turn_began));
                    let shown = self.look.dim(&format!("{frame} {doing} \u{b7} {secs}"));
                    out.push(Out::Screen(format!("\r\x1b[K{shown}")));
                    self.spinner = true;
                }
            }
            _ => {}
        }
    }

    pub(super) fn gone(&mut self, code: Option<i32>, out: &mut Vec<Out>) {
        let words = match code {
            Some(code) => format!("the agent ended (exit code {code})"),
            None => "the agent ended".to_string(),
        };
        let words = self.with_first_printed(words);
        self.fatal(words, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;

    #[test]
    fn turn_rate_limit_error_emits_actionable_note_and_rotates_when_enabled() {
        let base = std::env::temp_dir().join(format!("cursio-turns-rl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let now = crate::limits::now();
        crate::accounts::add_in(&base, Product::Claude, "alpha", now).unwrap();
        crate::accounts::add_in(&base, Product::Claude, "beta", now).unwrap();

        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);

        let mut out = Vec::new();
        engine.note_rate_limit_in(&base, "Error: rate_limit_error: 5-hour limit reached", &mut out);
        assert!(out.iter().any(|item| matches!(
            item,
            Out::Screen(text)
                if text.contains("Rate limit reached on profile alpha; next ready profile: beta")
        )));
        assert!(!out.iter().any(|item| matches!(item, Out::Chat(chat::Event::Note { .. }))));
        assert_eq!(
            crate::accounts::active_profile_in(&base, Product::Claude, now).unwrap().profile,
            "alpha"
        );

        // Enable auto-rotate and verify active profile switches to beta on rate-limit error.
        crate::accounts::set_status_in(&base, Product::Claude, "alpha", crate::accounts::QuotaStatus::Ok, now).unwrap();
        crate::accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
        out.clear();
        engine.note_rate_limit_in(&base, "HTTP 429: exceeded your current quota", &mut out);
        assert!(out.iter().any(|item| matches!(
            item,
            Out::Screen(text)
                if text.contains("Rate limit reached on profile alpha; next ready profile: beta")
        )));
        assert!(!out.iter().any(|item| matches!(item, Out::Chat(chat::Event::Note { .. }))));
        assert_eq!(
            crate::accounts::active_profile_in(&base, Product::Claude, now).unwrap().profile,
            "beta"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn steer_promotes_queued_message_and_cancels_turn_without_dropping_remaining_queue() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-steer".into());
        engine.enter(Phase::Turn(1));
        engine.queue.push_back(Saying { text: "first".into(), files: Vec::new() });
        engine.queue.push_back(Saying { text: "second".into(), files: Vec::new() });
        engine.queue.push_back(Saying { text: "third".into(), files: Vec::new() });

        let mut out = Vec::new();
        engine.steer(1, &mut out);
        // "second" is promoted to the front of the queue, and "first" and "third" are preserved.
        let texts: Vec<&str> = engine.queue.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["second", "first", "third"]);
        assert!(engine.cancelling.is_some(), "active turn should be cancelling");
        assert!(!out.iter().any(|o| matches!(o, Out::Chat(chat::Event::Unqueued { .. }))), "must not drop queued items");
    }

    #[test]
    fn subagent_wake_surfaces_ask_and_emits_note_and_status() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-sub".into());
        engine.enter(Phase::Idle);

        let mut out = Vec::new();
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                parent_pane: 901,
                child_pane: 902,
                child_name: Some("worker-a".into()),
                state: AgentState::Waiting,
                message: Some("Needs approval".into()),
                ask: Some("Allow bash tool?".into()),
            },
            &mut out,
        );
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Chat(chat::Event::Note { text, bad: false })
                if text == "Subagent pane 902 (worker-a) needs input: Allow bash tool?"
        )));
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Told(Told { state: Some(AgentState::Waiting), .. })
        )));
        assert_eq!(
            crate::asked::subagent_ask_for(901).as_deref(),
            Some("pane 902 (worker-a): Allow bash tool?")
        );
        crate::asked::clear_subagent_asks_for(901);
    }
}
