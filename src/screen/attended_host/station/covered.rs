//! Only a platform refusal before delivery can supply this reason. Never include a control title or platform text in the recovery instruction.

pub fn covered_words(ru: bool) -> &'static str {
    if ru {
        "Кнопка не видна. Я остановился. Освободите её и повторите просьбу в Треде."
    } else {
        "Button out of view. I stopped. Uncover it and ask again in the Thread."
    }
}

/// The count belongs to the stopped turn, never to the window or assistant.
pub fn covered_reply(verified: usize, ru: bool) -> String {
    let reason = covered_words(ru);
    match (verified, ru) {
        (0, _) => reason.into(),
        (_, true) => format!("Подтверждено нажатий: {verified}. {reason}"),
        (_, false) => format!("Verified presses: {verified}. {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_keeps_only_the_confirmed_prefix() {
        for ru in [true, false] {
            for verified in 1..8 {
                let report = covered_reply(verified, ru);
                assert!(report.contains(&verified.to_string()));
                assert!(report.ends_with(covered_words(ru)));
            }
        }
    }
}
