use super::*;


#[gpui_kit::test]
fn plugins_page_draws_get_plugins_provenance_update_rollback_and_catalog_controls(cx: &mut TestAppContext) {
    use crate::plugin_install::CatalogEntry;
    use crate::plugin_proto::{PluginStatus, PluginSummary};
    use crate::settings_ui::plugins_page::PluginDo;

    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let plugin_events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let events_sink = plugin_events.clone();
    let _sub = cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.plugins.catalogs_loaded = true;
            view.plugins.catalog_entries = vec![CatalogEntry {
                id: "ci-watch".into(),
                name: "CI Watcher".into(),
                description: "Live workflow status on the rail".into(),
                source: "owner/ci-watch".into(),
                reference: None,
                tags: vec!["ci".into()],
                catalog: "catalog-one".into(),
            }];
            view.set_plugins(
                vec![PluginSummary {
                    id: "open-prs".into(),
                    name: "Open Pull Requests".into(),
                    version: "0.2.0".into(),
                    description: "Shows open pull requests".into(),
                    status: PluginStatus::Off,
                    enabled: false,
                    approved: false,
                    source: Some("owner/open-prs @ 1234567".into()),
                    behind: true,
                    rolled_back: Some("rolled back from 89abcde: crashed 1s after update".into()),
                    ..Default::default()
                }],
                true,
                cx,
            );
        });
        cx.subscribe(&view, move |_, event, _| {
            if let SettingsEvent::Plugin(what) = event {
                events_sink.borrow_mut().push(what.clone());
            }
        })
    }).unwrap();

    // The line of the plugin is open and the rows behind `More` are shut: a person opens each to reach what is under it.
    plugin_open(cx, handle, "open-prs");
    fold_open(cx, handle, &view, super::plugins_page::MORE_ID);
    let boxes = drawn(cx, handle);
    for control in [
        "plugin-card-open-prs",
        "plugin-update-open-prs",
        "plugin-rollback-open-prs",
        "plugins-install-field",
        "plugins-install",
        "plugins-check-updates",
        "catalog-install-ci-watch",
    ] {
        assert!(boxes.has(control), "{control} not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }

    let told = said(cx, &view);
    assert!(told.contains("plugin open-prs source: owner/open-prs @ 1234567 (behind)"), "{told}");
    assert!(told.contains("plugin open-prs rolled_back: rolled back from 89abcde"), "{told}");
    assert!(told.contains("catalog ci-watch: CI Watcher"), "{told}");

    click(cx, handle, "plugin-update-open-prs");
    click(cx, handle, "plugin-rollback-open-prs");
    click(cx, handle, "plugins-check-updates");

    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_plugin_install("owner/my-plugin", window, cx);
        });
    }).unwrap();
    drawn(cx, handle);
    click(cx, handle, "plugins-install");
    // The catalog is narrowed to what is typed above it, so the field is emptied before an entry of it is pressed.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_plugin_install("", window, cx);
        });
    }).unwrap();
    drawn(cx, handle);
    click(cx, handle, "catalog-install-ci-watch");

    assert_eq!(
        *plugin_events.borrow(),
        vec![
            PluginDo::Update("open-prs".into()),
            PluginDo::Rollback("open-prs".into()),
            PluginDo::CheckUpdates,
            PluginDo::Install {
                source: "owner/my-plugin".into(),
                ref_: None,
            },
            PluginDo::Install {
                source: "owner/ci-watch".into(),
                ref_: None,
            },
        ]
    );
}

