use super::*;

// A local shortcut is possible only when the complete utterance spells out
// each target. Anything needing interpretation stays with the Thread. Never
// execute a prefix or use a label inferred by the realtime model.
#[derive(Debug, PartialEq)]
pub(super) enum Feedback { Status, Names }

#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    labels: Vec<String>,
    ru: bool,
    feedback: Feedback,
}

pub(super) fn plan(line: &str, parse: fn(&str) -> Option<String>) -> Option<Plan> {
    if line.contains(char::is_control) { return None }
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let line = line.trim_end_matches(['.', '!']);
    let ru = line.starts_with("нажми ") || line.starts_with("сначала нажми ");
    let (lead, first, button, separators) = if ru {
        ("нажми ", "сначала ", "кнопку ", [" и затем ", " и потом ", " затем ", " потом "])
    } else {
        ("press ", "first ", "button ", [" and then ", " then ", " and next ", " next "])
    };
    let body = line.strip_prefix(first).unwrap_or(line).strip_prefix(lead)?;
    let (mut rest, feedback) = confirmation(body.strip_prefix(first).unwrap_or(body), ru);
    let mut labels = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut explicit = true;
    loop {
        // Split in spoken order. Trying each conjunction in turn can join
        // earlier steps into a title, especially with mixed conjunctions.
        let boundary = separators.iter().filter_map(|s| rest.find(s).map(|pos| (pos, s.len()))).min();
        let raw = match boundary {
            Some((pos, _)) => rest[..pos].strip_suffix(',').unwrap_or(&rest[..pos]),
            None => rest,
        };
        let raw = if labels.is_empty() { raw } else { raw.strip_prefix(lead).unwrap_or(raw) };
        explicit &= raw.starts_with(button) || (!ru && raw.starts_with("the button "));
        let raw = if ru { raw } else { raw.strip_prefix("the button ").unwrap_or(raw) };
        let raw = raw.strip_prefix(button).unwrap_or(raw);
        let title = raw.strip_prefix('«').and_then(|t| t.strip_suffix('»'))
            .or_else(|| raw.strip_prefix('"').and_then(|t| t.strip_suffix('"')))
            .or_else(|| raw.strip_prefix('“').and_then(|t| t.strip_suffix('”'))).unwrap_or(raw);
        if matches!(title.split_whitespace().next()?, "не" | "нет" | "ни" | "никогда" | "not" | "no" | "never" | "don't" |
            "don’t" | "dont" | "skip" | "cancel" | "отмена" | "нажми" | "press") { return None }
        let name = parse(&format!("{lead}{button}{title}"))?;
        if !seen.insert(key(&name)) { return None }
        labels.push(name);
        let Some((pos, len)) = boundary else { break };
        rest = &rest[pos + len..];
    }
    // Longer lists must explicitly name the control on every step. Leave
    // conversational continuations and omitted objects to the agent.
    if labels.len() > 2 && !explicit { return None }
    (labels.len() > 1).then_some(Plan { labels, ru, feedback })
}

// A request to hear the outcome is already fulfilled by Next::finish.
// Strip only a complete trailing clause, never a condition or another task.
fn confirmation(text: &str, ru: bool) -> (&str, Feedback) {
    // A readback is a verb, an optional object and a completion marker.
    // Keep the grammar closed: an unparsed condition belongs to the executor.
    let endings: &[&str] = if ru { &["когда закончишь", "когда будет готово", "после завершения"] }
        else { &["when done", "when you finish", "when you're done", "when you’re done", "afterwards"] };
    for end in endings {
        let Some(head) = text.strip_suffix(end).and_then(|s| s.strip_suffix(' ')) else { continue };
        let head = head.strip_suffix(',').unwrap_or(head);
        for (pos, _) in head.rmatch_indices(' ') {
            let clause = &head[pos + 1..];
            let (verb, object) = clause.split_once(' ').unwrap_or((clause, ""));
            let feedback = match (ru, verb, object) {
                (true, "скажи" | "сообщи", "" | "мне" | "вслух") |
                (false, "tell", "me") | (false, "let", "me know") => Feedback::Status,
                (true, "скажи" | "назови" | "озвучь", "их" | "обе кнопки" | "их названия" | "названия" |
                    "их вслух" | "названия вслух" | "их названия вслух") |
                (false, "read" | "name" | "say", "both buttons" | "their names" | "them aloud" | "their names aloud") => Feedback::Names,
                _ => continue,
            };
            let name = &head[..pos];
            let name = name.strip_suffix(if ru { " и" } else { " and" }).unwrap_or(name);
            return (name.strip_suffix([',', '.', ';']).unwrap_or(name), feedback)
        }
    }
    (text, Feedback::Status)
}

fn key(name: &str) -> String { name.to_lowercase().replace('ё', "е") }

pub(super) struct Next {
    at: Instant,
    plan: Plan,
    completed: usize,
}

impl Next {
    pub(super) fn ready(&self) -> bool { self.at.elapsed() >= Duration::from_millis(350) }

    // One operation per trip through the event loop. Every invocation of
    // apply must re-resolve the current control and revalidate the lease.
    pub(super) fn advance(slot: &mut Option<Self>, press: &mut Option<WindowPress>, stop: &AtomicBool) -> Option<String> {
        let mut step = slot.take()?;
        if stop.load(Ordering::Acquire) { return None }
        let name = &step.plan.labels[step.completed];
        let result = if step.at.elapsed() < SECOND * 2 {
            let action = press.as_mut()?;
            action.used.push(key(name));
            if stop.load(Ordering::Acquire) { return None }
            (action.apply)(name, stop)
        } else { Ok(Some(false)) };
        if stop.load(Ordering::Acquire) { return None }
        let ru = step.plan.ru;
        let total = step.plan.labels.len();
        if result != Ok(Some(true)) {
            *press = None;
            let count = step.completed;
            let Ok(result) = result else {
                return Some(crate::screen::attended_host::station::covered_reply(count, ru));
            };
            return Some(match (result, ru) {
                (Some(_), true) => format!("Нажато кнопок: {count} из {total}. Дальше остановился."),
                (Some(_), false) => format!("Stopped after {count} of {total} presses."),
                (None, true) => format!("Подтверждено нажатий: {count}. Следующее проверить не удалось."),
                (None, false) => format!("Confirmed {count} presses. Could not verify the next one."),
            })
        }
        step.completed += 1;
        if step.completed < total {
            step.at = Instant::now();
            *slot = Some(step);
            return None
        }
        // This path goes to appendSpeech. Even a readback request cannot
        // send private control labels to the remote voice.
        Some(match (ru, total) {
            (true, 2) => "Обе кнопки нажаты.".into(),
            (false, 2) => "Both buttons pressed.".into(),
            (true, _) => format!("Готово. Нажато кнопок: {total}."),
            (false, _) => format!("Pressed all {total} buttons."),
        })
    }
}

pub(super) fn begin(line: &str, press: &mut Option<WindowPress>, stop: &AtomicBool, next: &mut Option<Next>) -> Option<Option<&'static str>> {
    let action = press.as_mut()?;
    let plan = plan(line, action.parse)?;
    if next.is_some() || stop.load(Ordering::Acquire) || plan.labels.iter().any(|label| action.used.contains(&key(label))) {
        return Some(None)
    }
    // Reserve only attempted targets. A barge-in drops Next and a fresh
    // explicit order can still name a control we never reached.
    action.used.push(key(&plan.labels[0]));
    if stop.load(Ordering::Acquire) { return Some(None) }
    let result = (action.apply)(&plan.labels[0], stop);
    if stop.load(Ordering::Acquire) { return Some(None) }
    if result == Ok(Some(true)) {
        *next = Some(Next { at: Instant::now(), plan, completed: 1 });
        return Some(None)
    }
    *press = None;
    let Ok(result) = result else { return Some(Some(crate::screen::attended_host::station::covered_words(plan.ru))) };
    Some(Some(match (result,plan.ru) {
        (Some(false),true) => "Первую кнопку нажать не удалось.",
        (Some(false),false) => "Could not press the first button.",
        (_,true) => "Не удалось проверить первое нажатие.",
        (_,false) => "Could not verify the first press.",
    }))
}

// Transfer the grant itself, including its spent titles, for just one
// step. Only the ingestion loop can authorize a subsequent step.
struct Work {
    generation: u64,
    cancelled: Arc<AtomicBool>,
    press: Option<WindowPress>,
    next: Option<Next>,
    order: Option<(String, bool)>,
    dispatch: assignment::Dispatch,
    speech: Option<String>,
}

pub(super) struct Actions {
    fence: Arc<assignment::Fence>,
    send: mpsc::SyncSender<Work>,
    done: Receiver<Work>,
    pub(super) busy: bool,
    pub(super) restore: bool,
}

impl Actions {
    pub(super) fn new(fence: Arc<assignment::Fence>, thread: &str) -> Result<Self> {
        let (send, jobs) = mpsc::sync_channel::<Work>(1);
        let (answers, done) = mpsc::sync_channel(1);
        let owner = thread.to_owned();
        let guard = fence.clone();
        std::thread::Builder::new().name("Voice window action".into()).spawn(move || {
            for mut job in jobs {
                if guard.generation() == job.generation && !job.cancelled.load(Ordering::Acquire) {
                    job.speech = if let Some((text, handoff)) = job.order.take() {
                        job.dispatch.armed = Some(job.cancelled.clone());
                        route_order(&text, &owner, &mut job.press, &job.cancelled, &mut job.next, &mut job.dispatch, handoff)
                            .map(str::to_owned)
                    } else {
                        Next::advance(&mut job.next, &mut job.press, &job.cancelled)
                    };
                }
                if answers.send(job).is_err() { break }
            }
        }).map_err(|_| "Voice window worker")?;
        Ok(Self { fence, send, done, busy: false, restore: false })
    }

    pub(super) fn submit(&mut self, generation: u64, order: Option<(String, bool)>, press: &mut Option<WindowPress>,
        next: &mut Option<Next>, dispatch: &mut assignment::Dispatch) -> Result<()> {
        if self.busy || press.is_none() { return Ok(()) }
        let Some(cancelled) = self.fence.register(generation) else { return Ok(()) };
        let job = Work { generation, cancelled, order, press: press.take(), next: next.take(),
            dispatch: std::mem::take(dispatch), speech: None };
        self.send.try_send(job).map_err(|_| "Voice window worker")?;
        self.busy = true;
        self.restore = true;
        Ok(())
    }

    pub(super) fn poll(&mut self, press: &mut Option<WindowPress>, next: &mut Option<Next>,
        dispatch: &mut assignment::Dispatch) -> Result<Option<String>> {
        if !self.busy { return Ok(None) }
        let job = match self.done.try_recv() {
            Ok(job) => job,
            Err(mpsc::TryRecvError::Empty) => return Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => return Err("Voice window worker"),
        };
        self.busy = false;
        if !std::mem::take(&mut self.restore) { return Ok(None) }
        // Even a cancelled attempt may have clicked. Preserve the spent
        // target, but never its continuation, receipt or success speech.
        *press = job.press;
        if self.fence.generation() != job.generation || job.cancelled.load(Ordering::Acquire) { return Ok(None) }
        *next = job.next;
        *dispatch = job.dispatch;
        Ok(job.speech)
    }
}

impl Drop for Actions {
    fn drop(&mut self) { self.fence.invalidate(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn action() -> Option<WindowPress> {
        Some(WindowPress { used: vec![], task: None,
            parse: |s| s.strip_prefix("нажми кнопку ").filter(|s| matches!(*s,"лимон"|"яблоко")).map(String::from),
            apply: Box::new(|_,_| Ok(Some(true))) })
    }

    #[test]
    fn interruption_keeps_attempted_targets_spent_and_unreached_targets_available() {
        let stop = AtomicBool::new(false);
        let (sent, applied) = mpsc::channel();
        let mut press = Some(WindowPress {
            used: vec![], task: None,
            parse: |s| s.strip_prefix("press button ").map(str::to_owned),
            apply: Box::new(move |name, _| { sent.send(name.to_owned()).unwrap(); Ok(Some(true)) }),
        });
        let mut next = None;
        let line = "Press button Delta then button Maple";
        assert_eq!(begin(line, &mut press, &stop, &mut next), Some(None));
        assert!(next.is_some());
        let mut waiting = true;
        dialogue::Dialogue::default().silence(&mut Interrupt::default(), &mut assignment::Dispatch::default(),
            &mut next, &mut waiting);
        assert!(!waiting);
        assert!(next.is_none());
        assert_eq!(begin(line, &mut press, &stop, &mut next), Some(None));
        assert!(next.is_none());
        let retry = "Press button Maple then button Orchid";
        assert_eq!(begin(retry, &mut press, &stop, &mut next), Some(None));
        assert!(Next::advance(&mut next, &mut press, &stop).is_some());
        assert_eq!(begin(retry, &mut press, &stop, &mut next), Some(None));
        assert_eq!(applied.try_iter().collect::<Vec<_>>(), ["delta", "maple", "orchid"]);
        assert!(next.is_none());
    }

    #[cfg(feature = "gui")]
    #[test]
    fn spoken_sequence_with_a_request_to_hear_the_outcome_stays_in_the_window() {
        let (send, received) = mpsc::sync_channel(1);
        let (record, clicks) = mpsc::channel();
        let parse = crate::press_order::exact_order;
        let mut press = Some(WindowPress { used: vec![], task: Some(send), parse,
            apply: Box::new(move |name, _| { record.send(name.to_owned()).unwrap(); Ok(Some(true)) }) });
        let mut dispatch = assignment::Dispatch::default();
        let mut next = None;
        let stop = AtomicBool::new(false);
        let line = "Нажми сначала кнопку «лимон», затем кнопку «яблоко», скажи вслух, когда закончишь";
        assert_eq!(route_order(line, "thread", &mut press, &stop, &mut next, &mut dispatch, true), None);
        assert!(!dispatch.busy() && received.try_recv().is_err());
        assert_eq!(clicks.try_recv().unwrap(), "лимон");
        assert!(clicks.try_recv().is_err());
        assert_eq!(Next::advance(&mut next, &mut press, &stop).as_deref(), Some("Обе кнопки нажаты."));
        assert_eq!(clicks.try_recv().unwrap(), "яблоко");
        assert!(clicks.try_recv().is_err());
        // A live transcript used this boundary and needlessly sent both presses to the Thread.
        assert_eq!(plan("Нажми сначала кнопку «лимон», затем кнопку «яблоко»; скажи вслух, когда закончишь.", parse),
            Some(Plan { labels: vec!["лимон".into(), "яблоко".into()], ru: true, feedback: Feedback::Status }));
        assert_eq!(plan("Press button Apply then button Close; let me know when done.", parse),
            Some(Plan { labels: vec!["apply".into(), "close".into()], ru: false, feedback: Feedback::Status }));
        assert!(plan("Press button Apply then button Close; send it and tell me when done.", parse).is_none());
        assert!(plan("Нажми кнопку Да, затем кнопку Нет; скажи вслух, если получилось.", parse).is_none());
        assert_eq!(plan("First press the button Save, then press the button Close and tell me when done.", parse),
            Some(Plan { labels: vec!["save".into(), "close".into()], ru: false, feedback: Feedback::Status }));
        for bad in ["Сначала нажми кнопку Да, затем не нажимай Нет, скажи когда закончишь",
            "Нажми сначала кнопку ОК, потом кнопку Выход, скажи когда закончишь и удали всё",
            "Press the button OK then never press Delete and tell me when done",
            "Press the button OK then Close if possible and tell me when done"] {
            assert!(plan(bad, parse).is_none(), "{bad}");
        }
    }

    #[cfg(feature = "gui")]
    #[test]
    fn a_verified_sequence_never_uploads_window_labels() {
        let line = "Нажми сначала кнопку Лимон, затем кнопку Яблоко; скажи их вслух, когда закончишь.";
        let parse = crate::press_order::exact_order;
        let stop = AtomicBool::new(false);
        for accepted in [true, false] {
            let (send, received) = mpsc::sync_channel(1);
            let (record, clicks) = mpsc::channel();
            let mut press = Some(WindowPress { used: vec![], task: Some(send), parse,
                apply: Box::new(move |name, _| { record.send(name.to_owned()).unwrap(); Ok(Some(name == "лимон" || accepted)) }) });
            let mut dispatch = assignment::Dispatch::default();
            let mut next = None;
            assert!(route_order(line, "thread", &mut press, &stop, &mut next, &mut dispatch, true).is_none());
            assert!(!dispatch.busy() && received.try_recv().is_err());
            assert_eq!(clicks.try_recv().unwrap(), "лимон");
            let result = Next::advance(&mut next, &mut press, &stop).unwrap();
            assert_eq!(clicks.try_recv().unwrap(), "яблоко");
            // Remote speech is limited to fixed verification statuses.
            assert!(!result.contains("лимон") && !result.contains("яблоко"));
            assert_eq!(press.is_some(), accepted);
        }
        assert_eq!(plan("Press button One then button Two; read them aloud when done.", parse).unwrap().feedback, Feedback::Names);
        for bad in ["Нажми кнопку Да, затем кнопку Нет; скажи их вслух, если получилось.",
                    "Нажми кнопку Да, затем кнопку Нет; не скажи их вслух, когда закончишь.",
                    "Press button One then button Two; press Delete and read them aloud when done."] {
            assert!(plan(bad, parse).is_none());
        }
    }

    #[test]
    fn both_names_before_first_and_new_consent_check_between_steps() {
        let stop = AtomicBool::new(false);
        let mut press = action();
        let mut next = None;
        for bad in ["Нажми Лимон, затем не нажимай Яблоко", "Нажми Лимон, затем Лимон", "Не нажми Лимон, потом Яблоко"] {
            assert!(begin(bad,&mut press,&stop,&mut next).is_none());
        }
        let line = "Нажми кнопку «Лимон», затем нажми кнопку «Яблоко».";
        assert_eq!(begin(line,&mut press,&stop,&mut next),Some(None));
        stop.store(true,Ordering::Release);
        assert!(Next::advance(&mut next, &mut press, &stop).is_none());
        stop.store(false,Ordering::Release);
        assert_eq!(begin(line,&mut press,&stop,&mut next),Some(None));
        assert!(next.is_none());
        let mut press = action();
        press.as_mut().unwrap().apply = Box::new(|_,_| Ok(None));
        assert!(begin(line,&mut press,&stop,&mut next).unwrap().is_some());
        assert!(press.is_none() && next.is_none());
    }

    #[cfg(feature = "gui")]
    #[test]
    fn only_complete_explicit_orders_can_advance_one_step_per_check() {
        let stop = AtomicBool::new(false);
        for count in 2..=8 {
            let titles: Vec<_> = (0..count).map(|i| format!("channel {}", i * 7 + count)).collect();
            let order = titles.iter().map(|name| format!("press button {name}")).collect::<Vec<_>>().join(" then ");
            for boundary in 1..=count {
                let (sent, seen) = mpsc::channel();
                let mut press = Some(WindowPress { used: vec![], task: None, parse: crate::press_order::exact_order,
                    apply: Box::new(move |name, _| { sent.send(name.to_owned()).unwrap(); Ok(Some(true)) }) });
                let mut next = None;
                for extra in [" then button", " then never press button Discard", " then button Stop if safe"] {
                    assert!(begin(&format!("{order}{extra}"), &mut press, &stop, &mut next).is_none());
                    assert!(next.is_none() && seen.try_recv().is_err());
                }
                assert_eq!(begin(&order, &mut press, &stop, &mut next), Some(None));
                assert_eq!(seen.try_recv().unwrap(), titles[0]);
                for i in 1..boundary {
                    assert!(seen.try_recv().is_err());
                    let result = Next::advance(&mut next, &mut press, &stop);
                    assert_eq!(result.is_some(), i + 1 == count);
                    assert_eq!(seen.try_recv().unwrap(), titles[i]);
                }
                assert_eq!(next.is_none(), boundary == count);
                stop.store(true, Ordering::Release);
                assert!(Next::advance(&mut next, &mut press, &stop).is_none());
                stop.store(false, Ordering::Release);
                assert!(next.is_none() && seen.try_recv().is_err());
            }
        }
    }
}
