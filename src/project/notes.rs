//! `cursio project notes`: the notes that a Manager keeps for a project (`manager_notes`), read by a Manager that starts or comes back, and
//! added to by it. The project is the one the command runs in or `--pane`'s, as for the other verbs, and a Worktree of it is the project itself.
//!
//! Who adds is told by the server, not by what the command says: a pane that another pane started and that the person never marked as a
//! Manager is a helper, and what a helper reads in a file or a page may be written to make it add a line that its Manager would later read as
//! its own memory. A helper adds nothing; its Manager hears of it already (the feed, and these notes). A Manager's lines say `Manager`, and
//! a person's own shell or an agent that the person started says `Person`.

use super::Said;
use crate::control::Args;
use crate::manager_notes;
use serde_json::json;
use std::path::Path;

/// Who adds a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Author {
    Manager,
    Person,
    Helper,
}

impl Author {
    /// The word that stands before what was said in the line.
    fn word(self) -> &'static str {
        match self {
            Author::Manager => "Manager",
            Author::Person => "Person",
            Author::Helper => "Helper",
        }
    }
}

/// Who a pane is, by what the server says of it: a Manager by its mark, a pane that another one started and nobody marked a helper, and any other
/// pane, or none at all (a shell outside Cursio), a person.
pub(super) fn author_of(pane: Option<&crate::wire::PaneInfo>) -> Author {
    match pane {
        Some(pane) if pane.manager => Author::Manager,
        Some(pane) if pane.parent.is_some() => Author::Helper,
        _ => Author::Person,
    }
}

/// Who runs this command: the pane in the environment (`$CURSIO_PANE`) as the session server knows it. Asked only when a line is to be added.
fn caller() -> Result<Author, String> {
    let Some(pane) = crate::control::current_pane() else { return Ok(Author::Person) };
    let mut line = crate::control::connect_to(None, false)
        .map_err(|why| format!("this is pane {pane} and the session server cannot be asked whether it leads: {why}"))?;
    let panes = crate::control::panes_of(&mut line)?;
    Ok(author_of(panes.iter().find(|info| info.id == pane)))
}

/// What the notes of `project` say, for a person and as data: the file as it is, or how it comes to be when there is none.
pub(super) fn read_said(data: &Path, project: &Path) -> Result<Said, String> {
    let file = manager_notes::file_for(data, project);
    match manager_notes::read_in(data, project).map_err(|error| format!("the notes cannot be read: {}", crate::io_words::why(&error)))? {
        Some(text) => Ok(Said { json: json!({"ok": true, "root": project.to_string_lossy(), "file": file.to_string_lossy(), "notes": text}), text }),
        None => Ok(Said {
            json: json!({"ok": true, "root": project.to_string_lossy(), "file": null, "notes": null}),
            text: format!(
                "no notes for {} yet: a line comes here when a helper of its Manager starts, finishes, fails or asks, and `cursio project notes add TEXT...` adds one of your own\n",
                crate::projects::name_of(project)
            ),
        }),
    }
}

/// Adds the words of `author` to the notes of `project`. A helper's are refused, and so are no words.
pub(super) fn add_said(data: &Path, project: &Path, words: &[String], author: Author) -> Result<Said, String> {
    if author == Author::Helper {
        return Err("a helper adds nothing to the notes: its Manager hears of it, and what is worth keeping is the Manager's to say".to_string());
    }
    let Some(line) = manager_notes::own_line(author.word(), &words.join(" ")) else {
        return Err("add what? `cursio project notes add TEXT...` (put `--` before a text that starts with a dash)".to_string());
    };
    let file = manager_notes::add_in(data, project, std::slice::from_ref(&line))
        .map_err(|error| format!("the notes cannot be written: {}", crate::io_words::why(&error)))?;
    Ok(Said {
        json: json!({"ok": true, "root": project.to_string_lossy(), "file": file.to_string_lossy(), "added": line}),
        text: format!("added to the notes of {}\n", crate::projects::name_of(project)),
    })
}

/// `cursio project notes [add TEXT...]` for the project whose root is `root`.
pub(super) fn said(root: &Path, args: &Args) -> Result<Said, String> {
    let project = manager_notes::project_of(root)
        .ok_or_else(|| format!("{} is not a project (it is the whole of a disk or of a home): open the folder of one", root.display()))?;
    let data = crate::config::data_dir();
    match args.words.split_first() {
        None => read_said(&data, &project),
        Some((word, text)) if word == "add" => add_said(&data, &project, text, caller()?),
        Some((word, _)) => Err(format!("cursio project notes {word}? (nothing reads them, `add TEXT...` adds a line)")),
    }
}
