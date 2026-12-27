//! Handing something to an assistant: the card says who and what before anything is sent, looking at it changes nothing, and a press on it is answered from what is true THEN, so that an assistant that
//! was put away, a Project that was taken back, an agent that was changed or one that was switched off between the choice and the press gets nothing.

use super::Fault;
use super::agent::{Facts, Next, Why};
use super::boundary::Denied;
use super::fixtures::{health, personal, place, seat, signed_in, store_at};
use super::handover::{File, MOST_SELECTION, Parcel, Preview, Stop, confirm, quoted, show, unquoted};
use super::id::AssistantId;
use super::permit::Refused;
use super::record::Draft;
use super::store::Store;
use std::path::PathBuf;

/// A store with a Project assistant of the folder `one`, and the folder.
fn world(tag: &str) -> (Store, PathBuf, PathBuf, AssistantId) {
    let top = crate::testkit::scratch::fresh(&format!("assistants-handover-{tag}"));
    let (one, two) = (top.join("one"), top.join("two"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let path = place(&format!("handover-{tag}"));
    let store = store_at(&path);
    let id = store.create(personal("Mira")).unwrap();
    store.allow_folder(&id, 1, &one).unwrap();
    (store, one, two, id)
}

fn parcel() -> Parcel {
    Parcel { words: "please review this".into(), selection: "fn main() {\n\n    run();\n}".into(), files: vec![File { path: "/work/notes.md".into(), bytes: 120 }] }
}

fn card(store: &Store, id: &AssistantId, folder: &std::path::Path) -> Preview {
    let mut draft = parcel();
    let file = folder.join("notes.md");
    std::fs::write(&file, b"review").unwrap();
    draft.files = vec![File { path: file.to_string_lossy().into_owned(), bytes: 6 }];
    show(&store.read(), id, "", folder, draft, &Facts::default()).unwrap()
}

#[test]
fn a_selection_goes_as_a_quote_that_gives_back_every_letter_of_it() {
    for text in ["one line", "two\nlines", "a\n\nblank in the middle", "> already quoted\n>> twice", "  leading spaces\n\ttab", "ends with a break\n", "\n"] {
        assert_eq!(unquoted(&quoted(text)), text, "{text:?}");
    }
    let one = Parcel { words: "see".into(), selection: "x\ny".into(), files: Vec::new() };
    assert_eq!(one.message(), "see\n\n> x\n> y");
    assert_eq!(Parcel { selection: "x".into(), ..Parcel::default() }.message(), "> x", "a selection alone has no words above it");
    assert_eq!(Parcel { words: "  just words  ".into(), ..Parcel::default() }.message(), "just words");
    assert!(Parcel::default().is_empty() && Parcel { words: " \n ".into(), ..Parcel::default() }.is_empty());
    assert!(!Parcel { files: vec![File { path: "a".into(), bytes: 0 }], ..Parcel::default() }.is_empty());
}

#[test]
fn the_card_says_who_gets_it_where_it_works_and_what_goes_and_changes_nothing() {
    let (store, one, _, id) = world("card");
    let before = store.read();
    let shown = show(&before, &id, "", &one.join("src"), parcel(), &Facts::default()).unwrap();
    assert_eq!(shown.cover.name, "Mira");
    assert_eq!(shown.cover.agent, super::lines::agent_name("claude"));
    assert_eq!(shown.cover.project, crate::os_fs::canonical(&one).unwrap().to_string_lossy());
    assert_eq!(shown.parcel, parcel());
    assert!(shown.unconfirmed, "with no facts at all the agent is not confirmed, and the card says so");
    let healthy = health("claude", signed_in());
    let sure = show(&before, &id, "", &one, parcel(), &Facts { health: Some(&healthy), ..Facts::default() }).unwrap();
    assert!(sure.cover.revision == shown.cover.revision);
    let after = store.read();
    assert_eq!(after.all(), before.all(), "showing a card opens no Thread, makes no binding and writes nothing");
    assert!(after.get(&id).unwrap().bindings.is_empty());
}

#[test]
fn an_assistant_that_is_not_allowed_here_gets_no_card() {
    let (store, _, two, id) = world("elsewhere");
    let refused = show(&store.read(), &id, "", &two, parcel(), &Facts::default());
    assert_eq!(refused, Err(Stop::Refused(Refused::Place(Denied::NotAllowed))));
    assert!(refused.unwrap_err().to_string().contains("not allowed"));
}

#[test]
fn a_press_hands_over_exactly_what_the_card_showed() {
    let (store, one, _, id) = world("press");
    let shown = card(&store, &id, &one);
    let sendable = confirm(&store.read(), &shown, "", &one, &Facts::default()).unwrap();
    assert_eq!(sendable.to, id);
    assert_eq!(sendable.message, shown.parcel.message());
    assert_eq!(sendable.files, shown.parcel.files);
    assert_eq!(sendable.cleared.folder, crate::os_fs::canonical(&one).unwrap());
    assert!(!sendable.message.contains("notes.md"), "a file goes as a file and its name is not made into words");
}

#[test]
fn nothing_to_hand_over_is_refused_at_the_press_and_so_is_a_selection_that_is_too_long() {
    let (store, one, _, id) = world("empty");
    let empty = show(&store.read(), &id, "", &one, Parcel::default(), &Facts::default()).unwrap();
    assert_eq!(confirm(&store.read(), &empty, "", &one, &Facts::default()), Err(Stop::Empty));
    let long = Parcel { selection: "x".repeat(MOST_SELECTION + 1), ..Parcel::default() };
    assert_eq!(show(&store.read(), &id, "", &one, long, &Facts::default()), Err(Stop::TooLong { most: MOST_SELECTION }));
    let exact = Parcel { selection: "x".repeat(MOST_SELECTION), ..Parcel::default() };
    assert!(show(&store.read(), &id, "", &one, exact, &Facts::default()).is_ok(), "what is not over the most is not cut");
}

#[test]
fn an_assistant_put_away_between_the_card_and_the_press_gets_nothing() {
    let (store, one, _, id) = world("archived");
    let shown = card(&store, &id, &one);
    store.archive(&id, store.read().get(&id).unwrap().revision).unwrap();
    let refused = confirm(&store.read(), &shown, "", &one, &Facts::default());
    assert!(matches!(refused, Err(Stop::Refused(Refused::Assistant(_)))), "{refused:?}");
    store.restore(&id, store.read().get(&id).unwrap().revision, None).unwrap();
    assert_eq!(confirm(&store.read(), &shown, "", &one, &Facts::default()), Err(Stop::Changed), "one that was put away and brought back is not the one that was shown: the card is shown again");
}

#[test]
fn a_project_taken_back_between_the_card_and_the_press_gets_nothing() {
    let (store, one, _, id) = world("revoked");
    let shown = card(&store, &id, &one);
    let project = store.read().get(&id).unwrap().allowed[0].project.clone();
    store.revoke_project(&id, store.read().get(&id).unwrap().revision, &project).unwrap();
    assert_eq!(confirm(&store.read(), &shown, "", &one, &Facts::default()), Err(Stop::Refused(Refused::Place(Denied::NotAllowed))));
}

#[test]
fn a_folder_that_was_taken_away_and_made_again_between_the_card_and_the_press_gets_nothing() {
    let (store, one, _, id) = world("remade");
    let shown = card(&store, &id, &one);
    std::fs::remove_dir_all(&one).unwrap();
    assert_eq!(confirm(&store.read(), &shown, "", &one, &Facts::default()), Err(Stop::Refused(Refused::Place(Denied::FolderMissing))));
    std::fs::create_dir_all(one.join("src")).unwrap();
    let again = confirm(&store.read(), &shown, "", &one, &Facts::default());
    assert!(matches!(again, Err(Stop::Refused(Refused::Place(Denied::ProjectChanged { .. })))), "{again:?}");
}

#[test]
fn an_agent_that_was_changed_or_switched_off_between_the_card_and_the_press_gets_nothing() {
    let (store, one, _, id) = world("agent");
    let shown = card(&store, &id, &one);
    let off = Facts { switched_off: true, ..Facts::default() };
    match confirm(&store.read(), &shown, "", &one, &off) {
        Err(Stop::Refused(Refused::Agent(stop))) => assert_eq!((stop.why, stop.next), (Why::SwitchedOff, Next::TurnOn)),
        other => panic!("{other:?}"),
    }
    // Another agent set up for it: what the card said of who gets it is not so any more.
    let revision = store.read().get(&id).unwrap().revision;
    store
        .edit(&id, revision, super::lifecycle::Edit { talks: Some(seat("codex")), ..Default::default() })
        .unwrap();
    assert_eq!(confirm(&store.read(), &shown, "", &one, &Facts::default()), Err(Stop::Changed));
    // And the card that is made again says the new agent.
    let fresh = card(&store, &id, &one);
    assert_eq!(fresh.cover.agent, super::lines::agent_name("codex"));
    assert!(confirm(&store.read(), &fresh, "", &one, &Facts::default()).is_ok());
}

#[test]
fn an_assistant_of_another_computer_or_of_another_file_gets_no_card() {
    let (store, one, _, _) = world("other");
    let remote = store.create(Draft { host: "other-computer".into(), ..personal("Remote") }).unwrap();
    assert_eq!(show(&store.read(), &remote, "", &one, parcel(), &Facts::default()), Err(Stop::Refused(Refused::Place(Denied::OtherComputer))));
    let theirs = store_at(&place("handover-other-file")).create(personal("Else")).unwrap();
    let shown = show(&store.read(), &theirs, "", &one, parcel(), &Facts::default());
    assert!(matches!(shown, Err(Stop::Refused(Refused::Assistant(Fault::Unknown(_))))), "{shown:?}");
}

#[test]
fn the_card_is_answered_the_same_for_each_of_three_stand_in_agents() {
    let top = crate::testkit::scratch::fresh("assistants-handover-three");
    let one = top.join("one");
    std::fs::create_dir_all(&one).unwrap();
    let store = store_at(&place("handover-three"));
    for key in ["claude", "codex", "omp"] {
        let id = store.create(Draft { talks: seat(key), ..personal(&format!("Helper {key}")) }).unwrap();
        store.allow_folder(&id, 1, &one).unwrap();
        let healthy = health(key, signed_in());
        let facts = Facts { health: Some(&healthy), ..Facts::default() };
        let shown = show(&store.read(), &id, "", &one, Parcel { words: "review".into(), ..Parcel::default() }, &facts).unwrap();
        assert_eq!(shown.cover.agent, super::lines::agent_name(key));
        let sent = confirm(&store.read(), &shown, "", &one, &facts).unwrap();
        assert_eq!((sent.to, sent.message), (id.clone(), shown.parcel.message()));
        // The agent that is not signed in is refused with what to do, for each of the three.
        let signed_out = health(key, crate::agents_health::Found { here: true, signed_in: Some(false), ..Default::default() });
        match confirm(&store.read(), &shown, "", &one, &Facts { health: Some(&signed_out), ..Facts::default() }) {
            Err(Stop::Refused(Refused::Agent(stop))) => assert_eq!((stop.why, stop.next), (Why::SignedOut, Next::SignIn), "{key}"),
            other => panic!("{key}: {other:?}"),
        }
    }
}

#[test]
fn confirmation_rechecks_the_source_and_every_attachment() {
    let (store, one, other, id) = world("attachment-scope");
    let facts = Facts::default();
    let shown = card(&store, &id, &one);

    assert_eq!(confirm(&store.read(), &shown, "", &one.join("src"), &facts), Err(Stop::Changed));
    let path = PathBuf::from(&shown.parcel.files[0].path);
    std::fs::rename(&path, other.join("saved")).unwrap();
    assert!(confirm(&store.read(), &shown, "", &one, &facts).is_err());
    std::fs::write(&path, b"longer draft").unwrap();
    assert!(confirm(&store.read(), &shown, "", &one, &facts).is_err());
    let mut updated = shown.parcel.clone();
    updated.files[0].bytes = std::fs::metadata(&path).unwrap().len();
    let fresh = show(&store.read(), &id, "", &one, updated.clone(), &facts).unwrap();
    assert!(confirm(&store.read(), &fresh, "", &one, &facts).is_ok());
    updated.files.push(File { path: other.join("saved").to_string_lossy().into_owned(), bytes: 6 });
    let outside = show(&store.read(), &id, "", &one, updated, &facts).unwrap();
    assert!(matches!(confirm(&store.read(), &outside, "", &one, &facts), Err(Stop::Refused(Refused::Place(Denied::NotAllowed)))));
}

#[test]
fn a_same_tick_regrant_after_restart_needs_a_fresh_card() {
    let path = place("handover-same-tick");
    let store = store_at(&path);
    let id = store.create(personal("Editor")).unwrap();
    let folder = crate::testkit::scratch::fresh("handover-regrant");
    let project = store.allow_folder(&id, 1, &folder).unwrap().project;
    let shown = card(&store, &id, &folder);
    let before = store.read().get(&id).unwrap().last_withdrawal();
    let reopened = store_at(&path);
    reopened.revoke_project(&id, 2, &project).unwrap();
    let facts = Facts::default();
    assert!(confirm(&store.read(), &shown, "", &folder, &facts).is_err());
    reopened.allow_folder(&id, 3, &folder).unwrap();
    assert_eq!(confirm(&store.read(), &shown, "", &folder, &facts), Err(Stop::Changed));
    assert_ne!(store.read().get(&id).unwrap().last_withdrawal(), before);
    let next = card(&reopened, &id, &folder);
    assert!(confirm(&store.read(), &next, "", &folder, &facts).is_ok());
}

#[test]
fn the_review_belongs_to_one_recipient_and_one_selection_until_send() {
    use super::handover::verify_draft;
    let (store, one, _, id) = world("file-dispatch");
    let sibling = store.create(personal("Editor")).unwrap();
    store.allow_folder(&sibling, 1, &one).unwrap();
    let shown = card(&store, &id, &one);
    let facts = Facts::default();
    let snapshot = store.read();
    let mut switched = shown.clone();
    switched.cover = show(&snapshot, &sibling, "", &one, shown.parcel.clone(), &facts).unwrap().cover;
    assert_eq!(confirm(&snapshot, &switched, "", &one, &facts), Err(Stop::Changed));
    let mut omitted = shown.clone();
    omitted.parcel.files.clear();
    assert_eq!(confirm(&snapshot, &omitted, "", &one, &facts), Err(Stop::Changed));

    let ready = confirm(&snapshot, &shown, "", &one, &facts).unwrap();
    assert_eq!(ready.to, id);
    let paths = vec![ready.files[0].path.clone()];
    let path = PathBuf::from(&paths[0]);
    let saved = path.metadata().unwrap().modified().unwrap();
    let dispatch = || verify_draft(&store.read(), &shown, &one, &facts, &paths);
    assert!(dispatch().is_ok());
    let unexpected = vec![one.join("different").to_string_lossy().into_owned()];
    assert_eq!(verify_draft(&snapshot, &shown, &one, &facts, &unexpected), Err(Stop::Changed));
    std::fs::rename(&path, one.join("original")).unwrap();
    std::fs::write(&path, b"edited").unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(saved).unwrap();
    assert_eq!(path.metadata().unwrap().modified().unwrap(), saved);
    assert_eq!(dispatch(), Err(Stop::Changed));
    assert_eq!(confirm(&snapshot, &shown, "", &one, &facts), Err(Stop::Changed));
    assert!(verify_draft(&snapshot, &shown, &one, &facts, &[]).is_ok());
    let fresh = show(&snapshot, &id, "", &one, shown.parcel.clone(), &facts).unwrap();
    for _ in 0..2 {
        assert!(verify_draft(&snapshot, &fresh, &one, &facts, &paths).is_ok());
    }
    store.revoke_project(&id, snapshot.get(&id).unwrap().revision, fresh.project_id()).unwrap();
    assert!(verify_draft(&store.read(), &fresh, &one, &facts, &paths).is_err());
    assert!(show(&store.read(), &sibling, "", &one, shown.parcel, &facts).is_ok());
}

#[test]
fn a_placeholder_cannot_become_an_approved_empty_file_or_a_relative_reference() {
    let (store, one, _, id) = world("empty-chip");
    let facts = Facts::default();
    let path = one.join("empty");
    let mut draft = Parcel::default();
    draft.files.push(File { path: path.to_str().unwrap().into(), bytes: 0 });
    let missing = show(&store.read(), &id, "", &one, draft.clone(), &facts).unwrap();
    std::fs::File::create(&path).unwrap();
    assert!(confirm(&store.read(), &missing, "", &one, &facts).is_err());
    let saved = show(&store.read(), &id, "", &one, draft.clone(), &facts).unwrap();
    assert!(confirm(&store.read(), &saved, "", &one, &facts).is_ok());
    for name in [PathBuf::from("empty"), one.join("src/../empty"), one.join("src")] {
        draft.files[0].path = name.to_string_lossy().into_owned();
        let invalid = show(&store.read(), &id, "", &one, draft.clone(), &facts).unwrap();
        assert!(confirm(&store.read(), &invalid, "", &one, &facts).is_err());
    }
}

#[cfg(unix)]
#[test]
fn redirecting_a_parent_after_startup_invalidates_the_draft() {
    use super::handover::verify_draft;
    let (store, one, two, id) = world("redirect-draft");
    let facts = Facts::default();
    let shown = card(&store, &id, &one.join("src"));
    let paths = vec![shown.parcel.files[0].path.clone()];
    let dispatch = || verify_draft(&store.read(), &shown, &one.join("src"), &facts, &paths);
    assert!(dispatch().is_ok());
    std::fs::rename(one.join("src"), one.join("saved")).unwrap();
    std::fs::write(two.join("src/notes.md"), b"secret").unwrap();
    std::os::unix::fs::symlink(two.join("src"), one.join("src")).unwrap();
    assert!(dispatch().is_err());
    std::fs::remove_file(one.join("src")).unwrap();
    std::fs::rename(one.join("saved"), one.join("src")).unwrap();
    assert!(dispatch().is_ok());
}

#[test]
fn the_draft_needs_a_local_source_and_a_readable_file_on_the_last_press() {
    use super::handover::verify_draft;
    let (store, one, _, id) = world("last-read");
    let shown = card(&store, &id, &one);
    let facts = Facts::default();
    let snapshot = store.read();
    let paths = vec![shown.parcel.files[0].path.clone()];
    let path = PathBuf::from(&paths[0]);
    assert!(show(&snapshot, &id, "", std::path::Path::new(""), shown.parcel.clone(), &facts).is_err());
    assert!(confirm(&snapshot, &shown, "another-host", &one, &facts).is_err());
    let check = || verify_draft(&snapshot, &shown, &one, &facts, &paths);
    assert!(check().is_ok());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let saved = path.metadata().unwrap().permissions();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0)).unwrap();
        let unreadable = std::fs::File::open(&path).is_err();
        let blocked = check().is_err();
        std::fs::set_permissions(&path, saved).unwrap();
        assert!(!unreadable || blocked);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Hold the writer first. A review has to be able to read, even when
        // asking for the size and file number is allowed.
        let parcel = shown.parcel.clone();
        drop(shown);
        let writer = std::fs::OpenOptions::new().write(true).share_mode(0).open(&path).unwrap();
        let locked = show(&snapshot, &id, "", &one, parcel, &facts).unwrap();
        assert!(confirm(&snapshot, &locked, "", &one, &facts).is_err());
        drop(writer);
    }
    let fresh = show(&snapshot, &id, "", &one, Parcel {
        files: vec![File { path: paths[0].clone(), bytes: path.metadata().unwrap().len() }],
        ..Parcel::default()
    }, &facts).unwrap();
    assert!(verify_draft(&snapshot, &fresh, &one, &facts, &paths).is_ok());
}
