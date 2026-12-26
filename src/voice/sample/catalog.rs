//! Settings and the call menu share the device inventory. A missing preference
//! stays on disk so a reconnected device can supply it again.
use crate::voice::turns::Voice;

fn usable(voice: &Voice) -> bool {
    !voice.skip && !voice.id.is_empty() && voice.id.trim() == voice.id && !voice.id.contains('\0')
}

pub(crate) fn selected<'a>(voices: &'a [Voice], saved: &str) -> Option<&'a Voice> {
    voices.iter().find(|voice| usable(voice) && voice.id == saved.trim())
}

pub(crate) fn available(voices: &[Voice], language: &str) -> Vec<(String, String)> {
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<_> = voices.iter().filter(|voice| usable(voice) && seen.insert(&voice.id)).collect();
    list.sort_by_key(|voice| super::primary(&voice.language) != language);
    let mut labels = std::collections::HashMap::new();
    list.into_iter().map(|voice| {
        let name = display_name(&voice.name, &voice.id, language);
        let tag = voice.language.trim().replace('_', "-");
        let label = match (language, tag.as_str()) {
            ("ru", "ru-RU") => format!("{name} (русский)"),
            ("ru", "en-US") => format!("{name} (английский, США)"),
            ("ru", "en-GB") => format!("{name} (английский, Великобритания)"),
            ("en", "ru-RU") => format!("{name} (Russian)"),
            (_, "") => name,
            _ => format!("{name} ({tag})"),
        };
        // Some SAPI tokens share a display name, as do multiple grades
        // of a single macOS voice. Keep each choice distinguishable.
        let count = labels.entry(label.clone()).or_insert(0);
        *count += 1;
        let label = if *count > 1 { format!("{label} · {count}") } else { label };
        (label, voice.id.clone())
    }).collect()
}

// SAPI tokens often end in a version number. Splitting on dots first
// would turn a saved Windows narrator into a single digit.
fn display_name(name: &str, id: &str, language: &str) -> String {
    let raw = if name.trim().is_empty() { id } else { name.trim() };
    let token = raw.rsplit('\\').next().unwrap_or(raw);
    let short = if let Some(rest) = token.strip_prefix("TTS_MS_") {
        rest.split('_').nth(1).unwrap_or(token)
    } else if token.starts_with("com.apple.") {
        token.rsplit('.').next().unwrap_or(token)
    } else {
        token
    };
    let clean = short.trim_start_matches("Microsoft ").trim_end_matches(" Desktop");
    let short = if clean.is_empty() { id } else { clean };
    if language != "ru" {
        return short.to_string();
    }
    match short {
        "Milena" | "MILENA" => "Милена".into(),
        "YURI" | "Yuri" => "Юрий".into(),
        "IRINA" | "Irina" => "Ирина".into(),
        "PAVEL" | "Pavel" => "Павел".into(),
        _ => short.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// Resolve a saved device preference for display or playback only. A provider
/// token is never passed through to the OS without an exact inventory match.
pub(crate) fn current(voices: Option<&[Voice]>, saved: &str) -> String {
    voices.and_then(|list| selected(list, saved)).map(|voice| voice.id.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::turns::Grade;

    fn native(id: &str, tag: &str) -> Voice {
        Voice { id: id.into(), name: String::new(), language: tag.into(), grade: Grade::Compact, preferred: false, skip: false }
    }

    #[test]
    fn removal_and_return_preserve_the_exact_token_across_devices() {
        let pc = native(r"HKLM\Tokens\TTS_MS_RU-RU_IRINA_11.0", "ru_RU");
        let mac = native("com.apple.voice.compact.ru-RU.Milena", "ru-RU");
        let saved = pc.id.clone();
        assert!(selected(std::slice::from_ref(&mac), &saved).is_none());
        assert!(selected(&[], &saved).is_none());
        let installed = [mac, pc];
        assert_eq!(selected(&installed, &saved), Some(&installed[1]));
        assert_eq!(available(&installed, "ru")[1].1, saved);
    }

    #[test]
    fn repeated_enumeration_filters_invalid_and_hidden_entries_before_matching() {
        let mut hidden = native("hidden", "ru");
        hidden.skip = true;
        let en = native("one", "en-US");
        let voices = [hidden, native("", "ru"), en.clone(), en, native("two", "RU_ru")];
        assert!(selected(&voices, "hidden").is_none());
        for language in ["ru", "en", "ru"] {
            let options = available(&voices, language);
            assert_eq!(options.len(), 2);
            assert_eq!(options[0].1, if language == "ru" { "two" } else { "one" });
        }
    }

    #[test]
    fn the_device_fallback_never_uses_a_provider_name_or_a_different_token() {
        let mut voice = native("native", "ru-RU");
        voice.name = "same".into();
        let voices = [voice];
        assert!(current(None, "native").is_empty());
        assert!(current(Some(&voices), "same").is_empty());
        assert_eq!(current(Some(&voices), " native "), "native");
        assert!(current(Some(&[]), "native").is_empty());
        assert_eq!(current(Some(&voices), "native"), "native");
    }
}
