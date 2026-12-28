//! Drafts are immutable outside this module. Only the reviewed indices can
//! be applied, against the same Project, decisions and complete topic index.
use super::{Fault, book::{Book, review_policy}, journal::{Groups, normalized}, record::Decision, scope::Anchor, store::Memory};
use crate::atomic_file;
use serde::Serialize;
use serde_json::json;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) enum Action {
    RetireDuplicate(String),
    Move(String),
    Stale,
    Superseded(String),
    Conflict(String),
}

#[derive(Clone, Debug)]
pub(crate) struct TidyDraft {
    at: Anchor,
    revision: u64,
    groups: Groups,
    rows: Vec<Decision>,
    actions: Vec<(usize, Action)>,
}

fn subject(text: &str) -> Option<(&str, &str)> {
    let (key, value) = text.split_once([':', '='])?;
    (!key.trim().is_empty() && !value.trim().is_empty()).then_some((key.trim(), value.trim()))
}

fn contradiction(a: &str, b: &str) -> bool {
    ["do not ", "don't ", "never ", "не "].iter().any(|prefix| {
        a.strip_prefix(prefix) == Some(b) || b.strip_prefix(prefix) == Some(a)
    })
}

impl TidyDraft {
    pub(crate) fn analyze(book: &Book, at: Anchor, groups: Groups, now: u64, days: u64) -> Self {
        let mut rows = book.of(at.assistant(), at.project()).filter(|row| row.is_accepted()
            && super::words::clean(&row.text).is_ok_and(|clean| clean == row.text)).cloned().collect::<Vec<_>>();
        let protected = |row: &Decision| row.required || row.other.get("pinned").is_some_and(|v| v.as_bool() != Some(false));
        rows.sort_by(|a, b| b.changed.max(b.made).cmp(&a.changed.max(a.made)).then(a.id.cmp(&b.id)));
        let keys = rows.iter().map(|one| normalized(&one.text)).collect::<Vec<_>>();
        let mut actions = Vec::new();
        for (i, one) in rows.iter().enumerate() {
            let text = &keys[i];
            if !protected(one) && !text.is_empty() && let Some((_, keep)) = rows.iter().enumerate()
                .find(|(j, row)| (protected(row) || *j < i) && row.reach == one.reach && keys[*j] == *text)
            {
                actions.push((i, Action::RetireDuplicate(keep.text.clone())));
                continue;
            }
            if !groups.assignments.contains_key(one.id.as_str()) {
                let plain = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
                let line = format!(" {} ", plain(text));
                let mut matches = groups.names.iter().filter(|name| {
                    let token = plain(&normalized(name));
                    !token.is_empty() && line.contains(&format!(" {token} "))
                });
                if let Some(name) = matches.next() && matches.next().is_none() {
                    actions.push((i, Action::Move(name.clone())));
                }
            }
            if review_policy::marked(one) { continue; }
            let reason = (0..i).filter(|&j| rows[j].reach == one.reach).find_map(|j| {
                if contradiction(text, &keys[j]) {
                    Some(Action::Conflict(rows[j].text.clone()))
                } else if let (Some((a, x)), Some((b, y))) = (subject(text), subject(&keys[j])) && a == b && x != y {
                    Some(Action::Superseded(rows[j].text.clone()))
                } else { None }
            });
            if let Some(action) = reason.or_else(|| book.review_after(one, now, days).due.then_some(Action::Stale)) {
                actions.push((i, action));
            }
        }
        Self { at, revision: book.revision(), groups, rows, actions }
    }

    pub(crate) fn review(&self) -> impl Iterator<Item = (&Decision, &Action)> {
        self.actions.iter().map(|(i, action)| (&self.rows[*i], action))
    }

    fn apply(&self, book: &mut Book, at: &Anchor, groups: Groups, selected: &[usize], now: u64) -> Result<(), Fault> {
        if at != &self.at || book.revision() != self.revision || groups != self.groups || book.has_unread_rows()
            || self.rows.iter().any(|row| book.get(&row.id) != Some(row))
            || selected.is_empty() || selected.windows(2).any(|p| p[0] >= p[1])
        {
            return Err(Fault::Stale { revision: book.revision() });
        }
        let mut next = groups.clone();
        for &index in selected {
            let (i, action) = self.actions.get(index).ok_or(Fault::Scope("Unknown review item"))?;
            let row = &self.rows[*i];
            match action {
                Action::RetireDuplicate(_) => book.set_retired(at, row, true, now)?,
                Action::Move(name) => { next.assignments.insert(row.id.as_str().into(), name.clone()); }
                _ => book.mark_stale(at, &row.id, row.revision)?,
            }
        }
        if groups != next {
            book.set_groups(at.assistant(), &groups, &next, now)?;
        }
        book.append(json!({"kind":"tidy", "assistant":at.assistant(), "project":at.project(),
            "decisions":selected.iter().map(|&n| &self.rows[self.actions[n].0].id).collect::<Vec<_>>()}), now)?;
        book.dirty = true;
        Ok(())
    }
}

impl Memory {
    pub(crate) fn apply_tidy(&self, draft: &TidyDraft, selected: &[usize],
        current: impl FnOnce(&Book) -> Result<(Anchor, Groups), Fault>) -> Result<(), Fault>
    {
        let result = self.change(|book, now| {
            let (at, groups) = current(book)?;
            draft.apply(book, &at, groups, selected, now)
        });
        if let Err(fault) = result {
            // Keep the reviewed inputs, never a partial rewrite of the book.
            let record = json!({"revision":draft.revision, "assistant":draft.at.assistant(), "project":draft.at.project(),
                "rows":draft.rows, "actions":draft.actions, "selected":selected, "groups":draft.groups});
            let bytes = record.to_string();
            let name = format!("tidy-{}.salvage", crate::sha256::hex(bytes.as_bytes()));
            atomic_file::write(&self.file.with_file_name(name), bytes.as_bytes(), atomic_file::PRIVATE)
                .map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
            return Err(fault);
        }
        Ok(())
    }
}
