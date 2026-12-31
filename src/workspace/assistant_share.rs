//! Local snapshots. Only reviewed text and a public agent key can reach the clipboard or sheet.
use super::*;
use crate::assistants::{id::AssistantId, names, record::Scope};
use crate::assistants::{Fault, package::{self, BotPackage}, soul};
use crate::assistant_space::{activity::{Activity, Cadence}, look_around};
#[path = "assistant_channels.rs"]
pub(super) mod channels;
mod codec;
mod review;
use review::Review;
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
    Role(&'static str),
    Custom(Words),
}

impl Item {
    fn words(&self) -> Words {
        match self {
            Self::Sample(item) => Words { role: item.role().into(), ..Words::default() },
            Self::Role(role) => Words { role: (*role).into(), ..Words::default() },
            Self::Custom(words) => words.clone(),
        }
    }

    fn line(&self) -> Option<String> {
        match self {
            Self::Sample(item) => Some(item.line()),
            Self::Role(_) => self.words().encode(),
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
    }
}

fn field_action(index: usize, included: bool) -> (&'static str, &'static str) {
    if included {
        [("assistant-share-name", tr!("Exclude name")), ("assistant-share-toggle-role", tr!("Exclude role")),
         ("assistant-share-instructions", tr!("Exclude instructions")), ("assistant-share-agent", tr!("Exclude agent"))][index]
    } else {
        [("assistant-share-name", tr!("Include name")), ("assistant-share-toggle-role", tr!("Include role")),
         ("assistant-share-instructions", tr!("Include instructions")), ("assistant-share-agent", tr!("Include agent"))][index]
    }
}

#[derive(Clone, Copy)]
enum Direction { Export, Import }

#[derive(Clone)]
enum Source {
    Thread(PaneId, AssistantId),
    General(gpui_kit::EntityId, Option<(AssistantId, u64)>),
}

enum Step {
    Choose,
    ExportPackage,
    ImportPackage,
    ReviewPackage(Box<BotPackage>, Direction, usize),
    ReviewActivity(Box<BotPackage>, String, bool),
    SavePackage(Box<BotPackage>),
    CreatePackage(Box<BotPackage>, String, bool),
    #[cfg(not(test))]
    Telegram,
    Paste,
    Export(Item),
    Import(Review),
    Copy(Item),
    Draft(Review),
    Clear(Review),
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
            self.share_step(Source::Thread(pane, tie.assistant.clone()), Step::Choose, window, cx);
        }
    }

    pub(super) fn bot_package(&mut self, export: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        let Some(owner) = sheet.package_owner() else { return };
        if export && owner.is_none() { return }
        let source = Source::General(sheet.name.entity_id(), owner);
        self.share_step(source, if export { Step::ExportPackage } else { Step::ImportPackage }, window, cx);
    }

    fn share_step(&mut self, source: Source, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.assistants.store.read();
        let personal = |id: &AssistantId| snapshot.get(id).filter(|one| one.is_active() && matches!(one.scope, Scope::Personal)
            && snapshot.unread().is_empty() && one.host.is_empty());
        let one = match &source {
            Source::Thread(pane, owner) => {
                let Some(one) = personal(owner).filter(|one| self.tabs.get(self.active).is_some_and(|tab| tab.focused == *pane)
                    && self.tie_of_pane(*pane, &snapshot, cx).is_some_and(|tie| &tie.assistant == owner && tie.host.is_empty()
                        && tie.agent == one.talks.agent)) else {
                    self.say_here(tr!("Open a personal assistant to share a template").to_string(), true, cx);
                    return;
                };
                Some(one)
            }
            Source::General(editor, owner) => {
                if self.machine.is_some() || !self.assistants.sheet.as_ref().is_some_and(|sheet|
                    sheet.name.entity_id() == *editor && sheet.package_owner().as_ref() == Some(owner)) { return }
                if let Some((id, revision)) = owner {
                    let Some(one) = personal(id).filter(|one| one.revision == *revision) else {
                        self.say_here(tr!("Assistant changed. Preview the template again.").into(), true, cx);
                        return;
                    };
                    Some(one)
                } else { None }
            }
        };
        let current = || one.map_or_else(Words::default, |one| Words {
            agent: if codec::portable(&one.talks.agent) { one.talks.agent.clone() } else { String::new() },
            name: one.name.clone(), role: one.role.clone(), instructions: one.conversation_rules.clone(),
        });
        let mut rows = Vec::new();
        let mut preview = Vec::new();
        let labels = [tr!("Name"), tr!("Role"), tr!("Instructions")];
        let heading = match step {
            Step::Choose => {
                rows.push(("assistant-share-role", tr!("Preview current template"), Step::Export(Item::Custom(Words { instructions: String::new(), ..current() }))));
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
                for (id, label, role) in [
                    ("assistant-share-debug", tr!("Debug"), tr!("Reproduce bugs and isolate their causes")),
                    ("assistant-share-tests", tr!("Tests"), tr!("Design tests for edge cases and regressions")),
                    ("assistant-share-performance", tr!("Performance"), tr!("Measure slow paths and verify improvements")),
                    ("assistant-share-release", tr!("Release notes"), tr!("Summarize user-visible changes and migration steps")),
                ] {
                    rows.push((id, label, Step::Export(Item::Role(role))));
                }
                rows.push(("assistant-share-paste", tr!("Review template from clipboard"), Step::Paste));
                rows.push(("assistant-export-package", tr!("Export…"), Step::ExportPackage));
                rows.push(("assistant-import-package", tr!("Import…"), Step::ImportPackage));
                #[cfg(not(test))]
                if let Some(one) = one && self.bot_channels(&one.id).is_ok_and(|rows| rows.iter().any(|c| c.enabled
                    && c.kind == crate::assistants::channels::ChannelKind::Telegram)) {
                    rows.push(("assistant-check-telegram", tr!("Check"), Step::Telegram));
                }
                preview.push(tr!("Name, role, instructions and public agent").to_string());
                preview.push(tr!("No Project, history, memory or access").to_string());
                preview.push(tr!("Open draft checks the clipboard again").to_string());
                tr!("Local assistant template")
            }
            #[cfg(not(test))]
            Step::Telegram => { if let Some(one) = one { self.check_telegram(one.id.clone(), cx); } return }
            Step::ImportPackage | Step::ExportPackage => {
                let importing = matches!(step, Step::ImportPackage);
                let picker = importing.then(|| cx.prompt_for_paths(gpui_kit::PathPromptOptions {
                    files: true, directories: false, multiple: false, prompt: Some(tr!("Import").into()),
                }));
                let avatar = one.and_then(|one| super::assistant_identity::avatar(one.id.as_str()));
                let store = self.assistants.store.clone();
                let one = one.cloned();
                cx.spawn_in(window, async move |this, cx| {
                    let path = if let Some(picker) = picker {
                        let Ok(Ok(Some(paths))) = picker.await else { return };
                        let Some(path) = paths.into_iter().next() else { return };
                        Some(path)
                    } else { None };
                    let result = cx.background_executor().spawn(async move {
                        if let Some(path) = path {
                            read_package(&path).map(|p| (p, Direction::Import))
                        } else {
                            prepare_package(&store, &one.ok_or(Fault::NoId)?, avatar).map(|p| (p, Direction::Export))
                        }
                    }).await;
                    let _ = this.update_in(cx, |this, window, cx| match result {
                        Ok((pkg, direction)) => this.share_step(source, Step::ReviewPackage(Box::new(pkg), direction, 0), window, cx),
                        Err(why) => this.say_here(why.to_string(), true, cx),
                    });
                }).detach();
                return;
            }
            Step::ReviewPackage(ref pkg, direction, index) => {
                let target = match direction {
                    Direction::Import => available_name(&snapshot, &pkg.name),
                    Direction::Export => pkg.name.clone(),
                };
                let details = package_details(pkg, &target);
                // Bound text shaping and the number of menu items even for a
                // maximum-size SOUL. The file is never reread between pages.
                let (page, more) = package_page(&details, index);
                for line in page.lines() { preview.extend(lines(line, window, cx)); }
                if index > 0 {
                    rows.push(("assistant-package-previous", tr!("Previous"),
                        Step::ReviewPackage(pkg.clone(), direction, index - 1)));
                }
                if more {
                    rows.push(("assistant-package-next", tr!("Next"),
                        Step::ReviewPackage(pkg.clone(), direction, index + 1)));
                }
                preview.push(tr!("No Project, history, memory or access").into());
                match direction {
                    Direction::Export => {
                        rows.push(("assistant-save-package", tr!("Save to file…"), Step::SavePackage(pkg.clone())));
                        tr!("Export…")
                    }
                    Direction::Import => {
                        preview.push(tr!("Review changes before confirming.").into());
                        if pkg.skills.iter().any(|slug| package::catalog_skill(slug).is_some()) {
                            rows.push(("assistant-install-package-skills", tr!("Create bot and install catalog skills"),
                                Step::ReviewActivity(pkg.clone(), target.clone(), true)));
                        }
                        rows.push(("assistant-create-package", tr!("Create bot"), Step::ReviewActivity(pkg.clone(), target, false)));
                        tr!("Import…")
                    }
                }
            }
            Step::ReviewActivity(ref pkg, ref name, install) => {
                if pkg.look_around.cadence == "Off" {
                    return self.share_step(source, Step::CreatePackage(pkg.clone(), name.clone(), install), window, cx);
                }
                preview.extend(lines(name, window, cx));
                preview.push(cadence_label(pkg).into());
                for line in pkg.look_around.focus.lines() { preview.extend(lines(line, window, cx)); }
                let mut off = pkg.clone();
                off.disable_activity();
                rows.push(("assistant-package-off", tr!("Off"), Step::CreatePackage(off, name.clone(), install)));
                rows.push(("assistant-package-enable", tr!("Turn on"), Step::CreatePackage(pkg.clone(), name.clone(), install)));
                tr!("Look around")
            }
            Step::SavePackage(ref pkg) => {
                let asked = cx.prompt_for_new_path(&crate::os_paths::home_dir(), Some("bot.cursio-bot.json"));
                let pkg = pkg.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let Ok(Ok(Some(path))) = asked.await else { return };
                    let result = cx.background_executor().spawn(async move { save_package(path, &pkg) }).await;
                    let _ = this.update(cx, |this, cx| match result {
                        Ok(()) => this.say_here(tr!("Saved").into(), false, cx),
                        Err(why) => this.say_here(why.to_string(), true, cx),
                    });
                }).detach();
                return;
            }
            Step::CreatePackage(ref pkg, ref name, install) => {
                let store = self.assistants.store.clone();
                let (pkg, name) = (pkg.clone(), name.clone());
                cx.spawn(async move |this, cx| {
                    let result = cx.background_executor().spawn(async move {
                        package::import_reviewed(&store, &pkg, &name, install, |id| install_preferences(id, &pkg))
                    }).await;
                    let _ = this.update(cx, |this, cx| match result {
                        Ok(_) => {
                            this.assistants.forget();
                            cx.refresh_windows();
                            this.say_here(tr!("Saved").into(), false, cx);
                        }
                        Err(why) => this.say_here(why.to_string(), true, cx),
                    });
                }).detach();
                return;
            }
            Step::Paste => {
                let clipboard = cx.read_from_clipboard().and_then(|clip| clip.text()).unwrap_or_default();
                let item = Item::parse(&clipboard).filter(Item::ready);
                let Some(item) = item else {
                    self.share_step(source, Step::Choose, window, cx);
                    let reason = if codec::unsupported(&clipboard) {
                        tr!("Unsupported template version. Ask for a compatible copy.")
                    } else {
                        tr!("Check the template for missing text, paths or secrets.")
                    };
                    self.say_here(reason.to_string(), true, cx);
                    return;
                };
                return self.share_step(source, Step::Import(Review::new(clipboard, item.words())), window, cx);
            }
            Step::Import(ref review) => {
                if !codec::still_current(Some(&review.original), cx.read_from_clipboard().and_then(|clip| clip.text()).as_deref()) {
                    self.share_step(source, Step::Choose, window, cx);
                    self.say_here(tr!("Clipboard changed. Review the template again.").to_string(), true, cx);
                    return;
                }
                let source = &review.source;
                let local = current();
                let selected = &review.selected;
                let taken = name_taken(&snapshot, &selected.name);
                let offered = !source.agent.is_empty() && self.offers_shared_agent(&source.agent);
                preview.push(tr!("New draft without Project or access").to_string());
                preview.push(tr!("Compare with the open assistant").to_string());
                if taken {
                    preview.push(tr!("Name taken. Enter a new name in the draft.").to_string());
                }
                for (index, value) in source.fields().into_iter().enumerate() {
                    if value.is_empty() {
                        continue;
                    }
                    let difference = if value == local.fields()[index] { tr!("Same") } else { tr!("Different") };
                    let skipped = selected.fields()[index].is_empty() || (index == 0 && taken);
                    let status = if skipped { tr!("Skipped") } else { tr!("Included") };
                    preview.push(format!("{} · {} · {}", labels[index], difference, status));
                    preview.extend(lines(value, window, cx));
                    if index == 0 && taken {
                        continue;
                    }
                    let (id, label) = field_action(index, !selected.fields()[index].is_empty());
                    rows.push((id, label, Step::Import(review.toggle(index))));
                }
                if !source.agent.is_empty() {
                    let status = if !offered {
                        tr!("Agent unavailable")
                    } else if selected.agent.is_empty() {
                        tr!("Skipped")
                    } else if source.agent == local.agent {
                        tr!("Same")
                    } else {
                        tr!("Different")
                    };
                    preview.push(format!("{} · {} · {}", tr!("Agent"), crate::assistants::lines::agent_name(&source.agent), status));
                    if offered {
                        let (id, label) = field_action(3, !selected.agent.is_empty());
                        rows.push((id, label, Step::Import(review.toggle(3))));
                    }
                }
                if selected.agent.is_empty() || !offered {
                    preview.push(tr!("Choose an agent in the new draft").to_string());
                }
                if review.draft(Some(&review.original), taken, offered).is_some() {
                    rows.push(("assistant-share-draft", tr!("Open new draft"), Step::Draft(review.clone())));
                } else {
                    preview.push(tr!("Include a name, role or instructions to continue").to_string());
                }
                rows.push(("assistant-share-clear", tr!("Clear template from clipboard"), Step::Clear(review.clone())));
                tr!("Review incoming fields")
            }
            Step::Export(ref item) => {
                let words = item.words();
                preview.push(tr!("Local copy only. No live access.").to_string());
                let source = current();
                if matches!(item, Item::Custom(_)) && !source.instructions.is_empty() && words.instructions.is_empty() {
                    preview.push(tr!("Instructions excluded").to_string());
                }
                if !words.agent.is_empty() {
                    preview.push(format!("{} · {}", tr!("Agent"), crate::assistants::lines::agent_name(&words.agent)));
                }
                if matches!(item, Item::Custom(_)) && !source.agent.is_empty() {
                    let (id, label) = field_action(3, !words.agent.is_empty());
                    rows.push((id, label, Step::Export(Item::Custom(words.toggled(&source, 3)))));
                }
                for (index, value) in words.fields().into_iter().enumerate() {
                    let included = !value.is_empty();
                    if included {
                        preview.push(labels[index].to_string());
                        if value.len() <= 4096 && codec::safe_text(value) && !value.chars().any(char::is_control) {
                            preview.extend(lines(value, window, cx));
                        } else {
                            preview.push(tr!("Field blocked. Exclude it to continue.").to_string());
                        }
                    }
                    if matches!(item, Item::Custom(_)) && !source.fields()[index].is_empty() {
                        let changed = words.toggled(&source, index);
                        let (id, label) = field_action(index, included);
                        rows.push((id, label, Step::Export(Item::Custom(changed))));
                    }
                }
                if item.ready() {
                    preview.push(tr!("Exclude fields with private details or credentials").to_string());
                    rows.push(("assistant-share-copy", tr!("Copy template"), Step::Copy(item.clone())));
                } else {
                    preview.push(tr!("Select a field. Remove paths, secrets and long text.").to_string());
                }
                tr!("Template contents")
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
                if !codec::still_current(Some(&item.original), clipboard.as_deref()) {
                    self.share_step(source, Step::Choose, window, cx);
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
                let taken = name_taken(&snapshot, &item.selected.name);
                let offered = !item.selected.agent.is_empty() && self.offers_shared_agent(&item.selected.agent);
                if !item.selected.agent.is_empty() && !offered {
                    let mut updated = item.clone();
                    updated.selected.agent.clear();
                    return self.share_step(source, Step::Import(updated), window, cx);
                }
                let Some(Words { agent, name, role, instructions }) = item.draft(clipboard.as_deref(), taken, offered) else {
                    return self.share_step(source, Step::Import(item.clone()), window, cx);
                };
                return self.open_shared_role(agent, name, role, instructions, window, cx);
            }
        };
        if matches!(source, Source::Thread(..)) && !matches!(step, Step::Choose) {
            rows.push(("assistant-share-back", tr!("Back"), Step::Choose));
        }
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let revision = one.map(|one| (one.id.clone(), one.revision));
        let at = window.mouse_position();
        let (actions, steps): (Vec<_>, Vec<_>) = rows.into_iter().map(|(name, label, step)| {
            let text = match &step {
                Step::ExportPackage | Step::ImportPackage => format!("{label} · {}", package::SUFFIX),
                #[cfg(not(test))]
                Step::Telegram => format!("{label} · {:?}", crate::assistants::channels::ChannelKind::Telegram),
                _ => label.to_owned(),
            };
            ((name, text), step)
        }).unzip();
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
                let source = source.clone();
                let revision = revision.clone();
                let pending = pending.clone();
                let focus = menu.focus_handle(menu_cx);
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), || name.to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        if this.sidebar.menu_focus.as_ref() != Some(&focus) {
                            return;
                        }
                        let Some(next) = pending.take().and_then(|steps| steps.into_iter().nth(index)) else { return };
                        this.close_tab_menu(window, cx);
                        if matches!(&next, Step::Export(Item::Custom(_)) | Step::Copy(Item::Custom(_)) | Step::Draft(_) | Step::ExportPackage | Step::SavePackage(_))
                            && !revision.as_ref().is_some_and(|(id, rev)| this.assistants.store.read().get(id).is_some_and(|one| one.revision == *rev))
                        {
                            if matches!(source, Source::Thread(..)) { this.share_step(source.clone(), Step::Choose, window, cx); }
                            this.say_here(tr!("Assistant changed. Preview the template again.").to_string(), true, cx);
                            return;
                        }
                        this.share_step(source.clone(), next, window, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-share", None, at, popup, window, cx);
    }
}

fn package_page(details: &str, index: usize) -> (&str, bool) {
    // Use page numbers because the proposed name or language can change
    // between presses. Even a single oversized cluster must make progress.
    let mut rest = details;
    for at in 0..=index {
        let end = crate::graphemes::clusters(rest).nth(1200).map_or(rest.len(), |(offset, _)| offset);
        if at == index || end == rest.len() { return (&rest[..end], end < rest.len()) }
        rest = &rest[end..];
    }
    (rest, false)
}

fn cadence_label(pkg: &BotPackage) -> &'static str {
    Workspace::look_cadences().into_iter()
        .find(|(cadence, _)| serde_json::json!(cadence) == pkg.look_around.cadence)
        .map_or(tr!("Unavailable"), |(_, name)| name)
}

fn package_details(pkg: &BotPackage, target: &str) -> String {
    use crate::assistants::connectors::Transport;
    let mut details = vec![format!("{} · {}", tr!("Name"), pkg.name), format!("{} · {}", tr!("Version"), pkg.version)];
    if target != pkg.name { details.push(format!("{} · {target}", tr!("Create bot"))); }
    if let Some(key) = &pkg.avatar_key { details.push(format!("{} · {key}", tr!("Bot avatars"))); }
    details.push(format!("{} · {}", tr!("Role"), pkg.role));
    for (label, seat) in [(tr!("Thread"), &pkg.talks), (tr!("Worker"), pkg.works.as_ref().unwrap_or(&pkg.talks))] {
        details.push(format!("{label} · {} · {}", seat.agent, seat.model.as_deref().unwrap_or(tr!("Default"))));
    }
    details.push(format!("{} · {}", tr!("Look around"), cadence_label(pkg)));
    if !pkg.look_around.focus.is_empty() { details.push(pkg.look_around.focus.clone()); }
    details.push(format!("{} · {}", tr!("Skills"), pkg.skills.len()));
    for slug in &pkg.skills {
        let origin = if package::catalog_skill(slug).is_some() { tr!("Catalog") } else { tr!("Missing") };
        details.push(format!("{slug} · {origin}"));
    }
    if !pkg.skills.is_empty() {
        details.push(tr!("Only enabled skill names are shared. Installation uses the local catalog.").into());
    }
    details.push(format!("{} · {} · {}", tr!("MCP servers"), pkg.connectors.servers.len(), tr!("Off")));
    for server in &pkg.connectors.servers {
        details.push(format!("{} · {}", server.name, server.id));
        match &server.transport {
            Transport::Stdio { command, args } => {
                details.push(format!("{} · {command} · {}", tr!("Command"), serde_json::json!(args)));
            }
            Transport::StreamableHttp { url } => details.push(format!("{} · {url}", tr!("URL"))),
        }
        if !server.env_var_names.is_empty() {
            details.push(format!("{} · {}", tr!("Environment"), server.env_var_names.join(", ")));
        }
    }
    if !pkg.route_paths.is_empty() {
        details.push(tr!("Routing paths").into());
        details.extend(pkg.route_paths.iter().cloned());
    }
    if !pkg.conversation_rules.is_empty() {
        details.push(tr!("Instructions").into());
        details.push(pkg.conversation_rules.clone());
    }
    if let Some(soul) = &pkg.soul_md {
        details.push(tr!("SOUL.md").into());
        details.push(soul.clone());
    }
    details.join("\n")
}

fn available_name(snapshot: &crate::assistants::snapshot::Snapshot, name: &str) -> String {
    if !name_taken(snapshot, name) { return name.to_owned() }
    let base = crate::graphemes::head(name, names::MOST_NAME - 5).trim_end();
    (2..=9999).map(|n| format!("{base} {n}")).find(|s| !name_taken(snapshot, s)).unwrap_or_else(|| name.into())
}

fn file_error(error: std::io::Error) -> Fault { Fault::Disk(crate::io_words::why(&error)) }

fn read_package(path: &std::path::Path) -> Result<BotPackage, Fault> {
    let (bytes, _) = soul::read(path, package::LIMIT).map_err(file_error)?;
    let raw = std::str::from_utf8(&bytes).map_err(|_| Fault::Text(tr!("Check the template for missing text, paths or secrets.").into()))?;
    Ok(package::preview_import(raw)?.package)
}

fn prepare_package(store: &crate::assistants::store::Store, one: &crate::assistants::record::Assistant,
    avatar: Option<&str>) -> Result<BotPackage, Fault>
{
    let activity = Activity::read(&look_around::path(&one.id)).map_err(Fault::Text)?;
    let cadence = serde_json::json!(activity.cadence);
    let text = if one.allowed.iter().any(|a| crate::assistants::store::is_home(&a.root)) {
        let home = soul::home(store, one).map_err(file_error)?;
        let (bytes, version) = soul::read(&home.join(soul::FILE), soul::LIMIT).map_err(file_error)?;
        version.map(|_| String::from_utf8(bytes)).transpose()
            .map_err(|_| Fault::Text(tr!("SOUL.md is unavailable in this assistant’s home.").into()))?
    } else { None };
    let cadence = cadence.as_str().ok_or_else(|| Fault::Text(tr!("Bot activity did not load.").into()))?;
    package::export_package(store, one, text.as_deref(), avatar, cadence, &activity.focus)
}

fn save_package(mut path: std::path::PathBuf, pkg: &BotPackage) -> Result<(), Fault> {
    if !path.as_os_str().to_string_lossy().ends_with(package::SUFFIX) {
        path.as_mut_os_string().push(package::SUFFIX);
    }
    if !crate::atomic_file::write_new(&path, &pkg.encode()?, crate::atomic_file::PRIVATE).map_err(file_error)? {
        return Err(Fault::Text(tr_f!("{path} is there already. Write another name", path = path.display())));
    }
    Ok(())
}

fn install_preferences(id: &AssistantId, pkg: &BotPackage) -> Result<(), Fault> {
    let cadence: Cadence = serde_json::from_value(serde_json::json!(pkg.look_around.cadence))
        .map_err(|_| Fault::Text(tr!("Check the template for missing text, paths or secrets.").into()))?;
    Activity::change(&look_around::path(id), |s| {
        s.cadence = cadence;
        s.focus.clone_from(&pkg.look_around.focus);
        Ok(())
    }).map_err(Fault::Text)?;
    if let Some(key) = &pkg.avatar_key {
        let dir = crate::config::data_dir().join("assistant-avatars");
        crate::atomic_file::make_private_folders(&dir).map_err(file_error)?;
        if !crate::atomic_file::write_new(&dir.join(id.as_str()), key.as_bytes(), crate::atomic_file::PRIVATE).map_err(file_error)? {
            return Err(Fault::NoId);
        }
    }
    Ok(())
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
    fn package_pages_keep_whole_clusters_and_survive_a_shorter_name() {
        let text = "e\u{301}".repeat(1201);
        let (first, more) = package_page(&text, 0);
        let (last, end) = package_page(&text, 1);
        assert!(more && !end);
        assert_eq!(format!("{first}{last}"), text);
        assert_eq!(last, "e\u{301}");
        assert_eq!(package_page("short", 1), ("short", false));
    }

    #[test]
    fn file_review_keeps_the_selected_contents_and_avoids_existing_names() {
        use crate::assistants::{record::{Draft, Seat}, store::Store};
        let base = crate::testkit::scratch::fresh("package-file");
        let store = Store::at(base.join("assistants.json"));
        let id = store.change(|snapshot, now| snapshot.create(Draft {
            name: "Blue".into(), role: String::new(), scope: Scope::Personal, host: String::new(),
            talks: Seat { agent: "claude".into(), model: None }, works: None, allowed: Vec::new(),
        }, now)).unwrap();
        let snapshot = store.inspect();
        let pkg = package::export_package(&store, snapshot.get(&id).unwrap(), None, None, "Off", "").unwrap();
        save_package(base.join("bot"), &pkg).unwrap();
        let file = base.join("bot.cursio-bot.json");
        let preview = read_package(&file).unwrap();
        assert_eq!(preview, pkg);
        let mut detailed = preview.clone();
        detailed.talks.model = Some("talk-model".into());
        detailed.works = Some(package::SeatHint { agent: "codex".into(), model: Some("worker-model".into()) });
        detailed.soul_md = Some("First line\nLast line".into());
        detailed.skills = vec!["unknown-skill".into()];
        detailed.look_around.focus = "Review regressions".into();
        detailed.route_paths = vec!["src/**".into()];
        detailed.connectors.servers.push(crate::assistants::connectors::BotMcpServer {
            id: "local".into(), name: "Local".into(), enabled: false, last_check: None,
            env_var_names: vec!["SERVICE_KEY".into()],
            transport: crate::assistants::connectors::Transport::Stdio { command: "serve-local".into(), args: vec!["--stdio".into()] },
        });
        let details = package_details(&detailed, "Green");
        for value in ["talk-model", "worker-model", "First line\nLast line", "unknown-skill", "Review regressions",
            "src/**", "SERVICE_KEY", "serve-local", "--stdio", "Green"] {
            assert!(details.contains(value));
        }
        assert!(save_package(file.clone(), &pkg).is_err());
        let target = available_name(&snapshot, &preview.name);
        assert!(!name_taken(&snapshot, &target));
        crate::atomic_file::write(&file, b"{}", crate::atomic_file::PRIVATE).unwrap();
        assert!(read_package(&file).is_err());
        let new_id = package::import_package(&store, &preview, &target).unwrap();
        assert_ne!(id, new_id);
        assert_eq!(store.inspect().get(&id), snapshot.get(&id));
    }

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

use crate::assistants::{channels::{ChannelConfig, ChannelKind}, store::Store};

pub(super) fn channel_name(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Telegram => tr!("Telegram"),
        ChannelKind::Slack => tr!("Slack"),
        ChannelKind::Discord => tr!("Discord"),
        ChannelKind::GitHub => tr!("GitHub"),
        ChannelKind::Linear => tr!("Linear"),
        ChannelKind::Webhook => tr!("Webhook"),
    }
}

pub(super) fn can_poll(channel: &ChannelConfig) -> bool {
    channel.enabled && channel.kind != ChannelKind::Webhook
}

/// Webhooks have a reviewed callback URL but no polling API.
pub(super) fn can_reply(channel: &ChannelConfig) -> bool {
    channel.enabled && (channel.kind != ChannelKind::Webhook || channel.endpoint_url.is_some())
        && channel.validate().is_ok()
}

/// The Inbox card accepts a single notice. Keep every account and its count
/// in that notice, including work saved before a later request failed.
#[cfg(not(test))]
pub(super) fn poll_channels(store: &Store, id: &AssistantId, rows: &[ChannelConfig]) -> Result<String, String> {
    channels::poll_channels(store, id, rows).notice()
}

#[cfg(not(test))]
pub(super) fn reply_to_channel(store: &Store, id: &AssistantId, channel: &ChannelConfig,
    message: &str, body: &str, approved: bool) -> Result<(), Fault> {
    channels::send_channel_reply(store, id, channel, message, body, approved)
}

// Production transports are absent from desktop tests.
#[cfg(test)]
pub(super) fn poll_channels(_: &Store, _: &AssistantId, _: &[ChannelConfig]) -> Result<String, String> {
    Err(tr!("Unavailable").into())
}

#[cfg(test)]
pub(super) fn reply_to_channel(_: &Store, _: &AssistantId, _: &ChannelConfig,
    _: &str, _: &str, _: bool) -> Result<(), Fault> {
    Err(Fault::Text(tr!("Unavailable").into()))
}
