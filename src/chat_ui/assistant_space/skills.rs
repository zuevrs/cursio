//! Selection belongs to the creation form. A page keeps only the snapshot for its assistant.
#![cfg(feature = "gui")]

use crate::assistant_skills::catalog::{self, Skill, Template};
use crate::assistant_skills::home::Home;
use crate::assistant_skills::manifest::Sync;
use crate::assistants::id::AssistantId;
use std::collections::BTreeSet;
use std::io;
use super::*;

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
                    Ok(Some(report)) if report.conflicts.is_empty() && report.failed.is_empty() => tr!("Skills synced").to_owned(),
                    Ok(Some(report)) => {
                        let mut names = report.conflicts;
                        names.extend(report.failed.into_iter().map(|(root, kind)| {
                            format!("{root} · {}", crate::io_words::why(&io::Error::from(kind)))
                        }));
                        tr_f!("Skills left unchanged: {names}", names = names.join(", ")).to_string()
                    }
                    Err(error) => crate::io_words::why(&error),
                }
            }
            Err(error) => crate::io_words::why(&error),
        };
        cx.notify();
    }

    pub(crate) fn bot_skills(&self, owner: &str) -> Option<(&[(String, bool)], bool, &str)> {
        let skills = self.assistant_page.skills.as_ref().filter(|s| s.assistant.as_str() == owner)?;
        Some((&skills.rows, skills.pending.is_some(), &skills.status))
    }

    pub(crate) fn sheet_skills(&mut self, owner: &str, sync: bool, toggle: Option<(String, bool)>, cx: &mut Context<Self>) {
        if self.assistant_settings_visible(owner) {
            self.request_skills(owner, sync, toggle, cx);
        }
    }
}
