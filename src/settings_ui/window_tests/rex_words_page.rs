//! The two lines of Rex's small words that a page lays out as a line of its own (`build134_rex_small_words`): the sentence under the Notifications
//! grid that says which switch brings a faded column back, and the one under the Computers page that says where the list is kept and when Cursio
//! connects. Each is an `Item::About` of the page, so what is asked here is whether the page has it, in the place it belongs, and only when it is
//! true of the page.

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[gpui_kit::test]
fn the_notifications_page_says_which_switch_brings_a_faded_column_back_only_while_a_column_is_faded(cx: &mut TestAppContext) {
    let cases = [
        ("", None),
        ("dock_badge = false\n", Some("Turn on Dock badge above to use the Badge column")),
        ("[notifications]\nenabled = false\n", Some("Turn on Banners above to use the Banner column")),
        (
            "dock_badge = false\n[notifications]\nenabled = false\n",
            Some("Turn on Banners and Dock badge above to use the Banner and Badge columns"),
        ),
    ];
    for (file, want) in cases {
        let config = Config::parse(file).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
        let told: Vec<&'static str> = cx
            .update_window(handle, |_, _, cx| {
                view.update(cx, |view, cx| {
                    view.notification_items(cx)
                        .into_iter()
                        .filter_map(|item| match item {
                            Item::About(words) if words.starts_with("Turn on") => Some(words),
                            _ => None,
                        })
                        .collect()
                })
            })
            .expect("the window is open");
        assert_eq!(told, want.into_iter().collect::<Vec<_>>(), "the page of {file:?}");
    }
}

#[gpui_kit::test]
fn the_computers_page_says_where_its_list_is_kept_and_when_it_connects_once_there_is_a_list(cx: &mut TestAppContext) {
    let footer = super::super::page_words::COMPUTERS_FOOTER;
    // The list is the `[[machine]]` of the settings file, and a connection is made by what the three of its words name: a tab, Check and Try again,
    // and Watch. Each of them is a thing the page has under that very word.
    assert_eq!(
        footer,
        "The list is kept in the settings file. Cursio connects to a computer when you open a tab on it, press Check or Try again, or turn on Watch for it"
    );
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
                    (items.len(), matches!(items.last(), Some(Item::About(words)) if *words == footer))
                })
            })
            .expect("the window is open");
        assert_eq!(last.1, stands, "the page of {} computers has its last line {}", config.machines.len(), if stands { "as it is" } else { "none" });
        // Mended to the NEW fact (his A1046c): where there is a list the page has the switch `Only online` after the three blocks and before the line, so the page with a list is five
        // items (the three blocks, the switch, the line); a page with none is the three blocks, as it was. Mended again (the pack settings a, second part): the list has the block `SSH agent`
        // too, after the switch, so six items (the three blocks, the switch, the SSH agent block, the line).
        assert_eq!(last.0, if stands { 6 } else { 3 }, "three blocks, the switch `Only online`, the SSH agent block and the line under them where there is a list");
    }
}
