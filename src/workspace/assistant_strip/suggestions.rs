//! Only proposals with a review destination belong in the count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Memory, Automation }

pub fn pending(memory_proposal: bool, scheduled: bool, needs_approval: bool) -> Option<Kind> {
    if memory_proposal { Some(Kind::Memory) }
    else if scheduled && needs_approval { Some(Kind::Automation) }
    else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_proposals_ignore_saved_facts_ordinary_tasks_and_running_automations() {
        let mut rows = vec![(false,false,false); 17];
        rows.extend([(true,false,false); 3]);
        rows.extend([(false,true,true), (false,true,false), (false,false,true)]);
        let offers = rows.into_iter().filter_map(|(m,s,a)| pending(m,s,a)).collect::<Vec<_>>();
        assert_eq!(offers, [Kind::Memory, Kind::Memory, Kind::Memory, Kind::Automation]);
    }
}

#[cfg(feature = "gui")]
mod ui {
    use super::super::*;

    pub(in crate::workspace::assistant_strip) type Offer = (super::Kind, String, ProjectId, work::Target);

    impl Workspace {
        pub(in crate::workspace::assistant_strip) fn suggestion_badge(
            &self, line: &Line, count: usize, cx: &mut Context<Self>,
        ) -> gpui_kit::AnyElement {
            let theme = self.theme;
            let id = line.id.clone();
            let key = format!("assistant-suggestions-{}", id.as_str());
            let handle = self.assistants.stop_of(&key, cx);
            let badge = div().id(SharedString::from(key.clone())).flex_none().flex().items_center()
                .text_size(px(12.0)).text_color(theme.text_dim).font_features(controls::card_kit::tabular())
                .cursor_pointer().child(format!("\u{1f4a1} {count}"))
                .tooltip(widgets::tip_with(tr!("Waiting for approval").into(), line.name.clone(), theme))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.review_suggestions(&id, event.position(), window, cx);
                }));
            probe::named(controls::key_stop(badge, &handle, key.clone(), &theme), move || key).into_any_element()
        }

        fn review_suggestions(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
            // Refresh on press. The list may have changed in another window since the last frame.
            self.assistants.pages.borrow_mut().clear();
            let snapshot = self.assistants.store.read();
            let Some(one) = snapshot.get(id).filter(|one| one.is_active() && self.machine.is_none()) else {
                return self.notice_error(tr!("Bot unavailable. Try again."), cx);
            };
            let offers = self.pending_offers(one);
            if offers.is_empty() { return self.notice_error(tr!("Search bots again"), cx) }
            let theme = self.theme;
            let owner = cx.weak_entity();
            let id = id.clone();
            let menu = controls::build_menu(window, cx, Some(320.0), move |mut menu, _, _| {
                for (i, (kind, text, project, target)) in offers.iter().cloned().enumerate() {
                    let owner = owner.clone();
                    let id = id.clone();
                    let label = match kind {
                        super::Kind::Memory => tr!("Memory"),
                        super::Kind::Automation => tr!("Automation"),
                    };
                    let title = format!("{label} · {text}");
                    menu = menu.item(controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(title.clone(), Default::default(), true, theme),
                            move || format!("assistant-suggestion-{i}"))
                    }).on_click(move |_, window, cx| {
                        owner.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.visit_work(&id, &project, &target, window, cx);
                        }).ok();
                    }));
                }
                menu
            });
            self.show_tab_menu("assistant-suggestions", None, at, menu, window, cx);
        }
    }
}

#[cfg(feature = "gui")]
pub(super) use ui::Offer;
