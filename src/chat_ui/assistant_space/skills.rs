//! Selection belongs to the creation form. A page keeps only the snapshot for its assistant.
#![cfg(feature = "gui")]

use crate::assistant_skills::catalog::{self, Skill, Template};
use crate::assistant_skills::home::Home;
use crate::assistant_skills::manifest::Sync;
use crate::assistants::id::AssistantId;
use std::collections::BTreeSet;
use std::io;
use super::*;
use gpui_kit::component::{Disableable as _, switch::Switch};

#[derive(Clone, Debug, Default)]
pub(crate) struct Selection {
    template: Option<&'static Template>,
    checked: BTreeSet<&'static str>,
}

impl Selection {
    pub fn select(&mut self, id: Option<&str>) -> Option<&'static Template> {
        self.template = id.and_then(catalog::template);
        self.checked = self.template.into_iter().flat_map(|t| t.skills).map(|s| s.slug).collect();
        self.template
    }

    pub fn rows(&self) -> impl Iterator<Item = (&'static Skill, bool)> + '_ {
        self.template.into_iter().flat_map(|t| t.skills).map(|s| (s, self.checked.contains(s.slug)))
    }

    pub fn toggle(&mut self, slug: &str) {
        if let Some(skill) = self.template.and_then(|t| t.skills.iter().find(|s| s.slug == slug))
            && !self.checked.remove(slug) {
            self.checked.insert(skill.slug);
        }
    }

    /// Keep the exact instructions in the editable profile and the approval fingerprint.
    /// A later edit to a file in a working folder cannot silently change them.
    pub fn append_to(&self, rules: &mut String) {
        for (skill, _) in self.rows().filter(|(_, selected)| *selected) {
            if !rules.is_empty() { rules.push(' '); }
            rules.push_str(skill.steps);
        }
    }

    pub fn seed(&self, home: &Home) -> io::Result<()> {
        if let Some(template) = self.template {
            home.seed(template, &self.checked.iter().copied().collect::<Vec<_>>())?;
        }
        Ok(())
    }
}

pub(super) struct Skills {
    assistant: AssistantId,
    rows: Vec<(String, bool)>,
    pending: Option<u64>,
    status: String,
}

impl ChatView {
    pub(super) fn request_skills(&mut self, owner: &str, sync: bool, toggle: Option<(String, bool)>, cx: &mut Context<Self>) {
        let Some(assistant) = AssistantId::parse(owner) else { return };
        let page = &mut self.assistant_page;
        let skills = page.skills.get_or_insert_with(|| Skills {
            assistant, rows: Vec::new(), pending: None, status: String::new(),
        });
        if skills.assistant.as_str() != owner || skills.pending.is_some() { return; }
        page.request = page.request.wrapping_add(1);
        skills.pending = Some(page.request);
        skills.status = if sync { tr!("Working…") } else { tr!("Loading…") }.to_owned();
        cx.emit(ChatEvent::AssistantSpace(Act::Skills { owner: owner.to_owned(), request: page.request, sync, toggle }));
        cx.notify();
    }

    pub(crate) fn finish_skills(&mut self, request: u64, rows: io::Result<Vec<(String, bool)>>,
        sync: io::Result<Option<Sync>>, cx: &mut Context<Self>) {
        let Some(skills) = self.assistant_page.skills.as_mut().filter(|s| s.pending == Some(request)) else { return };
        skills.pending = None;
        skills.status = match rows {
            Ok(rows) => {
                skills.rows = rows;
                match sync {
                    Ok(None) => String::new(),
                    Ok(Some(report)) if report.conflicts.is_empty() => tr!("Skills synced").to_owned(),
                    Ok(Some(report)) => tr_f!("Skills left unchanged: {names}", names = report.conflicts.join(", ")).to_string(),
                    Err(error) => crate::io_words::why(&error),
                }
            }
            Err(error) => crate::io_words::why(&error),
        };
        cx.notify();
    }

    pub(super) fn skill_section(&self, space: &Space, cx: &Context<Self>) -> Option<AnyElement> {
        let skills = self.assistant_page.skills.as_ref().filter(|s| s.assistant.as_str() == space.assistant)?;
        if skills.rows.is_empty() && skills.status.is_empty() && !self.assistant_page.settings && !self.assistant_page.showing_skills { return None; }
        let theme = self.theme;
        let id = space.assistant.clone();
        let busy = skills.pending.is_some();
        let mut rows = Vec::new();
        for (skill, enabled) in &skills.rows {
            let slug = skill.clone();
            let owner = id.clone();
            let key = format!("assistant-own-skill-{slug}");
            let label = crate::assistant_grants::scrub::text(skill);
            let toggle = Switch::new(SharedString::from(key.clone())).small().checked(*enabled).disabled(busy)
                .accessibility_label(SharedString::from(label.clone()))
                .on_click(cx.listener(move |view, next: &bool, _, cx| {
                    cx.stop_propagation();
                    if !busy && view.settings_owner(&owner, cx) {
                        view.request_skills(&owner, true, Some((slug.clone(), *next)), cx);
                    }
                }));
            rows.push(div().w_full().min_h(px(LINE_LEAST)).flex().items_center().gap(px(S2)).px(px(S2))
                .child(div().min_w_0().flex_1().whitespace_normal().text_size(px(WORDS)).child(label))
                .child(named(div().child(toggle), move || key)).into_any_element());
        }
        let status = if rows.is_empty() && skills.status.is_empty() { tr!("No skills yet") } else { &skills.status };
        let button = crate::controls::icon_button("assistant-own-skills-sync", assets::RELOAD, theme)
            .tab_index(0).disabled(busy).tip_said(tr!("Sync skills"), None)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if !busy && view.settings_owner(&id, cx) {
                    view.request_skills(&id, true, None, cx);
                }
            }));
        if !status.is_empty() {
            rows.push(div().w_full().min_h(px(LINE_LEAST)).px(px(S2)).flex().items_center()
                .child(div().flex_1().min_w_0().text_size(px(WORDS)).text_color(dim(theme))
                    .child(crate::assistant_grants::scrub::text(status))).into_any_element());
        }
        let header = div().w_full().flex().items_center().justify_between()
            .child(part_title(theme, tr!("Skills")))
            .child(named(div().child(button), || "assistant-own-skills-sync".to_owned()));
        Some(div().w_full().flex_none().flex().flex_col().gap(px(S2))
            .child(header).child(settings::grouped(theme, rows)).into_any_element())
    }
}
