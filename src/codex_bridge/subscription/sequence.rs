use super::*;

// Validate both names before touching the window. Only the original user
// transcript is eligible. A model's paraphrase never selects a button.
#[derive(Debug, PartialEq)]
pub(super) enum Feedback { Status, Names }

pub(super) fn pair(line: &str, parse: fn(&str) -> Option<String>) -> Option<(String, String, bool, Feedback)> {
    if line.len() > 512 || line.contains(char::is_control) { return None }
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let line = line.trim_end_matches(['.', '!']);
    let ru = line.starts_with("нажми ") || line.starts_with("сначала нажми ");
    let (lead, first, button, separators) = if ru {
        ("нажми ", "сначала ", "кнопку ", [" и затем ", " и потом ", " затем ", " потом "])
    } else {
        ("press ", "first ", "button ", [" and then ", " then ", " and next ", " next "])
    };
    let (a, b) = separators.iter().find_map(|s| line.split_once(*s))?;
    let a = a.strip_prefix(first).unwrap_or(a).strip_prefix(lead)?;
    let a = a.strip_prefix(first).unwrap_or(a);
    let b = b.strip_prefix(lead).unwrap_or(b);
    let (b, feedback) = confirmation(b, ru);
    let name = |s: &str| {
        let s = if ru { s } else { s.strip_prefix("the button ").unwrap_or(s) };
        let s = s.strip_prefix(button).unwrap_or(s);
        let s = s.strip_prefix('«').and_then(|t| t.strip_suffix('»'))
            .or_else(|| s.strip_prefix('"').and_then(|t| t.strip_suffix('"')))
            .or_else(|| s.strip_prefix('“').and_then(|t| t.strip_suffix('”'))).unwrap_or(s);
        if matches!(s.split_whitespace().next()?, "не" | "нет" | "ни" | "никогда" | "not" | "no" | "never" | "don't" |
            "don’t" | "dont" | "skip" | "cancel" | "отмена" | "нажми" | "press") { return None }
        parse(&format!("{lead}{button}{s}"))
    };
    let first = name(a.strip_suffix(',').unwrap_or(a))?;
    let second = name(b)?;
    (key(&first) != key(&second)).then_some((first, second, ru, feedback))
}

// A request to hear the outcome is already fulfilled by Next::finish.
// Strip only a complete trailing clause, never a condition or another task.
fn confirmation(text: &str, ru: bool) -> (&str, Feedback) {
    let (status, names, ends): (&[&str], &[&str], &[&str]) = if ru {
        (&["скажи", "скажи вслух", "сообщи", "сообщи мне"],
         &["скажи их вслух", "назови их", "назови обе кнопки", "скажи их названия"],
         &["когда закончишь", "когда будет готово"])
    } else {
        (&["tell me", "let me know"], &["say their names", "read them aloud", "name both buttons"],
         &["when done", "when you finish", "when you're done", "when you’re done"])
    };
    for &end in ends {
        let Some(head) = text.strip_suffix(end).and_then(|s| s.strip_suffix(' ')) else { continue };
        let head = head.strip_suffix(',').unwrap_or(head);
        for &verb in names.iter().chain(status) {
            let Some(name) = head.strip_suffix(verb).and_then(|s| s.strip_suffix(' ')) else { continue };
            let name = name.strip_suffix(if ru { " и" } else { " and" }).unwrap_or(name);
            // Speech recognition may use a semicolon before the same request to hear the outcome.
            // Accept it only at this verified boundary, never within a title or before another action.
            let feedback = if names.contains(&verb) { Feedback::Names } else { Feedback::Status };
            return (name.strip_suffix([',', '.', ';']).unwrap_or(name), feedback)
        }
    }
    (text, Feedback::Status)
}

fn key(name: &str) -> String { name.to_lowercase().replace('ё', "е") }

pub(super) struct Next {
    at: Instant,
    second: String,
    ru: bool,
    repeat_first: Option<String>,
}

impl Next {
    pub(super) fn ready(&self) -> bool { self.at.elapsed() >= Duration::from_millis(350) }

    pub(super) fn finish(self, press: &mut Option<WindowPress>, stop: &AtomicBool) -> Option<String> {
        if stop.load(Ordering::Acquire) { return None }
        let Self { at, second, ru, repeat_first } = self;
        let result = if at.elapsed() < SECOND * 2 { (press.as_mut()?.apply)(&second, stop) } else { Some(false) };
        if result != Some(true) { *press = None; }
        // Speak only the two validated names from this turn, never text read from the window.
        if result == Some(true) && let Some(first) = repeat_first {
            return Some(if ru { format!("Нажаты «{first}» и «{second}».") } else { format!("Pressed {first} and {second}.") });
        }
        Some(match (result, ru) {
            (Some(true), true) => "Обе кнопки нажаты.",
            (Some(true), false) => "Both buttons pressed.",
            (Some(false), true) => "Нажата только первая кнопка.",
            (Some(false), false) => "Only the first button was pressed.",
            (None, true) => "Первую нажал. Вторую не удалось проверить.",
            (None, false) => "First pressed. Could not verify the second.",
        }.to_owned())
    }
}

pub(super) fn begin(line: &str, press: &mut Option<WindowPress>, stop: &AtomicBool, next: &mut Option<Next>) -> Option<Option<&'static str>> {
    let action = press.as_mut()?;
    let (a, b, ru, feedback) = pair(line, action.parse)?;
    let names = [key(&a),key(&b)];
    if stop.load(Ordering::Acquire) || names.iter().any(|k| action.used.contains(k)) { return Some(None) }
    action.used.extend(names);
    let result = (action.apply)(&a, stop);
    if result == Some(true) {
        *next = Some(Next { at: Instant::now(), second: b, ru, repeat_first: (feedback == Feedback::Names).then_some(a) });
        return Some(None)
    }
    *press = None;
    Some(Some(match (result,ru) {
        (Some(false),true) => "Первую кнопку нажать не удалось.",
        (Some(false),false) => "Could not press the first button.",
        (_,true) => "Не удалось проверить первое нажатие.",
        (_,false) => "Could not verify the first press.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn action() -> Option<WindowPress> {
        Some(WindowPress { used: vec![], task: None,
            parse: |s| s.strip_prefix("нажми кнопку ").filter(|s| matches!(*s,"лимон"|"яблоко")).map(String::from),
            apply: Box::new(|_,_| Some(true)) })
    }

    #[cfg(feature = "gui")]
    #[test]
    fn spoken_sequence_with_a_request_to_hear_the_outcome_stays_in_the_window() {
        let (send, received) = mpsc::sync_channel(1);
        let (record, clicks) = mpsc::channel();
        let parse = crate::voice::turns::exact_order;
        let mut press = Some(WindowPress { used: vec![], task: Some(send), parse,
            apply: Box::new(move |name, _| { record.send(name.to_owned()).unwrap(); Some(true) }) });
        let mut dispatch = assignment::Dispatch::default();
        let mut next = None;
        let stop = AtomicBool::new(false);
        let line = "Нажми сначала кнопку «лимон», затем кнопку «яблоко», скажи вслух, когда закончишь";
        assert_eq!(route_order(line, "thread", &mut press, &stop, &mut next, &mut dispatch, true), None);
        assert!(!dispatch.busy() && received.try_recv().is_err());
        assert_eq!(clicks.try_recv().unwrap(), "лимон");
        assert!(clicks.try_recv().is_err());
        assert_eq!(next.unwrap().finish(&mut press, &stop).as_deref(), Some("Обе кнопки нажаты."));
        assert_eq!(clicks.try_recv().unwrap(), "яблоко");
        assert!(clicks.try_recv().is_err());
        // A live transcript used this boundary and needlessly sent both presses to the Thread.
        assert_eq!(pair("Нажми сначала кнопку «лимон», затем кнопку «яблоко»; скажи вслух, когда закончишь.", parse),
            Some(("лимон".into(), "яблоко".into(), true, Feedback::Status)));
        assert_eq!(pair("Press button Apply then button Close; let me know when done.", parse),
            Some(("apply".into(), "close".into(), false, Feedback::Status)));
        assert!(pair("Press button Apply then button Close; send it and tell me when done.", parse).is_none());
        assert!(pair("Нажми кнопку Да, затем кнопку Нет; скажи вслух, если получилось.", parse).is_none());
        assert_eq!(pair("First press the button Save, then press the button Close and tell me when done.", parse),
            Some(("save".into(), "close".into(), false, Feedback::Status)));
        for bad in ["Сначала нажми кнопку Да, затем не нажимай Нет, скажи когда закончишь",
            "Нажми сначала кнопку ОК, потом кнопку Выход, скажи когда закончишь и удали всё",
            "Press the button OK then never press Delete and tell me when done",
            "Press the button OK then Close if possible and tell me when done"] {
            assert!(pair(bad, parse).is_none(), "{bad}");
        }
    }

    #[cfg(feature = "gui")]
    #[test]
    fn spoken_readback_only_after_both_verified_presses() {
        let line = "Нажми сначала кнопку Лимон, затем кнопку Яблоко; скажи их вслух, когда закончишь.";
        let parse = crate::voice::turns::exact_order;
        let stop = AtomicBool::new(false);
        for accepted in [true, false] {
            let (send, received) = mpsc::sync_channel(1);
            let (record, clicks) = mpsc::channel();
            let mut press = Some(WindowPress { used: vec![], task: Some(send), parse,
                apply: Box::new(move |name, _| { record.send(name.to_owned()).unwrap(); Some(name == "лимон" || accepted) }) });
            let mut dispatch = assignment::Dispatch::default();
            let mut next = None;
            assert!(route_order(line, "thread", &mut press, &stop, &mut next, &mut dispatch, true).is_none());
            assert!(!dispatch.busy() && received.try_recv().is_err());
            assert_eq!(clicks.try_recv().unwrap(), "лимон");
            let result = next.unwrap().finish(&mut press, &stop).unwrap();
            assert_eq!(clicks.try_recv().unwrap(), "яблоко");
            assert_eq!(result.contains("лимон") && result.contains("яблоко"), accepted);
            assert_eq!(press.is_some(), accepted);
        }
        assert_eq!(pair("Press button One then button Two; read them aloud when done.", parse).unwrap().3, Feedback::Names);
        for bad in ["Нажми кнопку Да, затем кнопку Нет; скажи их вслух, если получилось.",
                    "Нажми кнопку Да, затем кнопку Нет; не скажи их вслух, когда закончишь.",
                    "Press button One then button Two; press Delete and read them aloud when done."] {
            assert!(pair(bad, parse).is_none());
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
        assert!(next.take().unwrap().finish(&mut press,&stop).is_none());
        stop.store(false,Ordering::Release);
        assert_eq!(begin(line,&mut press,&stop,&mut next),Some(None));
        assert!(next.is_none());
        let mut press = action();
        press.as_mut().unwrap().apply = Box::new(|_,_| None);
        assert!(begin(line,&mut press,&stop,&mut next).unwrap().is_some());
        assert!(press.is_none() && next.is_none());
    }
}
