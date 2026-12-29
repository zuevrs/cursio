//! A goal names controls, never coordinates, keystrokes or a program. Parse
//! the whole order before the first look, then spend one fresh frame at a time.
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SpokenResult {
    Pressed(u8),
    NeedsTitle(u8),
    Covered(u8),
    AlreadySet(String),
    Verified(u8),
    Enabled(Vec<String>),
    NeedsNewWindow,
    Ambiguous(String),
    MissingTarget(String),
    Unverified(String),
}

impl SpokenResult {
    /// Only a whole, standalone inspection can bypass the work handoff.
    pub fn is_inspection(words: &str) -> bool {
        parse(words).is_some_and(|steps| inspection(&steps))
    }

    /// Control names are for the local voice only. The bridge gets a fixed status.
    pub fn local_reply(self, ru: bool) -> Option<String> {
        use SpokenResult::*;
        Some(match self {
            Pressed(_) | Verified(_) | NeedsTitle(_) | Covered(_) => return None,
            NeedsNewWindow => if ru { "Выбери новое окно и разреши управление.".into() }
                else { "Select the new window and allow control.".into() },
            AlreadySet(name) => if ru { format!("Уже настроено. {name}.") } else { format!("{name} is already set.") },
            Enabled(names) if names.is_empty() => if ru { "В этом окне не видно включённых переключателей.".into() }
                else { "No visible switches are on.".into() },
            Enabled(names) => {
                let list = names.join(", ");
                if ru { format!("Включено: {list}.") } else { format!("Enabled: {list}.") }
            }
            Ambiguous(name) => if ru { format!("Есть несколько вариантов «{name}». Уточни выбор.") }
                else { format!("More than one control matches {name}. Which one?") },
            MissingTarget(name) => if ru { format!("В этом окне недоступно «{name}».") }
                else { format!("I couldn't find an available control named {name} in this window.") },
            Unverified(name) => if ru { format!("Не удалось проверить «{name}».") }
                else { format!("I couldn't verify {name}.") },
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Verb { Open, Select, Click, Set(bool), Inspect }

pub(super) struct Step {
    verb: Verb,
    name: String,
}

pub(super) fn inspection(steps: &[Step]) -> bool {
    matches!(steps, [Step { verb: Verb::Inspect, .. }])
}

fn verb(word: &str) -> Option<Verb> {
    Some(match word {
        "open" | "открой" | "откройте" => Verb::Open,
        "enable" | "включи" | "включите" => Verb::Set(true),
        "disable" | "выключи" | "выключите" | "отключи" | "отключите" => Verb::Set(false),
        "select" | "выбери" | "выберите" => Verb::Select,
        "click" | "нажми" | "нажмите" => Verb::Click,
        "check" | "посмотри" | "посмотрите" | "проверь" | "проверьте" => Verb::Inspect,
        _ => return None,
    })
}

// A malformed goal cannot become a shorter list of presses via the legacy
// grammar, even when the first clause happens to be an exact button name.
pub(super) fn state_request(words: &str) -> bool {
    words.split_whitespace().any(|w| matches!(verb(&w.trim_matches([',', '.', '!', '?']).to_lowercase()),
        Some(Verb::Set(_) | Verb::Open | Verb::Inspect)))
}

pub(super) fn parse(words: &str) -> Option<Vec<Step>> {
    if words.len() > 512 || words.contains(char::is_control) { return None }
    let lower = words.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let line = lower.trim_end_matches(['.', '!']);
    let line = ["agent, ", "agent: ", "агент, ", "агент: ", "ask the agent in this thread to ",
        "ask the agent in the thread to ", "попроси агента в треде "]
        .into_iter().find_map(|s| line.strip_prefix(s)).unwrap_or(line);
    let line = ["please ", "пожалуйста, ", "пожалуйста "].into_iter().find_map(|s| line.strip_prefix(s)).unwrap_or(line);
    let mut steps = Vec::new();
    let mut rest = line;
    loop {
        if steps.len() == 8 { return None }
        let question = rest.strip_suffix('?').unwrap_or(rest);
        let question = ["check ", "посмотри, ", "посмотри ", "проверь, ", "проверь ",
            "посмотрите, ", "посмотрите ", "проверьте, ", "проверьте "]
            .into_iter().find_map(|s| question.strip_prefix(s)).unwrap_or(question);
        if matches!(question, "what is currently enabled" | "what is enabled" | "what's currently enabled" |
            "что сейчас включено" | "что включено" | "что включено сейчас") {
            steps.push(Step { verb: Verb::Inspect, name: String::new() });
            return Some(steps);
        }
        let (word, body) = rest.split_once(' ')?;
        let action = verb(word)?;
        if action == Verb::Inspect { return None }
        let end = body.find(',').unwrap_or(body.len());
        let end = [" and ", " then ", " и ", " затем ", " потом "].into_iter()
            .filter_map(|s| body.find(s)).fold(end, usize::min);
        let mut name = &body[..end];
        if action == Verb::Click {
            name = name.strip_prefix("на ").or_else(|| name.strip_prefix("on ")).unwrap_or(name);
        }
        name = name.strip_prefix("the ").unwrap_or(name);
        name = ["button ", "кнопку ", "option ", "пункт "].into_iter().find_map(|s| name.strip_prefix(s)).unwrap_or(name);
        let name = [('"','"'), ('«','»'), ('“','”')].into_iter()
            .find_map(|(a,b)| name.strip_prefix(a)?.strip_suffix(b)).unwrap_or(name);
        if name.len() > 96 || name.trim() != name || !name.chars().any(char::is_alphanumeric)
            || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+'))
            || name.split_whitespace().any(|w| verb(w).is_some() || matches!(w,
                "no" | "not" | "never" | "dont" | "or" | "if" | "unless" | "without" | "except" | "instead" |
                "stop" | "cancel" | "when" | "twice" | "again" | "не" | "ни" | "нет" | "никогда" | "если" |
                "или" | "либо" | "когда" | "без" | "вместо" | "стоп" | "отмени" | "дважды" | "снова"))
            || steps.iter().any(|s: &Step| same(&s.name, name)) { return None }
        steps.push(Step { verb: action, name: name.to_owned() });
        if end == body.len() { return Some(steps) }
        let tail = body[end..].strip_prefix(',').unwrap_or(&body[end..]).trim_start();
        rest = ["and then ", "and ", "then ", "и затем ", "и потом ", "и ", "затем ", "потом "]
            .into_iter().find_map(|s| tail.strip_prefix(s))?;
    }
}

fn same(a: &str, b: &str) -> bool {
    fn title(s: &str) -> String {
        match s.trim().to_lowercase().replace('ё', "е").as_str() {
            "настройки" => "settings".into(),
            "темный режим" => "dark mode".into(),
            other => other.to_owned(),
        }
    }
    title(a) == title(b)
}

pub(super) struct Control {
    pub key: String,
    pub name: String,
    pub role: String,
    pub toggle: bool,
    pub state: Option<bool>,
    pub available: bool,
}

pub(super) type Answer<T> = Result<T, Option<SpokenResult>>;

pub(super) trait Window {
    fn preview(&mut self) -> Answer<Vec<Control>>;
    fn press(&mut self, control: &Control) -> Answer<()>;
}

fn resolve<'a>(controls: &'a [Control], name: &str) -> Answer<&'a Control> {
    let mut matching = controls.iter().filter(|c| same(&c.name, name));
    let first = matching.next().ok_or_else(|| Some(SpokenResult::MissingTarget(name.into())))?;
    if matching.next().is_some() { return Err(Some(SpokenResult::Ambiguous(name.into()))) }
    if !first.available { return Err(Some(SpokenResult::MissingTarget(name.into()))) }
    Ok(first)
}

pub(super) fn enabled(controls: &[Control]) -> Answer<SpokenResult> {
    let mut names = Vec::new();
    for c in controls.iter().filter(|c| c.available && c.toggle) {
        resolve(controls, &c.name)?;
        if c.state.ok_or_else(|| Some(SpokenResult::Unverified(c.name.clone())))? { names.push(c.name.clone()); }
    }
    Ok(SpokenResult::Enabled(names))
}

pub(super) fn run(steps: &[Step], stop: &AtomicBool, window: &mut impl Window) -> Answer<SpokenResult> {
    use SpokenResult::*;
    let current = || if stop.load(Ordering::Acquire) { Err(None) } else { Ok(()) };
    let mut count = 0;
    let mut last = None;
    for (index, step) in steps.iter().enumerate() {
        current()?;
        let controls = window.preview()?;
        current()?;
        if step.verb == Verb::Inspect {
            return enabled(&controls);
        }
        // When the setting is already visible and correct, opening its
        // container would be the only (and unnecessary) input.
        if let [open, set] = steps && index == 0 && open.verb == Verb::Open
            && let Verb::Set(on) = set.verb && let Ok(c) = resolve(&controls, &set.name)
            && c.toggle && c.state == Some(on) {
            return Ok(AlreadySet(c.name.clone()));
        }
        let target = resolve(&controls, &step.name)?;
        let desired = match step.verb {
            Verb::Set(on) => Some(on),
            Verb::Select | Verb::Open if target.toggle => Some(true),
            Verb::Click if target.toggle => Some(!target.state.ok_or_else(|| Some(Unverified(step.name.clone())))?),
            _ => None,
        };
        if let Some(on) = desired {
            if !target.toggle || target.state.is_none() { return Err(Some(Unverified(step.name.clone()))) }
            if target.state == Some(on) {
                last = Some(AlreadySet(target.name.clone()));
                continue;
            }
        }
        current()?;
        window.press(target)?;
        current()?;
        if let Some(on) = desired {
            let after = window.preview()?;
            current()?;
            let actual = resolve(&after, &step.name)?;
            if actual.role != target.role || actual.name != target.name || actual.state != Some(on) {
                return Err(Some(Unverified(step.name.clone())));
            }
        }
        count += 1;
        last = Some(Verified(count));
    }
    current()?;
    last.ok_or(None)
}

#[cfg(test)]
mod tests;
