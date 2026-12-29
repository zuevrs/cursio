//! A folder of its own that cannot be made (`sheet::settle_home`): the reason is the answer, the assistant stays as it was, and the same call goes on from there once the folder can be made, with no
//! second assistant and no Project that nobody named. The folder is refused by a FILE that stands where the folders of its own are made, which every system refuses the same way, and the file goes when
//! the test mends the matter. Real folders in a scratch place; nothing is started.

use super::Fault;
use super::fixtures::{place, store_at};
use super::id::AssistantId;
use super::sheet::{Fields, Form, Reach, may_settle_home, save, settle_home};
use super::store::{Store, is_home};
use std::path::PathBuf;

fn fields(name: &str) -> Fields {
    Fields { name: name.into(), agent: "claude".into(), ..Fields::empty(Reach::Personal, None) }
}

/// The place where the folders of its own are made: two folders above the one of any assistant.
fn homes_of(store: &Store) -> PathBuf {
    let any = AssistantId::parse(&format!("asst-{}", "1".repeat(32))).expect("the shape of an id");
    store.home_of(&any, "x").parent().and_then(|one| one.parent()).expect("two folders deep").to_path_buf()
}

/// A file stands where the folders of its own are made: no folder can be made below it.
fn refuse(store: &Store) {
    std::fs::write(homes_of(store), b"in the way").expect("a file in the way");
}

/// The file goes: the folders can be made again.
fn mend(store: &Store) {
    std::fs::remove_file(homes_of(store)).expect("the file goes");
}

/// What the system says of the folder of the assistant `id`, called `name`, as the window words it. Asked while the folder is refused: where it is not, this makes the folder.
fn why_of(store: &Store, id: &AssistantId, name: &str) -> String {
    let home = store.home_of(id, name);
    crate::io_words::why_at(&home, &crate::atomic_file::make_private_folders(&home).expect_err("the folder cannot be made"))
}

/// A folder that is a Project of the person's, as the disk names it.
fn project(tag: &str) -> PathBuf {
    let root = crate::testkit::scratch::fresh(&format!("assistants-home-refused-{tag}")).join("project");
    std::fs::create_dir_all(&root).expect("made");
    std::fs::canonicalize(root).expect("there")
}

#[test]
fn a_folder_of_its_own_that_cannot_be_made_is_answered_by_its_reason_and_the_assistant_stays_as_it_was() {
    let store = store_at(&place("home-refused"));
    let id = save(&store, &Form::New, &fields("ada"), "").unwrap();
    let before = store.read().get(&id).unwrap().clone();
    refuse(&store);
    let why = why_of(&store, &id, "ada");
    assert!(!why.is_empty(), "the system gives a reason");

    assert_eq!(settle_home(&store, &id), Err(Fault::Home(why.clone())), "the reason is the answer");
    let after = store.read().get(&id).unwrap().clone();
    assert!(after.allowed.is_empty(), "nothing is allowed to it: no folder, and no Project in its place");
    assert_eq!(after.revision, before.revision, "and nothing is written");
    assert!(may_settle_home(&after), "it may be given its folder once the folder can be made");
    assert_eq!(settle_home(&store, &id), Err(Fault::Home(why)), "asked again while the folder cannot be made, the answer is the same");
}

#[test]
fn once_the_folder_can_be_made_the_same_call_makes_it_for_the_same_assistant_and_no_second_one() {
    let store = store_at(&place("home-mended"));
    let id = save(&store, &Form::New, &fields("ada"), "").unwrap();
    refuse(&store);
    assert!(matches!(settle_home(&store, &id), Err(Fault::Home(_))));
    mend(&store);

    assert_eq!(settle_home(&store, &id), Ok(true), "the folder is made now");
    let kept = store.read().get(&id).unwrap().clone();
    assert!(kept.allowed.len() == 1 && is_home(&kept.allowed[0].root), "allowed in it alone: {:?}", kept.allowed);
    assert_eq!(store.read().active().count(), 1, "it is still the one assistant");
    assert_eq!(settle_home(&store, &id), Ok(false), "and a second folder is not made");
}

#[test]
fn a_sheet_that_made_an_assistant_saves_it_again_as_the_same_one_at_the_revision_it_left_and_not_as_a_new_one() {
    let store = store_at(&place("home-again"));
    let id = save(&store, &Form::New, &fields("ada"), "").unwrap();
    let left = store.read().get(&id).unwrap().revision;

    assert!(matches!(save(&store, &Form::New, &fields("ada"), ""), Err(Fault::NameTaken { .. })), "pressed as a new one again, its name is taken, and a changed name would make another");
    assert_eq!(save(&store, &Form::Edit { id: id.clone(), seen: left }, &fields("ada"), ""), Ok(id.clone()), "as the same assistant it is written again");
    assert_eq!(store.read().active().count(), 1, "and there is still one");
    assert_eq!(store.read().get(&id).unwrap().revision, left, "nothing of it changed, so nothing moved");
}

#[test]
fn a_change_to_no_project_whose_folder_cannot_be_made_leaves_the_project_taken_back_and_is_saved_again_at_its_new_revision() {
    let one = project("change");
    let store = store_at(&place("home-change"));
    let id = save(&store, &Form::New, &Fields { folders: vec![one.clone()], ..fields("ada") }, "").unwrap();
    let held = store.read().get(&id).unwrap().clone();
    assert_eq!(held.allowed.len(), 1, "it was allowed in the Project");
    refuse(&store);

    // The sheet takes the Project back: that is written, and with no Project and no folder the assistant has no place to work.
    let none = Fields { folders: Vec::new(), ..Fields::of(&held) };
    let opened_at = Form::Edit { id: id.clone(), seen: held.revision };
    assert_eq!(save(&store, &opened_at, &none, ""), Ok(id.clone()));
    let nowhere = store.read().get(&id).unwrap().clone();
    assert!(nowhere.allowed.is_empty() && may_settle_home(&nowhere), "the Project is taken back and nothing stands in its place");
    assert!(matches!(settle_home(&store, &id), Err(Fault::Home(_))), "its folder cannot be made");
    assert!(store.read().get(&id).unwrap().allowed.is_empty(), "and no Project of the person's is allowed in its place");

    // Saved again at the revision that the sheet was opened at it is out of date; at the revision that was left it is the same assistant, as it was.
    assert!(matches!(save(&store, &opened_at, &none, ""), Err(Fault::Stale { .. })));
    let left = Form::Edit { id: id.clone(), seen: nowhere.revision };
    assert_eq!(save(&store, &left, &none, ""), Ok(id.clone()));
    mend(&store);
    assert_eq!(settle_home(&store, &id), Ok(true));
    let kept = store.read().get(&id).unwrap().clone();
    assert!(kept.allowed.len() == 1 && is_home(&kept.allowed[0].root), "it works in its folder of its own alone: {:?}", kept.allowed);
    assert_eq!(store.read().active().count(), 1, "and it is still the one assistant");
}
