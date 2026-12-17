//! The notes that a scripted run says were written down for the work, so that the card of a switch can be pressed where no store of notes stands yet (the step `recall FILE`, `harness.rs`). An
//! offscreen build only: the app that a person runs has none of this, and nothing is read from a person's own files.
//!
//! FILE is a JSON list. Each element is
//! `{"id": "note-1", "revision": 1, "kind": "Constraint" or "Memory", "text": "...", "project": "/a/folder", "account": "work", "from": {"agent": "claude", "session": "s1", "title": "An earlier Thread", "stale": true}}`,
//! where `project`, `account` and `from` may be left out and `revision` is 1 by default. A `project` is the Project of that folder as this Computer names it. The file is read again at every look at
//! the notes, so that a script can change it between the card and the press and see the press refused; a file that cannot be read, or an element that is not as above, is a keeper that says so.

use crate::assistants::id::ProjectId;
use crate::handoff::recall::{Ask, Keeper, Kind, Link, Origin, Reach, Record, Silent, Spot, Unread};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The keeper of the file that a script named: none of its own where it names none, or says `off`.
pub(super) fn keeper(file: &str) -> Arc<dyn Keeper> {
    match file {
        "" | "off" => Arc::new(Silent),
        file => Arc::new(Stand(PathBuf::from(file))),
    }
}

/// A keeper that is a file of the run's own.
struct Stand(PathBuf);

impl Keeper for Stand {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        let text = std::fs::read_to_string(&self.0).map_err(|error| Unread { why: crate::io_words::why(&error) })?;
        let lines: Vec<Line> = serde_json::from_str(&text).map_err(|error| Unread { why: error.to_string() })?;
        Ok(lines.into_iter().map(Line::record).collect())
    }
}

#[derive(Deserialize)]
enum Binds {
    Constraint,
    Memory,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Heard {
    agent: String,
    session: String,
    title: String,
    stale: bool,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    revision: Option<u64>,
    kind: Binds,
    text: String,
    project: Option<String>,
    account: Option<String>,
    from: Option<Heard>,
}

impl Line {
    fn record(self) -> Record {
        let project = self.project.map(|root| ProjectId::of("", &crate::os_fs::canonical(Path::new(&root)).unwrap_or_else(|_| PathBuf::from(&root))));
        let origin = self.from.map(|heard| {
            let spot = Spot { marks: Vec::new(), nth: 0, of: 1, before: 0 };
            Origin { agent: heard.agent, session: heard.session, title: heard.title, spot, link: if heard.stale { Link::Stale } else { Link::Exact } }
        });
        let kind = match self.kind {
            Binds::Constraint => Kind::Constraint,
            Binds::Memory => Kind::Memory,
        };
        Record { id: self.id, revision: self.revision.unwrap_or(1), kind, text: self.text, reach: Reach { project, account: self.account }, origin }
    }
}
