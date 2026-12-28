//! Commands consume an entire utterance. Do not strip quotes or questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control { Pause, Resume, Cancel }

pub(crate) fn control(line: &str) -> Option<Control> {
    match line.trim().trim_end_matches(['.', '!', '…']).trim_end().to_lowercase().as_str() {
        "pause" | "пауза" | "на паузу" | "приостанови" => Some(Control::Pause),
        "resume" | "возобнови" | "сними с паузы" => Some(Control::Resume),
        "stop" | "cancel" | "never mind" | "стоп" | "отмена" | "отмени" | "остановись" => Some(Control::Cancel),
        _ => None,
    }
}
