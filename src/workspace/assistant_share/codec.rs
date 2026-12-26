//! Each field has a four-digit UTF-8 byte count. No escaping, optional tail or
//! extension map. Even a cut in the last field invalidates the entire line.
const PREFIX: &str = "cursio:role:v2/";
const LIMITS: [usize; 3] = [1024, 4096, 4096];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Words {
    pub agent: String,
    pub name: String,
    pub role: String,
    pub instructions: String,
}

// Even a built-in alias can be a private executable name. Only exact card keys travel.
pub(super) fn portable(key: &str) -> bool {
    !key.is_empty() && key.len() <= 32 && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && crate::vendors::all().iter().any(|vendor| vendor.spec().key == key)
}

fn private_path(value: &str) -> bool {
    value.contains('\\') || value.contains(":/") || value.contains("~/")
        || value.match_indices('/').any(|(at, _)| value[..at].chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '=' | '(' | '[' | '"' | '\'' | '`' | ':')))
}

// Do not display rejected text even in the local preview. Check spaced
// credential labels too, before they can cross a clipboard boundary.
pub(super) fn safe_text(value: &str) -> bool {
    if private_path(value) || crate::typeahead::looks_secret(value) {
        return false;
    }
    // A delimiter can hide a key prefix from the whitespace-based detector.
    if value.split([':', ',', ';', '(', '[', '{', '"', '\'', '`']).any(crate::report::is_key_shape) {
        return false;
    }
    let lower: String = value.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_lowercase()).collect();
    !["apikey", "cookie:", "authorization:", "privatekey", "accesskey", "signin:"]
        .iter().any(|label| lower.contains(label))
}

impl Words {
    pub fn fields(&self) -> [&str; 3] {
        [&self.name, &self.role, &self.instructions]
    }

    pub fn toggled(&self, source: &Self, index: usize) -> Self {
        let mut next = self.clone();
        let field = match index {
            0 => &mut next.name,
            1 => &mut next.role,
            2 => &mut next.instructions,
            3 => &mut next.agent,
            _ => return next,
        };
        if field.is_empty() {
            *field = if index == 3 { source.agent.clone() } else { source.fields()[index].to_owned() };
        } else {
            field.clear();
        }
        next
    }

    fn valid(&self) -> bool {
        let fields = self.fields();
        fields.iter().any(|s| !s.is_empty()) && fields.into_iter().zip(LIMITS).all(|(s, limit)| {
            s.len() <= limit && safe_text(s) && s.trim() == s && !s.chars().any(|c| {
                c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
            })
        })
    }

    pub fn encode(&self) -> Option<String> {
        if !self.valid() {
            return None;
        }
        let mut line = if self.agent.is_empty() {
            PREFIX.to_owned()
        } else {
            if !portable(&self.agent) {
                return None;
            }
            format!("cursio:role:v3/{}/", self.agent)
        };
        for field in self.fields() {
            line.push_str(&format!("{:04x}", field.len()));
            line.push_str(field);
        }
        Some(line)
    }

    pub fn decode(text: &str) -> Option<Self> {
        if text.len() > PREFIX.len() + 45 + LIMITS.iter().sum::<usize>() {
            return None;
        }
        let mut words = Self::default();
        let mut rest = if let Some(body) = text.strip_prefix("cursio:role:v3/") {
            let (agent, tail) = body.split_once('/')?;
            if !portable(agent) {
                return None;
            }
            words.agent = agent.into();
            tail
        } else {
            text.strip_prefix(PREFIX)?
        };
        for (field, limit) in [&mut words.name, &mut words.role, &mut words.instructions].into_iter().zip(LIMITS) {
            let (size, tail) = rest.split_at_checked(4)?;
            if !size.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')) {
                return None;
            }
            let len = usize::from_str_radix(size, 16).ok()?;
            if len > limit {
                return None;
            }
            let (value, tail) = tail.split_at_checked(len)?;
            *field = value.to_owned();
            rest = tail;
        }
        (rest.is_empty() && words.valid()).then_some(words)
    }
}

/// Cloned menu callbacks share a single delivery, including reentrant clicks.
pub(super) struct Once<T>(std::rc::Rc<std::cell::Cell<Option<T>>>);

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Once<T> {
    pub fn new(value: T) -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(Some(value))))
    }

    pub fn take(&self) -> Option<T> {
        self.0.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_unicode_and_one_delivery() {
        let words = Words { agent: String::new(), name: "👩🏽‍💻".into(), role: "A:b/日本語".into(), instructions: "e\u{301}  «/0000»".into() };
        let line = words.encode().unwrap();
        let pending = Once::new(Words::decode(&line));
        assert_eq!(pending.clone().take(), Some(Some(words)));
        assert_eq!(pending.take(), None);
        for (end, _) in line.char_indices() {
            assert!(Words::decode(&line[..end]).is_none());
        }
        for tail in [" ", "\n", "/host", "0000", "?permissions=all"] {
            assert!(Words::decode(&format!("{line}{tail}")).is_none());
        }
        for bad in ["0001é00000000", "+001a00000000", "000000000000", "ffff", "0001\000000000", "0003\u{202e}00000000"] {
            assert!(Words::decode(&format!("{PREFIX}{bad}")).is_none());
        }
        assert!(Words::decode(&line.replace("v2/", "v3/")).is_none());
    }

    #[test]
    fn only_selected_fields_survive() {
        let source = Words { agent: String::new(), name: "Ada".into(), role: "Check".into(), instructions: "Ask first".into() };
        for mask in 0..8 {
            let mut selected = Words::default();
            for index in 0..3 {
                if mask & (1 << index) != 0 {
                    selected = selected.toggled(&source, index);
                }
            }
            if mask == 0 {
                assert!(selected.encode().is_none());
                continue;
            }
            let line = selected.encode().unwrap();
            for (index, field) in source.fields().into_iter().enumerate() {
                assert_eq!(line.contains(field), mask & (1 << index) != 0);
                assert_eq!(selected.toggled(&source, index).toggled(&source, index), selected);
            }
            assert_eq!(Words::decode(&line), Some(selected));
        }
    }

    #[test]
    fn recipient_can_recreate_only_a_public_agent() {
        let mut words = Words { agent: "codex".into(), role: "Review".into(), ..Words::default() };
        let line = words.encode().unwrap();
        assert_eq!(Words::decode(&line), Some(words.clone()));
        for private in ["", "Codex", "local-profile", "codex?access=all", "../codex"] {
            assert!(Words::decode(&line.replace("/codex/", &format!("/{private}/"))).is_none());
        }
        for path in ["Read /Users/me/code", r"C:\private", "root=~/work", "file:///tmp/x"] {
            words.instructions = path.into();
            assert!(words.encode().is_none());
            assert_eq!(Words::decode(&words.toggled(&words, 2).encode().unwrap()).unwrap().agent, "codex");
        }
    }

    #[test]
    fn byte_limits_on_both_paths() {
        let mut words = Words { agent: String::new(), name: "é".repeat(512), role: "字".repeat(1365), instructions: "🙂".repeat(1024) };
        assert_eq!(Words::decode(&words.encode().unwrap()), Some(words.clone()));
        words.name.push('x');
        assert!(words.encode().is_none());
        assert!(Words::decode(&format!("{PREFIX}0401{}00000000", words.name)).is_none());
        assert!(Words::decode(&"x".repeat(100_000)).is_none());
    }
}

/// Only the exact reviewed snapshot may be consumed or cleared.
pub(super) fn still_current(reviewed: Option<&str>, clipboard: Option<&str>) -> bool {
    reviewed.is_some() && reviewed == clipboard
}

#[cfg(test)]
mod delivery {
    use super::*;

    #[test]
    fn replacement_cancel_retry_and_independent_copies() {
        let source = Words { name: "Ada".into(), role: "Review".into(), instructions: "Ask first".into(), ..Words::default() };
        let line = source.encode().unwrap();
        let other = Words { role: "Plan".into(), ..source.clone() }.encode().unwrap();
        let preview = Words::decode(&line).unwrap();
        let reviewed = preview.encode();
        for changed in [None, Some(""), Some(other.as_str())] {
            assert!(!still_current(reviewed.as_deref(), changed));
        }
        assert!(!still_current(None, None));
        let cancelled = Once::new(preview);
        drop(cancelled);
        let mut recipients = Vec::new();
        for name in ["Ada 2", "Ada 3"] {
            let pending = Once::new(Words::decode(&line).unwrap());
            let mut draft = pending.clone().take().unwrap();
            assert!(still_current(draft.encode().as_deref(), Some(&line)));
            draft.name = name.into();
            recipients.push(draft);
            assert!(pending.take().is_none());
        }
        recipients[0].role.clear();
        assert_eq!(recipients[1].role, source.role);
        assert_eq!(Words::decode(&line).unwrap(), source);
    }
}

pub(super) fn unsupported(text: &str) -> bool {
    text.strip_prefix("cursio:role:v").and_then(|body| body.split_once('/')).is_some_and(|(version, _)| {
        !matches!(version, "1" | "2" | "3") && !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit())
    })
}

#[cfg(test)]
mod rejection {
    use super::*;

    #[test]
    fn refuse_credentials_and_future_extensions_before_preview() {
        for value in ["API key: example", "Cookie : sample", "Authorization : Basic abc", "Read /tmp/private", "private key = value", "key:ghp_012345678901234567890"] {
            let line = format!("{PREFIX}00000000{:04x}{value}", value.len());
            assert!(Words::decode(&line).is_none());
            assert!(Words { instructions: value.into(), ..Words::default() }.encode().is_none());
        }
        let line = format!("{PREFIX}00000001A0000");
        assert!(!unsupported(&line));
        for version in ["0", "4", "03", "999"] {
            let other = line.replace("v2/", &format!("v{version}/"));
            assert!(unsupported(&other));
            assert!(Words::decode(&other).is_none());
        }
    }
}
