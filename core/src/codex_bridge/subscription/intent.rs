//! Only a matching handoff can authorize work. A granted window also has local controls.
use super::{control::{control, Control}, WindowPress, assignment, sequence, spoken_title};

#[derive(Debug, PartialEq)]
pub(super) enum Intent { Pause, Resume, Cancel, Local, Window, Thread, Conversation }

pub(super) fn classify(line: &str, window: &Option<WindowPress>, delegated: bool, paused: bool) -> Intent {
    if let Some(command) = control(line) { return match command {
        Control::Pause => Intent::Pause, Control::Resume => Intent::Resume, Control::Cancel => Intent::Cancel,
    } }
    if paused { return Intent::Conversation }
    if window.is_some() && inspection(line) { return Intent::Window }
    if let Some(w) = window && (spoken_title(line.trim(), window).is_some() || sequence::plan(line, w.parse).is_some()) {
        return Intent::Local
    }
    if !delegated || !assignment::eligible(line) { return Intent::Conversation }
    if window.is_some() { Intent::Window } else { Intent::Thread }
}

pub(super) fn inspection(line: &str) -> bool {
    crate::screen::attended::SpokenResult::is_inspection(line)
}

// A handoff is a routing decision, never proof that the caller gave an
// instruction. Require an imperative, with a free-form object. Ambiguous
// speech can still be answered conversationally by the live assistant.
pub(super) fn explicit(task: &str) -> bool {
    if task.contains(['?', '？', '"', '«', '»', '“', '”', '„', '‘', '’', '\'', '`']) { return false }
    let lower = task.to_lowercase();
    let mut words = lower.split_whitespace().map(|s| s.trim_end_matches([',', '.', '!', ':', ';']));
    let Some(mut verb) = words.next() else { return false };
    while matches!(verb, "please" | "now" | "only" | "just" | "пожалуйста" | "теперь" | "сначала") {
        let Some(next) = words.next() else { return false };
        verb = next;
    }
    if !matches!(verb,
        "add" | "analyze" | "analyse" | "apply" | "audit" | "build" | "calculate" | "change" | "check" | "choose" |
        "clean" | "click" | "close" | "compare" | "compile" | "copy" | "count" | "create" | "debug" | "delete" |
        "describe" | "display" | "edit" | "enable" | "disable" | "expand" | "explain" | "export" | "filter" |
        "find" | "fix" | "generate" | "go" | "group" | "implement" | "include" | "inspect" | "install" |
        "investigate" | "keep" | "list" | "look" | "make" | "move" | "open" | "organize" | "pick" | "preserve" |
        "press" | "read" | "refactor" | "remove" | "rename" | "replace" | "report" | "review" | "run" | "save" |
        "scroll" | "search" | "select" | "set" | "show" | "sort" | "start" | "summarize" | "switch" | "test" |
        "toggle" | "trace" | "translate" | "turn" | "type" | "update" | "use" | "verify" | "write" |
        "откройте" | "включите" | "выключите" | "отключи" | "отключите" | "нажмите" | "выберите" |
        "проверьте" | "посмотрите" | "введи" | "включи" | "выбери" | "выполни" | "выключи" | "добавь" | "закрой" | "запусти" | "измени" |
        "исправь" | "найди" | "нажми" | "напиши" | "обнови" | "объясни" | "открой" | "отсортируй" | "перейди" |
        "переключи" | "покажи" | "поправь" | "посмотри" | "посчитай" | "посчитать" | "проверь" | "проанализируй" |
        "прокрути" | "прочитай" | "прочти" | "сделай" | "собери" | "создай" | "сохрани" | "сравни" | "удали"
    ) { return false }
    let mut body = words.peekable();
    body.peek().is_some_and(|s| !s.is_empty()) && !body.any(|part| {
        part.split(|c: char| !c.is_alphanumeric()).any(|word| matches!(word,
            "if" | "unless" | "suppose" | "assuming" | "hypothetically" | "would" | "could" | "might" |
            "maybe" | "perhaps" | "not" | "never" | "no" | "dont" | "quote" | "unquote" |
            "если" | "бы" | "вдруг" | "возможно" | "не" | "нет" | "никогда" | "цитата"))
    })
}
