//! The first menu of the model's chip: its rows, the list beside each, and the keys.

use super::*;

#[gpui_kit::test]
fn scratch_geometry(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "llm-router/deepseek", "DeepSeek-V4.1-Flash (auto, off-peak)"),
        setting("thinking", "Thinking", "thought_level", "medium", "Medium"),
    ];
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: items.clone() }], cx));
    for width in [900.0f32, 480.0, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            for (name, at) in &boxes {
                if name.starts_with("chat-model") || name.starts_with("chat-setting") || name == "chat-more" || name == "chat-send" {
                    eprintln!("BOX {width} {name}: {at:?}");
                }
            }
        })
        .unwrap();
    }
    let _ = terminal;
}
