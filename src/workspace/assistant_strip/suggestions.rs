//! Up next and external messages have independent counts and destinations.
use super::*;

use crate::assistants::{inbox::Inbox, snapshot::Snapshot};
use futures::StreamExt as _;

/// The window owns the subscription only while a bot list is mounted. A
/// roster change cancels the old reader so it cannot publish stale counts.
#[derive(Default)]
pub(in crate::workspace) struct Inboxes {
    revision: Option<u64>,
    counts: HashMap<AssistantId, usize>,
    reader: Option<gpui_kit::Task<()>>,
}

impl Inboxes {
    pub(in crate::workspace) fn follow(cache: &Entity<Self>, people: &Snapshot, cx: &mut Context<Workspace>) {
        if cache.read(cx).revision == Some(people.revision()) { return }
        let owners: Vec<_> = people.active().filter(|one| one.host.is_empty()).map(|one| one.id.clone()).collect();
        cache.update(cx, |state, cx| {
            state.revision = Some(people.revision());
            state.counts.retain(|id, _| owners.contains(id));
            state.reader = (!owners.is_empty()).then(|| cx.spawn(async move |this, cx| {
                let mut watch = None;
                loop {
                    // Subscribe before reading so a simultaneous delivery cannot be lost.
                    let ids = owners.clone();
                    let subscribe = watch.is_none();
                    let (next, counts) = cx.background_executor().spawn(async move {
                        let next = if subscribe { watch_inboxes() } else { None };
                        let counts: HashMap<_, _> = ids.into_iter().filter_map(|id| {
                            let count = Inbox::here(&id).pending_count().ok()?;
                            (count > 0).then_some((id, count))
                        }).collect();
                        (next, counts)
                    }).await;
                    if this.update(cx, |state, cx| {
                        if state.counts != counts {
                            state.counts = counts;
                            cx.notify();
                        }
                    }).is_err() { break }
                    if subscribe { watch = next; }
                    if let Some((_, events)) = &mut watch {
                        if events.next().await != Some(true) { watch = None; }
                    } else {
                        // A filesystem without notifications still reflects other windows.
                        cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
                    }
                }
            }));
        });
    }

    pub(in crate::workspace) fn pending(&self, id: &AssistantId) -> usize {
        self.counts.get(id).copied().unwrap_or_default()
    }
}

/// Watch the parent until the first delivery creates the inbox directory.
/// Atomic replacements and dismissals in other windows take the same path.
fn watch_inboxes() -> Option<(::notify::RecommendedWatcher, futures::channel::mpsc::Receiver<bool>)> {
    use ::notify::{Event, EventKind, RecursiveMode, Watcher as _};
    let root = crate::config::data_dir();
    let dir = root.join("bot-inbox");
    let ready = dir.is_dir();
    let target = dir.clone();
    let (mut send, events) = futures::channel::mpsc::channel(1);
    let mut watch = ::notify::recommended_watcher(move |event: ::notify::Result<Event>| {
        match event {
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) if event.paths.iter().any(|path| path.starts_with(&target)) => {
                let _ = send.try_send(ready && !event.paths.contains(&target));
            }
            Err(_) => { let _ = send.try_send(false); }
            _ => {}
        }
    }).ok()?;
    watch.watch(if ready { &dir } else { &root }, RecursiveMode::NonRecursive).ok()?;
    if !ready && dir.is_dir() { return None }
    Some((watch, events))
}

pub(in crate::workspace) fn inbox_button(key: String, bot: &str, count: usize, theme: Theme)
    -> gpui_kit::Stateful<gpui_kit::Div>
{
    let label = format!("{} · {bot} · {count}", tr!("Bot Inbox"));
    div().id(SharedString::from(key)).role(gpui_kit::Role::Button).aria_label(SharedString::from(label.clone()))
        .flex_none().flex().items_center().gap(px(design::XS)).cursor_pointer().lit(&theme, Lit::Row)
        .text_size(px(11.0)).text_color(theme.text_dim).font_features(controls::card_kit::tabular())
        .child(glyph(assets::BELL, controls::ICON_SMALL, theme.text_dim)).child(count.to_string())
        .tooltip(widgets::tip_of(label, None, theme))
}

impl Workspace {
    pub(in crate::workspace) fn open_bot_inbox(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        // Inbox is the first section of Automations. Up next has its own Project selection.
        self.open_assistant_notes(id.clone(), crate::workspace::assistant_notes::View::Background, window, cx);
    }

    pub(super) fn inbox_badge(&self, line: &Line, count: usize, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if count == 0 { return None }
        let key = format!("assistant-inbox-{}", line.id.as_str());
        let handle = self.assistants.stop_of(&key, cx);
        let id = line.id.clone();
        let badge = inbox_button(key.clone(), &line.name, count, self.theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_bot_inbox(&id, window, cx);
            }));
        Some(probe::named(controls::key_stop(badge, &handle, key.clone(), &self.theme), move || key).into_any_element())
    }
}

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

    #[gpui_kit::test]
    fn pending_inbox_messages_do_not_light_the_suggestion_badge(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::workspace::assistants_tests::{changed, found_agents, project_folder, scene, with};

        let (opened, store) = scene(cx, "inbox-sidebar", &[(71294, "outside")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("inbox-sidebar");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        let other = AssistantId::fresh(|_| false).unwrap();
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            let line = ws.assistant_lines(cx).into_iter().find(|line| line.id == owner).unwrap();
            let mut cache = Inboxes::default();
            cache.counts.insert(owner.clone(), 2);
            assert_eq!(cache.pending(&other), 0);
            assert!(ws.inbox_badge(&line, cache.pending(&owner), cx).is_some());
            assert!(ws.suggestion_badge(&line, cx).is_none());
            cache.counts.remove(&owner);
            assert!(ws.inbox_badge(&line, cache.pending(&owner), cx).is_none());
            assert!(Badge::for_bot(&owner, 1).is_some());
            ws.open_bot_inbox(&owner, window, cx);
            let card = ws.assistants.notes.card.as_ref().unwrap();
            assert_eq!(card.id, owner);
            assert!(matches!(card.view, crate::workspace::assistant_notes::View::Background));
        });
    }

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
