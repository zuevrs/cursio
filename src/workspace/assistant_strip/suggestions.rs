//! Only unseen Up next items belong here. Memory proposals and worker
//! approvals remain searchable and still contribute to the waiting state.
use super::*;

struct Badge {
    owner: AssistantId,
    count: std::num::NonZeroUsize,
}

impl Badge {
    fn for_bot(id: &AssistantId, unseen: usize) -> Option<Self> {
        Some(Self { owner: id.clone(), count: std::num::NonZeroUsize::new(unseen)? })
    }

    fn open(&self, ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        ws.open_up_next(&self.owner, window, cx);
    }
}

impl Workspace {
    pub(super) fn suggestion_badge(&self, line: &Line, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let next = Badge::for_bot(&line.id, self.unseen_up_next_count(&line.id))?;
        let theme = self.theme;
        let key = format!("assistant-suggestions-{}", line.id.as_str());
        let handle = self.assistants.stop_of(&key, cx);
        let badge = div().id(SharedString::from(key.clone())).flex_none().flex().items_center()
            .text_size(px(12.0)).text_color(theme.text_dim).font_features(controls::card_kit::tabular())
            .cursor_pointer().lit(&theme, Lit::Row).child(format!("\u{1f4a1} {}", next.count))
            .tooltip(widgets::tip_with(tr!("Up next").into(), line.name.clone(), theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                next.open(this, window, cx);
            }));
        Some(probe::named(controls::key_stop(badge, &handle, key.clone(), &theme), move || key).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reviewable proposals used to feed the bulb. Only the unseen count can create one now.
    #[gpui_kit::test]
    fn unseen_up_next_count_drives_the_badge_and_opens_its_owner(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::workspace::assistants_tests::{changed, found_agents, project_folder, scene, with};

        let (opened, store) = scene(cx, "up-next-sidebar", &[(71293, "outside")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("up-next-sidebar");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            let line = ws.assistant_lines(cx).into_iter().find(|line| line.id == owner).unwrap();
            assert_eq!(ws.unseen_up_next_count(&owner), 0);
            assert!(ws.suggestion_badge(&line, cx).is_none());
            let next = Badge::for_bot(&owner, 3).unwrap();
            assert_eq!(next.count.get(), 3);
            next.open(ws, window, cx);
            let card = ws.assistants.notes.card.as_ref().unwrap();
            assert_eq!(card.id, owner);
            assert!(matches!(card.view, crate::workspace::assistant_notes::View::Background));
        });
    }
}
