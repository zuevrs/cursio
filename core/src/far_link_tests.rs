//! What the far end says of a link (`Item::link`, `Item::target`): the list of a folder tells which of its entries are links, and where they lead, so that the files of another computer are
//! marked as the files of this one are. What is no link is said as it always was, so that an older window is told nothing that it does not know, and an older far end, which says
//! nothing of links, is read as before.

use super::*;
use crate::testkit::odd::Odd;
use std::path::PathBuf;

// MENDED to the new fact (the choice b5874: a link to a folder opens as a folder does): the far end said of a link to a folder that it is no folder ("a link to a folder is not
// followed"), and said nothing of where it leads. It is a folder and a link now, and has its target.
#[test]
fn the_list_of_a_folder_says_which_of_its_entries_are_links_and_where_they_lead_and_the_window_reads_it_so() {
    let odd = Odd::new("far-link-list");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real")).unwrap();
    std::fs::write(project.join("a.txt"), "x").unwrap();
    if !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    let told = answer(&Question::List { dir: text_of(&project) });
    let item = |name: &str| told.items.iter().find(|item| item.name == name).cloned().unwrap_or_else(|| panic!("{name} is listed: {:?}", told.items));
    let linked = item("to-real");
    assert_eq!((linked.dir, linked.link), (true, true), "a link to a folder is a folder that opens, and a link");
    assert!(linked.target.as_deref().is_some_and(|target| Path::new(target).ends_with("real")), "and it says where it leads: {linked:?}");
    assert_eq!(item("real"), Item { name: "real".into(), dir: true, link: false, target: None });
    assert_eq!(item("a.txt"), Item { name: "a.txt".into(), dir: false, link: false, target: None });
    // As the window has it after the line has been over the connection: the entries that are links are the same, with what they lead to.
    let line = serde_json::to_string(&told).unwrap();
    let read: Told = serde_json::from_str(&line).unwrap();
    let listing = read.listing(&project);
    let links: Vec<&str> = listing.entries.iter().filter(|entry| entry.link).map(|entry| entry.name.as_str()).collect();
    assert_eq!(links, ["to-real"]);
    let entry = listing.entries.iter().find(|entry| entry.link).unwrap();
    assert_eq!(entry.target, linked.target, "the window has the link's own words for where it leads");
    assert!(listing.entries.iter().filter(|entry| entry.dir && !entry.link).all(|entry| entry.target.is_none()), "a folder is no link: {listing:?}");
}

#[test]
fn an_item_that_is_no_link_is_said_as_it_always_was_and_a_far_end_that_says_nothing_of_links_is_read_as_before() {
    // What is no link has no word of it on the line.
    let plain = Item { name: "a.txt".into(), dir: false, link: false, target: None };
    assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"name":"a.txt","dir":false}"#);
    let linked = Item { name: "to-real".into(), dir: false, link: true, target: None };
    assert_eq!(serde_json::to_string(&linked).unwrap(), r#"{"name":"to-real","dir":false,"link":true}"#);
    // A link that says where it leads says it after the rest, and no sooner than it has to.
    let leading = Item { name: "ui".into(), dir: true, link: true, target: Some("../libs/ui".into()) };
    assert_eq!(serde_json::to_string(&leading).unwrap(), r#"{"name":"ui","dir":true,"link":true,"target":"../libs/ui"}"#);
    assert_eq!(serde_json::from_str::<Item>(&serde_json::to_string(&leading).unwrap()).unwrap(), leading);
    // An older far end says the folder or nothing, and none of its entries is a link.
    let older: Item = serde_json::from_str(r#"{"name":"src","dir":true}"#).unwrap();
    assert_eq!(older, Item { name: "src".into(), dir: true, link: false, target: None });
    let oldest: Item = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
    assert_eq!(oldest, Item { name: "x".into(), dir: false, link: false, target: None });
    // A newer one may say more of an item than this window reads, and the rest is let be, as it is of every answer.
    let told: Told = serde_json::from_str(r#"{"id":1,"items":[{"name":"l","link":true,"leads_to":"elsewhere"}]}"#).unwrap();
    assert_eq!(told.items, [Item { name: "l".into(), dir: false, link: true, target: None }]);
}

#[test]
fn where_a_far_item_leads_reaches_the_row_of_a_link_and_of_nothing_else() {
    let root = PathBuf::from("/cursio/far/away/app");
    let told = Told {
        items: vec![
            Item { name: "ui".into(), dir: true, link: true, target: Some("../libs/ui".into()) },
            Item { name: "src".into(), dir: true, link: false, target: Some("../elsewhere".into()) },
        ],
        ..Told::default()
    };
    let listing = told.listing(&root);
    let target_of = |name: &str| listing.entries.iter().find(|entry| entry.name == name).map(|entry| entry.target.clone());
    assert_eq!(target_of("ui"), Some(Some("../libs/ui".to_string())), "a link brings its words to its row");
    assert_eq!(target_of("src"), Some(None), "what is no link has none, whatever a far end says");
}
