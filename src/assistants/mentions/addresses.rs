//! The offer and Return must agree on which parts of a pasted draft are prose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Naming {
    pub at: usize,
    pub word: String,
    pub name: String,
}

fn after_quote(text: &str, end: char) -> Option<usize> {
    let mut escaped = false;
    for (at, ch) in text.char_indices() {
        if !escaped && ch == end {
            let next = at + ch.len_utf8();
            // An apostrophe between letters belongs to the quoted word.
            if matches!(end, '\'' | '’') && text[..at].chars().next_back().is_some_and(char::is_alphanumeric)
                && text[next..].chars().next().is_some_and(char::is_alphanumeric)
            {
                continue;
            }
            return Some(next);
        }
        escaped = !escaped && ch == '\\';
    }
    None
}

/// A shorter run, or a delimiter embedded in a sample, cannot close a
/// fenced block. Otherwise addresses later in the sample become recipients.
fn after_code(rest: &str, fence: &str, block: bool) -> Option<usize> {
    let mark = fence.chars().next()?;
    if block {
        let mut offset = 0;
        for line in rest.split_inclusive(['\r', '\n']) {
            let trimmed = line.trim();
            if offset > 0 && trimmed.starts_with(fence) && trimmed.trim_start_matches(mark).is_empty() {
                return Some(offset + line.len());
            }
            offset += line.len();
        }
        return None;
    }
    let mut offset = 0;
    while let Some(start) = rest[offset..].find(mark) {
        let begin = offset + start;
        offset = rest.len() - rest[begin..].trim_start_matches(mark).len();
        if offset - begin == fence.len() {
            return Some(offset);
        }
    }
    None
}

fn candidates(draft: &str) -> Vec<Naming> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut indent = true;
    while from < draft.len() {
        let begin = from;
        let mark = draft[begin..].chars().next().unwrap();
        from += mark.len_utf8();
        let boundary = draft[..begin].chars().next_back().is_none_or(char::is_whitespace);
        if indent && mark == '>' {
            from += draft[from..].find(['\r', '\n']).unwrap_or(draft.len() - from);
            continue;
        }
        if matches!(mark, '\r' | '\n') {
            indent = true;
            continue;
        }
        if mark.is_whitespace() {
            continue;
        }
        let line_start = indent;
        indent = false;
        if mark == '`' || (line_start && draft[begin..].starts_with("~~~")) {
            let rest = draft[begin..].trim_start_matches(mark);
            let fence = &draft[begin..draft.len() - rest.len()];
            let first_line = rest.split(['\r', '\n']).next().unwrap_or_default();
            let block = line_start && fence.len() >= 3 && !first_line.contains(mark);
            let Some(width) = after_code(rest, fence, block) else { break };
            from = draft.len() - rest.len() + width;
            indent = block;
            continue;
        }
        if mark != '@' {
            let end = match mark {
                '“' => '”', '«' => '»', '‘' => '’', '「' => '」', '『' => '』',
                '"' | '\'' if boundary || draft[..begin].ends_with(['(', '[', '{', ':', '=']) => mark,
                _ => continue,
            };
            // An unfinished quotation may still be receiving pasted lines.
            let Some(width) = after_quote(&draft[from..], end) else { break };
            from += width;
            continue;
        }
        if !boundary {
            continue;
        }
        let rest = &draft[from..];
        let name = if let Some(quoted) = rest.strip_prefix('"') {
            let Some(close) = quoted.find('"') else { break };
            from += close + 2;
            &quoted[..close]
        } else {
            let width = rest.find(char::is_whitespace).unwrap_or(rest.len());
            from += width;
            &rest[..width]
        };
        if name.contains(['@', '`']) || draft[from..].chars().next().is_some_and(|ch| !ch.is_whitespace()) {
            continue;
        }
        found.push(Naming { at: begin, word: draft[begin..from].to_owned(), name: name.to_owned() });
    }
    found
}

pub(crate) fn namings(draft: &str) -> Vec<Naming> {
    candidates(draft).into_iter().filter(|word| !word.name.is_empty()).collect()
}

pub(crate) fn chosen_word(draft: &str, range: &std::ops::Range<usize>) -> bool {
    // The menu can complete an unfinished quoted name at the caret.
    let Some(word) = draft.get(range.clone()) else { return false };
    if range.end == draft.len() && word.starts_with("@\"") && !word[2..].contains('"') {
        let closed = format!("{draft}\"");
        return candidates(&closed).iter().any(|item| item.at == range.start && item.at + item.word.len() == closed.len());
    }
    candidates(draft).iter().any(|item| item.at == range.start && item.word == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_literals_are_inert_in_both_entry_paths() {
        for literal in [
            "'we're asking @Vega later'", "‘we’re asking @Vega later’",
            "  > review @Vega later\r\n> @Vega", "'ask @Vega here'", "‘try @Vega again’",
            "「call @Vega later」", "~~~text\n@Vega\n~~~", r#"label="say \"yes\" @Vega next""#,
            "‘unfinished @Vega draft", "prefix “ask @Vega next", "mail@Vega", "@@Vega",
        ] {
            assert!(namings(literal).is_empty(), "{literal}");
            for (at, token) in literal.match_indices("@Vega") {
                assert!(!chosen_word(literal, &(at..at + token.len())), "{literal}");
            }
        }
    }

    #[test]
    fn embedded_delimiters_do_not_expand_the_group() {
        for sample in [
            "~~~~lang\n~~~\n@隼 x\n~~~~",
            "```\nexample ``` @隼 x\n```",
            "``a ``` @隼 x``",
        ] {
            let draft = format!("@Nox read\n{sample}\n@Sol");
            let at = draft.find("@隼").unwrap();
            assert!(!chosen_word(&draft, &(at..at + "@隼".len())));
            assert_eq!(namings(&draft).iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["Nox", "Sol"]);
        }
    }

    #[test]
    fn explicit_names_resume_after_quoted_lines() {
        let draft = "don't forward\n> @Elm check\n@\"Blue Fox\" @榆 'ignore @Elm here' @ELM";
        let names = namings(draft);
        assert_eq!(names.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Blue Fox", "榆", "ELM"]);
        for item in names {
            assert!(chosen_word(draft, &(item.at..item.at + item.word.len())));
        }
        for prefix in ["@", "@\"Blue"] {
            assert!(chosen_word(prefix, &(0..prefix.len())));
            assert!(namings(prefix).is_empty());
        }
    }
}
