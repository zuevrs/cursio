use super::*;

// Validate both names before touching the window. Only the original user
// transcript is eligible. A model's paraphrase never selects a button.
pub(super) fn pair(line: &str, parse: fn(&str) -> Option<String>) -> Option<(String, String, bool)> {
    let line = line.trim().trim_end_matches(['.', '!']).to_lowercase();
    let ru = line.starts_with("нажми ");
    let separators = if ru { [" и затем ", " и потом ", " затем ", " потом "] }
        else { [" and then ", " then ", " and next ", " next "] };
    let (a,b) = separators.iter().find_map(|s| line.split_once(*s))?;
    let lead = if ru { "нажми " } else { "press " };
    let button = if ru { "кнопку " } else { "button " };
    let name = |s: &str| {
        let s = s.strip_prefix(lead).unwrap_or(s);
        let s = s.strip_prefix(button).unwrap_or(s);
        let s = s.strip_prefix('«').and_then(|t| t.strip_suffix('»'))
            .or_else(|| s.strip_prefix('"').and_then(|t| t.strip_suffix('"'))).unwrap_or(s);
        if matches!(s.split_whitespace().next()?, "не" | "нет" | "not" | "don't" | "skip" | "cancel" | "отмена") { return None }
        parse(&format!("{lead}{button}{s}"))
    };
    if !a.starts_with(lead) { return None }
    let first = name(a.strip_suffix(',').unwrap_or(a))?;
    let second = name(b)?;
    (key(&first) != key(&second)).then_some((first, second, ru))
}

fn key(name: &str) -> String { name.to_lowercase().replace('ё', "е") }

pub(super) struct Next(Instant, String, bool);

impl Next {
    pub(super) fn ready(&self) -> bool { self.0.elapsed() >= Duration::from_millis(350) }

    pub(super) fn finish(self, press: &mut Option<WindowPress>, stop: &AtomicBool) -> Option<&'static str> {
        if stop.load(Ordering::Acquire) { return None }
        let Self(at, second, ru) = self;
        let result = if at.elapsed() < SECOND * 2 { (press.as_mut()?.apply)(&second, stop) } else { Some(false) };
        if result != Some(true) { *press = None; }
        Some(match (result, ru) {
            (Some(true), true) => "Обе кнопки нажаты.",
            (Some(true), false) => "Both buttons pressed.",
            (Some(false), true) => "Нажата только первая кнопка.",
            (Some(false), false) => "Only the first button was pressed.",
            (None, true) => "Первую нажал. Вторую не удалось проверить.",
            (None, false) => "First pressed. Could not verify the second.",
        })
    }
}

pub(super) fn begin(line: &str, press: &mut Option<WindowPress>, stop: &AtomicBool, next: &mut Option<Next>) -> Option<Option<&'static str>> {
    let action = press.as_mut()?;
    let (a,b,ru) = pair(line, action.parse)?;
    let names = [key(&a),key(&b)];
    if stop.load(Ordering::Acquire) || names.iter().any(|k| action.used.contains(k)) { return Some(None) }
    action.used.extend(names);
    let result = (action.apply)(&a, stop);
    if result == Some(true) {
        *next = Some(Next(Instant::now(), b, ru));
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
