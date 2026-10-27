//! The text fields of the Plugins page live as long as the settings window does, so they are told when the scheme changes (b304, fix95 p6): the field
//! that installs a plugin, and the field of each text setting of a plugin. They were told of nothing, so after a switch of the scheme they drew the
//! ink of the scheme the window had been opened in (the other fields of the window are told in `SettingsView::set_theme`).

use super::*;
use crate::plugin_proto::{PluginSettingSummary, PluginStatus, PluginSummary, SettingKind};

#[gpui_kit::test]
fn the_fields_of_the_plugins_page_are_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let setting = PluginSettingSummary {
                key: "folder".into(),
                kind: SettingKind::Text,
                title: "Folder".into(),
                default: serde_json::json!(""),
                value: serde_json::json!("~/notes"),
                choices: Vec::new(),
                min: None,
                max: None,
                description: None,
            };
            let plugin = PluginSummary { id: "notes".into(), name: "Notes".into(), status: PluginStatus::Off, settings: vec![setting], ..Default::default() };
            view.set_plugins(vec![plugin], true, cx);
        });
    })
    .unwrap();
    drawn(cx, handle);
    let kept: Vec<Entity<Field>> = cx.update(|cx| {
        let page = view.read(cx);
        page.plugins.install_field.iter().chain(page.plugins.fields.values()).cloned().collect()
    });
    assert_eq!(kept.len(), 2, "the page keeps the field that installs and the field of its one text setting");
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark, light);
    for told in [light, dark] {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(told, cx))).unwrap();
        for field in &kept {
            assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "a field of the Plugins page is in the scheme that the window changed to");
        }
    }
}
