use crate::assistant_tasks::record::Access;
use crate::assistant_triggers::book::Book;
use crate::assistant_triggers::make::Edit;
use crate::assistant_triggers::record::{State, Trigger};
use crate::assistant_triggers::Fault;

/// Executed under the same store lock as Add. Scope and revision come from the
/// expanded row, never from a fresh lookup by position after a list refresh.
pub(crate) fn save_interval(book: &mut Book, seen: &Trigger, brief: Option<&str>, when: &str, now: i64) -> Result<(), Fault> {
    let current = book.get(&seen.id).ok_or_else(|| Fault::Unknown(seen.id.clone()))?;
    if current != seen || current.access != Access::Read || current.tz.is_some()
        || !matches!(current.state, State::Disabled | State::Paused { .. })
    {
        return Err(Fault::Stale { revision: current.revision });
    }
    if current.when == when {
        return Ok(());
    }
    if book.is_busy(&seen.id) {
        return Err(Fault::Busy);
    }
    let task = brief.unwrap_or(&seen.brief);
    if book.of_assistant(&seen.assistant).any(|other| {
        other.id != seen.id && other.project == seen.project && other.folder == seen.folder
            && other.access == seen.access && other.tz.is_none() && other.when == when
            && other.brief.trim() == task.trim() && !matches!(other.state, State::Done { .. })
    }) {
        return Err(Fault::Text(tr!("This Project already has this check-in. Review its status above. Your draft is still here.").to_string()));
    }
    let edit = Edit {
        when: Some(when.to_string()),
        name: brief.filter(|_| seen.name == super::name_of(&seen.brief)).map(super::name_of),
        brief: brief.map(str::to_string),
        ..Edit::default()
    };
    book.edit(&seen.id, seen.revision, edit, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_tasks::record::Caller;
    use crate::assistant_triggers::event::{WHEN_FILES, WHEN_FOUR_HOURS, WHEN_HOURLY};
    use crate::assistant_triggers::file::{Doc, Found, Loaded};
    use crate::assistant_triggers::make::{Draft, zone_of};
    use crate::assistants::id::{AssistantId, BindingId, ProjectId};

    #[test]
    fn changing_a_saved_check_in_does_not_arm_or_duplicate_it() {
        let mut book = Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing });
        let zone = zone_of(None).unwrap();
        let now = 1_800_000_000;
        let draft = Draft {
            assistant: AssistantId::fresh(|_| false).unwrap(),
            project: ProjectId::of("", std::path::Path::new("example")),
            folder: "example".into(),
            name: "test".into(),
            when: WHEN_FOUR_HOURS.into(),
            tz: None,
            brief: "original".into(),
            access: Access::Read,
            source: Caller {
                host: String::new(),
                agent: "fixture".into(),
                thread: "local".into(),
                binding: BindingId::fresh(|_| false),
            },
            quota: Default::default(),
        };
        let id = book.create(draft.clone(), now, &zone).unwrap();
        let seen = book.get(&id).unwrap().clone();
        let mut conflict = Draft { when: WHEN_FILES.into(), brief: "inspect".into(), ..draft };
        let other = book.create(conflict.clone(), now, &zone).unwrap();
        assert!(save_interval(&mut book, &seen, Some("inspect"), WHEN_FILES, now).is_err());
        assert_eq!(book.get(&id), Some(&seen));
        book.delete(&other, book.get(&other).unwrap().revision).unwrap();
        conflict.assistant = AssistantId::fresh(|id| id == &seen.assistant).unwrap();
        conflict.source.binding = BindingId::fresh(|_| false);
        conflict.source.thread = "separate".into();
        let separate = book.create(conflict, now, &zone).unwrap();
        let untouched = book.get(&separate).unwrap().clone();
        save_interval(&mut book, &seen, Some("inspect"), WHEN_FILES, now).unwrap();
        assert!(matches!(save_interval(&mut book, &seen, None, WHEN_HOURLY, now), Err(Fault::Stale { .. })));
        let saved = book.get(&id).unwrap().clone();
        assert_eq!(saved.source, seen.source);
        assert!(matches!(saved.state, State::Disabled));
        assert!(saved.approved.is_none() && !saved.trial_current());
        save_interval(&mut book, &saved, None, WHEN_FILES, now).unwrap();
        assert_eq!(book.get(&id), Some(&saved));
        assert_eq!(book.get(&separate), Some(&untouched));
        assert_eq!(book.all().len(), 2);
    }
}
