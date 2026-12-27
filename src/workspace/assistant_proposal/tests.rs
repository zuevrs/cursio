use super::suggestion;

#[test]
fn plain_answers_need_no_special_language() {
    for reply in ["Use short labels.", "Группировать примеры по дате.", "Create another chat"] {
        assert_eq!(suggestion(reply).as_deref(), Some(reply));
    }
    for reply in ["", "> Use short labels.", "Use tabs\nMore text", "Save the password", "Use `git status`", "“Create another chat”"] {
        assert!(suggestion(reply).is_none());
    }
}

#[test]
fn the_original_message_stays_reviewed_after_edit_and_clear_in_its_own_project() {
    use super::{Reviewed, fingerprint, unavailable, user_source};
    use crate::assistant_memory::{source::propose_reply, store::Memory};
    use crate::testkit::assistant_memory::{people, source};
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = Memory::at(crate::testkit::assistants::place("message-preference"));
    let input = "List constraints before estimates";
    let reply = "Both sections are ready";
    let prompt = fingerprint(input);
    let answer = fingerprint(reply);
    let mut reviewed = Reviewed::default();
    let blocked = |reviewed: &Reviewed| unavailable(&memory.read(), reviewed, at.assistant(), at.project(), input);
    let propose = |book: &mut super::Book, now| propose_reply(book, &at, input, source("origin"), now, &prompt, &answer);
    assert!(!blocked(&reviewed));
    let id = memory.change(propose).unwrap();
    let shown = memory.read().get(&id).unwrap().clone();
    assert!(!shown.is_accepted());
    assert!(user_source(&shown));
    assert!(blocked(&reviewed));
    assert!(!unavailable(&memory.read(), &reviewed, &world.ola, &world.app, input));
    assert!(!unavailable(&memory.read(), &reviewed, &world.mira, &world.other_app, input));

    memory.change(|book, now| book.edit(&at, &id, shown.revision, "Include constraints in estimates", now)).unwrap();
    assert!(blocked(&reviewed));
    assert!(user_source(memory.read().get(&id).unwrap()));
    assert!(memory.change(|book, _| book.remove(&id, shown.revision)).is_err());
    assert!(blocked(&reviewed));
    reviewed.remember(at.assistant().as_str(), at.project().as_str(), fingerprint(&crate::assistant_memory::words::key(input)));
    memory.change(|book, _| Ok(book.clear(at.assistant(), at.project()))).unwrap();
    assert!(blocked(&reviewed));
    assert!(!blocked(&Reviewed::default()));
}
