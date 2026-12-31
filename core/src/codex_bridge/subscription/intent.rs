//! Only call controls and executable command prefixes have local meaning.
//! Natural-language intent belongs to V3, including punctuation and quotes.
use super::*;

pub(super) fn eligible(line: &str) -> bool {
    // Never execute a shortened brief. The transport already bounds the
    // wire frame, so the local guard counts text independent of its encoding.
    if crate::graphemes::head(line, MAX) != line { return false }
    let line = line.trim();
    !line.is_empty() && !line.starts_with(['/', '!']) && !line.contains('\0')
        && !spoken_hang_up(line) && control::control(line).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegated_text_keeps_questions_quotes_and_whole_multilingual_briefs() {
        for line in ["Создай файл \"notes.txt\"", "Проверь, почему падает тест?", "Où est l’erreur ?",
            "ファイル「メモ」を作成", "Explain “stop” and 'hang up'."] {
            assert!(eligible(line));
        }
        let brief = "Проверь сборку. Затем объясни результат.\n".repeat(150);
        assert!(eligible(&brief));
        assert!(eligible(&"я".repeat(MAX)));
        assert!(!eligible(&"я".repeat(MAX + 1)));
        for line in ["", " /cmd", "!run", "a\0b", "stop!", "положи трубку", "hang up"] {
            assert!(!eligible(line));
        }
    }
}
