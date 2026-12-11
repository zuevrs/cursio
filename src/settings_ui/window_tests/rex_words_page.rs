//! The line of Rex's small words that the Computers page lays out as a line of its own (`build134_rex_small_words`): the one that says where the list is kept and when Cursio connects. It is an
//! `Item::About` of the page, so what is asked here is whether the page has it, in the place it belongs, and only when it is true of the page. (The sentence that the Notifications page had
//! under its grid, about a faded column, is gone: a column whose switch is off is no longer drawn.)

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[gpui_kit::test]
fn the_computers_page_says_where_its_list_is_kept_and_when_it_connects_once_there_is_a_list(cx: &mut TestAppContext) {
    let footer = super::super::page_words::COMPUTERS_FOOTER;
    // The list is the `[[machine]]` of the config file, and a connection is made by what the three of its words name: a tab, Check and Try again,
    // and Watch. Each of them is a thing the page has under that very word. (The line's exact words are not pinned any more: the one word for the file changed them.)
    assert!(footer.contains("Check or Try again") && footer.contains("Watch"), "the line still names what makes a connection: {footer:?}");
    assert!(!footer.contains("machine"), "a computer is not a machine in the words of the window");
    for (config, stands) in [
        (Config::default(), false),
        (Config { machines: vec![machine("devbox", "me@devbox")], ..Config::default() }, true),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
        let last = cx
            .update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    let items = view.computers_items(window, cx);
                    (items.len(), matches!(items.last(), Some(Item::About(words)) if *words == footer), view.searchable_plan(Page::Computers).len())
                })
            })
            .expect("the window is open");
        assert_eq!(last.1, stands, "the page of {} computers has its last line {}", config.machines.len(), if stands { "as it is" } else { "none" });
        // The count is read from the page's own table of rows (`searchable_plan`, which the search is given, and which `computers_items` keeps to under the same conditions), and not told
        // here by a number that every row the page gains makes wrong: the page is the rows of that table and, where there is a list, the line under them, which a search does not list.
        assert_eq!(last.0, last.2 + usize::from(stands), "the rows of the page's table, and the line under them where there is a list");
    }
}
