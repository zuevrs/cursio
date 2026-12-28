//! Local transcript edits and the optional text that a cleanup model may receive.

fn language(lang: &str) -> &str {
    lang.split(['-', '_']).next().unwrap_or_default()
}

fn spoken(token: &str) -> &str {
    token.trim_end_matches([',', '.', '!', '?', '…'])
}

/// A cue identifies a possible repair. Keep both sides for the person or model to interpret.
pub fn is_correction_cue(token: &str, lang: &str) -> bool {
    let word = spoken(token);
    let lang = language(lang);
    (lang.eq_ignore_ascii_case("en") && word.eq_ignore_ascii_case("actually"))
        || (lang.eq_ignore_ascii_case("ru") && matches!(word.to_lowercase().as_str(), "точнее" | "вернее"))
}

/// Match whole spoken tokens. Leave identifiers, inline code and unrelated whitespace intact.
pub fn strip_fillers(text: &str, lang: &str) -> String {
    let en = language(lang).eq_ignore_ascii_case("en");
    let ru = language(lang).eq_ignore_ascii_case("ru");
    if !en && !ru {
        return text.to_owned();
    }
    let mut result = String::with_capacity(text.len());
    let mut tokens = text.split_whitespace().peekable();
    let mut end = 0;
    let mut skipped = false;
    let mut code = false;
    while let Some(token) = tokens.next() {
        let start = end + text[end..].find(token).unwrap();
        let gap = &text[end..start];
        end = start + token.len();
        if token.matches('`').count() % 2 == 1 {
            code = !code;
        }
        let word = spoken(token);
        if !code && en && (word.eq_ignore_ascii_case("um") || word.eq_ignore_ascii_case("uh")) {
            skipped = true;
            continue;
        }
        if !code && ru {
            let lower = word.to_lowercase();
            if matches!(lower.as_str(), "ээ" | "эээ" | "эм") {
                skipped = true;
                continue;
            }
            if lower == "ну" && tokens.peek().is_some_and(|next| spoken(next).to_lowercase() == "это") {
                let next = tokens.next().unwrap();
                end += text[end..].find(next).unwrap() + next.len();
                skipped = true;
                continue;
            }
        }
        if !skipped || !result.is_empty() {
            result.push_str(gap);
        }
        result.push_str(token);
        skipped = false;
    }
    if !skipped {
        result.push_str(&text[end..]);
    }
    result
}

const CONTEXT_LIMIT: usize = 512;

#[derive(Default)]
pub struct CleanupOptions {
    pub enabled: bool,
}

/// Only finished text crosses this boundary. The owner keeps the pending request
/// until completion, Skip or cancellation, and ignores replies after taking it.
pub struct CleanupRequest {
    pub transcript: String,
    pub context: String,
}

impl CleanupOptions {
    pub fn request(&self, transcript: &str, context: &str) -> Option<CleanupRequest> {
        (self.enabled && !transcript.trim().is_empty()).then(|| CleanupRequest {
            transcript: transcript.to_owned(),
            context: crate::graphemes::head(context, CONTEXT_LIMIT).to_owned(),
        })
    }
}

impl CleanupRequest {
    pub fn skip(self) -> String {
        self.transcript
    }

    pub fn cancel(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hesitations_are_language_specific_and_leave_code_intact() {
        assert_eq!(strip_fillers("Um, use uh, enum um_id uh.rs `let um = 1`", "en-US"),
                   "use enum um_id uh.rs `let um = 1`");
        assert_eq!(strip_fillers("Ээ, ну это, проверь ну и это", "ru_RU"), "проверь ну и это");
        assert_eq!(strip_fillers("um, ээ", "de"), "um, ээ");
        assert_eq!(strip_fillers("um uh", "en"), "");
        assert_eq!(strip_fillers("a  b\n  c", "en"), "a  b\n  c");
    }

    #[test]
    fn correction_cues_are_whole_words() {
        assert!(is_correction_cue("Actually,", "en"));
        assert!(is_correction_cue("Точнее", "ru"));
        assert!(is_correction_cue("вернее", "ru"));
        assert!(!is_correction_cue("actually_valid", "en"));
        assert!(!is_correction_cue("точнее", "en"));
    }

    #[test]
    fn cleanup_requires_consent_and_skip_keeps_the_original() {
        let mut options = CleanupOptions::default();
        assert!(options.request("words", "private").is_none());
        options.enabled = true;
        assert!(options.request(" ", "private").is_none());
        let prefix = "a".repeat(CONTEXT_LIMIT - 1);
        let request = options.request(" um, words ", &format!("{prefix}e\u{301}more")).unwrap();
        assert_eq!(request.context, prefix);
        assert_eq!(request.skip(), " um, words ");
        options.request("words", "").unwrap().cancel();
    }
}
