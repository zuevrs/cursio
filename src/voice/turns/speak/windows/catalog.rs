//! What SAPI says of a voice, read as the facts that the choice of a voice goes by (`Voice`). These are plain functions on text and run anywhere: nothing here asks the system.
//!
//! SAPI names the languages of a voice by locale numbers in hexadecimal (`409` is English of the US), most specific first and joined by `;`. A voice whose numbers name no language that is known
//! here cannot be matched to the language of a reply, so it is not offered to read one.

use super::super::{Grade, Voice};

/// A voice as its token in SAPI describes it.
pub(super) struct Token<'a> {
    /// The id of the token, which the voice is asked for by.
    pub id: &'a str,
    pub name: &'a str,
    /// The `Language` attribute of the token: locale numbers in hexadecimal, joined by `;` (`409;9`).
    pub languages: &'a str,
    /// It is the voice that this PC uses when it is not told which.
    pub default: bool,
}

/// The locales that the voices of a PC are made for, with the tag of each: language and place.
const PLACES: &[(u32, &str)] = &[
    (0x0401, "ar-SA"),
    (0x0402, "bg-BG"),
    (0x0403, "ca-ES"),
    (0x0404, "zh-TW"),
    (0x0405, "cs-CZ"),
    (0x0406, "da-DK"),
    (0x0407, "de-DE"),
    (0x0408, "el-GR"),
    (0x0409, "en-US"),
    (0x040A, "es-ES"),
    (0x040B, "fi-FI"),
    (0x040C, "fr-FR"),
    (0x040D, "he-IL"),
    (0x040E, "hu-HU"),
    (0x0410, "it-IT"),
    (0x0411, "ja-JP"),
    (0x0412, "ko-KR"),
    (0x0413, "nl-NL"),
    (0x0414, "nb-NO"),
    (0x0415, "pl-PL"),
    (0x0416, "pt-BR"),
    (0x0418, "ro-RO"),
    (0x0419, "ru-RU"),
    (0x041A, "hr-HR"),
    (0x041B, "sk-SK"),
    (0x041D, "sv-SE"),
    (0x041E, "th-TH"),
    (0x041F, "tr-TR"),
    (0x0421, "id-ID"),
    (0x0422, "uk-UA"),
    (0x0423, "be-BY"),
    (0x0424, "sl-SI"),
    (0x042A, "vi-VN"),
    (0x0439, "hi-IN"),
    (0x0449, "ta-IN"),
    (0x044A, "te-IN"),
    (0x0804, "zh-CN"),
    (0x0807, "de-CH"),
    (0x0809, "en-GB"),
    (0x080A, "es-MX"),
    (0x080C, "fr-BE"),
    (0x0813, "nl-BE"),
    (0x0816, "pt-PT"),
    (0x0C01, "ar-EG"),
    (0x0C04, "zh-HK"),
    (0x0C07, "de-AT"),
    (0x0C09, "en-AU"),
    (0x0C0A, "es-ES"),
    (0x0C0C, "fr-CA"),
    (0x1009, "en-CA"),
    (0x100C, "fr-CH"),
    (0x1409, "en-NZ"),
    (0x1809, "en-IE"),
    (0x1C09, "en-ZA"),
    (0x4009, "en-IN"),
];

/// The languages by the number that Windows gives each (the low ten bits of a locale), for a locale that has no place of its own above.
const LANGUAGES: &[(u32, &str)] = &[
    (0x01, "ar"),
    (0x02, "bg"),
    (0x03, "ca"),
    (0x04, "zh"),
    (0x05, "cs"),
    (0x06, "da"),
    (0x07, "de"),
    (0x08, "el"),
    (0x09, "en"),
    (0x0A, "es"),
    (0x0B, "fi"),
    (0x0C, "fr"),
    (0x0D, "he"),
    (0x0E, "hu"),
    (0x0F, "is"),
    (0x10, "it"),
    (0x11, "ja"),
    (0x12, "ko"),
    (0x13, "nl"),
    (0x14, "nb"),
    (0x15, "pl"),
    (0x16, "pt"),
    (0x18, "ro"),
    (0x19, "ru"),
    (0x1B, "sk"),
    (0x1D, "sv"),
    (0x1E, "th"),
    (0x1F, "tr"),
    (0x20, "ur"),
    (0x21, "id"),
    (0x22, "uk"),
    (0x23, "be"),
    (0x24, "sl"),
    (0x25, "et"),
    (0x26, "lv"),
    (0x27, "lt"),
    (0x29, "fa"),
    (0x2A, "vi"),
    (0x2B, "hy"),
    (0x2F, "mk"),
    (0x37, "ka"),
    (0x39, "hi"),
    (0x3F, "kk"),
    (0x45, "bn"),
    (0x46, "pa"),
    (0x47, "gu"),
    (0x49, "ta"),
    (0x4A, "te"),
    (0x4B, "kn"),
    (0x4C, "ml"),
    (0x4E, "mr"),
    (0x53, "km"),
    (0x54, "lo"),
    (0x55, "my"),
    (0x5B, "si"),
    (0x61, "ne"),
];

/// The voice that a token is, or none where the token names no language that is known.
pub(super) fn voice_of(token: &Token<'_>) -> Option<Voice> {
    let language = locales(token.languages).find_map(tag_of)?;
    Some(Voice { id: token.id.to_string(), name: token.name.to_string(), language, grade: Grade::Compact, skip: false, preferred: token.default })
}

/// The locale numbers of a `Language` attribute, in the order that it lists them. What is not a number is passed over.
fn locales(listed: &str) -> impl Iterator<Item = u32> + '_ {
    listed.split(';').filter_map(|part| {
        let part = part.trim();
        let digits = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")).unwrap_or(part);
        // A locale is a language number of sixteen bits; what Windows puts above them is the order of sorting.
        u32::from_str_radix(digits, 16).ok().map(|number| number & 0xFFFF)
    })
}

/// The tag of a locale: its place where that is known, else its language; none for a language that is not known.
fn tag_of(locale: u32) -> Option<String> {
    if let Some((_, tag)) = PLACES.iter().find(|(number, _)| *number == locale) {
        return Some((*tag).to_string());
    }
    let language = locale & 0x3FF;
    LANGUAGES.iter().find(|(number, _)| *number == language).map(|(_, tag)| (*tag).to_string())
}
