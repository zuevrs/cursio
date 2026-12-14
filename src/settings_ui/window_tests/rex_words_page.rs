//! The line of Rex's small words that the Computers page lays out as a line of its own (`build134_rex_small_words`): the one that says where the list is kept and when Cursio connects. It is an
//! `Item::About` of the page, so what is asked here is whether the page has it, in the place it belongs, and only when it is true of the page. (The sentence that the Notifications page had
//! under its grid, about a faded column, is gone: a column whose switch is off is no longer drawn.)

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// MENDED to the new fact (the calm Computers page): the line that says where the list is kept and when Cursio connects stands at the foot of the fold `More` and not under the list, once
/// there is a list, and it has no label, so a search does not list it. The page's own rows and blocks are the table of the search (`searchable_plan`), the fold's items are its own.
#[gpui_kit::test]
fn the_computers_page_says_where_its_list_is_kept_and_when_it_connects_once_there_is_a_list_at_the_foot_of_more(cx: &mut TestAppContext) {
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
        let (folded, labelled, listed, table) = cx
            .update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    let items = view.computers_items(window, cx);
                    let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(_))) else { panic!("the page has its fold `More`") };
                    let unlabelled = more.items.iter().filter(|item| matches!(item, Item::Block { label, .. } if label.is_empty())).count();
                    // MENDED to the new fact (the one kit of forms): a line of a form (the place of `~/.ssh/config`, the field of a custom agent) is a row that a search does not list.
                    let unlisted = more.items.iter().filter(|item| matches!(item, Item::Row(row) if !row.searched)).count();
                    (more.items.len(), more.items.len() - unlabelled, more.items.len() - unlabelled - unlisted, view.searchable_plan(Page::Computers).len())
                })
            })
            .expect("the window is open");
        assert_eq!(folded - labelled, usize::from(stands), "the page of {} computers has the line {}", config.machines.len(), if stands { "at the foot of the fold" } else { "nowhere" });
        // The rows of the table are the two blocks above the fold and what the fold holds that has a label and is listed.
        assert_eq!(table, 2 + listed, "the table of the search lists what the page has under a label");
    }
}
