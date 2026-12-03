//! What the name of a program says it is, and so which logo it carries: the one reading of a name that the marks of the window (`mark`) and the chip of a
//! model's name in the Thread (`chat_options`) both ask, in every build.

use super::VendorId;

/// What a name is known as: an agent that has a card (its logo and its colours are the card's), or a program that has only a logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Agent(VendorId),
    Logo(&'static str),
}

/// What the name of a program says it is. A name is read by the card first (key, binary, display name, spelling), then oh-my-pi
/// spelled out, then a long name found in what is written round it (`claude-code`, `ClaudeCode`), then a short one only as a word of
/// its own (`omp` is in `composer`). It is the one reading of a name: the logo and the colours of a program are told by it both.
pub fn known(kind: &str) -> Option<Known> {
    use super::{claude, codex, cursor, devin, dsh, gemini, grok, omp, opencode, pi};
    const INSIDE: [(&str, Known); 9] = [
        (claude::SPEC.key, Known::Agent(VendorId::Claude)),
        (codex::SPEC.key, Known::Agent(VendorId::Codex)),
        (gemini::SPEC.key, Known::Agent(VendorId::Gemini)),
        (opencode::SPEC.key, Known::Agent(VendorId::OpenCode)),
        ("openhands", Known::Logo("cursio/logo-openhands.svg")),
        ("deepseek", Known::Agent(VendorId::Dsh)),
        ("copilot", Known::Logo("cursio/logo-copilot.svg")),
        (cursor::SPEC.key, Known::Agent(VendorId::Cursor)),
        ("mistral", Known::Logo("cursio/logo-mistral.svg")),
    ];
    const WORD: [(&str, Known); 13] = [
        (grok::SPEC.key, Known::Agent(VendorId::Grok)),
        ("qwen", Known::Logo("cursio/logo-qwen.svg")),
        ("kimi", Known::Logo("cursio/logo-kimi.svg")),
        ("goose", Known::Logo("cursio/logo-goose.svg")),
        ("cline", Known::Logo("cursio/logo-cline.svg")),
        (devin::SPEC.key, Known::Agent(VendorId::Devin)),
        ("junie", Known::Logo("cursio/logo-junie.svg")),
        ("trae", Known::Logo("cursio/logo-trae.svg")),
        ("amp", Known::Logo("cursio/logo-amp.svg")),
        ("vibe", Known::Logo("cursio/logo-mistral.svg")),
        (dsh::SPEC.key, Known::Agent(VendorId::Dsh)),
        (pi::SPEC.key, Known::Agent(VendorId::Pi)),
        (omp::SPEC.key, Known::Agent(VendorId::Omp)),
    ];
    if let Some(vendor) = crate::vendors::by_key(kind).or_else(|| crate::vendors::by_binary(kind)) {
        return Some(Known::Agent(vendor));
    }
    let name = kind.trim().to_lowercase();
    if spelled_out_omp(&name) {
        return Some(Known::Agent(VendorId::Omp));
    }
    INSIDE
        .iter()
        .find(|(word, _)| name.contains(word))
        .or_else(|| WORD.iter().find(|(short, _)| name.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == *short)))
        .map(|(_, known)| *known)
}

/// Whether a name is oh-my-pi spelled out (`oh my pi`, `oh-my-pi`, `OhMyPi`): that is omp, and not pi, whose name it ends in.
fn spelled_out_omp(name: &str) -> bool {
    name.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().contains("ohmypi")
}
