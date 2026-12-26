//! Local snapshots. Only reviewed text and a public agent key can reach the clipboard or sheet.
use super::*;
use crate::assistants::{id::AssistantId, names, record::Scope};
mod codec;
mod template;
use codec::{Once, Words};
use template::Template;

impl Template {
    fn role(self) -> &'static str {
        match self {
            Self::Review => tr!("Review changes for bugs and missing tests"),
            Self::Plan => tr!("Plan a change in small steps"),
            Self::Guide => tr!("Write a guide for new contributors"),
        }
    }
}

#[derive(Clone)]
enum Item {
    Sample(Template),
    Custom(Words),
}

impl Item {
    fn words(&self) -> Words {
        match self {
            Self::Sample(item) => Words { role: item.role().into(), ..Words::default() },
            Self::Custom(words) => words.clone(),
        }
    }

    fn line(&self) -> Option<String> {
        match self {
            Self::Sample(item) => Some(item.line()),
            Self::Custom(words) => words.encode(),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Template::parse(text).map(Self::Sample).or_else(|| Words::decode(text).map(Self::Custom))
    }

    // The sheet normalizes Unicode on save. Preserve the original spelling in the draft.
    fn ready(&self) -> bool {
        let words = self.words();
        self.line().is_some()
            && (words.name.is_empty() || names::clean(&words.name).is_ok())
            && names::line(&words.role, "role", true).is_ok()
            && crate::graphemes::without_tags(&words.instructions).1 == 0
            && crate::graphemes::without_unseen_keeping_joiners(&words.instructions) == words.instructions
            && !words.instructions.contains('\u{ad}')
            && crate::graphemes::clusters(&words.instructions).count() <= 600
            && !words.fields().into_iter().any(crate::typeahead::looks_secret)
    }
}

enum Step {
    Choose,
    Paste,
    Export(Item),
    Import(Item),
    Copy(Item),
    Draft(Item),
    Clear(Item),
}

fn name_taken(snapshot: &crate::assistants::snapshot::Snapshot, candidate: &str) -> bool {
    let key = names::typed_key(candidate);
    !candidate.is_empty() && snapshot.active().filter(|other| matches!(other.scope, Scope::Personal)).any(|other| {
        std::iter::once(&other.name).chain(&other.former_names).any(|name| names::key(name) == key)
    })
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
            && snapshot.unread().is_empty() && one.host.is_empty()
            && self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane)
            && self.tie_of_pane(pane, &snapshot, cx).is_some_and(|tie| &tie.assistant == owner && tie.host.is_empty()
                && tie.agent == one.talks.agent)) else {
            self.say_here(tr!("Open a personal assistant to share a template").to_string(), true, cx);
            return;
        };
        let current = || Words {
            agent: if codec::portable(&one.talks.agent) { one.talks.agent.clone() } else { String::new() },
            name: one.name.clone(), role: one.role.clone(), instructions: one.conversation_rules.clone(),
        };
        let mut rows = Vec::new();
        let mut preview = Vec::new();
        let labels = [tr!("Name"), tr!("Role"), tr!("Instructions")];
        let heading = match step {
            Step::Choose => {
                rows.push(("assistant-share-role", tr!("Preview current template"), Step::Export(Item::Custom(current()))));
                for (id, item) in ["assistant-share-review", "assistant-share-plan", "assistant-share-guide"]
                    .into_iter().zip(Template::ALL)
                {
                    let label = match item {
                        Template::Review => tr!("Review"),
                        Template::Plan => tr!("Plan"),
                        Template::Guide => tr!("Docs"),
                    };
                    rows.push((id, label, Step::Export(Item::Sample(item))));
                }
                rows.push(("assistant-share-paste", tr!("Review template from clipboard"), Step::Paste));
                preview.push(tr!("Name, role, instructions and public agent").to_string());
                preview.push(tr!("No Project, history, memory or access").to_string());
                preview.push(tr!("Open draft checks the clipboard again").to_string());
                tr!("Local assistant template")
            }
            Step::Paste => {
                let item = cx.read_from_clipboard().and_then(|clip| clip.text())
                    .and_then(|text| Item::parse(&text)).filter(Item::ready);
                let Some(item) = item else {
                    self.share_step(pane, owner, Step::Choose, window, cx);
                    self.say_here(tr!("Check the template for missing text, paths or secrets.").to_string(), true, cx);
                    return;
                };
                return self.share_step(pane, owner, Step::Import(item), window, cx);
            }
            Step::Export(ref item) | Step::Import(ref item) => {
                let exporting = matches!(&step, Step::Export(_));
                let words = item.words();
                preview.push(tr!("Local copy only. No live access.").to_string());
                if words.agent.is_empty() {
                    preview.push(tr!("Choose an agent in the new draft").to_string());
                } else {
                    preview.push(format!("{} · {}", tr!("Agent"), crate::assistants::lines::agent_name(&words.agent)));
                }
                let source = if exporting { current() } else { Words::default() };
                for (index, value) in words.fields().into_iter().enumerate() {
                    let included = !value.is_empty();
                    if included {
                        preview.push(labels[index].to_string());
                        if value.len() <= 4096 && !value.chars().any(char::is_control) {
                            preview.extend(lines(value, window, cx));
                        } else {
                            preview.push(tr!("This field is too long or contains controls").to_string());
                        }
                    }
                    if exporting && matches!(item, Item::Custom(_)) && !source.fields()[index].is_empty() {
                        let changed = words.toggled(&source, index);
                        let (id, label) = if included {
                            [("assistant-share-name", tr!("Exclude name")), ("assistant-share-toggle-role", tr!("Exclude role")),
                             ("assistant-share-instructions", tr!("Exclude instructions"))][index]
                        } else {
                            [("assistant-share-name", tr!("Include name")), ("assistant-share-toggle-role", tr!("Include role")),
                             ("assistant-share-instructions", tr!("Include instructions"))][index]
                        };
                        rows.push((id, label, Step::Export(Item::Custom(changed))));
                    }
                }
                if exporting {
                    if item.ready() {
                        preview.push(tr!("Exclude fields with private details or credentials").to_string());
                        rows.push(("assistant-share-copy", tr!("Copy template"), Step::Copy(item.clone())));
                    } else {
                        preview.push(tr!("Select a field. Remove paths, secrets and long text.").to_string());
                    }
                    tr!("Template contents")
                } else {
                    preview.push(tr!("New draft without Project or access").to_string());
                    if name_taken(&snapshot, &words.name) {
                        preview.push(tr!("Name taken. Enter a new name in the draft.").to_string());
                    }
                    rows.push(("assistant-share-clear", tr!("Clear template from clipboard"), Step::Clear(item.clone())));
                    rows.push(("assistant-share-draft", tr!("Open new draft"), Step::Draft(item.clone())));
                    tr!("Included in the draft")
                }
            }
            Step::Copy(item) => {
                if let Some(line) = item.line().filter(|_| item.ready()) {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(line));
                    self.say_here(tr!("Template copied").to_string(), false, cx);
                }
                return;
            }
            Step::Draft(ref item) | Step::Clear(ref item) => {
                let clipboard = cx.read_from_clipboard().and_then(|clip| clip.text());
                if !codec::still_current(item.line().as_deref(), clipboard.as_deref()) {
                    self.share_step(pane, owner, Step::Choose, window, cx);
                    self.say_here(tr!("Clipboard changed. Review the template again.").to_string(), true, cx);
                    return;
                }
                if matches!(&step, Step::Clear(_)) {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
                    self.say_here(tr!("Template removed from clipboard").to_string(), false, cx);
                    return;
                }
                if self.assistants.sheet.is_some() {
                    self.say_here(tr!("Finish the open assistant draft first").to_string(), true, cx);
                    return;
                }
                let Words { agent, mut name, role, instructions } = item.words();
                if name_taken(&snapshot, &name) {
                    name.clear();
                }
                return self.open_shared_role(agent, name, role, instructions, window, cx);
            }
        };
        if !matches!(step, Step::Choose) {
            rows.push(("assistant-share-back", tr!("Back"), Step::Choose));
        }
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let revision = one.revision;
        let id = owner.clone();
        let at = window.mouse_position();
        let (actions, steps): (Vec<_>, Vec<_>) = rows.into_iter().map(|(name, label, step)| ((name, label), step)).unzip();
        let pending = Once::new(steps);
        let popup = controls::build_menu(window, cx, Some(420.0), move |menu, window, menu_cx| {
            let width = (f32::from(crate::scale::viewport(window).width) - 32.0).clamp(180.0, 360.0);
            let mut menu = menu.min_w(px(width)).max_w(px(width));
            let content = std::iter::once(heading.to_string()).chain(preview);
            for (line, label) in content.enumerate() {
                menu = menu.item(controls::menu_item(move |_, _| {
                    let row = div().w(px(width - 40.0)).text_size(px(13.0)).text_color(theme.text).child(label.clone());
                    probe::named(row, || format!("assistant-share-preview-{line}"))
                }).disabled(true));
            }
            menu = menu.separator();
            for (index, (name, label)) in actions.into_iter().enumerate() {
                let here = here.clone();
                let id = id.clone();
                let pending = pending.clone();
                let focus = menu.focus_handle(menu_cx);
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || name.to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        if this.sidebar.menu_focus.as_ref() != Some(&focus) {
                            return;
                        }
                        let Some(next) = pending.take().and_then(|steps| steps.into_iter().nth(index)) else { return };
                        this.close_tab_menu(window, cx);
                        if matches!(&next, Step::Export(Item::Custom(_)) | Step::Copy(Item::Custom(_)))
                            && !this.assistants.store.read().get(&id).is_some_and(|one| one.revision == revision)
                        {
                            this.share_step(pane, &id, Step::Choose, window, cx);
                            this.say_here(tr!("Assistant changed. Preview the template again.").to_string(), true, cx);
                            return;
                        }
                        this.share_step(pane, &id, next, window, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-share", None, at, popup, window, cx);
    }
}

// Shape whole clusters so even an unbroken instruction fits a narrow popup.
fn lines(value: &str, window: &Window, cx: &gpui_kit::App) -> Vec<String> {
    let room = (f32::from(crate::scale::viewport(window).width) - 32.0).clamp(180.0, 360.0) - 52.0;
    let mut result = Vec::new();
    let mut start = 0;
    for (at, cluster) in crate::graphemes::clusters(value) {
        let part = &value[start..at + cluster.len()];
        if at > start && controls::choice_shape::words_width(cx, part, 13.0, gpui_kit::FontWeight::NORMAL) > room {
            result.push(value[start..at].to_owned());
            start = at;
        }
    }
    result.push(value[start..].to_owned());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_and_export_have_the_same_sheet_limits() {
        let source = Words { agent: String::new(), name: "👩‍💻".repeat(40), role: "界".repeat(120), instructions: "é".repeat(600) };
        let item = Item::Custom(source.clone());
        assert!(item.ready());
        assert_eq!(Item::parse(&item.line().unwrap()).filter(Item::ready).unwrap().words(), source);
        for index in 0..3 {
            let mut words = source.clone();
            match index {
                0 => words.name.push('a'),
                1 => words.role.push('b'),
                _ => words.instructions.push('c'),
            }
            let item = Item::Custom(words);
            assert!(!item.ready());
            assert!(Item::parse(&item.line().unwrap()).filter(Item::ready).is_none());
        }
    }

    #[test]
    fn unsafe_fields_block_delivery_until_excluded() {
        let source = Words { role: "Check changes".into(), instructions: "Authorization: Bearer example".into(), ..Words::default() };
        assert!(!Item::Custom(source.clone()).ready());
        let safe = Item::Custom(source.toggled(&source, 2));
        assert!(safe.ready());
        assert!(Item::parse(&safe.line().unwrap()).unwrap().words().instructions.is_empty());
        for item in Template::ALL {
            assert_eq!(Item::parse(&item.line()).unwrap().words().role, item.role());
        }
    }
}
