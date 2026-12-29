//! A session that an agent lists and that has never had a turn: OpenCode's `session/new` makes one at once and calls it `New session - <ISO time>`
//! until its first prompt names it. Such a row has nothing to go back to, so the Sessions panel and the search leave it out, and a Thread that was
//! asked to go back to one shows the ordinary room, not "Previous messages aren't shown here".

use super::*;
use crate::sessions::Product;

const PLACEHOLDER: &str = "New session - 2026-11-14T20:21:03.817Z";

fn said_in(agent: &str, id: &str, title: &str) -> Said {
    Said { agent: agent.into(), id: id.into(), cwd: "/work/app".into(), title: Some(title.into()), at: Some(1_700_000_000) }
}

fn cache(agent: &str, sessions: Vec<Said>) -> Cache {
    Cache { agent: agent.into(), root: "/work/app".into(), machine: None, when: 1_000, sessions }
}

#[test]
fn a_stored_list_with_a_placeholder_and_a_real_session_lists_the_real_one() {
    let kept = cache("OpenCode", vec![said_in("OpenCode", "ses_empty", PLACEHOLDER), said_in("OpenCode", "ses_real", "Fix the parser")]);
    let roots = vec![PathBuf::from("/work/app")];
    let none: HashSet<&str> = HashSet::new();
    let ids = |rows: Vec<Said>| rows.into_iter().map(|said| said.id).collect::<Vec<_>>();
    assert_eq!(ids(shown(std::slice::from_ref(&kept), &roots, &none, 12).rows), ["ses_real"], "the panel");

    let dir = std::env::temp_dir().join(format!("cursio-asked-placeholder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    save(&dir, &kept).expect("saved");
    let past = sessions_in(Product::OpenCode, &dir, &roots, crate::sessions::Reach::one("ses_empty"));
    assert!(past.is_empty(), "asked for by its id, the search still does not list it: {past:?}");
    let all = sessions_in(Product::OpenCode, &dir, &roots, crate::sessions::Reach::ALL);
    assert_eq!(all.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["ses_real"], "the list of the card");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_placeholder_title_is_the_cards_word_and_only_opencodes_and_only_in_its_shape() {
    let says = |title: &str| Product::OpenCode.spec().asked_sessions.is_some_and(|store| store.is_placeholder(title));
    assert!(says(PLACEHOLDER));
    assert!(says("New session - 2026-11-14T20:21:03Z"), "no milliseconds");
    assert!(says("  New session - 2026-11-14T20:21:03.817Z  "), "spaces around");
    // A title that a person's first words made is never taken for it, even when it begins alike.
    for title in ["New session", "New session - ", "New session - tomorrow", "New session - 2026-11-14", "Fix the New session - 2026-11-14T20:21:03.817Z", "New session - 2026-11-14T20:21:03.817Z and more"] {
        assert!(!says(title), "{title:?}");
    }
    // The other agents list nothing as a placeholder: none was seen in their stored lists.
    for product in [Product::Cursor, Product::Dsh, Product::Gemini] {
        let store = product.spec().asked_sessions.expect("an agent that is asked");
        assert!(!store.is_placeholder(PLACEHOLDER), "{product:?}");
    }
}

#[test]
fn a_session_listed_under_a_placeholder_has_no_content_and_a_real_title_has() {
    let dir = std::env::temp_dir().join(format!("cursio-asked-placeholder-content-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = Path::new("/work/app");
    save(&dir, &cache("OpenCode", vec![said_in("OpenCode", "ses_empty", PLACEHOLDER), said_in("OpenCode", "ses_real", "Fix the parser")])).expect("saved");
    assert!(!has_content(&dir, "OpenCode", root, "ses_empty"), "named by OpenCode's own placeholder: nothing was said in it");
    assert!(has_content(&dir, "OpenCode", root, "ses_real"));
    // Another agent that lists the same words keeps them as a title: the card decides, not the words.
    save(&dir, &cache("Cursor Agent", vec![said_in("Cursor Agent", "c1", PLACEHOLDER)])).expect("saved");
    assert!(has_content(&dir, "Cursor Agent", root, "c1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_lookup_that_decides_the_room_of_a_resumed_thread_says_no_for_a_placeholder_and_yes_for_a_real_title() {
    // `chat_states::state_of` gives `Silent` only where this says the session has something in it (and `Plain`, the ordinary room, where it says no).
    let dir = std::env::temp_dir().join(format!("cursio-asked-placeholder-room-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cwd = Path::new("/work/app");
    save(&dir, &cache("OpenCode", vec![said_in("OpenCode", "ses_empty", PLACEHOLDER), said_in("OpenCode", "ses_real", "Fix the parser")])).expect("saved");
    let store = Product::OpenCode.spec().asked_sessions.expect("OpenCode is asked");
    let held = |id: &str| store.has_content(&dir, "OpenCode", cwd, id);
    assert!(!held("ses_empty"), "the room is the ordinary one: the mark, the name, the folder");
    assert!(held("ses_real"), "the sentence `Previous messages aren't shown here` stays for a session that has a real title");
    let _ = std::fs::remove_dir_all(&dir);
}
