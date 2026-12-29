//! Clipboard transfers carry only reviewed words. Never import an owner,
//! a delivery mark, a source link or a rule that must be obeyed.
use super::{Fault, MOST_DECISIONS, book::Book, readd_guard::ReaddGuard, scope::Anchor, words};

const HEADER: &str = "# Cursio memory\n\n";

pub(crate) fn encode(rows: &[&str], markdown: bool) -> Option<String> {
    if rows.is_empty() || rows.iter().any(|text| !words::clean(text).is_ok_and(|clean| clean == *text)) {
        return None;
    }
    if !markdown {
        return serde_json::to_string_pretty(rows).ok();
    }
    let mut out = HEADER.to_owned();
    for row in rows {
        out.push_str("- ");
        out.push_str(&row.replace('\n', "\n  "));
        out.push('\n');
    }
    Some(out)
}

pub(crate) fn decode(raw: &str) -> Option<Vec<String>> {
    if raw.len() as u64 > super::file::READ_AT_MOST { return None }
    let input = raw.trim().replace("\r\n", "\n");
    let rows = if let Some(list) = input.strip_prefix(HEADER) {
        let mut rows = Vec::<String>::new();
        for line in list.lines() {
            if let Some(text) = line.strip_prefix("- ") {
                if rows.len() == MOST_DECISIONS { return None }
                rows.push(text.to_owned());
            } else {
                let last = rows.last_mut()?;
                last.push('\n');
                last.push_str(if line.is_empty() { "" } else { line.strip_prefix("  ")? });
            }
        }
        rows
    } else {
        serde_json::from_str::<Vec<String>>(&input).ok()?
    };
    if rows.is_empty() || rows.len() > MOST_DECISIONS { return None }
    rows.iter().map(|text| words::clean(text).ok()).collect()
}

/// Call inside Memory::change so a failed batch cannot leave a partial import.
pub(crate) fn merge(book: &mut Book, at: &Anchor, rows: &[String], now: u64) -> Result<usize, Fault> {
    let mut keys = book.of(at.assistant(), at.project()).map(|row| words::key(&row.text))
        .collect::<std::collections::BTreeSet<_>>();
    let mut count = 0;
    for text in rows {
        if keys.insert(words::key(text)) {
            ReaddGuard::new(book, at).check(text)?;
            book.save(at, text, None, now)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::fixtures::{memory_at, people, place};

    #[test]
    fn both_formats_preserve_bullets_paragraphs_and_unicode() {
        let rows = ["Сборка\n- nested\n\n# Notes", "Use \"stable\""];
        for markdown in [true, false] {
            let raw = encode(&rows, markdown).unwrap().replace('\n', "\r\n");
            assert_eq!(decode(&raw).unwrap(), rows);
        }
        assert!(decode("# Cursio memory\n\n- good\nbad").is_none());
        assert!(decode(r#"["ok", ""]"#).is_none());
    }

    #[test]
    fn rejected_import_rolls_back_and_duplicates_do_not_approve_proposals() {
        let world = people();
        let at = world.anchor(&world.ola, &world.app);
        let memory = memory_at(&place("import"));
        let id = memory.change(|book, now| {
            let old = book.save(&at, "Removed", None, now)?;
            book.remove(&old, 1)?;
            book.put_forward(&at, "Review", None, now)
        }).unwrap();
        assert!(memory.change(|book, now| merge(book, &at, &["New".into(), "Removed".into()], now)).is_err());
        assert_eq!(memory.read().all().len(), 1);
        assert_eq!(memory.change(|book, now| merge(book, &at, &["New".into(), "Review".into()], now)).unwrap(), 1);
        assert!(!memory.read().get(&id).unwrap().is_accepted());
    }
}
