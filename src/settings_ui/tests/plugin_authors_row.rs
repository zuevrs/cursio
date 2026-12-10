//! The row `For plugin authors` behind More on the Plugins page opens a page of the docs that is in the repository and names every place of the window that a plugin may fill
//! (the page of Settings that listed them is gone, and the table that the host checks a plugin against stays in code).

use super::*;

#[test]
fn the_row_opens_a_page_of_the_docs_that_names_every_place() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(plugins_list::AUTHORS_FILE);
    let page = std::fs::read_to_string(&file).expect("the page of the docs that the row opens is in the repository");
    for place in crate::plugin_host::places::TABLE.iter() {
        assert!(page.contains(&format!("`{}`", place.id)), "{} is not named in {}", place.id, plugins_list::AUTHORS_FILE);
    }
}
