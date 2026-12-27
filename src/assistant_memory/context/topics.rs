//! Group the optional decisions already offered for one delegation. Labels
//! can only narrow that list. Never open a topic document or a conversation.

use crate::assistants::id::{AssistantId, ProjectId};
use crate::handoff::recall::{self, Kind, Record, Unread};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Topic {
    pub name: String,
    pub key: String,
    pub members: Vec<(String, u64)>,
}

#[derive(Default)]
pub(crate) struct Offer {
    pub rows: Vec<Record>,
    pub topics: Vec<Topic>,
}

/// Always reread through the delegation keeper. The topic index is only
/// consulted after the recipient and the eligible decisions are known.
pub(crate) fn read<F: Fn(&str) -> Option<String>>(
    keeper: &dyn recall::Keeper,
    owner: &AssistantId,
    project: &ProjectId,
    labels: impl FnOnce() -> Result<F, Unread>,
) -> Result<Offer, Unread> {
    let ask = recall::Ask { project: Some(project.clone()), account: String::new(), thread: None };
    let picked = recall::pick(keeper.read_of(owner, &ask), &ask, &Default::default());
    if let Some(unread) = picked.unread() {
        return Err(unread.clone());
    }
    if picked.rows().is_empty() {
        return Ok(Offer::default());
    }
    let rows = picked.rows().iter().map(|one| one.record.clone()).collect();
    group(owner, project, rows, labels()?)
}

/// The keeper has already checked acceptance, owner, reach, redaction,
/// required rules and limits. The index supplies labels only for these ids.
/// Bind optional members to the whole visible group so a rename, move,
/// deletion or new member invalidates an old press and a saved preview.
/// Rules retain their independent identity and can never be toggled off here.
fn group(
    owner: &AssistantId,
    project: &ProjectId,
    mut rows: Vec<Record>,
    label: impl Fn(&str) -> Option<String>,
) -> Result<Offer, Unread> {
    let mut groups = BTreeMap::<String, Vec<usize>>::new();
    for (at, row) in rows.iter().enumerate() {
        if row.reach.project.as_ref().is_some_and(|scope| scope != project) || row.reach.account.is_some() {
            return Err(Unread { why: "The decision is outside this Project.".into() });
        }
        if row.kind == Kind::Memory && row.reach.project.is_some() && let Some(name) = label(&row.id) {
            groups.entry(name).or_default().push(at);
        }
    }

    let mut topics = Vec::new();
    // recall::pick orders records by kind and id. Lengths delimit arbitrary
    // user text. Only the fingerprint is kept beside the preview's ids.
    for (name, indices) in groups {
        let mut snapshot = String::new();
        let mut append = |value: &str| {
            snapshot.push_str(&value.len().to_string());
            snapshot.push(':');
            snapshot.push_str(value);
        };
        append(owner.as_str());
        append(project.as_str());
        append(&name);
        for &at in &indices {
            let row = &rows[at];
            append(&row.id);
            append(&row.revision.to_string());
            append(&row.text);
        }
        let stamp = crate::sha256::hex(snapshot.as_bytes());
        let mut members = Vec::new();
        for at in indices {
            let row = &mut rows[at];
            row.id.push('-');
            row.id.push_str(&stamp);
            members.push((row.id.clone(), row.revision));
        }
        topics.push(Topic { name, key: format!("topic-{stamp}"), members });
    }
    Ok(Offer { rows, topics })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::recall::Reach;

    fn note(project: &ProjectId, id: &str, text: &str) -> Record {
        Record {
            id: id.into(),
            revision: 1,
            kind: Kind::Memory,
            text: text.into(),
            reach: Reach { project: Some(project.clone()), account: None },
            origin: None,
        }
    }

    #[test]
    fn only_a_current_visible_group_can_replay_a_topic_press() {
        let owner = AssistantId::fresh(|_| false).unwrap();
        let other = AssistantId::fresh(|id| id == &owner).unwrap();
        let project = ProjectId::of("", std::path::Path::new("/delta"));
        let away = ProjectId::of("", std::path::Path::new("/gamma"));
        let a = note(&project, "a", "Pack the directory");
        let b = note(&project, "b", "Preserve the version");
        let mut rule = note(&project, "c", "Keep a local copy");
        rule.kind = Kind::Constraint;
        let grouped = |who: &AssistantId, rows, name: &str| {
            group(who, &project, rows, |id| (id != "d").then(|| name.to_owned())).unwrap()
        };
        let rows = vec![rule.clone(), a.clone(), b.clone(), note(&project, "d", "Unrelated")];
        let first = grouped(&owner, rows.clone(), "Shipping");
        let again = grouped(&owner, rows.clone(), "Shipping");
        assert_eq!(first.topics, again.topics);
        assert_eq!(first.topics[0].members.len(), 2);
        assert_eq!(first.rows[0], rule);
        assert_eq!(first.rows[3], rows[3]);
        let mut edited = rows.clone();
        edited[2].text.push_str(" in the archive");
        let mut less = rows.clone();
        less.remove(1);
        for fresh in [
            grouped(&owner, edited, "Shipping"),
            grouped(&owner, less, "Shipping"),
            grouped(&owner, rows.clone(), "Archive"),
            grouped(&other, rows.clone(), "Shipping"),
            group(&owner, &project, rows.clone(), |_| None).unwrap(),
        ] {
            assert!(fresh.topics.iter().all(|one| one.key != first.topics[0].key));
            assert!(fresh.rows.iter().all(|one| one.id != first.rows[2].id));
        }
        assert!(group(&owner, &away, rows, |_| Some("Shipping".into())).is_err());
        let mut confined = a;
        confined.reach.account = Some("separate".into());
        assert!(group(&owner, &project, vec![confined], |_| Some("Shipping".into())).is_err());
    }
}
