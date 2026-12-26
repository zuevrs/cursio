//! A missing pane can be restored. An ended conversation cannot pass its approval to another Thread.
use super::*;
use crate::assistant_tasks::record::{Caller, Operation};
use crate::assistants::{id::ProjectId, snapshot::Snapshot};

pub(in crate::workspace) fn source_is_current(people: &Snapshot, owner: &AssistantId, project: &ProjectId, caller: &Caller) -> bool {
    let Some((person, binding)) = people.sole_holder_of(&caller.thread) else { return false };
    &person.id == owner && &binding.project == project && binding.part == Part::Talks
        && caller.binding.as_ref() == Some(&binding.id) && binding.who.agent == caller.agent
        && binding.who.host == caller.host && caller.host.is_empty()
}

impl Workspace {
    pub(super) fn recover_proposal(&mut self, pane: PaneId, tie: &super::super::assistants::Of, task: &Operation, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let Some(id) = task.caller.binding.as_ref() else { return };
        if source_is_current(&people, &task.owner, &task.project, &task.caller) {
            return self.space_open_conversation(pane, tie, id.as_str(), window, cx);
        }
        let ended = people.get(&task.owner).is_some_and(|one| one.bindings.iter().any(|b| {
            &b.id == id && b.part == Part::Talks && b.project == task.project && !b.is_active()
                && b.conversation.as_deref() == Some(task.caller.thread.as_str())
        }));
        if !ended {
            return self.space_says(tr!("The Thread that wrote it is not open here").to_string(), cx);
        }
        let key = task.id.clone();
        let caller = task.caller.clone();
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let here = here.clone();
            let key = key.clone();
            let caller = caller.clone();
            menu.item(controls::menu_item(move |_, _| {
                controls::menu_line(tr!("The original Thread ended"), Default::default(), false, theme)
            }).disabled(true)).separator()
                .item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(tr!("Don't hand over"), Default::default(), true, theme), || "assistant-ended-decline".to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let Some(now) = this.space_tie(pane, cx) else { return };
                        let tasks = this.delegate.stores.tasks.read();
                        let Some(task) = tasks.get(&key) else { return };
                        if task.owner == now.assistant && task.project == now.project && task.caller == caller
                            && Stand::of(task) == Stand::NeedsYou(Need::Yes) && task.start.is_none()
                            && !source_is_current(&this.assistants.store.read(), &task.owner, &task.project, &task.caller) {
                            this.delegate_decline(&key.to_string(), cx);
                        }
                    }).ok();
                }))
        });
        self.show_tab_menu("assistant-ended", None, at, popup, window, cx);
    }
}
