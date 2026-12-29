//! The preview of a handed-over task: everything a person is shown before they say yes, made once and sealed.
//!
//! A `Preview` holds who it is for, which agent and model do the work, on which Computer and account, in which project and folder, what the task is, the passages that were picked out, the files
//! that it is told to read, what it is allowed to do, how it is held, and what was LEFT OUT and why. Its private fields have no setters: it is made by `Preview::build` and read through its
//! getters, and the digest that goes with it (`digest`) is what a yes is bound to. A preview that was read back from a file is only used when `intact` says that its digest, its brief and its
//! brief's make-up are all what the fields say (a hand edit of the file, or a build that wrote it another way, is not one a person saw).
//!
//! ## What is in the packet, and what cannot be
//!
//! The brief that the child gets as its first message is made from the statement, the passages, the decisions that a person chose and the file names, in `render`, and from nothing else: `intact` makes
//! the brief again from the fields and holds it equal to the one that is kept, so nothing can ride in it that the preview does not show. No history of a Thread, no log and no content of a file is
//! added by this module, and no memory of the assistant either unless a person chose it for this very task: a preview is made with NO decision unless the caller names some (`build_with`), the ones
//! it names are in the preview, in its digest and in the brief, and a task that carries any is `Material::Decisions`, which no rule covers. The start asks the same (`guard`): the first message must
//! be exactly this brief. What looks like a secret is left out and listed: a passage or a decision whose text the redactor would change (`report::redact`: a key, a
//! token, a login in an address, a private key), and a file whose name usually holds one (`refs`). A statement or a title that looks like a secret is not left out, since it is the task: the preview
//! is refused.

use super::refs::{self, FileRef, Kind};
use super::scope::{Actions, Material};
use crate::assistant_tasks::evidence::WorktreeId;
use crate::assistant_tasks::record::{Access, Executor, Operation};
use crate::assistants::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The most bytes of what the assistant says the task is.
pub const MOST_STATEMENT: usize = 6 * 1024;
/// The most bytes of one passage, and how many there may be. A longer passage is refused and never cut: a cut passage is not what the assistant picked.
pub const MOST_PASSAGE: usize = 4 * 1024;
pub const MOST_PASSAGES: usize = 8;
/// Reserved preview source. Even an inbound passage with this label requires a fresh yes.
pub const PERSONALITY_SOURCE: &str = "Assistant personality";
/// The most files that a task is told to read.
pub const MOST_FILES: usize = 16;
/// The most decisions of the assistant that go along with one task, and the most bytes of one on its one line. What a person chose is carried whole and never cut: a longer one is refused.
pub const MOST_DECISIONS: usize = 8;
pub const MOST_DECISION: usize = 2 * 1024;

/// ACP sends larger pictures as reduced copies. Keep the approved bytes intact.
pub const MOST_IMAGE: u64 = 3 << 20;
pub const REATTACH: &str = "The image is missing, changed or unsupported. Reattach a PNG or JPEG up to 3 MB from this Project or paste a screenshot.";
pub const NO_IMAGES: &str = "Choose an agent that accepts images and reattach the image.";

/// Only an explicit choice on the parent card can add binary data. A Project
/// file reference on its own still means "read this path in your checkout".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub path: String,
    pub mime: String,
    pub byte_len: u64,
    pub sha256: String,
}

impl Attachment {
    pub fn supported(host: &str, agent: &str) -> bool {
        use crate::vendors::thread_caps::{Cap, Run, Which};
        host.is_empty() && matches!(Run::of_card(crate::vendors::by_key(agent)).get(Which::Images), Cap::Yes(_))
    }

    fn path_ok(path: &str) -> bool {
        !path.is_empty() && path.len() <= 4096 && path.trim() == path && !path.chars().any(char::is_control)
            && !path.split(['/', '\\']).any(|part| part == "..")
    }

    fn bounded(&self) -> bool {
        Self::path_ok(&self.path) && matches!(self.mime.as_str(), "image/png" | "image/jpeg")
            && (1..=MOST_IMAGE).contains(&self.byte_len) && self.sha256.len() == 64
            && self.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    /// The only source outside the Project is a direct child of the private
    /// paste store. Project paths must resolve to themselves, including every parent.
    fn read(folder: &Path, path: &str) -> Option<(Self, Vec<u8>)> {
        use std::io::Read as _;
        if !Self::path_ok(path) { return None }
        let input = Path::new(path);
        let pasted = crate::kept_pictures::pasted_dir();
        let (root, relative) = if input.is_absolute() && input.parent() == Some(pasted.as_path()) {
            if !crate::os_fs::is_own_private_folder(&std::fs::symlink_metadata(&pasted).ok()?) { return None }
            (crate::os_fs::canonical(&pasted).ok()?, input.file_name()?.to_str()?)
        } else {
            let name = if input.is_absolute() { input.strip_prefix(folder).ok()?.to_str()? } else { path };
            if crate::os_fs::canonical(folder).ok()? != folder { return None }
            (folder.to_owned(), name)
        };
        let found = refs::resolve(&root, relative).ok()?;
        if found.kind != Kind::File || found.real != found.path || looks_secret(relative) { return None }
        let source = root.join(&found.path);
        if root.join(relative) != source { return None }
        let mut options = std::fs::File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        }
        let file = options.open(&source).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || !(1..=MOST_IMAGE).contains(&meta.len()) || crate::os_fs::canonical(&source).ok()? != source {
            return None;
        }
        #[cfg(unix)]
        if crate::os_fs::file_identity(&meta) != crate::os_fs::file_identity(&std::fs::symlink_metadata(&source).ok()?) {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(meta.len() + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 != meta.len() { return None }
        let mime = match source.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                && bytes.ends_with(b"\0\0\0\0IEND\xaeB`\x82") => "image/png",
            "jpg" | "jpeg" if bytes.starts_with(&[255, 216, 255]) && bytes.ends_with(&[255, 217]) => "image/jpeg",
            _ => return None,
        };
        let (width, height) = crate::term_images::image_dimensions(&bytes)?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 32_000_000 { return None }
        let image = Self { path: path.into(), mime: mime.into(), byte_len: meta.len(), sha256: crate::sha256::hex(&bytes) };
        Some((image, bytes))
    }

    pub fn select(folder: &Path, path: &str) -> Result<Self, &'static str> {
        Self::read(folder, path).map(|(image, _)| image).ok_or(REATTACH)
    }

    /// Deliver the very bytes checked here. The worker never reopens a parent path.
    pub fn verified(&self, folder: &Path) -> Result<Vec<u8>, &'static str> {
        let (actual, bytes) = Self::read(folder, &self.path).ok_or(REATTACH)?;
        if actual != *self { return Err(REATTACH) }
        Ok(bytes)
    }
}

/// Domain separation keeps an image grant distinct from every legal text brief.
pub(crate) fn brief_digest(text: &str, image: Option<&Attachment>) -> String {
    let Some(image) = image else { return crate::sha256::hex(text.as_bytes()) };
    let mut parts = String::from("assistant-image-v1\0");
    for part in [text, &image.path, &image.mime, &image.byte_len.to_string(), &image.sha256] {
        put(&mut parts, part);
    }
    crate::sha256::hex(parts.as_bytes())
}

/// A passage that the assistant picked out, as it is given.
#[derive(Clone, Copy, Debug)]
pub struct Passage<'a> {
    /// Where it is from, on one line: a file, a Thread, a page.
    pub source: &'a str,
    pub text: &'a str,
}

/// What the task is, as the assistant says it.
#[derive(Clone, Copy, Debug)]
pub struct Content<'a> {
    pub title: &'a str,
    pub statement: &'a str,
    pub passages: &'a [Passage<'a>],
    /// Paths of files or folders in the folder the task works in, as written.
    pub files: &'a [&'a str],
}

/// What is true of the world when the preview is made: who, where and how it is held. Everything here comes from the checks that were made (`permit`, the card, the confinement), never from the
/// request.
#[derive(Clone, Copy, Debug)]
pub struct Basics<'a> {
    pub recipient: &'a AssistantId,
    pub recipient_name: &'a str,
    pub executor: &'a Executor,
    /// The agent as a person calls it.
    pub agent_name: &'a str,
    pub host: &'a str,
    pub account: &'a str,
    pub project: &'a ProjectId,
    /// The folder the task works in, a real place (links followed): the files that are named are looked at in it.
    pub folder: &'a Path,
    pub access: Access,
    /// How the agent is held to that access, in words (`confine::Held`).
    pub held: &'a str,
    /// Where the work is done and what becomes of it, in words.
    pub isolation: &'a str,
}

/// A passage as the preview shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub source: String,
    pub text: String,
}

/// A decision of the assistant that a person chose to hand over with this one task, as the preview shows it and the brief carries it: the one line of its words, whether it is a rule that must be
/// kept, and the name and revision that its keeper knows it by, so that a decision that is changed or taken back afterwards is not the one that was shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carried {
    pub id: String,
    pub revision: u64,
    /// A rule that must be kept, and not a note.
    pub rule: bool,
    pub text: String,
}

/// Why a thing was left out of the preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "left", rename_all = "snake_case")]
pub enum Left {
    /// The passage's text looks like it holds a secret.
    Secret,
    /// The path cannot be used.
    Path { why: refs::Why },
}

impl Left {
    pub fn code(&self) -> &'static str {
        match self {
            Left::Secret => "secret",
            Left::Path { why } => why.code(),
        }
    }

    pub fn words(&self) -> String {
        match self {
            Left::Secret => "its text looks like it holds a secret".to_string(),
            Left::Path { why } => why.words(),
        }
    }
}

/// Something that was asked to go along and does not: what it was, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Omitted {
    /// A label that never holds the text of a passage: its place in the list and where it is from, or the path that was named.
    pub what: String,
    pub why: Left,
}

impl Omitted {
    /// How a passage that was left out is named: its place in the list (the first is 1) and where it is from.
    pub fn passage(place: usize, source: &str) -> String {
        format!("passage {place} from {source}")
    }

    /// How a file that was left out is named: the path that was asked for, on one line.
    pub fn file(raw: &str) -> String {
        format!("file {}", crate::assistant_tasks::one_line(raw))
    }

    /// How a decision that was left out is named: its place in the list that was given (the first is 1), and never its words.
    pub fn decision(place: usize) -> String {
        format!("decision {place}")
    }
}

/// Why a preview could not be made at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// This has nothing in it.
    Empty(&'static str),
    /// This is longer than a packet takes: it is never cut, since a cut text is not what was picked.
    Long { what: &'static str, most: usize },
    /// There are more of these than a packet takes.
    Many { what: &'static str, most: usize },
    /// This holds control characters that a terminal would take for a command.
    Control(&'static str),
    /// This looks like it holds a secret, and it is the task itself, so it cannot be left out.
    Secret(&'static str),
    /// A line that cannot be kept (the words say why).
    Line(String),
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unfit::Empty(what) => write!(out, "the {what} is empty"),
            Unfit::Long { what, most } => write!(out, "the {what} is longer than {most} bytes: give the task less to go on"),
            Unfit::Many { what, most } => write!(out, "there are more than {most} {what}: pick fewer"),
            Unfit::Control(what) => write!(out, "the {what} has control characters in it"),
            Unfit::Secret(what) => write!(out, "the {what} looks like it holds a secret, and nothing that does is handed to another agent"),
            Unfit::Line(words) => out.write_str(words),
        }
    }
}

/// The preview. Made by `build`, read through its getters, and bound by `digest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preview {
    recipient: AssistantId,
    recipient_name: String,
    executor: Executor,
    agent_name: String,
    host: String,
    account: String,
    project: ProjectId,
    folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<WorktreeId>,
    access: Access,
    title: String,
    statement: String,
    passages: Vec<Shown>,
    files: Vec<FileRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<Attachment>,
    /// The decisions of the assistant that a person chose to hand over with this task: none unless one was chosen (`build_with`), and then rules first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    decisions: Vec<Carried>,
    actions: Actions,
    material: Material,
    omitted: Vec<Omitted>,
    held: String,
    isolation: String,
    brief: String,
    brief_digest: String,
    digest: String,
}

/// Adds one part to what a digest is made of, with its length in front so that two parts cannot be moved against each other to make the same text.
fn put(text: &mut String, part: &str) {
    text.push_str(&part.len().to_string());
    text.push(':');
    text.push_str(part);
    text.push('\0');
}

fn access_word(access: Access) -> &'static str {
    match access {
        Access::Read => "read",
        Access::Edit => "edit",
    }
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::File => "file",
        Kind::Folder => "folder",
    }
}

/// The brief from what the preview shows: the statement, then each passage between marks that say where it begins and ends and where it is from, then the decisions that a person chose (the rules that
/// must be kept, then the others, each on a line of its own, between marks, and told to be no permission), then the names of the files. Nothing else, and no decisions where none was chosen.
fn render(statement: &str, passages: &[Shown], decisions: &[Carried], files: &[FileRef]) -> String {
    let mut out = statement.trim_end().to_string();
    for (at, one) in passages.iter().enumerate() {
        let number = at + 1;
        out.push_str(&format!("\n\n--- Passage {number}, from {} ---\n{}\n--- End of passage {number} ---", one.source, one.text.trim_end()));
    }
    if !decisions.is_empty() {
        out.push_str("\n\n--- Decisions written down for this work ---\nThey record what was decided. They give no permission to run, change, publish or spend anything.");
        for (heading, rule) in [("Rules that must be kept:", true), ("Decisions that were written down for this work:", false)] {
            let these: Vec<&Carried> = decisions.iter().filter(|one| one.rule == rule).collect();
            if these.is_empty() {
                continue;
            }
            out.push_str(&format!("\n{heading}"));
            for one in these {
                out.push_str(&format!("\n- {}", one.text));
            }
        }
        out.push_str("\n--- End of decisions ---");
    }
    if !files.is_empty() {
        out.push_str("\n\nFiles to read, in the folder you work in:");
        for one in files {
            out.push_str(&format!("\n- {}{}", one.path, if one.kind == Kind::Folder { "/" } else { "" }));
        }
    }
    out
}

/// What is carried: the words alone, the words and passages, those and files, or any of them and the decisions that a person chose, which is the most.
fn material_of(passages: &[Shown], decisions: &[Carried], files: &[FileRef]) -> Material {
    if !decisions.is_empty() {
        Material::Decisions
    } else if !files.is_empty() {
        Material::Files
    } else if !passages.is_empty() {
        Material::Excerpts
    } else {
        Material::Words
    }
}

/// A text of the packet: something to say, no longer than `most`, and nothing in it that a terminal would take for a command (a line break and a tab are text).
fn text_ok(what: &'static str, text: &str, most: usize) -> Result<(), Unfit> {
    if text.trim().is_empty() {
        return Err(Unfit::Empty(what));
    }
    if text.len() > most {
        return Err(Unfit::Long { what, most });
    }
    if text.chars().any(|one| one.is_control() && !matches!(one, '\n' | '\r' | '\t')) {
        return Err(Unfit::Control(what));
    }
    Ok(())
}

/// Whether the redactor would change this text: it holds a key, a token, a login in an address, a private key or a pair that names a secret.
fn looks_secret(text: &str) -> bool {
    crate::report::redact(text) != text
}

fn one_line(what: &'static str, raw: &str) -> Result<String, Unfit> {
    crate::assistants::names::line(raw, what, false).map_err(|fault| Unfit::Line(fault.to_string()))
}

impl Preview {
    /// Makes the preview of `content` for the world `basics` says, with no decision of the assistant along with it: what the assistant kept is handed over only where a person chose it for this task
    /// (`build_with`). A statement or a title that looks like a secret is refused; a passage that does and a file that cannot be used are left out and listed, so that what goes is exactly what is
    /// shown and what does not is shown too.
    pub fn build(basics: &Basics<'_>, content: &Content<'_>) -> Result<Preview, Unfit> {
        Preview::build_with(basics, content, &[])
    }

    /// `build`, with the decisions in `chosen` handed over with the task: each is shown, sealed with the preview and told in the brief, the rules that must be kept first, and any whose words the redactor
    /// would change is left out and listed by its place in `chosen`, never by its words. A decision with no name, a name given twice, words on more than one line, no words or more than a
    /// `MOST_DECISION` of them, and more than `MOST_DECISIONS` of them, are refused and never cut. With none chosen this is `build`, to the digest.
    pub fn build_with(basics: &Basics<'_>, content: &Content<'_>, chosen: &[Carried]) -> Result<Preview, Unfit> {
        let title = one_line("title", content.title)?;
        text_ok("statement", content.statement, MOST_STATEMENT)?;
        if looks_secret(&title) {
            return Err(Unfit::Secret("title"));
        }
        if looks_secret(content.statement) {
            return Err(Unfit::Secret("statement"));
        }
        if content.passages.len() > MOST_PASSAGES {
            return Err(Unfit::Many { what: "passages", most: MOST_PASSAGES });
        }
        if content.files.len() > MOST_FILES {
            return Err(Unfit::Many { what: "files", most: MOST_FILES });
        }
        if chosen.len() > MOST_DECISIONS {
            return Err(Unfit::Many { what: "decisions", most: MOST_DECISIONS });
        }
        let mut omitted = Vec::new();
        let mut passages = Vec::new();
        for (at, one) in content.passages.iter().enumerate() {
            let source = one_line("source of a passage", one.source)?;
            text_ok("passage", one.text, MOST_PASSAGE)?;
            if looks_secret(one.text) || looks_secret(&source) {
                omitted.push(Omitted { what: Omitted::passage(at + 1, &source), why: Left::Secret });
                continue;
            }
            passages.push(Shown { source, text: one.text.to_string() });
        }
        let mut decisions: Vec<Carried> = Vec::new();
        for (at, one) in chosen.iter().enumerate() {
            text_ok("decision", &one.text, MOST_DECISION)?;
            if one.id.trim().is_empty() || chosen[..at].iter().any(|before| before.id == one.id) {
                return Err(Unfit::Line("a decision is given with no name, or twice".to_string()));
            }
            if one.text.contains(['\n', '\r']) {
                return Err(Unfit::Line("the words of a decision are told on one line".to_string()));
            }
            if looks_secret(&one.text) {
                // An optional omission cannot turn into permission to work without a required rule.
                if one.rule {
                    return Err(Unfit::Secret("rule"));
                }
                omitted.push(Omitted { what: Omitted::decision(at + 1), why: Left::Secret });
                continue;
            }
            decisions.push(one.clone());
        }
        // The rules that must be kept come first and the others follow, each by its name, so that the brief and the digest are the same whatever order the decisions were given in.
        decisions.sort_by(|one, other| (!one.rule, &one.id).cmp(&(!other.rule, &other.id)));
        let mut files: Vec<FileRef> = Vec::new();
        for raw in content.files {
            match refs::resolve(basics.folder, raw) {
                Ok(found) if files.iter().any(|have| have.real == found.real) => {}
                Ok(found) => files.push(found),
                Err(why) => omitted.push(Omitted { what: Omitted::file(raw), why: Left::Path { why } }),
            }
        }
        let statement = content.statement.trim().to_string();
        let brief = render(&statement, &passages, &decisions, &files);
        if brief.len() > crate::assistant_tasks::propose::MOST_PACKET {
            return Err(Unfit::Long { what: "brief", most: crate::assistant_tasks::propose::MOST_PACKET });
        }
        let mut preview = Preview {
            recipient: basics.recipient.clone(),
            recipient_name: basics.recipient_name.to_string(),
            executor: basics.executor.clone(),
            agent_name: basics.agent_name.to_string(),
            host: basics.host.to_string(),
            account: basics.account.to_string(),
            project: basics.project.clone(),
            folder: basics.folder.to_str().ok_or_else(|| Unfit::Line("The project path cannot be represented exactly.".into()))?.to_owned(),
            folder_id: Some(WorktreeId::of(basics.folder).ok_or_else(|| Unfit::Line("The project folder could not be identified.".into()))?),
            access: basics.access,
            title,
            statement,
            actions: Actions::of(basics.access),
            material: material_of(&passages, &decisions, &files),
            passages,
            files,
            image: None,
            decisions,
            omitted,
            held: basics.held.to_string(),
            isolation: basics.isolation.to_string(),
            brief_digest: crate::sha256::hex(brief.as_bytes()),
            brief,
            digest: String::new(),
        };
        preview.digest = preview.seal();
        Ok(preview)
    }

    pub fn image(&self) -> Option<&Attachment> {
        self.image.as_ref()
    }

    pub(super) fn with_image(mut self, image: &Attachment) -> Result<Self, Unfit> {
        if !image.bounded() { return Err(Unfit::Line(REATTACH.into())) }
        if !Attachment::supported(&self.host, &self.executor.agent) {
            return Err(Unfit::Line(NO_IMAGES.into()));
        }
        // The existing highest scope requires personal approval and cannot become a rule.
        self.material = Material::Decisions;
        self.image = Some(image.clone());
        self.brief_digest = brief_digest(&self.brief, self.image());
        self.digest = self.seal();
        Ok(self)
    }

    /// The digest of every field: what a yes is bound to.
    fn seal(&self) -> String {
        let mut text = String::from("assistant-preview\0");
        put(&mut text, self.recipient.as_str());
        put(&mut text, &self.recipient_name);
        put(&mut text, &self.executor.agent);
        put(&mut text, self.executor.model.as_deref().unwrap_or(""));
        put(&mut text, &self.agent_name);
        put(&mut text, &self.host);
        put(&mut text, &self.account);
        put(&mut text, self.project.as_str());
        put(&mut text, &self.folder);
        if let Some(id) = self.folder_id {
            put(&mut text, "folder identity");
            put(&mut text, &id.device.to_string());
            put(&mut text, &id.number.to_string());
            put(&mut text, &id.born.to_string());
        }
        put(&mut text, access_word(self.access));
        put(&mut text, &self.title);
        put(&mut text, &self.statement);
        put(&mut text, &self.passages.len().to_string());
        for one in &self.passages {
            put(&mut text, &one.source);
            put(&mut text, &one.text);
        }
        put(&mut text, &self.files.len().to_string());
        for one in &self.files {
            put(&mut text, &one.path);
            put(&mut text, kind_word(one.kind));
            put(&mut text, &one.real);
        }
        // A preview with no decision in it is sealed as it always was; one that has some is another preview, whatever else is the same.
        if !self.decisions.is_empty() {
            put(&mut text, "decisions");
            put(&mut text, &self.decisions.len().to_string());
            for one in &self.decisions {
                put(&mut text, &one.id);
                put(&mut text, &one.revision.to_string());
                put(&mut text, if one.rule { "rule" } else { "note" });
                put(&mut text, &one.text);
            }
        }
        put(&mut text, &self.actions.words());
        put(&mut text, self.material.words());
        put(&mut text, &self.omitted.len().to_string());
        for one in &self.omitted {
            put(&mut text, &one.what);
            put(&mut text, one.why.code());
        }
        put(&mut text, &self.held);
        put(&mut text, &self.isolation);
        put(&mut text, &self.brief_digest);
        crate::sha256::hex(text.as_bytes())
    }

    /// Whether this is a preview that `build` made: the digest is of the fields, the brief is of the fields and nothing more, and what it allows and carries are what its fields say. One that is
    /// not (a file that was edited by hand, another build's shape) was not shown to anyone and is never bound to.
    pub fn intact(&self) -> bool {
        self.image().is_none_or(Attachment::bounded)
            && self.digest == self.seal()
            && self.brief_digest == brief_digest(&self.brief, self.image())
            && self.brief == render(&self.statement, &self.passages, &self.decisions, &self.files)
            && self.actions == Actions::of(self.access)
            && self.material == if self.image.is_some() { Material::Decisions } else { material_of(&self.passages, &self.decisions, &self.files) }
    }

    /// Whether `task` is the task that this was made for: the part that is not is named. A task whose parts are the same has the same digest (`Operation::digest`), so this is the same question asked
    /// part by part, to say what changed.
    pub fn is_the_task(&self, task: &Operation) -> Result<(), &'static str> {
        if task.owner != self.recipient {
            Err("the assistant")
        } else if task.executor != self.executor {
            Err("the agent or the model that does the work")
        } else if task.host != self.host {
            Err("the Computer")
        } else if task.account != self.account {
            Err("the account")
        } else if task.project != self.project {
            Err("the project")
        } else if task.folder != self.folder {
            Err("the folder")
        } else if task.access != self.access {
            Err("what the task may do")
        } else if task.title != self.title {
            Err("the title")
        } else if task.child.is_none() && task.image()?.as_ref() != self.image() {
            Err("the selected image")
        } else if task.packet.digest != self.brief_digest {
            Err("the brief")
        } else {
            Ok(())
        }
    }

    /// Whether every file that is named is still the one that was shown, looked at now: the path that no longer holds (and why) is the first that does not.
    pub fn targets_hold(&self) -> Result<(), (String, refs::Why)> {
        let folder = Path::new(&self.folder);
        if self.folder_id.is_none() || self.folder_id != WorktreeId::of(folder) || !folder.is_dir() {
            return Err((self.folder.clone(), refs::Why::Swapped));
        }
        self.targets_in(folder)
    }

    // The committed tree can contain a link where the working folder
    // showed a regular file. Check the actual delivery location too.
    pub(super) fn targets_in(&self, folder: &Path) -> Result<(), (String, refs::Why)> {
        for one in &self.files {
            refs::still_holds(folder, one).map_err(|why| (one.path.clone(), why))?;
        }
        Ok(())
    }

    pub fn recipient(&self) -> &AssistantId {
        &self.recipient
    }
    pub fn recipient_name(&self) -> &str {
        &self.recipient_name
    }
    pub fn executor(&self) -> &Executor {
        &self.executor
    }
    pub fn agent_name(&self) -> &str {
        &self.agent_name
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn account(&self) -> &str {
        &self.account
    }
    pub fn project(&self) -> &ProjectId {
        &self.project
    }
    pub fn folder(&self) -> &str {
        &self.folder
    }
    pub fn access(&self) -> Access {
        self.access
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn statement(&self) -> &str {
        &self.statement
    }
    pub fn passages(&self) -> &[Shown] {
        &self.passages
    }
    pub fn files(&self) -> &[FileRef] {
        &self.files
    }
    /// The decisions of the assistant that go along with the task, rules first: none unless a person chose some for it.
    pub fn decisions(&self) -> &[Carried] {
        &self.decisions
    }
    pub fn actions(&self) -> Actions {
        self.actions
    }
    pub fn material(&self) -> Material {
        self.material
    }
    pub fn omitted(&self) -> &[Omitted] {
        &self.omitted
    }
    pub fn held(&self) -> &str {
        &self.held
    }
    pub fn isolation(&self) -> &str {
        &self.isolation
    }
    /// The brief exactly as the child's Thread will be given it.
    pub fn brief(&self) -> &str {
        &self.brief
    }
    pub fn brief_digest(&self) -> &str {
        &self.brief_digest
    }
    /// What a yes is bound to.
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

// The tests are a child of this module so that they can read what the getters do not give: the digest and the brief are checked against the fields themselves.
#[cfg(test)]
#[path = "packet_tests.rs"]
mod tests;

#[cfg(test)]
mod delivery_tests {
    use super::*;
    use crate::assistant_grants::fixtures::{Setup, with};

    #[test]
    fn replacement_at_the_same_path_invalidates_even_a_words_only_grant() {
        let world = Setup::new("replaced-folder");
        let preview = world.preview();
        let saved = world.folder.with_extension("prior");
        std::fs::rename(&world.folder, &saved).unwrap();
        std::fs::create_dir(&world.folder).unwrap();
        assert!(preview.targets_hold().is_err());
        assert_ne!(preview.digest(), world.preview().digest());
        std::fs::remove_dir(&world.folder).unwrap();
        std::fs::rename(saved, &world.folder).unwrap();
        assert!(preview.targets_hold().is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_valid_project_reference_cannot_escape_from_the_delivery_folder() {
        let world = Setup::new("delivery-link");
        let preview = Preview::build(&world.basics(Access::Edit), &with("Review", &[], &["src/lib.rs"])).unwrap();
        let delivery = world.folder.join("delivery");
        std::fs::create_dir(&delivery).unwrap();
        std::os::unix::fs::symlink(world.folder.join("src"), delivery.join("src")).unwrap();
        assert!(preview.targets_hold().is_ok());
        assert!(preview.targets_in(&delivery).is_err());
    }
}

#[cfg(test)]
mod recovery_tests {
    use crate::assistant_grants::rig::{Reply, Rig, Wants, commit_repo, say_yes, thread_of, trees_of};
    use std::{fs, path::Path, process::Command};

    #[test]
    fn retry_after_refusal_keeps_the_diff_and_a_closed_task_cannot_restart() {
        let rig = Rig::new("edit-recovery");
        let project = &rig.world.root;
        if !commit_repo(project) {
            return;
        }
        let door = rig.door("run-a");
        let mut wants = Wants::edit(&rig, "press-recovery");
        wants.files.push("README.md".into());
        let offer = wants.offer(&rig, &door).unwrap();
        say_yes(&rig, &door, &offer).unwrap();
        rig.agents.script([Reply::Nothing("unavailable")]);
        assert!(door.start(&offer.operation, &rig.here()).is_err());
        let place = rig.world.tasks.read().get(&offer.operation).unwrap().place.clone().unwrap();
        let tree = Path::new(&place.cwd);
        let original = fs::read(project.join("README.md")).unwrap();
        fs::write(tree.join("README.md"), "pending review").unwrap();
        let switch = |args: &[&str]| {
            let mut git = Command::new(crate::disk::git().unwrap());
            crate::testkit::git::hermetic(&mut git);
            assert!(git.current_dir(tree).args(args).output().unwrap().status.success());
        };
        switch(&["switch", "-qc", "different"]);
        assert!(door.start(&offer.operation, &rig.here()).is_err());
        assert_eq!(rig.agents.threads(), 0);
        switch(&["switch", "-q", &place.branch]);
        thread_of(door.start(&offer.operation, &rig.here()));
        assert_eq!(rig.agents.threads(), 1);
        assert_eq!(rig.agents.seen().last().unwrap().folder, tree);
        door.stop(&offer.operation).unwrap();
        assert!(door.start(&offer.operation, &rig.here()).is_err());
        assert_eq!(rig.agents.seen().len(), 2);
        assert_eq!(trees_of(project), 2);
        assert_eq!(fs::read(tree.join("README.md")).unwrap(), b"pending review");
        assert_eq!(fs::read(project.join("README.md")).unwrap(), original);
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::assistant_grants::fixtures::Setup;
    use std::fs;

    #[test]
    fn only_a_bounded_local_picture_of_the_declared_type_can_be_selected() {
        let world = Setup::new("image-limits");
        let dir = &world.folder;
        let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[1, 2, 3]).unwrap();
        fs::write(dir.join("shot.png"), &png).unwrap();
        let image = Attachment::select(dir, "shot.png").unwrap();
        assert_eq!(image.sha256, crate::sha256::hex(&png));
        assert_eq!(image.byte_len, png.len() as u64);
        assert_eq!(image.verified(dir).unwrap(), png);
        for name in ["shot.jpg", "shot.svg", "credentials.png"] {
            fs::write(dir.join(name), &png).unwrap();
            assert!(Attachment::select(dir, name).is_err());
        }
        let outside = dir.parent().unwrap().join("outside.png");
        fs::write(&outside, &png).unwrap();
        for path in ["../outside.png", r"..\outside.png", outside.to_str().unwrap(), "src/../shot.png", "shot.png:part"] {
            assert!(Attachment::select(dir, path).is_err());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside, dir.join("link.png")).unwrap();
            assert!(Attachment::select(dir, "link.png").is_err());
        }
        fs::write(dir.join("shot.png"), b"plain text").unwrap();
        assert!(Attachment::select(dir, "shot.png").is_err());
        let file = fs::File::create(dir.join("shot.png")).unwrap();
        assert!(Attachment::select(dir, "shot.png").is_err());
        file.set_len(MOST_IMAGE + 1).unwrap();
        assert!(Attachment::select(dir, "shot.png").is_err());
        assert!(!Attachment::supported("", "unknown"));
        assert!(!Attachment::supported("remote", "codex"));
    }

    #[test]
    fn attachment_metadata_is_sealed_and_legacy_briefs_are_byte_identical() {
        let world = Setup::new("image-seal");
        let plain = world.preview();
        let legacy = serde_json::to_value(&plain).unwrap();
        assert!(legacy.get("image").is_none());
        let restored: Preview = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored, plain);
        assert_eq!(restored.brief_digest(), crate::sha256::hex(plain.brief().as_bytes()));
        assert!(restored.intact());
        fs::write(world.folder.join("shot.png"), crate::term_images::encode_uncompressed_png(1, 1, 2, &[1, 2, 3]).unwrap()).unwrap();
        let image = Attachment::select(&world.folder, "shot.png").unwrap();
        let shown = plain.clone().with_image(&image).unwrap();
        assert!(shown.intact());
        assert_eq!(shown.brief(), plain.brief());
        assert_ne!(shown.brief_digest(), plain.brief_digest());
        assert_ne!(shown.digest(), plain.digest());
        assert!(shown.material() > Material::Files);
        for (field, value) in [("path", "other.png".into()), ("mime", "image/jpeg".into()),
            ("byte_len", 1.into()), ("sha256", "0".repeat(64).into())] {
            let mut row = serde_json::to_value(&shown).unwrap();
            row["image"][field] = value;
            let changed: Preview = serde_json::from_value(row).unwrap();
            assert!(!changed.intact());
            assert!(changed.image().unwrap().verified(&world.folder).is_err());
        }
    }
}
