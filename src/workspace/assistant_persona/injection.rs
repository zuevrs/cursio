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
        crate::assistants::persona_save::save(&store, &mira.id, one.revision, one.role.clone(), rules).unwrap();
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
