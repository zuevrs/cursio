//! What the far end says of a link (`Item::link`): the list of a folder tells which of its entries are links, so that the files of another computer are marked as the files of this one
//! are. What is no link is said as it always was, so that an older window is told nothing that it does not know, and an older far end, which says nothing of links, is read as before.

use super::*;
use crate::testkit::odd::Odd;

#[test]
fn the_list_of_a_folder_says_which_of_its_entries_are_links_and_the_window_reads_it_so() {
    let odd = Odd::new("far-link-list");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real")).unwrap();
    std::fs::write(project.join("a.txt"), "x").unwrap();
    if !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    let told = answer(&Question::List { dir: text_of(&project) });
    let item = |name: &str| told.items.iter().find(|item| item.name == name).cloned().unwrap_or_else(|| panic!("{name} is listed: {:?}", told.items));
    assert_eq!(item("to-real"), Item { name: "to-real".into(), dir: false, link: true }, "a link to a folder is not followed: it is no folder, and it is a link");
    assert_eq!(item("real"), Item { name: "real".into(), dir: true, link: false });
    assert_eq!(item("a.txt"), Item { name: "a.txt".into(), dir: false, link: false });
    // As the window has it after the line has been over the connection: the entries that are links are the same.
    let line = serde_json::to_string(&told).unwrap();
    let read: Told = serde_json::from_str(&line).unwrap();
    let listing = read.listing(&project);
    let links: Vec<&str> = listing.entries.iter().filter(|entry| entry.link).map(|entry| entry.name.as_str()).collect();
    assert_eq!(links, ["to-real"]);
    assert!(listing.entries.iter().filter(|entry| entry.dir).all(|entry| !entry.link), "a folder is no link: {listing:?}");
}

#[test]
fn an_item_that_is_no_link_is_said_as_it_always_was_and_a_far_end_that_says_nothing_of_links_is_read_as_before() {
    // What is no link has no word of it on the line.
    let plain = Item { name: "a.txt".into(), dir: false, link: false };
    assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"name":"a.txt","dir":false}"#);
    let linked = Item { name: "to-real".into(), dir: false, link: true };
    assert_eq!(serde_json::to_string(&linked).unwrap(), r#"{"name":"to-real","dir":false,"link":true}"#);
    // An older far end says the folder or nothing, and none of its entries is a link.
    let older: Item = serde_json::from_str(r#"{"name":"src","dir":true}"#).unwrap();
    assert_eq!(older, Item { name: "src".into(), dir: true, link: false });
    let oldest: Item = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
    assert_eq!(oldest, Item { name: "x".into(), dir: false, link: false });
    // A newer one may say more of an item than this window reads, and the rest is let be, as it is of every answer.
    let told: Told = serde_json::from_str(r#"{"id":1,"items":[{"name":"l","link":true,"leads_to":"elsewhere"}]}"#).unwrap();
    assert_eq!(told.items, [Item { name: "l".into(), dir: false, link: true }]);
}
