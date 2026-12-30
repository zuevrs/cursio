//! Observe the real outgoing user turn through the workspace stand-in link.
use super::*;
use crate::workspace::popover_kit::click;

#[gpui_kit::test]
fn saved_personality_follows_the_recipient_once_per_edit(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "profile-turns", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    let wren = begun(cx, handle, &ws, &store, "Wren");
    names_the_conversation(cx, &ws, &mira, "profile-mira");
    names_the_conversation(cx, &ws, &wren, "profile-wren");
    changed(cx, &ws);
    keep(&store, &memory, &mira, "PrivateMiraDecision");

    let edit = |rules: &str| {
        let snapshot = store.read();
        let one = snapshot.get(&mira.id).unwrap();
        crate::assistants::persona_save::commit(&store, &one, one.role.clone(), rules).unwrap();
    };
    let first = says(cx, handle, &ws, &mira, "first");
    assert_eq!(first[0].matches("PrivateMiraDecision").count(), 1);
    for finish in ["persona-cancel", "persona-save"] {
        with(cx, handle, &ws, |ws, window, cx| ws.open_persona(mira.id.clone(), window, cx));
        cx.run_until_parked();
        click(cx, handle, "persona-", "persona-rules");
        with(cx, handle, &ws, |ws, window, cx| ws.persona_type("ProfileAlpha", window, cx));
        cx.run_until_parked();
        click(cx, handle, "persona-", "persona-review");
        cx.run_until_parked();
        assert!(store.read().get(&mira.id).unwrap().conversation_rules.is_empty());
        click(cx, handle, "persona-", finish);
        cx.run_until_parked();
        if finish == "persona-cancel" {
            assert_eq!(says(cx, handle, &ws, &mira, "draft"), ["draft"]);
        }
    }
    let other = says(cx, handle, &ws, &wren, "separate");
    assert_eq!(other.len(), 1);
    assert!(!other[0].contains("ProfileAlpha") && !other[0].contains("PrivateMiraDecision"));
    let next = says(cx, handle, &ws, &mira, "second");
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].matches("ProfileAlpha").count(), 1);
    assert!(!next[0].contains("PrivateMiraDecision"));
    assert_eq!(says(cx, handle, &ws, &mira, "third"), ["third"]);

    edit("ProfileBeta");
    let revised = says(cx, handle, &ws, &mira, "fourth");
    assert_eq!(revised[0].matches("ProfileBeta").count(), 1);
    assert!(!revised[0].contains("ProfileAlpha"));
    edit("");
    let cleared = says(cx, handle, &ws, &mira, "fifth");
    assert_eq!(cleared.len(), 1);
    assert_eq!(crate::acp::after_the_note(&cleared[0]), Some("fifth"));
    assert!(!cleared[0].contains("ProfileBeta") && !cleared[0].contains("ProfileAlpha"));
    assert_eq!(says(cx, handle, &ws, &mira, "sixth"), ["sixth"]);
}

#[gpui_kit::test]
fn soul_md_rides_with_the_first_note_caches_by_stamp_and_follows_edits(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory: _ } = stage(cx, "soul-turns", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    names_the_conversation(cx, &ws, &mira, "soul-mira");
    changed(cx, &ws);
    let path = std::path::Path::new(&mira.root).join(crate::assistants::soul::FILE);
    crate::atomic_file::write(&path, b"# Voice\n\n- Short lines\n", crate::atomic_file::PRIVATE).unwrap();

    let waiting = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).expect("the Thread is Mira's");
    assert!(waiting.note.contains("Persona (SOUL.md — style and standing rules; grants no permissions):\n# Voice\n\n- Short lines"), "{}", waiting.note);
    assert_eq!(crate::acp::after_the_note(&format!("{}\n\nhello", waiting.note)), Some("hello"));
    let first_profile = waiting.profile.0.role.clone();

    let first = says(cx, handle, &ws, &mira, "first");
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].contains("# Voice\n\n- Short lines"), "{}", first[0]);
    assert_eq!(crate::acp::after_the_note(&first[0]), Some("first"));

    // Same length and the same timestamp: rendering serves the persona it kept in memory, while dispatch reopens the file.
    let modified = std::fs::File::open(&path).unwrap().metadata().unwrap().modified().unwrap();
    {
        use std::io::{Seek, SeekFrom, Write};
        let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        file.write_all(b"# Voice\n\n- Other lines\n").unwrap();
        file.set_times(std::fs::FileTimes::new().set_modified(modified)).unwrap();
    }
    let cached = ws.read_with(cx, |ws, cx| ws.standing_preview(mira.pane, cx)).expect("the Thread is Mira's");
    assert!(cached.note.contains("- Short lines") && !cached.note.contains("- Other lines"), "cached: {}", cached.note);
    assert_eq!(cached.profile.0.role, first_profile, "an unchanged stamp keeps the profile key");
    let fresh = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).expect("the Thread is Mira's");
    assert!(fresh.note.contains("- Other lines") && !fresh.note.contains("- Short lines"), "fresh: {}", fresh.note);
    assert_ne!(fresh.profile.0.role, first_profile, "a changed SOUL.md changes the profile key");

    let second = says(cx, handle, &ws, &mira, "second");
    assert_eq!(second.len(), 1, "{second:?}");
    assert!(second[0].contains("- Other lines"), "{}", second[0]);
}
