//! Presentation only. Claude's ACP capture (claude-background-command.jsonl) lists
//! several selection keys for one custom model. OpenCode's edit capture instead
//! pairs a provider / title with a provider/slug. Never infer a backend from a key.
fn readable(slug: &str) -> Option<String> {
    let (family, rest) = slug.split_once('-')?;
    if !family.starts_with(|c: char| c.is_ascii_lowercase())
        || !family.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        || !slug.contains(|c: char| c.is_ascii_digit())
        || rest.is_empty()
        || !rest.split('-').all(|part| {
            part.split('.').all(|segment| !segment.is_empty() && segment.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        })
    {
        return None;
    }
    let mut title = if family.len() <= 3 { family.to_ascii_uppercase() } else { capital(family) };
    for part in rest.split('-') {
        title.push(' ');
        title.push_str(&capital(part));
    }
    Some(title)
}

fn capital(token: &str) -> String {
    let mut word = token.to_string();
    word[..1].make_ascii_uppercase();
    word
}

pub(crate) fn display(name: &str, value: &str, group: &str) -> Option<String> {
    let name = name.trim();
    if let Some((base, suffix)) = name.rsplit_once(" (") {
        if base.starts_with("glm-") && suffix.strip_suffix(')') == Some(value) && !value.is_empty()
            && value.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return readable(base).map(|title| format!("{title} · {value}"));
        }
    }
    let (provider, id) = value.split_once('/').unwrap_or(("", value));
    let (label, model) = name.split_once(" / ").unwrap_or(("", name));
    let equivalent = |a: &str, b: &str| a.replace(' ', "-").eq_ignore_ascii_case(b);
    if model.is_empty() || !equivalent(model, id) || (!label.is_empty() && !equivalent(label, provider)) {
        return None;
    }
    // An id matching its label is common even for deliberately named models.
    // Only expand a bare slug for GLM, or a redundant provider / slug route.
    let slug = (model == id && id.starts_with("glm-")) || id.starts_with("hy4-");
    if label.is_empty() && !slug {
        return None;
    }
    let title = if slug { readable(id)? } else { model.to_owned() };
    if !label.is_empty() && !equivalent(group, provider) {
        return Some(format!("{label} / {title}"));
    }
    (title != name).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_an_id_does_not_make_a_provider_label_a_slug() {
        for id in ["gpt-5.4", "swe-2-medium", "gpt-5.2-codex", "custom-7"] {
            for name in [id.to_owned(), id.to_uppercase(), id.replace('-', " ")] {
                assert_eq!(display(&name, id, "").as_deref().unwrap_or(&name), name);
                let route = format!("OpenCode Go / {name}");
                assert_eq!(display(&route, &format!("opencode-go/{id}"), "opencode-go").as_deref(), Some(name.as_str()));
            }
        }
    }

    #[test]
    fn selection_keys_survive_a_shared_custom_model() {
        let titles: Vec<_> = ["opus", "sonnet", "haiku"].map(|key| {
            let title = display(&format!("glm-5.3-flash ({key})"), key, "").unwrap();
            assert!(title.contains(key) && title.contains("5.3"));
            title
        }).into_iter().collect();
        assert_ne!(titles[0], titles[1]);
        assert!(display("glm-5.3-flash (opus)", "other", "").is_none());
    }

    #[test]
    fn only_a_matching_route_can_lose_its_group_prefix() {
        let name = "OpenCode Go / Hy4 flash";
        let id = "opencode-go/hy4-flash";
        assert_eq!(display(name, id, "opencode-go"), display("hy4-flash", "hy4-flash", ""));
        assert!(display(name, "opencode-go/m0", "opencode-go").is_none());
        assert!(display(name, id, "").unwrap().contains('/'));
        assert!(display("Custom", id, "").is_none());
    }
}
