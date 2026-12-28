//! Handing something from an ordinary Thread to an assistant, and nothing more than what was shown.
//!
//! A person who names an assistant with `@` in the field of a Thread does not hand over the Thread. What goes is a `Parcel`: the words they wrote for it, the text they selected, the files they
//! attached, and each of those is listed on a card, with who gets it and where it works, BEFORE anything is sent (`show`). A press on the card then asks again (`confirm`) with the assistant, its
//! folder, its agent and the card that was shown all read NOW: an assistant that was archived, a Project that was taken back, an agent that was changed or one that cannot be used any more between
//! the choice and the press is refused with the reason, and nothing of the parcel reaches it. Choosing an assistant, looking at the card and cancelling it change nothing: no assistant is opened,
//! no agent is started, no message is made until `confirm` says yes and the window sends.

use super::agent::{Facts, Part};
use super::binding::Identity;
use super::boundary::Cleared;
use super::id::AssistantId;
use super::lines::agent_name;
use super::permit::{Ask, Refused};
use super::sheet::Reach;
use super::snapshot::Snapshot;
use std::path::Path;

/// The most text of a selection that is handed over: what is longer is not cut (a half of a passage is another passage) but refused, and the person selects less.
pub const MOST_SELECTION: usize = 20_000;

/// A file that is handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Where it lies, as the field of the Thread has it.
    pub path: String,
    pub bytes: u64,
}

/// What is handed over, and nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parcel {
    /// What the person wrote for the assistant, without the name that addressed it.
    pub words: String,
    /// The text that they selected in the Thread, exactly as it stands there; empty where they selected none.
    pub selection: String,
    /// The files that they attached to the message.
    pub files: Vec<File>,
}

impl Parcel {
    /// Nothing is in it: there is nothing to hand over.
    pub fn is_empty(&self) -> bool {
        self.words.trim().is_empty() && self.selection.is_empty() && self.files.is_empty()
    }

    /// The message that the assistant gets, as the card shows it: the words, and the selection under them with each of its lines quoted, so that it is told from the words and nothing of it is
    /// changed (`unquoted` gives it back).
    pub fn message(&self) -> String {
        let mut out = self.words.trim().to_string();
        if !self.selection.is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(&quoted(&self.selection));
        }
        out
    }
}

/// `text` with each of its lines after a `> `: a line break of the text stays one.
pub fn quoted(text: &str) -> String {
    text.split('\n').map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// What `quoted` quoted, as it was: the tail of a message that is only a quote.
#[cfg(test)]
pub fn unquoted(quote: &str) -> String {
    quote.split('\n').map(|line| line.strip_prefix("> ").or_else(|| line.strip_prefix('>')).unwrap_or(line)).collect::<Vec<_>>().join("\n")
}

/// Who gets it and where they work, as the card says it. Every part of it is checked again at `confirm`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub id: AssistantId,
    pub name: String,
    /// The agent that it talks with, by the name of its card.
    pub agent: String,
    pub model: Option<String>,
    pub reach: Reach,
    /// The folder of the Project that it would work in, as it really lies.
    pub project: String,
    /// What the assistant was at when the card was made: one that was changed since is looked at again.
    pub revision: u64,
}

/// The card: who, and what would go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub cover: Cover,
    pub parcel: Parcel,
    /// What could not be confirmed of the agent (it may still be used): the card says that the start finds out.
    pub unconfirmed: bool,
    source: Cleared,
    reviewed: (Cover, Parcel),
    attachments: Option<Vec<Attachment>>,
}

impl Preview {
    pub(crate) fn project_id(&self) -> &super::id::ProjectId {
        &self.source.project
    }
}

/// Keep the original open so deleting and recreating a name cannot recycle its
/// number while a review or a handed draft is live.
#[derive(Clone, Debug)]
struct Attachment {
    selected: File,
    target: std::path::PathBuf,
    identity: (u64, u64),
    modified: std::time::SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
    _held: std::sync::Arc<std::fs::File>,
}

impl PartialEq for Attachment {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(unix)]
        if self.changed != other.changed {
            return false;
        }
        self.selected == other.selected && self.target == other.target
            && self.identity == other.identity && self.modified == other.modified
    }
}

impl Eq for Attachment {}

fn inspect(file: &File, source: &Cleared, owner: &super::record::Assistant) -> Option<Attachment> {
    let path = Path::new(&file.path);
    if !path.is_absolute() || path.components().any(|part| part == std::path::Component::ParentDir) {
        return None;
    }
    let target = crate::os_fs::canonical(path).ok()?;
    if !target.starts_with(&source.root)
        || owner.check_use("", path.parent()?).ok()?.project != source.project
        || owner.check_use("", target.parent()?).ok()?.project != source.project {
        return None;
    }
    let before = target.symlink_metadata().ok()?;
    if !before.is_file() || before.len() != file.bytes {
        return None;
    }
    #[cfg(unix)]
    let identity = crate::os_fs::file_identity(&before)?;
    #[cfg(windows)]
    let local = |meta: &std::fs::Metadata| {
        use std::os::windows::fs::MetadataExt;
        // Reparse points, offline files and recall-on-access placeholders.
        meta.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) == 0
    };
    #[cfg(windows)]
    let identity = {
        if !local(&before) {
            return None;
        }
        crate::os_query::file_identity(&target)?
    };

    // A metadata-only lookup can succeed for an unreadable file. Never follow
    // a link substituted between resolving the selection and opening it.
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(crate::os_fs::O_NONBLOCK | 0x20000000); // O_NOFOLLOW_ANY
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let mut held = options.open(&target).ok()?;
    let meta = held.metadata().ok()?;
    if !meta.is_file() || meta.len() != file.bytes || crate::os_fs::canonical(path).ok()? != target {
        return None;
    }
    #[cfg(unix)]
    if crate::os_fs::file_identity(&meta)? != identity || crate::os_fs::file_identity(&target.symlink_metadata().ok()?)? != identity {
        return None;
    }
    #[cfg(windows)]
    {
        if !local(&meta)
            || crate::os_query::held_identity(&held)? != identity || crate::os_query::file_identity(&target)? != identity {
            return None;
        }
    }
    if file.bytes > 0 {
        use std::io::Read;
        held.read_exact(&mut [0]).ok()?;
    }
    let modified = meta.modified().ok()?;
    if modified != before.modified().ok()? {
        return None;
    }
    #[cfg(unix)]
    let changed = {
        use std::os::unix::fs::MetadataExt;
        (meta.ctime(), meta.ctime_nsec())
    };
    Some(Attachment {
        selected: file.clone(), target, identity, modified,
        #[cfg(unix)]
        changed,
        _held: held.into(),
    })
}

fn attachments(parcel: &Parcel, source: &Cleared, owner: &super::record::Assistant) -> Option<Vec<Attachment>> {
    parcel.files.iter().map(|file| inspect(file, source, owner)).collect()
}

/// Why nothing is handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The assistant cannot be used for this now, and why (`permit`).
    Refused(Refused),
    /// There is nothing to hand over: no words, no selection and no files.
    Empty,
    /// The selection is longer than `MOST_SELECTION`.
    TooLong { most: usize },
    /// The assistant is not as it was when the card was shown (it was changed, or its Project or agent is another): the card is shown again.
    Changed,
}

impl std::fmt::Display for Stop {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stop::Refused(refused) => std::fmt::Display::fmt(refused, out),
            Stop::Empty => out.write_str("there is nothing to hand over: write something, select some text or attach a file"),
            Stop::TooLong { most } => write!(out, "the selection is longer than {most} letters: select less of it"),
            Stop::Changed => out.write_str("the assistant was changed since you looked at it: look at it again"),
        }
    }
}

/// Who the use is for: this Computer and the agent that was set up, with no account (nothing is gone back to here, so none is compared).
fn who_for(snapshot: &Snapshot, id: &AssistantId, host: &str) -> Option<Identity> {
    snapshot.get(id).map(|one| Identity { host: host.to_string(), agent: one.seat_for(Part::Talks).agent.clone(), account: String::new() })
}

/// What a use for the talking is permitted, and the cover of it, read now.
fn cover_now(snapshot: &Snapshot, id: &AssistantId, host: &str, folder: &Path, facts: &Facts) -> Result<(Cover, Cleared, bool), Stop> {
    let who = who_for(snapshot, id, host).ok_or_else(|| Stop::Refused(Refused::Assistant(super::Fault::Unknown(id.clone()))))?;
    let permit = snapshot.permit(&Ask { assistant: id, part: Part::Talks, folder, who: &who, binding: None, facts }).map_err(Stop::Refused)?;
    let one = permit.assistant;
    let cover = Cover {
        id: one.id.clone(),
        name: one.name.clone(),
        agent: agent_name(&one.talks.agent),
        model: one.talks.model.clone(),
        reach: Reach::of(&one.scope),
        project: permit.cleared.root.to_string_lossy().into_owned(),
        revision: one.revision,
    };
    Ok((cover, permit.cleared.clone(), !permit.ready.unconfirmed.is_empty()))
}

/// The card for handing `parcel` to the assistant `id` from a Thread that works in `folder` of the Computer `host`: who gets it and where it works, and what goes. Refused where the assistant
/// cannot be used for this, with the reason; nothing is changed or started either way.
pub fn show(snapshot: &Snapshot, id: &AssistantId, host: &str, folder: &Path, parcel: Parcel, facts: &Facts) -> Result<Preview, Stop> {
    if parcel.selection.chars().count() > MOST_SELECTION {
        return Err(Stop::TooLong { most: MOST_SELECTION });
    }
    let (cover, source, unconfirmed) = cover_now(snapshot, id, host, folder, facts)?;
    let attachments = attachments(&parcel, &source, snapshot.get(id).ok_or(Stop::Changed)?);
    Ok(Preview { reviewed: (cover.clone(), parcel.clone()), cover, parcel, unconfirmed, source, attachments })
}

/// What a press on the card may go on with: the message, the files and the folder that the assistant works in, as they were checked at that moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sendable {
    pub to: AssistantId,
    pub cleared: Cleared,
    /// The message exactly as the card shows it.
    pub message: String,
    pub files: Vec<File>,
}

/// The answer to a press on the card: `snapshot` is a read of the file made NOW (not the one the card was made from), and so are `folder` and `facts`. It says yes only for what was shown: the
/// assistant and what the card said of it are as they were, it may still be used in this folder, and there is something to hand over.
pub fn confirm(snapshot: &Snapshot, shown: &Preview, host: &str, folder: &Path, facts: &Facts) -> Result<Sendable, Stop> {
    if shown.cover != shown.reviewed.0 || shown.parcel != shown.reviewed.1 {
        return Err(Stop::Changed);
    }
    if shown.parcel.is_empty() {
        return Err(Stop::Empty);
    }
    verify(snapshot, shown, host, folder, facts, |_| true)?;
    Ok(Sendable {
        to: shown.cover.id.clone(),
        cleared: shown.source.clone(),
        message: shown.parcel.message(),
        files: shown.parcel.files.clone(),
    })
}

/// A handed draft can outlive startup. Removing a chip must let the person
/// recover without silently blessing a replacement of any remaining file.
pub(crate) fn verify_draft(snapshot: &Snapshot, shown: &Preview, folder: &Path, facts: &Facts, paths: &[String]) -> Result<(), Stop> {
    // A changed spelling must not turn a reviewed attachment into an
    // unchecked one. Only deliberate omissions can narrow the original list.
    let mut selected = shown.reviewed.1.files.iter();
    for path in paths {
        if !selected.any(|file| &file.path == path) {
            return Err(Stop::Changed);
        }
    }
    verify(snapshot, shown, "", folder, facts, |file| paths.contains(&file.path))
}

fn verify(snapshot: &Snapshot, shown: &Preview, host: &str, folder: &Path, facts: &Facts, retained: impl Fn(&File) -> bool) -> Result<(), Stop> {
    let (cover, cleared, unconfirmed) = cover_now(snapshot, &shown.reviewed.0.id, host, folder, facts)?;
    if cover != shown.reviewed.0 || cleared != shown.source || (unconfirmed && !shown.unconfirmed) {
        return Err(Stop::Changed);
    }
    let owner = snapshot.get(&cover.id).ok_or(Stop::Changed)?;
    let denied = || Stop::Refused(Refused::Place(super::boundary::Denied::NotAllowed));
    for original in shown.attachments.as_ref().ok_or_else(denied)? {
        if retained(&original.selected) {
            let current = inspect(&original.selected, &cleared, owner).ok_or_else(denied)?;
            if &current != original {
                return Err(Stop::Changed);
            }
        }
    }
    Ok(())
}

/// Only a named destination can receive a recap. Keep it separate from
/// the approved parcel so a replay cannot change what the person sent.
pub(crate) fn sibling_context(snapshot: &Snapshot, tasks: &crate::assistant_tasks::book::Book,
    owner: &AssistantId, caller: &crate::assistant_tasks::record::Caller, now: u64,
) -> Option<crate::assistant_tasks::book::SiblingWork> {
    let mut packet = tasks.sibling_work(snapshot, owner, caller, now)?;
    packet.text = quoted(&packet.text);
    Some(packet)
}
