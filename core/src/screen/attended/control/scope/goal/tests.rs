use super::*;
use SpokenResult::*;

#[derive(Default)]
struct Fixture {
    clicks: Vec<String>,
    stop: std::sync::Arc<AtomicBool>,
    dark: bool,
    opened: bool,
    duplicate: bool,
    unknown: bool,
    stuck: bool,
    separate: bool,
    cancel: bool,
}

impl Window for Fixture {
    fn preview(&mut self) -> Answer<Vec<Control>> {
        if self.opened && self.separate { return Err(Some(NeedsNewWindow)) }
        let mut controls = Vec::new();
        let mut add = |name: &str, toggle: bool, state| {
            controls.push(Control { key: controls.len().to_string(), name: name.into(),
                role: if toggle { "AXSwitch" } else { "AXButton" }.into(), toggle, state, available: true });
        };
        if !self.opened {
            add("Settings", false, None);
        } else {
            add("Dark Mode", true, (!self.unknown).then_some(self.dark));
            if self.duplicate { add("Dark Mode", true, Some(false)) }
        }
        Ok(controls)
    }

    fn press(&mut self, control: &Control) -> Answer<()> {
        self.clicks.push(control.name.clone());
        if self.cancel { self.stop.store(true, Ordering::Release); }
        if control.toggle { self.dark ^= !self.stuck; } else { self.opened = true; }
        Ok(())
    }
}

fn perform(words: &str, fixture: Fixture) -> (Answer<SpokenResult>, Vec<String>) {
    let mut f = fixture;
    let stop = f.stop.clone();
    let outcome = run(&parse(words).unwrap(), &stop, &mut f);
    (outcome, f.clicks)
}

const GOAL: &str = "open Settings and enable Dark Mode";

#[test]
fn each_clause_uses_the_new_window_contents() {
    for words in [GOAL, "Открой настройки и включи тёмный режим", "Click Settings, then enable Dark Mode.",
        "Выбери настройки, затем включи темный режим", "Нажми на настройки и затем включи Dark Mode"] {
        let (result, clicks) = perform(words, Fixture::default());
        assert_eq!(result, Ok(Verified(2)), "{words}");
        assert_eq!(clicks, ["Settings", "Dark Mode"]);
    }
}

#[test]
fn desired_state_is_idempotent_and_requires_positive_readback() {
    let ready = || Fixture { opened: true, dark: true, ..Default::default() };
    for words in [GOAL, "enable Dark Mode", "включи тёмный режим", "select Dark Mode"] {
        assert_eq!(perform(words, ready()), (Ok(AlreadySet("Dark Mode".into())), vec![]));
    }
    assert_eq!(perform(GOAL, Fixture { dark: true, ..Default::default() }).1, ["Settings"]);
    for words in ["disable Dark Mode", "выключи тёмный режим"] {
        assert_eq!(perform(words, ready()).0, Ok(Verified(1)));
    }
    let (result, clicks) = perform("enable Dark Mode", Fixture { unknown: true, ..ready() });
    assert!(matches!(result, Err(Some(Unverified(_)))) && clicks.is_empty());
    assert!(matches!(perform("disable Dark Mode", Fixture { stuck: true, ..ready() }).0, Err(Some(Unverified(_)))));
}

#[test]
fn questions_never_act() {
    for words in ["what is currently enabled?", "check what is currently enabled", "Что сейчас включено?", "посмотри, что сейчас включено"] {
        let (answer, clicks) = perform(words, Fixture { opened: true, dark: true, ..Default::default() });
        assert_eq!(answer, Ok(Enabled(vec!["Dark Mode".into()])));
        assert!(clicks.is_empty());
    }
    for words in ["open Settings and check what is currently enabled?", "Открой настройки и посмотри, что сейчас включено"] {
        let (answer, clicks) = perform(words, Fixture { dark: true, ..Default::default() });
        assert_eq!(answer, Ok(Enabled(vec!["Dark Mode".into()])));
        assert_eq!(clicks, ["Settings"]);
    }
}

#[test]
fn ambiguous_missing_replaced_and_cancelled_plans_stop() {
    for (fixture, reason) in [
        (Fixture { duplicate: true, ..Default::default() }, Some(Ambiguous("dark mode".into()))),
        (Fixture { separate: true, ..Default::default() }, Some(NeedsNewWindow)),
        (Fixture { cancel: true, ..Default::default() }, None),
    ] {
        let (answer, clicks) = perform(GOAL, fixture);
        assert_eq!(answer, Err(reason));
        assert_eq!(clicks, ["Settings"]);
    }
    assert_eq!(perform("open Missing", Fixture::default()), (Err(Some(MissingTarget("missing".into()))), vec![]));
    for words in ["Open Settings and run a script", "open Settings and do not enable Dark Mode",
        "enable Dark Mode?", "включи тему если можно", "open Settings or click Next", "click a and click A"] {
        assert!(parse(words).is_none());
    }
}
