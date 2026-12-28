//! Commands consume an entire utterance. Do not strip quotes or questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control { Pause, Resume, Cancel }

const ORDERS: &str = include_str!("control_orders.toml");

pub(crate) fn control(line: &str) -> Option<Control> {
    let spoken = line.trim().trim_end_matches(['.', '!', '…']).trim_end().to_lowercase();
    for row in ORDERS.lines() {
        let Some((kind, phrases)) = row.split_once('=') else { continue };
        if phrases.split('|').any(|phrase| phrase.trim() == spoken) {
            return match kind.trim() {
                "pause" => Some(Control::Pause),
                "resume" => Some(Control::Resume),
                "cancel" => Some(Control::Cancel),
                _ => None,
            };
        }
    }
    None
}
