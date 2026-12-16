//! A language by its tag: the way Windows writes it (`ru-RU`), the way the Mac's side of a conversation asks for it (`ru_RU`), and the numbers that SAPI names the language of a
//! recognizer with (`409;9`). Only what is needed to tell whether a recognizer is for the language that was asked for.

use std::fmt;

/// A language, and the region of it where there is one: `ru-RU`, `en-US`, `ru`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tag {
    language: String,
    region: Option<String>,
}

impl Tag {
    /// Reads `ru-RU`, `ru_RU`, `RU-ru`, `ru`. A script (`zh-Hans-CN`) and what a system's locale adds (`ru_RU.UTF-8`, `de-DE@euro`, `en-US-u-ca-gregory`) are let go of. What is not a
    /// language (`auto`, the empty text, a single letter) is none: the system's own is meant then.
    pub fn parse(text: &str) -> Option<Tag> {
        let mut parts = text.trim().split(['-', '_', '.', '@']).filter(|part| !part.is_empty());
        let language = parts.next()?;
        if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        let mut region = None;
        for part in parts {
            let letters = part.chars().all(|c| c.is_ascii_alphabetic());
            if part.len() == 4 && letters {
                continue;
            }
            if (part.len() == 2 && letters) || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())) {
                region = Some(part.to_ascii_uppercase());
            }
            break;
        }
        Some(Tag { language: language.to_ascii_lowercase(), region })
    }

    /// The language by itself: `ru`.
    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    /// How near `other` is to this one when this is what was asked for: 0 for another language, 1 for the same language where the region is not the same (or where one of them names
    /// none), 2 for the same language and the same region.
    pub fn closeness(&self, other: &Tag) -> u8 {
        if self.language != other.language {
            0
        } else if self.region == other.region {
            2
        } else {
            1
        }
    }

    /// The tag of a number of Windows' locales (`0x0419` is `ru-RU`). A number that is a language only (`0x19`) names no region, and one that is not known names nothing.
    pub fn from_lcid(lcid: u32) -> Option<Tag> {
        const LOCALES: &[(u32, &str)] = &[
            (0x0409, "en-US"),
            (0x0809, "en-GB"),
            (0x0c09, "en-AU"),
            (0x1009, "en-CA"),
            (0x4009, "en-IN"),
            (0x0419, "ru-RU"),
            (0x0407, "de-DE"),
            (0x040c, "fr-FR"),
            (0x040a, "es-ES"),
            (0x0c0a, "es-ES"),
            (0x080a, "es-MX"),
            (0x0410, "it-IT"),
            (0x0411, "ja-JP"),
            (0x0412, "ko-KR"),
            (0x0804, "zh-CN"),
            (0x0404, "zh-TW"),
            (0x0416, "pt-BR"),
            (0x0816, "pt-PT"),
            (0x0422, "uk-UA"),
            (0x0415, "pl-PL"),
            (0x0413, "nl-NL"),
        ];
        const LANGUAGES: &[(u32, &str)] = &[
            (0x09, "en"),
            (0x19, "ru"),
            (0x07, "de"),
            (0x0c, "fr"),
            (0x0a, "es"),
            (0x10, "it"),
            (0x11, "ja"),
            (0x12, "ko"),
            (0x04, "zh"),
            (0x16, "pt"),
            (0x22, "uk"),
            (0x15, "pl"),
            (0x13, "nl"),
        ];
        if let Some((_, tag)) = LOCALES.iter().find(|(known, _)| *known == lcid) {
            return Tag::parse(tag);
        }
        LANGUAGES.iter().find(|(known, _)| *known == lcid & 0x3ff).and_then(|(_, tag)| Tag::parse(tag))
    }

    /// The languages that SAPI names for a recognizer in its `Language` attribute: locale numbers in hexadecimal with a `;` between (`409;9` is US English and English). The ones that are
    /// not known are left out, and none is named twice.
    pub fn from_sapi(text: &str) -> Vec<Tag> {
        let mut tags: Vec<Tag> = Vec::new();
        for part in text.split(';') {
            let digits = part.trim().trim_start_matches("0x");
            if let Some(tag) = u32::from_str_radix(digits, 16).ok().and_then(Tag::from_lcid)
                && !tags.contains(&tag)
            {
                tags.push(tag);
            }
        }
        tags
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.region {
            Some(region) => write!(f, "{}-{region}", self.language),
            None => f.write_str(&self.language),
        }
    }
}
