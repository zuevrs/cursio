/// A count of tokens as Claude Code writes it: `270k`, `1M`, `1,000k`, `200000`, `850`; none for what is not a count (a negative, `NaN`, `inf`).
pub(crate) fn amount_of(words: &str) -> Option<u64> {
    let (number, scale) = match words.chars().last()? {
        'k' | 'K' => (&words[..words.len() - 1], 1_000.0),
        'm' | 'M' => (&words[..words.len() - 1], 1_000_000.0),
        _ => (words, 1.0),
    };
    let integer = number.split('.').next()?;
    if integer.contains(',') {
        let mut groups = integer.split(',');
        if !(1..=3).contains(&groups.next()?.len()) || groups.any(|group| group.len() != 3) {
            return None;
        }
    }
    let digits = number.replace(',', "");
    if !digits.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') || number.split_once('.').is_some_and(|(_, fraction)| fraction.is_empty() || fraction.contains(',')) {
        return None;
    }
    let size = (digits.parse::<f64>().ok()? * scale).round();
    (0.0..=100_000_000.0).contains(&size).then_some(size as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_keep_non_round_limits_and_reject_invalid_groups() {
        assert_eq!(amount_of("1,048,576"), Some(1_048_576));
        assert_eq!(amount_of("21.6k"), Some(21_600));
        for invalid in ["-0", "1e6", "20,00", "1.,2", "200.", "NaN", "101M"] {
            assert_eq!(amount_of(invalid), None);
        }
    }
}
