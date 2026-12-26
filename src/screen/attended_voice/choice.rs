//! Resolve a complete turn against one observation. Keep no references between
//! turns. An ordinal without a role needs an explicit clarification from the host.
#[derive(Debug, PartialEq)]
pub(super) enum Choice {
    Pending,
    Clarify,
    Target { role: &'static str, name: String, ordinal: Option<usize> },
}

pub(super) fn parse(text: &str) -> Option<Choice> {
    let phrase = text.trim();
    // A correction replaces a pointing, never an action. Parse the replacement
    // alone before building any request for the original target.
    for marker in [" no ", " нет ", " actually ", " точнее ", " вернее "] {
        if let Some((before, after)) = phrase.rsplit_once(marker)
            && matches!(simple(before), Some(Choice::Target { .. } | Choice::Pending))
        {
            return Some(simple(after).unwrap_or(Choice::Clarify));
        }
    }
    simple(phrase)
}

fn simple(mut phrase: &str) -> Option<Choice> {
    for prefix in [
        "please ", "пожалуйста ", "а ", "теперь ", "now ", "and then ", "then ", "нет ", "no ", "i meant ",
        "я имел в виду ", "я имела в виду ", "can you ", "could you ", "можешь ",
        "show me ", "show ", "where is ", "wheres ", "покажи мне ", "покажи ", "где тут ", "где ", "the ",
    ] {
        if let Some(rest) = phrase.strip_prefix(prefix) {
            phrase = rest;
        }
    }
    if matches!(phrase, "it" | "that one" | "that" | "ее" | "его" | "это" | "ее покажи" | "его покажи") {
        return Some(Choice::Pending);
    }
    let (first, rest) = phrase.split_once(' ').unwrap_or((phrase, ""));
    let ordinal = match first {
        "first" | "первую" | "первая" | "первое" => Some(1),
        "second" | "вторую" | "вторая" | "второе" => Some(2),
        "third" | "третью" | "третья" | "третье" => Some(3),
        "last" | "последнюю" | "последняя" | "последнее" => Some(0),
        _ => None,
    };
    if ordinal.is_some() {
        phrase = rest;
        if matches!(phrase, "" | "one") {
            return Some(Choice::Clarify);
        }
    }
    let (noun, label) = phrase.split_once(' ').unwrap_or((phrase, ""));
    let role = match noun {
        "button" | "кнопка" | "кнопку" => "button",
        "field" | "поле" => "textfield",
        "link" | "ссылка" | "ссылку" => "link",
        "tab" | "вкладку" | "вкладка" => "tab",
        "error" | "ошибка" | "ошибку" if ordinal.is_some() => "error",
        _ => return None,
    };
    let name = label.strip_prefix("called ").or_else(|| label.strip_prefix("с названием ")).unwrap_or(label);
    if name.split_whitespace().any(|w| matches!(w, "and" | "then" | "or" | "и" | "или" | "потом" | "затем" | "не" | "not")) {
        return Some(Choice::Clarify);
    }
    Some(Choice::Target { role, name: name.into(), ordinal })
}

#[derive(Debug, PartialEq)]
pub(super) enum Miss {
    Missing,
    Ambiguous,
}

pub(super) fn select(mut items: Vec<String>, ordinal: Option<usize>) -> Result<String, Miss> {
    match ordinal {
        None if items.len() > 1 => Err(Miss::Ambiguous),
        Some(0) => items.pop().ok_or(Miss::Missing),
        position => items.into_iter().nth(position.unwrap_or(1) - 1).ok_or(Miss::Missing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_turn_uses_only_the_supplied_candidates() {
        let pair = || vec!["a".into(), "b".into()];
        assert_eq!(select(pair(), None), Err(Miss::Ambiguous));
        assert_eq!(select(pair(), Some(2)).unwrap(), "b");
        assert_eq!(select(vec!["new".into()], Some(2)), Err(Miss::Missing));
        assert_eq!(select(vec!["new".into()], Some(0)).unwrap(), "new");
        assert_eq!(select(Vec::new(), Some(0)), Err(Miss::Missing));
    }

    #[test]
    fn corrections_replace_the_target_and_sequences_never_queue_input() {
        for phrase in ["нет вторую кнопку", "no the second button", "and then the second button"] {
            assert_eq!(parse(phrase), Some(Choice::Target { role: "button", ordinal: Some(2), name: String::new() }));
        }
        assert_eq!(parse("button save no the second button"), parse("the second button"));
        assert_eq!(parse("покажи кнопку сохранить точнее ссылку помощь"), parse("ссылку помощь"));
        assert_eq!(parse("button save no click it"), Some(Choice::Clarify));
        assert_eq!(parse("а теперь ее"), Some(Choice::Pending));
        assert_eq!(parse("the second one"), Some(Choice::Clarify));
        assert_eq!(parse("show me the button save and then click it"), Some(Choice::Clarify));
        assert_eq!(parse("do not click the button"), None);
        assert_eq!(parse("no the link help"), Some(Choice::Target { role: "link", ordinal: None, name: "help".into() }));
    }
}
