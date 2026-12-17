//! The words of what may be allowed: nothing wider than a read or an edit in a Worktree can even be written down.

use super::scope::{Action, Actions, Class, Material};
use crate::assistant_tasks::record::{Access, Origin};

#[test]
fn a_task_that_changes_files_needs_to_read_them_too() {
    assert_eq!(Actions::of(Access::Read).list(), [Action::Read]);
    assert_eq!(Actions::of(Access::Edit).list(), [Action::Read, Action::EditInWorktree]);
}

#[test]
fn a_set_covers_what_is_inside_it_and_nothing_beyond() {
    let (read, edit) = (Actions::of(Access::Read), Actions::of(Access::Edit));
    assert!(edit.covers(read) && edit.covers(edit) && read.covers(read));
    assert!(!read.covers(edit), "a rule for reading does not cover editing");
    assert!(read.covers(Actions::default()), "nothing is covered by anything");
}

#[test]
fn a_set_is_kept_as_its_list_and_read_back_as_the_same_set() {
    let kept = serde_json::to_string(&Actions::of(Access::Edit)).unwrap();
    assert_eq!(kept, r#"["read","edit_in_worktree"]"#);
    assert_eq!(serde_json::from_str::<Actions>(&kept).unwrap(), Actions::of(Access::Edit));
    assert!(serde_json::from_str::<Actions>(r#"["read","merge"]"#).is_err(), "a word for merging does not exist, so a file that has one is not read");
    assert!(serde_json::from_str::<Actions>(r#"["publish"]"#).is_err());
}

#[test]
fn the_more_material_a_task_carries_the_higher_it_stands() {
    assert!(Material::Words < Material::Excerpts && Material::Excerpts < Material::Files);
}

#[test]
fn a_scheduled_run_is_of_its_automation_and_not_of_that_run() {
    let first = Origin::Scheduled { automation: "nightly".into(), run: "run-1".into() };
    let second = Origin::Scheduled { automation: "nightly".into(), run: "run-2".into() };
    assert_eq!(Class::of(&first), Class::of(&second));
    assert_ne!(Class::of(&first), Class::of(&Origin::OnDemand));
    assert_ne!(Class::of(&first), Class::of(&Origin::Scheduled { automation: "weekly".into(), run: "run-1".into() }));
}
