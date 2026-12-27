//! Settings and the call menu share the device inventory. A missing preference
//! stays on disk so a reconnected device can supply it again.
use crate::voice::turns::Voice;

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && !id.chars().any(char::is_control)
}

fn usable(voice: &Voice) -> bool {
    !voice.skip && valid_id(&voice.id)
}

pub(crate) fn selected<'a>(voices: &'a [Voice], saved: &str) -> Option<&'a Voice> {
    voices.iter().find(|voice| usable(voice) && voice.id == saved.trim())
}

pub(crate) fn available(voices: &[Voice], language: &str) -> Vec<(String, String)> {
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<_> = voices.iter().filter(|voice| usable(voice) && seen.insert(&voice.id)).collect();
    // Break ties by token so a rescan in a different OS order cannot
    // swap the identities behind two otherwise identical menu entries.
    list.sort_by_cached_key(|voice| {
        (super::primary(&voice.language) != language, &voice.language, std::cmp::Reverse(voice.grade), &voice.name, &voice.id)
    });
    let mut labels = std::collections::HashSet::new();
    let mut counts = std::collections::HashMap::new();
    list.into_iter().map(|voice| {
        let name = display_name(&voice.name, &voice.id);
        let tag = voice.language.trim().replace('_', "-");
        let base = if tag.is_empty() { name } else { format!("{name} ({tag})") };
        // A provider can also supply a name that already ends with the
        // suffix generated for an earlier pair of matching display names.
        let count = counts.entry(base.clone()).or_insert(1);
        let mut label = base.clone();
        while !labels.insert(label.clone()) {
            *count += 1;
            label = format!("{base} · {count}");
        }
        (label, voice.id.clone())
    }).collect()
}

// SAPI tokens often end in a version number. Splitting on dots first
// would turn a saved Windows narrator into a single digit.
fn display_name(name: &str, id: &str) -> String {
    let raw = if name.trim().is_empty() { id } else { name.trim() };
    let token = raw.rsplit('\\').next().unwrap_or(raw);
    let short = if let Some(rest) = token.strip_prefix("TTS_MS_") {
        rest.split('_').nth(1).unwrap_or(token)
    } else if token.starts_with("com.apple.") {
        token.rsplit('.').next().unwrap_or(token)
    } else {
        token
    };
    // Keep the installed name, including provider and language variants.
    short.split_whitespace().collect::<Vec<_>>().join(" ")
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

    #[test]
    fn ambiguous_menu_names_keep_their_tokens_when_the_device_rescans() {
        let mut first = native("alpha", "es-MX");
        first.name = "Narrador".into();
        let mut second = first.clone();
        second.id = "beta".into();
        let mut injected = native("other", "");
        injected.name = format!("{} ({}) · 2", first.name, first.language);
        let mut inventory = [first, second, injected, native("a\rb", "es")];
        let entries = available(&inventory, "es");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries.iter().map(|(name, _)| name).collect::<std::collections::HashSet<_>>().len(), entries.len());
        inventory.reverse();
        assert_eq!(available(&inventory, "es"), entries);
    }
}
