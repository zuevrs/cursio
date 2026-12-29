use super::*;
use serde_json::json;

#[test]
fn inspection_requires_an_exact_thread_and_rejects_extra_arguments() {
    for verb in ["active", "queued", "memory"] {
        assert_eq!(command(&[verb.into(), "--json".into()]), 2);
        assert_eq!(command(&[verb.into(), "--assistant".into(), "incomplete".into()]), 2);
    }
}

#[test]
fn journal_totals_never_include_another_scope_or_entry_text() {
    let log = json!([
        {"assistant":"a","project":"p","at":7,"text":"private"},
        {"assistant":"b","project":"p","at":11},
        {"assistant":"a","project":"q","at":17},
        {"assistant":"a","project":"p","at":3}
    ]);
    assert_eq!(journal_counts(Some(&log), "a", "p"), Some((2, 7)));
    assert_eq!(journal_counts(None, "a", "p"), Some((0, 0)));
    assert_eq!(journal_counts(Some(&json!({})), "a", "p"), None);
}

#[test]
fn inspecting_a_damaged_or_oversized_ledger_never_moves_it() {
    use crate::assistant_tasks::file::Doc;
    let scratch = crate::testkit::scratch::Scratch::new("inspect-ledger");
    let file = scratch.create().join("tasks.json");
    assert!(document(&file, 128, Doc::empty).is_some());
    assert!(!file.exists());
    for bytes in [b"{".as_slice(), br#"{"version":1,"operations":[]}"#.as_slice()] {
        std::fs::write(&file, bytes).unwrap();
        assert!(document(&file, 1, Doc::empty).is_none());
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
}

#[test]
fn the_same_local_target_is_required_for_all_three_inspections() {
    let scratch = crate::testkit::scratch::Scratch::new("inspect-local");
    let data = scratch.create();
    let mut world = crate::assistant_memory::fixtures::people();
    let binding = world.conversation_of_mira("private-session", "");
    let target = Target { assistant: world.mira.clone(), binding };
    let other = Target { assistant: world.pavel.clone(), binding: target.binding.clone() };
    for verb in ["active", "queued", "memory"] {
        let result = inspection(verb, &target, &world.all, data).unwrap();
        assert!(!result.to_string().contains("private-session"));
        assert!(inspection(verb, &other, &world.all, data).is_none());
    }
    world.all.close_binding(&target.assistant, &target.binding, 9).unwrap();
    assert!(inspection("active", &target, &world.all, data).is_none());
    assert_eq!(std::fs::read_dir(data).unwrap().count(), 0);
}
