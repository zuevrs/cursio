//! A plugin that comes with Cursio, on Settings -> Plugins (`plugin_included`): its card says `Included`, has no Remove, says what the plugin declares where the card that asks would have said it, and its
//! switch turns it on at once with no card that asks. A plugin of the person's own keeps the card that asks and the Remove.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::PluginDo;

fn plugin(id: &str, included: bool, enabled: bool) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("Plugin {id}"),
        status: if enabled { PluginStatus::Running } else { PluginStatus::Off },
        enabled,
        approved: included || enabled,
        included,
        capabilities: vec!["places".into(), "panes.read".into()],
        ..Default::default()
    }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, list: Vec<PluginSummary>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();
}

#[gpui_kit::test]
fn a_plugin_that_comes_with_cursio_says_so_has_no_remove_and_says_what_it_declares(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    tell(cx, handle, &view, vec![plugin("grounds", true, true), plugin("mine", false, true)]);
    // What a plugin says of itself stands under its line, which a press opens.
    plugin_open(cx, handle, "grounds");
    plugin_open(cx, handle, "mine");

    let boxes = drawn(cx, handle);
    let seen = || boxes.0.keys().collect::<Vec<_>>();
    assert!(boxes.has("plugin-included-grounds") && !boxes.has("plugin-included-mine"), "only the one that comes with Cursio says so; drawn: {:?}", seen());
    assert!(!boxes.has("plugin-remove-grounds") && boxes.has("plugin-remove-mine"), "a plugin of the app has no Remove and the person's has; drawn: {:?}", seen());
    assert!(boxes.has("plugin-toggle-grounds") && boxes.has("plugin-toggle-mine"), "both have the switch; drawn: {:?}", seen());
    assert!(boxes.has("plugin-declares-grounds") && boxes.has("plugin-places-grounds"), "what it declares stands under its name; drawn: {:?}", seen());
    // Mended to the new fact: every plugin says what it declares under its name, so that it is known before the plugin is turned on and not only on the card that asks; the plugin of the app said it here
    // alone, and the person's own did not.
    assert!(boxes.has("plugin-declares-mine") && boxes.has("plugin-places-mine"), "the person's own says what it declares under its name as well; drawn: {:?}", seen());

    let told = said(cx, &view);
    assert!(told.contains("plugin grounds included: yes, enabled yes"), "{told}");
    assert!(told.contains("plugin grounds declares: panes.read (declared, not enforced)"), "{told}");
    assert!(told.contains("plugin grounds places: ") && told.contains("(declared, enforced)"), "{told}");
    assert!(!told.contains("plugin mine included"), "{told}");
}

#[gpui_kit::test]
fn the_switch_of_a_plugin_that_comes_with_cursio_turns_it_on_at_once_and_the_persons_own_asks_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let _sub = cx
        .update_window(handle, |_, _, cx| {
            cx.subscribe(&view, move |_, event, _| {
                if let SettingsEvent::Plugin(what) = event {
                    sink.borrow_mut().push(what.clone());
                }
            })
        })
        .unwrap();
    tell(cx, handle, &view, vec![plugin("grounds", true, false), plugin("mine", false, false)]);
    drawn(cx, handle);

    click(cx, handle, "plugin-toggle-grounds");
    assert_eq!(*events.borrow(), vec![PluginDo::Enable("grounds".into())], "the plugin of the app is turned on by the press");
    assert!(!said(cx, &view).contains("plugins asking"), "and no card asks");
    assert!(!drawn(cx, handle).has("plugin-confirm"));

    click(cx, handle, "plugin-toggle-mine");
    assert_eq!(events.borrow().len(), 1, "the person's own plugin sends nothing until its card is answered");
    assert!(said(cx, &view).contains("plugins asking: turn on mine"));
    assert!(drawn(cx, handle).has("plugin-confirm"));

    // The list that comes back says it is on; the switch then turns it off, which asks nothing for any plugin.
    events.borrow_mut().clear();
    tell(cx, handle, &view, vec![plugin("grounds", true, true), plugin("mine", false, false)]);
    drawn(cx, handle);
    click(cx, handle, "plugin-toggle-grounds");
    assert_eq!(*events.borrow(), vec![PluginDo::Disable("grounds".into())]);
}
