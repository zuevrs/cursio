use super::*;
use crate::vendors::customize::Kind;

impl ChatView {
    /// Customize owns the inventory. Use the same agent filter as /skills and /mcp.
    pub(super) fn space_connections(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = self.terminal.read(cx).chat().and_then(|chat| crate::vendors::by_name(&chat.who));
        let actions = [
            ("assistant-space-skills", tr!("Skills"), Kind::Skills),
            ("assistant-space-servers", tr!("MCP servers"), Kind::Servers),
        ];
        let buttons = actions.into_iter().map(|(probe, label, kind)| {
            let button = div()
                .id(probe)
                .px(px(S2))
                .h(px(24.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .shaped(Form::Control)
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .map(|control| crate::controls::fade_fill(control, design::hover(&theme, Tone::Raised)))
                .child(label)
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(ChatEvent::Customize(Some(kind), agent));
                }));
            named(button, move || probe.to_string())
        });
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .child(part_title(theme, tr!("Tools")))
            .child(div().flex().items_center().children(buttons))
            .into_any_element()
    }
}
