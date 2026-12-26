//! Share a role by value. Only a closed choice crosses the review boundary.
use super::*;
use crate::assistants::{id::AssistantId, record::Scope};
mod template;
use template::Template;

#[derive(Clone, Copy)]
enum Step {
    Choose,
    Paste,
    Export(Template),
    Import(Template),
    Copy(Template),
    Draft(Template),
}

impl Workspace {
    pub(super) fn assistant_share(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tie) = self.space_tie(pane, cx) {
            self.share_step(pane, &tie.assistant, Step::Choose, window, cx);
        }
    }

    fn share_step(&mut self, pane: PaneId, owner: &AssistantId, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(owner).filter(|one| one.is_active() && matches!(one.scope, Scope::Personal)
            && self.space_tie(pane, cx).is_some_and(|tie| &tie.assistant == owner)) else {
            self.say_here(tr!("Open a personal assistant to share a template").to_string(), true, cx);
            return;
        };
        let mut rows = Vec::new();
        let mut info = None;
        let heading = match step {
            Step::Choose => {
                let current = Template::of(&one.role);
                if let Some(item) = current {
                    rows.push(("assistant-share-role", tr!("Preview current role"), Step::Export(item)));
                } else {
                    info = Some(tr!("Choose a built-in role for this template"));
                }
                for (id, item) in ["assistant-share-review", "assistant-share-plan", "assistant-share-guide"]
                    .into_iter().zip(Template::ALL)
                {
                    let label = match item {
                        Template::Review => tr!("Review"),
                        Template::Plan => tr!("Plan"),
                        Template::Guide => tr!("Docs"),
                    };
                    rows.push((id, label, Step::Export(item)));
                }
                rows.push(("assistant-share-paste", tr!("Review template from clipboard"), Step::Paste));
                tr!("Share only a role").to_string()
            }
            Step::Paste => {
                let item = cx.read_from_clipboard().and_then(|clip| clip.text())
                    .and_then(|text| Template::parse(&text));
                let Some(item) = item else {
                    self.say_here(tr!("Copy a complete Cursio v1 role and try again").to_string(), true, cx);
                    return;
                };
                return self.share_step(pane, owner, Step::Import(item), window, cx);
            }
            Step::Export(item) => {
                rows.push(("assistant-share-copy", tr!("Copy this line"), Step::Copy(item)));
                item.line()
            }
            Step::Import(item) => {
                info = Some(tr!("New draft without Project or access"));
                rows.push(("assistant-share-draft", tr!("Use role in new assistant"), Step::Draft(item)));
                item.line()
            }
            Step::Copy(item) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(item.line()));
                self.say_here(tr!("Role copied").to_string(), false, cx);
                return;
            }
            Step::Draft(item) => {
                if self.assistants.sheet.is_some() {
                    self.say_here(tr!("Finish the open assistant draft first").to_string(), true, cx);
                    return;
                }
                return self.open_shared_role(item.role(), window, cx);
            }
        };
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let id = owner.clone();
        let at = window.mouse_position();
        let popup = controls::build_menu(window, cx, Some(300.0), move |menu, window, _| {
            let width = f32::from(crate::scale::viewport(window).width);
            let mut menu = menu.min_w(px((width - 32.0).clamp(180.0, 360.0)));
            for label in std::iter::once(heading).chain(info.map(str::to_string)) {
                menu = menu.item(controls::menu_item(move |_, _| {
                    controls::menu_line(label.clone(), Default::default(), false, theme)
                }).disabled(true));
            }
            menu = menu.separator();
            for (name, label, next) in rows {
                let here = here.clone();
                let id = id.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || name.to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.share_step(pane, &id, next, window, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-share", None, at, popup, window, cx);
    }
}
