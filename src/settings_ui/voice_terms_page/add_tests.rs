use super::*;

#[test]
fn new_word_survives_write_failures_and_undo_respects_later_edits() {
    let word = VoiceTerm { heard: "deep cue".into(), text: "DeepQ".into(), machine: None, project: None };
    let mut held = Held::default();
    let edit = held.add(word.clone(), String::new());
    held.refused();
    assert!(held.undo.is_none());
    assert_eq!(held.add(word.clone(), String::new()), edit);
    assert!(held.written([&edit]));
    assert_eq!(held.open, Some(word.clone()));
    let changed = VoiceTerm { text: "DeepQueue".into(), ..word.clone() };
    assert!(matches!(held.put_back(Some(&[changed])), Back::Moved(_)));
    let undo = TermEdit::Remove(word.clone());
    assert_eq!(held.put_back(Some(std::slice::from_ref(&word))), Back::Ask(undo.clone()));
    held.refused();
    assert_eq!(held.put_back(Some(&[word])), Back::Ask(undo.clone()));
    assert!(held.written([&undo]));
    assert!(held.open.is_none() && held.undo.is_none());
}
