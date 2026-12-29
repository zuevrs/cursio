//! Scrub before logging, clipping or mirroring. Never include a parse error or the input in diagnostics.
use crate::report::{GONE, redact};
use serde_json::Value;

fn sensitive(key: &str) -> bool {
    let name: String = key.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect();
    matches!(name.as_str(), "auth" | "bearer" | "env" | "headers" | "key" | "pwd" | "session" | "signature")
        || ["authorization", "cookie", "apikey", "token", "secret", "password", "passwd", "privatekey", "credential", "accesskey"]
            .iter().any(|part| name.contains(part))
}

/// Drop whole subtrees, including unknown vendor headers and arbitrary environment names.
pub fn json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let named_secret = ["name", "key", "header"].iter()
                .any(|k| map.get(*k).and_then(Value::as_str).is_some_and(sensitive));
            for (key, item) in map {
                if sensitive(key) || (named_secret && key.eq_ignore_ascii_case("value")) {
                    *item = Value::String(GONE.into());
                } else {
                    json(item);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(json),
        Value::String(s) => *s = plain(s),
        _ => {}
    }
}

fn without_pem(mut rest: &str) -> String {
    let mut out = String::new();
    while let Some(start) = rest.find("-----BEGIN ") {
        out.push_str(&rest[..start]);
        out.push_str(GONE);
        rest = &rest[start + "-----BEGIN ".len()..];
        let Some((label, body)) = rest.split_once("-----") else { return out };
        if label.len() > 128 || label.contains(['\n', '\r']) {
            return out;
        }
        let Some((_, tail)) = body.split_once(&format!("-----END {label}-----")) else { return out };
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn line(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(ch) = rest.chars().next() {
        // Query names can themselves be encoded. Keep only the address.
        if ch == '?' && (rest.split_whitespace().next().is_some_and(|s| s.contains('=') || s.contains('%'))
            || out.contains("://"))
        {
            out.push('?');
            out.push_str(GONE);
            rest = rest.trim_start_matches(|c: char| !c.is_whitespace());
        } else if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_')).unwrap_or(rest.len());
            let (word, tail) = rest.split_at(end);
            let lower = word.to_ascii_lowercase();
            let after = tail.trim_start();
            if lower.starts_with("sk-") || lower.starts_with("ghp_") {
                out.push_str(GONE);
                rest = tail.trim_start_matches(|c: char| "._~+/=-".contains(c) || c.is_ascii_alphanumeric());
            } else if (lower == "bearer" && tail != after)
                || (sensitive(word) && after.trim_start_matches(['"', '\'']).trim_start().starts_with([':', '=']))
            {
                out.push_str(word);
                out.push(' ');
                out.push_str(GONE);
                break;
            } else {
                out.push_str(word);
                rest = tail;
            }
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

fn plain(input: &str) -> String {
    let clean = without_pem(input);
    let mut lines = String::with_capacity(clean.len());
    for (index, part) in clean.split('\n').enumerate() {
        if index != 0 {
            lines.push('\n');
        }
        lines.push_str(&line(part));
    }
    redact(&lines)
}

pub fn text(input: &str) -> String {
    if input.trim_start().starts_with(['{', '[']) && let Ok(mut value) = serde_json::from_str::<Value>(input) {
        json(&mut value);
        return value.to_string();
    }
    plain(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(input: &str) -> String {
        let clean = text(input);
        assert!(!clean.contains("canary"));
        assert!(text(&clean) == clean);
        clean
    }

    #[test]
    fn headers_and_short_tokens_do_not_need_a_provider_length_heuristic() {
        for input in ["authorization: Basic canary", "Proxy-Authorization: Bearer canary", "Cookie: a=1; sid=canary",
            "Set-Cookie: id=canary", "X-Api-Key : canary", "bEaReR\tcanary", "sk-canary", "ghp_canary",
            "https://example.test/a?opaque=canary&b=2", "https://example.test/?%74oken=canary",
            "https://u:canary@example.test/path", "failed: {\"accessToken\": \"canary\"",
        ] {
            check(input);
        }
    }

    #[test]
    fn removes_whole_pem_blocks_including_a_truncated_last_one() {
        let clean = check("ok -----BEGIN PRIVATE KEY-----\ncanary\n-----END PRIVATE KEY----- end\n-----BEGIN RSA PRIVATE KEY-----\ncanary");
        assert!(clean.starts_with("ok ") && clean.contains(" end"));
    }

    #[test]
    fn structured_mirrors_keep_safe_values_and_redact_containers_and_arrays() {
        let input = serde_json::json!({"servers":[{"name":"safe","headers":{"custom":"canary"},
            "env":{"CUSTOM":"canary"},"clientSecret":["canary"],"refresh_token":123,
            "url":"https://example.test/?key=canary","logs":["Bearer canary","ghp_canary",{"name":"Authorization","value":"canary"}]}]});
        let clean: Value = serde_json::from_str(&check(&input.to_string())).unwrap();
        assert_eq!(clean["servers"][0]["name"], "safe");
        assert_eq!(clean["servers"][0]["refresh_token"], GONE);
        assert_eq!(check("αβ file.rs:12\n"), "αβ file.rs:12\n");
    }
}
