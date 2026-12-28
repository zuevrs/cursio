//! Selection belongs to the creation form. A page keeps only the snapshot for its assistant.
#![cfg(feature = "gui")]

use crate::assistant_skills::catalog::{self, Skill, Template};
use crate::assistant_skills::home::{Home, Preview};
use crate::assistant_skills::manifest::Sync;
use crate::assistants::id::AssistantId;
use std::collections::BTreeSet;
use std::io;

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

#[derive(Clone, Debug, Default)]
pub(crate) enum Status {
    #[default]
    Idle,
    Syncing,
    Finished(Sync),
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Skills {
    pub assistant: AssistantId,
    pub rows: Vec<Preview>,
    pub status: Status,
    revision: u64,
}

impl Skills {
    pub fn new(assistant: AssistantId) -> Self {
        Self { assistant, rows: Vec::new(), status: Status::Idle, revision: 0 }
    }

    pub fn begin(&mut self) -> (AssistantId, u64) {
        self.revision += 1;
        self.status = Status::Syncing;
        (self.assistant.clone(), self.revision)
    }

    /// Ignore a completion that belongs to a different page or an older refresh.
    pub fn finish(&mut self, request: (AssistantId, u64), rows: io::Result<Vec<Preview>>, sync: io::Result<Sync>) {
        if request.0 != self.assistant || request.1 != self.revision {
            return;
        }
        self.status = match rows {
            Ok(rows) => {
                self.rows = rows;
                match sync {
                    Ok(report) => Status::Finished(report),
                    Err(error) => Status::Failed(crate::io_words::why(&error)),
                }
            }
            Err(error) => Status::Failed(crate::io_words::why(&error)),
        };
    }
}
