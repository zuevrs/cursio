use super::*;
use crate::escapes::Inked;

mod change_cut;
mod patch;
mod plan_document;
pub(super) use plan_document::{is_helpers_plan, is_typed_plan};

// ---- what it says ---------------------------------------------------------------------

/// What there is to show of what an agent said.
#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// A piece of what it says; `fresh` when a new message begins with it.
    Said { text: String, fresh: bool },
    /// A piece of what it thinks.
    Thought(String),
    /// It began something. `parent` is the call that it is a step of, when it is one of a child agent's, and `agent` the kind of child
    /// agent that it starts, when it starts one (see `child`); `args` what it was given, for a call that its title does not say more of.
    Began { id: String, title: String, kind: String, parent: Option<String>, agent: Option<String>, args: Option<String> },
    /// What is now known of a call that began before: its title, kind, parent, agent and arguments, as `Began` says them. Agents tell
    /// the whole of a call a little after they begin it, and the screen of the pane has no more to say of it.
    Info { id: String, title: String, kind: String, parent: Option<String>, agent: Option<String>, args: Option<String> },
    /// It ended something. `details` is what a window draws on the finished row. `printed` is what the screen of the pane is given when that is not
    /// the same: the diff of an edit that was asked about and allowed (b729) is already on the screen, printed with the question, and is not printed
    /// again; the window's card is gone when the person answers, so its finished row is the one place where the change can be seen and opened.
    Ended { id: String, title: String, ok: bool, details: Vec<Detail>, printed: Option<Vec<Detail>> },
    /// What it means to do, as it is now.
    Plan(Vec<Step>),
    /// What the user said, told again: when a session is gone back to, the agent says what was said in it. Its words, and the files that
    /// hold the pictures that went with it (a message of only pictures has no words).
    Asked(String, Vec<String>),
    /// What a tool printed, as much of it as is kept, when the lines of its `Ended` leave some out: told after it.
    Output { id: String, lines: Vec<Detail> },
    /// What a call that starts a child agent was sent to do, whole (`child::assignment_of`), for the card that rests on its row: told after the
    /// call that began the child, once the agent has said the input, and again only when the words change.
    Assigned { id: String, text: String },
    /// A file that the call makes: it was not there when the call was first told with its diff, which is before the agent writes it (b2595). The diff of such a file says `oldText: null`,
    /// and so does the diff of a file that an agent overwrites whole, so this is what tells the two apart: a window takes a file that was made away when a turn is undone from its diffs,
    /// and leaves one that was overwritten, whose earlier text the diffs do not hold.
    Made { id: String, path: String },
    /// The lines that a call printed in colour, told after the lines of its `Ended` (and of its `Output`) that they are lines of: the words of each and where its colours stand
    /// in them (`escapes::Inked`). The words of the call are plain, as they were; a window draws the colours over the words that say the same.
    Ink { id: String, lines: Vec<Inked> },
    /// Where the lines that a call printed are, all of them, when the lines of its `Output` leave some out: the name of the file and how many lines it holds
    /// (`chat::filed_output`). Told right after that `Output`.
    Filed { id: String, name: String, lines: usize },
}

/// A line of what a tool did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    Output(String),
    File(String),
    Added(String),
    Removed(String),
    /// A line that is the same on both sides, next to a change: what it is in the middle of.
    Same(String),
    /// Lines that are the same on both sides, between two changes, and are left out.
    Skip(usize),
    More(usize),
    /// Lines of what a tool printed, between the first of them and the last, that are left out.
    Left(usize),
    /// A command ended with this code. Checks also keep an explicit zero for task evidence. The code follows the output.
    Exit(i32),
    /// Lines of a change that are left out where a stretch of lines is longer than the card keeps of it: how many of them were put in and how many
    /// were taken away (`change_cut`). Where `More` says only how many entries were left out at the end, this keeps the size of the change true
    /// and puts the words that say it where the lines were, so that both sides of a rewrite are in what is kept.
    Cut { added: usize, removed: usize, files: usize },
    /// The line of the file at which the lines that follow begin, told after the name of a file whose change came with an exact patch (AIR `diffPatch`, `patch.rs`). It is the same line in
    /// the file as it was and as it is, for nothing before the first hunk has moved a line. `Skip` and `Cut` keep the count from there, which is how a card numbers its lines; a change
    /// that came as text has no such entry, for a snippet has no place in its file.
    At(usize),
}

impl Detail {
    /// Where the row after this one is in the file as it was and in the file as it is, given where this row is (None where that is not known): from the place that `At` tells, moved on by each
    /// line and each gap, and by the words of a cut, which stand for lines that were put in and taken away. A file's own name, and lines that were left out and not counted, take the place away, for
    /// what comes after them is somewhere else; what a command printed moves nothing. It is the one rule by which `ToolHunk::starts` and the numbers of the card are made.
    pub fn place_after(&self, place: Option<(usize, usize)>) -> Option<(usize, usize)> {
        match self {
            Detail::At(line) => Some((*line, *line)),
            Detail::Same(_) => place.map(|(old, new)| (old.saturating_add(1), new.saturating_add(1))),
            Detail::Removed(_) => place.map(|(old, new)| (old.saturating_add(1), new)),
            Detail::Added(_) => place.map(|(old, new)| (old, new.saturating_add(1))),
            Detail::Skip(count) => place.map(|(old, new)| (old.saturating_add(*count), new.saturating_add(*count))),
            Detail::Cut { added, removed, .. } => place.map(|(old, new)| (old.saturating_add(*removed), new.saturating_add(*added))),
            Detail::File(_) | Detail::More(_) | Detail::Left(_) => None,
            Detail::Output(_) | Detail::Exit(_) => place,
        }
    }

    /// Whether this is a line of a change that was cut short when it was told: a line of more than `MOST_LINE` characters keeps its head and ends in an ellipsis (`cut`), so it is not the
    /// line of the file, and a change that is put back or put on again from it would write the head and the ellipsis in the place of the whole line. A cut that lands inside a long cluster of
    /// characters keeps a few fewer than `MOST_LINE`, which `CUT_SLACK` allows for. A line of the file that really ends in an ellipsis and is that long is taken for one that was cut: the change
    /// is then not put back by its lines, which is the safe side.
    pub fn is_cut_short(&self) -> bool {
        const CUT_SLACK: usize = 16;
        match self {
            Detail::Added(line) | Detail::Removed(line) | Detail::Same(line) => line.ends_with('\u{2026}') && line.chars().count() + CUT_SLACK >= MOST_LINE,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub what: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Doing,
    Done,
}

/// What a tool call is, as far as it was told.
#[derive(Debug, Clone, Default)]
pub struct Tool {
    pub title: String,
    pub kind: String,
    status: String,
    /// What the agent calls the tool, when it says (see `child::name_of`).
    name: Option<String>,
    /// Whether the agent is Claude Code's adapter, which marks every telling of a call with the tool's name (`_meta.claudeCode.toolName`) and titles a tool that it has no words for by that name alone
    /// (`dialect::is_unworded_claude_tool`).
    claude_named: bool,
    /// How the card of the agent said this call in the shape that the window reads (`VendorAcpQuirks::reword_call`: `mcp__server__tool` for a tool of a server). The first words that the card gave stay: the agent
    /// may say what the call is in its first frame only, and may put its own title back in a later one.
    reworded: Option<crate::vendors::Reworded>,
    /// The call that this one is a step of, and the kind of child agent that it starts (an empty word where that is not said), as far as
    /// they were told: once known they stay.
    parent: Option<String>,
    agent: Option<String>,
    args: Option<String>,
    /// What a window was last told of the call, so that it is told again only when it changes (see `Tool::facts`).
    told: Option<Facts>,
    /// What a window was last told of what the call was sent to do (`Draw::Assigned`), so that it is told again only when the words change.
    assigned: Option<String>,
    /// The lines that the agent said in colour so far, as `wire::parse` found them in its words (`wire::INK`): what the card of the call is drawn in when it ends.
    inks: Vec<Inked>,
    /// The paths of the diffs that the call has told so far (`Tool::made_in`): the disk is looked at for a file when its diff is first told, and not again.
    sighted: Vec<String>,
    /// What the file that a call writes whole held before the call began, as the call names the file and as the text was (`Tool::look_before`): the diff of such a call says no old text, and a file that the
    /// agent overwrites would be told as every line of it put in and none taken out.
    before: Option<(String, String)>,
    /// Whether the disk was asked for `before`: once, at the first telling that names the file while the call has not ended.
    looked: bool,
    /// The files that a patch in the input of the call deletes, as the patch names them, with the text each held when the call was first told (`Tool::look_before_patch`): the patch says no lines of a file that it
    /// takes away, so what was taken out is what the disk had.
    deleted: Vec<(String, String)>,
    /// Whether the disk was asked for the files of such a patch: once, at the first telling that has the patch while the call has not ended.
    patched: bool,
    pub(super) content: Vec<Value>,
    pub(super) input: Option<Value>,
    /// What it came to, as the agent said it besides `content` (`rawOutput`): where some agents say a command's output and code.
    output: Option<Value>,
    /// What the agent said of the call, word for word, kept as hashes: the words are not kept past the turn, and this is what they are known again by (`Said::covers`).
    said: Said,
    pub(super) locations: Option<Value>,
    /// How many places the call named past `MOST_PLACES`: they are left out of `locations`, and the call is not one that names one file.
    pub(super) places_left_out: usize,
    streamed_output: String,
    exit_code: Option<i32>,
    /// Whether the call has said something about what it prints in a telling AFTER its first (`content` or `rawOutput`). What a call says of itself
    /// when it begins is no print of it (Claude Code's adapter puts a description of the command in `content`), so only what comes later is one. Nor is
    /// the `content` of a call that has not run: the protocol's status of a call that was given none is `pending`, and a command that waits for leave says
    /// what it is for in a telling of that kind before the card that asks (Grok Build), so words in `content` count as print only once the call
    /// has a status that says it began (`Tool::has_begun`).
    live: bool,
    /// The last lines of what the command had printed (`chat::live_of`), as a window was last told them while it was at work (`Draw::Output`), so that it is told
    /// again only when they change (`Tool::tail_to_tell`).
    tail_told: Vec<Detail>,
    /// Whether its diff was already shown, to ask for a permission.
    diff_shown: bool,
    /// The words that the agent's request for leave to make the call put in `content` after the call had begun: the reason that it asks for (Cursor Agent: `Not in allowlist: sleep`). They are
    /// for the card that asks and are no print of the call, so the row leaves them out while no later telling has said other content (`Tool::told_content`, `Transcript::set_aside_asked_words`).
    asked_words: Option<Vec<Value>>,
    ended: bool,
    /// Whether the person's Stop ended this call (`Transcript::cancel_all_but`) and not the agent's own word. What a command that was stopped says as it goes (what it printed, how it ended)
    /// comes after the Stop, and is told once, with the row left stopped (`stop_word_told`): the row has those words, as a session that is loaded has them.
    stopped: bool,
    /// Whether the words of a stopped command's `failed` telling were told.
    stop_word_told: bool,
    /// What the end of the call told, while that end is open to words that come after it: it had nothing under it, or only what the call streamed (`_meta.terminal_output_delta`). A telling that comes later and
    /// brings what the call printed has the end told once more (`Transcript::tool_call`, `retell`). None for a call that has not ended by its own telling and for one whose end had words of their own.
    ended_with: Option<Vec<Detail>>,
    /// The place of this call's end among the calls of the transcript that ended in their own telling, the first being 1 (0 while it has not ended, and for a call that was closed by something else's end): it tells which
    /// of two writes of one file is the last (`Transcript::last_written_to`).
    ended_at: u64,
    /// The place of this call's first telling among the calls of the transcript, the first being 1 (0 for a call that was made by a roster and not told as a call): the order in which the helpers began, which is what
    /// a call that lets one go goes by (`Transcript::end_oldest_open_helper`).
    began_at: u64,
    /// Whether the engine called it something of its own (`Transcript::retitle`): what the agent says of its title is then left as it was, so that
    /// the finished row says what the open one did.
    retitled: bool,
    /// Whether the call writes the plan as a file (`VendorAcpQuirks::plan_in_file`), and whether its row is left out: it is, when the call was known for that from its first telling, and is not
    /// when the agent said its input a little after it (the row was told by then, and it ends as every row does).
    plan_file: Option<PlanFile>,
    /// Whether the call is the agent's review of one of its own calls and has no row for now: its verdict is awaited, or it approved (`VendorAcpQuirks::review_of`). Nothing of it is told to a window.
    /// A review that comes to any other verdict is told at that telling as the call it is, a beginning and its end, and is quiet no more.
    quiet: bool,
}

/// What is told of a call that writes the plan as a file: the plan is drawn as the agent's words once (`plan_written`), and the row of the file is left out when it can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlanFile {
    Hidden,
    Shown,
}

/// What a window is told of a call besides what it printed: its title, kind, parent, agent and arguments.
type Facts = (String, String, Option<String>, Option<String>, Option<String>);

/// Whether `path` is a whole path of a file that is not there: the disk says `not found` for it. What it says otherwise (no right to look, a name that is too long) says nothing. A share or a device of
/// Windows that the Thread's `folder` is not on is not asked (`os_fs::is_far_from`): the path is a word of the agent's, and the disk would be the network, with the name of the person.
fn is_not_there(path: &str, folder: &std::path::Path) -> bool {
    let path = std::path::Path::new(path);
    path.is_absolute()
        && !crate::os_fs::is_far_from(path, Some(folder))
        && std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

/// Whether a diff says no old text of its own: it has none, or says `null`, or says an empty text (Gemini and Grok tell a file that they make so, and a diff of a file that was there is not one of them: its old text
/// is the file). What a whole write took the place of is then told by the disk (`Tool::look_before`), and a file that is not there is one that the call makes (`Tool::made_in`).
fn tells_no_old_text(entry: &Value) -> bool {
    entry.get("oldText").is_none_or(|old| old.is_null() || old.as_str() == Some(""))
}

/// Whether the name of a file is one that keeps secrets (a dotenv file, a key, a token, a credential): its text is never read to be told as what a write took away.
fn keeps_secrets(path: &std::path::Path) -> bool {
    let name = path.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    name.starts_with(".env")
        || name.starts_with("id_")
        || [".pem", ".key", ".p12", ".pfx", ".keystore", ".kdbx"].iter().any(|end| name.ends_with(end))
        || ["secret", "token", "credential", "password", "passwd", "private"].iter().any(|word| name.contains(word))
}

/// The text that the file `file` of the project `folder` holds now: a plain file below the folder (not a link, and not a path that a link takes out of it) of at most `MOST_BEFORE` bytes, which is text and is not one
/// that keeps secrets. None for anything else, which is then told as the agent told it.
fn read_before(file: &str, folder: &std::path::Path) -> Option<String> {
    use std::io::Read as _;
    if folder.as_os_str().is_empty() {
        return None;
    }
    let path = folder.join(file);
    if crate::os_fs::is_far_from(&path, Some(folder)) || keeps_secrets(&path) {
        return None;
    }
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > MOST_BEFORE {
        return None;
    }
    if !std::fs::canonicalize(&path).ok()?.starts_with(std::fs::canonicalize(folder).ok()?) {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path).ok()?.take(MOST_BEFORE + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST_BEFORE || bytes.iter().take(8000).any(|byte| *byte == 0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

impl Tool {
    /// Takes in the table of colours that an update came with (`wire::INK`): each line of it that the call has not got yet, up to `MOST_INKS` lines for the call.
    fn take_inks(&mut self, table: &Value) {
        if self.inks.len() >= MOST_INKS {
            return;
        }
        let Ok(lines) = serde_json::from_value::<Vec<Inked>>(table.clone()) else {
            return;
        };
        for line in lines {
            if self.inks.len() >= MOST_INKS {
                break;
            }
            if !self.inks.iter().any(|kept| kept.text == line.text && kept.runs == line.runs) {
                self.inks.push(line);
            }
        }
    }

    /// The paths of the diffs in `content` that the call tells for the first time and that are a file which is not there (b2595). The diff of a file that was not there says `oldText: null`, and so does the
    /// diff of one that the agent overwrites whole, so the disk tells them apart, and it does so now: the agent has not written the file yet when the call is first told (it asks first, or the call begins with
    /// its input), and the engine runs where the agent does, so what the disk says is what the agent's files are. A path that is not whole names no place that can be looked at from here, a disk that says
    /// anything but `not found` says nothing, and a path that was told before is not looked at again: the file that the agent wrote is there by then.
    fn made_in(&mut self, content: &[Value], folder: &std::path::Path) -> Vec<String> {
        let mut made = Vec::new();
        for entry in content {
            if text(entry, "type") != Some("diff") {
                continue;
            }
            let Some(path) = text(entry, "path") else {
                continue;
            };
            if self.sighted.iter().any(|told| told == path) {
                continue;
            }
            if self.sighted.len() < MOST_SIGHTED {
                self.sighted.push(path.to_string());
            }
            if tells_no_old_text(entry) && is_not_there(path, folder) {
                made.push(path.to_string());
            }
        }
        made
    }

    /// Whether the call writes a file whole: by what the agent calls the tool (`Write` of Claude Code, `write_file`, `create_file`), or, where the name is none that is known here (Grok says it only in its title and
    /// in a table of its own in `_meta`), by what the call was handed (`hands_whole_file`). The new text of its diff is then the file, and not a piece of it.
    fn writes_whole(&self) -> bool {
        self.kind == "edit"
            && (self.name.as_deref().is_some_and(|name| matches!(name.trim().to_ascii_lowercase().as_str(), "write" | "write_file" | "create_file"))
                || self.hands_whole_file())
    }

    /// Whether the input of the call is the text of a whole file and nothing that says which part of an older file it replaces: a `content` (or `file_text`) with no old text, no patch and no list of edits beside it.
    /// A tool that was handed a piece to find (`old_string`) or a patch is an edit, whatever else is in its input, and is told by its own diff.
    fn hands_whole_file(&self) -> bool {
        let Some(Value::Object(input)) = &self.input else { return false };
        let has = |names: &[&str]| input.keys().any(|key| names.iter().any(|name| key.eq_ignore_ascii_case(name)));
        has(&["content", "contents", "file_text", "file_content"])
            && !has(&[
                "old_string", "old_str", "oldstring", "oldtext", "old_text", "targetcontent", "search", "before", "original", "patch", "diff", "edits", "changes",
            ])
    }

    /// Reads the file that the call writes whole, once, at the first telling that names it and before the call has ended. The agent has not written it yet when its input is first said (it asks first, or the input comes
    /// as the model makes it), and the engine runs where the agent does, so the disk says what the file was. A file that is not there is a file that the call makes: its path is given back, to be told as made (`made_in` says
    /// the same of a diff that is told before the write, and Claude Code's adapter tells its diff with the end of the call, when the file is there). A session that is told again from its past (`live` is false: no turn of
    /// ours has begun) tells calls that were made long ago, and the disk says what the file is now and not what it was.
    fn look_before(&mut self, folder: &std::path::Path, live: bool) -> Option<String> {
        if !live || self.looked || self.ended || matches!(self.status.as_str(), "completed" | "failed") || !self.writes_whole() {
            return None;
        }
        let file = self.named_file()?;
        self.looked = true;
        if let Some(text) = read_before(&file, folder) {
            self.before = Some((file, text));
            return None;
        }
        if !is_not_there(&file, folder) || self.sighted.contains(&file) {
            return None;
        }
        if self.sighted.len() < MOST_SIGHTED {
            self.sighted.push(file.clone());
        }
        Some(file)
    }

    /// Looks, once, at the files that a patch in the input of the call adds and deletes (`dialect::patch_adds_and_deletes`: a patch of the envelope that the call hands `apply_patch`, or a command that hands one in a here-document),
    /// at the first telling that has the patch and before the call has ended: the patch is not applied when its call is first told, and the engine runs where the agent does. A file that it adds and that is not there is a file that
    /// the call makes: its name is given back as the patch writes it (which is the name on the row of the file), to be told as made, as `made_in` does for a diff that is told before the write; one that is there is overwritten, and is not
    /// told so. A file that it deletes is read, for the lines that were taken out (`told_deleted`). A session that is told again from its past is not looked at: the disk says what the files are now.
    fn look_before_patch(&mut self, folder: &std::path::Path, live: bool) -> Vec<String> {
        if !live || self.patched || self.ended || matches!(self.status.as_str(), "completed" | "failed") {
            return Vec::new();
        }
        let (added, deleted) = dialect::patch_adds_and_deletes(self.input.as_ref());
        if added.is_empty() && deleted.is_empty() {
            return Vec::new();
        }
        self.patched = true;
        // A patch names its files from where its command is run: the `cwd` that the call says where that is a whole path, and the folder of the Thread where it is not.
        let base = self
            .input
            .as_ref()
            .and_then(|input| ["cwd", "workdir"].iter().find_map(|key| text(input, key)))
            .map(std::path::Path::new)
            .filter(|base| base.is_absolute())
            .unwrap_or(folder)
            .to_path_buf();
        let made: Vec<String> = added.into_iter().filter(|file| is_not_there(&base.join(file).to_string_lossy(), folder)).take(MOST_SIGHTED).collect();
        for file in deleted.into_iter().take(MOST_SIGHTED) {
            if let Some(old) = read_before(&base.join(&file).to_string_lossy(), folder) {
                self.deleted.push((file, old));
            }
        }
        made
    }

    /// The files that the patch of the call took away, told as the lines that were taken out (`look_before_patch`): a diff from the text that the file held to none, for each that the diffs of the call do not name already.
    fn told_deleted(&mut self, content: &mut Vec<Value>) {
        for (file, old) in std::mem::take(&mut self.deleted) {
            if !content.iter().any(|entry| text(entry, "type") == Some("diff") && text(entry, "path") == Some(file.as_str())) {
                content.push(json!({"type": "diff", "path": file, "oldText": old, "newText": ""}));
            }
        }
    }

    /// Puts the text that the file held before the call into the diffs of `content` that say no old text and are of that file, so that what the call changed is the lines that differ and not every line of the file. A diff
    /// whose new text is what the file held is left as it was: the file was written before it was looked at.
    fn fill_before(&mut self, content: &mut [Value], folder: &std::path::Path) {
        let Some((file, old)) = self.before.take() else { return };
        let place = folder.join(&file);
        for entry in content {
            let of_the_file = text(entry, "type") == Some("diff")
                && tells_no_old_text(entry)
                && text(entry, "path").is_some_and(|path| folder.join(path) == place)
                && text(entry, "newText") != Some(old.as_str());
            if of_the_file && let Some(fields) = entry.as_object_mut() {
                fields.insert("oldText".to_string(), Value::String(old.clone()));
            }
        }
    }

    /// What a call that writes a file whole tells of the change where its agent tells none of its own (SEEN on dsh 0.0.1 and on OpenCode: `write` is handed the path and the text of the file, and its result is one line
    /// of words): the text that it was handed is the new text of the file, so it is told as a diff that says no old text, which `fill_before` gives what the file held where it was read, as for an agent that
    /// tells its own. A call that has a diff already, one that is not a whole write and one that names no file are left as they are. A text that is past `MOST_WRITTEN` is told by its first lines, as a change of that
    /// size is (`cap`), and the number of lines that are left out is given back for the words that say so (`Detail::Cut`); the file that it overwrites is not read in that case, for a change of its first part
    /// against the whole of the old file would say that every later line was taken away.
    fn told_as_diff(&mut self, content: &mut Vec<Value>) -> usize {
        if !self.writes_whole() || content.iter().any(|entry| text(entry, "type") == Some("diff")) {
            return 0;
        }
        let (Some(file), Some(Value::Object(input))) = (self.named_file(), &self.input) else { return 0 };
        let handed = ["content", "contents", "file_text", "file_content"]
            .iter()
            .find_map(|name| input.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).and_then(|(_, value)| value.as_str()));
        let Some(new) = handed else { return 0 };
        if new.len() <= MOST_WRITTEN {
            content.push(json!({"type": "diff", "path": file, "oldText": Value::Null, "newText": new}));
            return 0;
        }
        // The first part, in whole lines where it has one, and how many lines of the text it leaves out.
        let part = crate::graphemes::head_bytes(new, MOST_WRITTEN);
        let part = part.rfind('\n').map_or(part, |at| &part[..=at]);
        let left_out = new.lines().count().saturating_sub(part.lines().count());
        content.push(json!({"type": "diff", "path": file, "oldText": Value::Null, "newText": part}));
        self.before = None;
        left_out
    }

    /// The lines in colour that are lines of what the call is shown with: its details, and the whole of what it printed where that is told. A line that is said in colour and is
    /// not among them (a line of the command, a title) is not told.
    fn inked_in(&self, details: &[Detail], whole: Option<&[Detail]>) -> Vec<Inked> {
        if self.inks.is_empty() {
            return Vec::new();
        }
        let shown: std::collections::HashSet<&str> = details
            .iter()
            .chain(whole.into_iter().flatten())
            .filter_map(|detail| match detail {
                Detail::Output(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        self.inks.iter().filter(|line| shown.contains(line.text.as_str())).cloned().collect()
    }

    /// The file that the call is on, in the places that its title is read from (its input, its output, its `locations`): none for a call that
    /// names no file or one that is not a path (an address, omp's own).
    pub(super) fn named_file(&self) -> Option<String> {
        let span_in = self.input.as_ref().or(self.locations.as_ref());
        let span_out = self.output.as_ref().or(self.locations.as_ref());
        dialect::file_span_of(span_in, span_out).map(|span| span.path)
    }

    /// What the call is, as a window is told: a call that starts a child agent is of the kind `subagent`, whatever kind the agent gave it;
    /// the arguments are told for calls of tools of a server (their title says nothing of what they were given).
    fn facts(&self) -> Facts {
        let starts = self.agent.is_some();
        let kind = if starts { child::KIND.to_string() } else { self.kind.clone() };
        let said = self
            .args
            .clone()
            .or_else(|| {
                (!starts && child::is_mcp(&self.title, self.name.as_deref()))
                    .then(|| child::args_of(self.reworded.as_ref().and_then(|said| said.given.as_ref()).or(self.input.as_ref())))
                    .flatten()
            })
            .or_else(|| (!starts && self.kind == "other").then(|| dialect::omp_device_intent_of(self.name.as_deref(), self.input.as_ref())).flatten())
            // The code that omp ran where its call is titled by something else than the code (a cell of `eval`, a command that it worded by what it is for) is told beside the title, for the card of a command to hold.
            .or_else(|| (!starts && self.kind == "execute").then(|| dialect::omp_code_of(self.name.as_deref(), self.input.as_ref())).flatten().map(|code| cut(code, MOST_CODE)))
            // A call that Claude Code's adapter has no words for is titled by the tool's own name, and is told what it was given as a tool of a server is, so that its row says what the agent's own screen says of it (`ToolSearch`, `Monitor`).
            .or_else(|| {
                (!starts && self.kind == "other" && self.claude_named && dialect::is_unworded_claude_tool(&self.title, self.name.as_deref()))
                    .then(|| child::args_of(self.input.as_ref()))
                    .flatten()
            })
            // A call of a kind that nothing of the Thread has a word for is told what it was given too, so that its row says it as the row of a tool of a server does.
            .or_else(|| (!starts && dialect::is_unheard_kind(&self.kind)).then(|| child::args_of(self.input.as_ref())).flatten());
        (self.title.clone(), kind, self.parent.clone(), self.agent.clone().filter(|agent| !agent.is_empty()), said)
    }

    /// Whether the call is past `pending`, the status that a call has until its agent says another (the protocol's default): a call that has not been
    /// given leave to run, or whose input still comes in, has printed nothing, so the words that it carries are what it is for.
    fn has_begun(&self) -> bool {
        !matches!(self.status.as_str(), "" | "pending")
    }

    /// The content of the call as its row reads it: what the call said, and not the words that a request for leave put there as its reason (`asked_words`) while nothing was said after them. A command
    /// that was asked about and printed `hello` says `hello` on its row, and says nothing where it printed nothing.
    fn told_content(&self) -> &[Value] {
        match &self.asked_words {
            Some(asked) if *asked == self.content => &[],
            _ => &self.content,
        }
    }

    /// The last lines of what the command has printed so far, when they are other than the ones that a window was last told (`fix186` t3, b765): a command
    /// that is at work says them as it goes, so that the Thread's shut row can show a build move without being opened, and its open box can be followed and read back
    /// through. They are read as the end of the call is (`dialect::shown_of`: what is fenced is said without its fence) and bounded as the box bounds them
    /// (`chat::live_of`; the shut row takes the last five of them, `chat::tail_of`). Nothing for a call that is not a command, one that has ended, one that has said
    /// nothing of what it prints since it began (`live`), and one whose last lines are the ones that were told.
    fn tail_to_tell(&mut self) -> Option<Vec<Detail>> {
        if self.ended || self.kind != "execute" || matches!(self.status.as_str(), "completed" | "failed") {
            return None;
        }
        if !self.live && self.streamed_output.trim().is_empty() {
            return None;
        }
        let (content, output): (&[Value], Option<&Value>) = if self.live { (self.told_content(), self.output.as_ref()) } else { (&[], None) };
        let mut shown = dialect::shown_of(content, output, self.input.as_ref(), &self.status);
        // What the call streamed is its output where its content shows no words: a block that names the call's terminal (`{"type": "terminal"}`, Codex's adapter) says nothing that a row can show.
        if details_of(&shown.content, false).is_empty() && !self.streamed_output.trim().is_empty() {
            shown.content.push(json!({"type": "content", "content": {"type": "text", "text": self.streamed_output.trim_matches(['\r', '\n'])}}));
        }
        let tail = chat::live_told(&details_of(&shown.content, true));
        (!tail.is_empty() && tail != self.tail_told).then(|| {
            self.tail_told = tail.clone();
            tail
        })
    }

    /// The words of what the call gave back, as its agent told them: the strings of `rawOutput`, then those of each block of `content`, down to four levels
    /// of arrays and objects, each in the order it stands in the call.
    fn result_texts(&self) -> Vec<&str> {
        let mut texts = Vec::new();
        if let Some(output) = &self.output {
            texts_of(output, 4, &mut texts);
        }
        for block in &self.content {
            texts_of(block, 4, &mut texts);
        }
        texts
    }
}

/// The strings that stand in `value`, in the order they stand, down to `depth` levels of arrays and objects (the words of a result are in a string, a list of
/// blocks or an object that holds them, and no deeper).
fn texts_of<'a>(value: &'a Value, depth: usize, into: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => into.push(text),
        Value::Array(items) if depth > 0 => items.iter().for_each(|item| texts_of(item, depth - 1, into)),
        Value::Object(map) if depth > 0 => map.values().for_each(|inner| texts_of(inner, depth - 1, into)),
        _ => {}
    }
}

/// The conversation as far as it was told, so that what is said in pieces
/// can be shown as a whole.
#[derive(Default)]
pub struct Transcript {
    /// Live successes only. Restored from the binding when advancing after a reconnect.
    pub(super) compaction_generation: u64,
    /// Window sends already waiting at the time of success cannot refresh
    /// their standing in the composer. Only those exact queue entries qualify.
    pub(super) before_compaction: Option<(crate::assistants::id::BindingId, Vec<u64>)>,
    pub(super) queued_context: Option<(u64, crate::assistant_memory::context::Context)>,
    pub(super) tools: HashMap<String, Tool>,
    /// The calls that an agent began again under an id that it had given another call: for each such id, the id under which the call at work is kept
    /// (`id#2`, `id#3`) and how many calls bore it. What the agent says of the id after that (its end, a question about it) is said of that call (`live_id`).
    reused: HashMap<String, (String, usize)>,
    pub(super) left_out_tools: usize,
    /// How many messages of omp over its bound (`omp_rpc::MAX_RPC_LINE_BYTES`) this turn left out: the first is said, the rest are counted.
    pub(super) left_out_frames: usize,
    /// The words that say why the first end of a write that a loaded session told with a file's name only stayed so, where the agent's own record of the session cannot be read on this computer
    /// (`VendorAcpQuirks::replayed_record_missing`): said once, when the session is up, and not for the rest of its rows.
    pub(super) record_missing: Option<&'static str>,
    /// How many quiet and how many red notes of the agent's own this turn told as rows, and how many past `MOST_NOTES` it left out (`count_note`).
    notes: usize,
    bad_notes: usize,
    left_out_notes: usize,
    last_subagent: Option<String>,
    plan: Vec<Step>,
    /// The id of the plan that the steps in `plan` were drawn for, when a typed `plan_update` of the kind `items` drew them: a plan of that id that comes
    /// in a kind that is not read replaces them (`plan_update`). The older `plan` update has no id.
    list_id: Option<String>,
    message: Option<String>,
    /// What it said since its last step: the answer, if this is the last.
    said: String,
    /// Whether the last thing that was said stands on a paragraph of its own (a picture, a sound, a file), so that the words that come next begin a paragraph of
    /// their own (`separated`).
    apart_last: bool,
    /// What the user said, as the agent tells it again (see `Draw::Asked`): in pieces, until it is whole. Its id, its words and the files
    /// of its pictures.
    asked: Option<(Option<String>, String, Vec<String>)>,
    /// Where each picture of that message came among its words, as the agent told it, where the agent keeps the order of the blocks it saved (`keeps_order`): how many bytes of words came
    /// before it, and which of the files it is. `whole_asked` puts the labels back where the pictures stood (`inline_media::put_back`).
    asked_pictures: Vec<(usize, usize)>,
    /// How many bytes of the words of that message come before the end of the last of the person's own words: the lines that an adapter writes for a file that came along are no words
    /// (`inline_media::is_file_text`).
    asked_words_end: usize,
    /// Each block of passages that this computer sent as chips (`cited::sent`) as it came: how many bytes of words and how many of those pictures were before it. The engine puts such a block right
    /// after the pictures that stand in the words of its message, and the files that only came along after the block.
    asked_blocks: Vec<(usize, usize)>,
    /// Whether the agent that tells this transcript keeps the order of the blocks of a message as it saved them (`dialect::interleaves_media`). The engine says so before each piece of what the
    /// user said, for the program of a session can change; a transcript that is read back or made by a test does not, and puts no picture back in the words of a message.
    pub(super) keeps_order: bool,
    /// Whether the chunks of what the user said that this transcript was told are the replay of a saved session by an agent that writes a context of its own at the head of its sessions: that record
    /// was among them (`VendorAcpQuirks::is_replay_preamble`, which Gemini CLI's card says). That program tells each record of a session as ONE chunk and gives none an id, so after it a chunk with no id
    /// is a message of its own and not the next piece of the one before.
    replay: bool,
    /// The agent's card's words for what it writes in the replay of a saved session that nobody typed (`is_replay_preamble`, `is_replay_tool_answer`). The engine gives the card when it is made and a swap of
    /// the session keeps it; a transcript that is read back or made by a test has none, and takes no chunk of what the user said for the agent's own.
    pub(super) quirks: Option<&'static dyn crate::vendors::VendorAcpQuirks>,
    /// Whether a turn of ours has begun on this transcript (`began_turn`): until it has, what is told is a load, a record at a time (`user_chunk`).
    turned: bool,
    /// The words that the agent's card says name no kind where one stands in front of a title (`dialect::is_kindless_echo`, b782). The engine gives
    /// the card's words when it is made and a swap of the session keeps them; a transcript that is read back or made by a test has none.
    pub(super) kindless: &'static [&'static str],
    /// The folder that the Thread works in, which the engine gives when the transcript is made and a swap of the session keeps: a path that an agent says and that leaves the disks of this
    /// computer is asked of the disk only below it (`os_fs::is_far_from`). A transcript that is read back or made by a test has none, and asks the disk about no share and no device.
    pub(super) folder: std::path::PathBuf,
    /// The plan that the agent sent as a document and the Thread was told of last, and what makes the next words of the agent a message of their own
    /// (`plan_document`, b747).
    document: plan_document::Held,
    /// The ids of the jobs that the turns before this one began and that no call showed over, as the agent's card says them (`keep_jobs`), the oldest first and at
    /// most `MOST_JOBS`. The calls of a turn are let go as the next begins (`began_turn`), so a job that one turn started and a later turn waits for is known by this
    /// alone, to a card that is asked whether a Stop left it (`VendorAcpQuirks::stop_left_jobs`).
    pub(super) jobs: Vec<String>,
    /// What the calls of the turns before this one said of themselves, by the id the agent gave each, at most `MOST_EARLIER` (`began_turn` adds the calls of the turn that ends): an agent that says a
    /// call of an earlier turn again once the next message has begun another turn says nothing new, and the Thread draws no row for it (`Said::covers`).
    earlier: HashMap<String, Said>,
    /// The call that began each helper of OpenCode 2, by the helper's session: the last update of the call says the session (`rawOutput.metadata.sessionID`), and the steps that the helper takes
    /// after it come on the session of the turn with that session in their `_meta` or their ids (`child::helper_session_of`), so this is how a step finds the row that it sits under. It
    /// outlives a turn, as a helper does (`began_turn` leaves it), and is bounded as the calls are.
    helper_calls: HashMap<String, String>,
    /// What each helper of Claude Code reported, by the call that began the helper: the `message` of the helper's `SubagentHandback` call, kept until the helper's card ends, which is told with it where the adapter
    /// wrote only a sentence for the model there (`child::without_model_words`). Bounded as the calls are, and let go with them (`began_turn`).
    handbacks: HashMap<String, String>,
    /// The change that the agent asked to be let make, by the file it is of, for the call that makes it where the agent's card says that it is another call (`keep_asked_change`,
    /// `VendorAcpQuirks::asked_change_is_made_by_another_call`). Bounded as the calls are, and let go with them (`began_turn`).
    asked_changes: HashMap<String, Vec<Value>>,
    /// How many calls of this transcript ended in their own telling, so that each is given its place in the order of the ends (`Tool::ended_at`). The calls of a turn are let go as the next begins, and the count goes on.
    ended_calls: u64,
    /// How many calls of this transcript were told, so that each is given its place in the order of the beginnings (`Tool::began_at`).
    began_calls: u64,
}

pub(super) const MOST_DETAIL: usize = 8;
/// Of what a tool printed, so many lines from its head and so many from its tail are what a card shows: the end of a test
/// run that failed is looked for as much as its beginning.
pub(super) const HEAD: usize = 6;
pub(super) const TAIL: usize = MOST_DETAIL * 2 - HEAD;
/// What a card can be opened to show of what a tool printed: so many lines from its head and from its tail, and no more
/// than `MOST_WHOLE` bytes of them as JSON, which a window takes in one event of at most `osc::REPORT_LIMIT`.
pub(super) const WHOLE_HEAD: usize = 60;
pub(super) const WHOLE_TAIL: usize = 180;
const MOST_WHOLE: usize = 48 * 1024;
/// A message of the user's that is told again is at most so long: what is asked of the agent can be a whole file.
const MOST_ASKED: usize = 6000;
/// What is kept of what an agent said since it last did something, which is its end (it is the end that says how it went).
const MOST_SAID: usize = 64 * 1024;
/// How many steps a plan has, and how long the words of one are: real plans have a few dozen steps, and an agent that says more
/// is not better understood, and a window is told all of them at each change.
pub(super) const MOST_STEPS: usize = 1000;
pub(super) const MOST_STEP: usize = 2000;
/// How many tool calls one turn may hold in memory; a runaway agent that starts more is noted once and the rest are left out.
pub(super) const MOST_TOOLS: usize = 2000;
/// How many places of one call are kept (`Tool::locations`). The places say which file the call is on (the first that names a path does) and whether it is on one file
/// at all (a call that names more than a handful is not a read of one); nothing that is shown or decided reads a hundred thousand of them, and a call that names so many
/// was copied whole each time it was told or asked about. The rest are counted (`Tool::places_left_out`), so that a list that was cut is never taken for a short one.
pub(super) const MOST_PLACES: usize = 64;
/// How many calls of the turns before are known by what they said of themselves (`Transcript::earlier`): the newest turns' calls, and what is older is let go together.
const MOST_EARLIER: usize = 1000;
/// How many jobs of the turns before are kept (`Transcript::keep_jobs`): the newest of them. A session has a handful; an agent that began more and showed none over
/// does not make the list grow without end.
const MOST_JOBS: usize = 64;
/// How many lines in colour a call keeps: the most that an update tells (`escapes::MOST_INKED`).
const MOST_INKS: usize = crate::escapes::MOST_INKED;
/// How many paths of its diffs a call remembers having been told (`Tool::made_in`): a diff of one beyond them is looked at each time that it is told, which is no more than the disk says at that time.
const MOST_SIGHTED: usize = 64;
/// How large a file may be for the text it held to be read before an agent writes it whole (`Tool::look_before`): a file past this is told as the agent told it.
const MOST_BEFORE: u64 = 256 * 1024;
/// How long the text of a whole write may be for it to be told as a change where the agent tells none (`Tool::told_as_diff`): a longer one is told by its first lines and the words that the rest is left out.
const MOST_WRITTEN: usize = 1024 * 1024;
/// How many characters of the code of a call are told beside its title (`Tool::facts`): the card of a command shows a cell of code, not a program, and a window is told it at each change.
const MOST_CODE: usize = 4000;
/// How many notes of the agent's own making (its notices, its compactions, the links it opens) one turn tells as rows, of each of the two kinds, the
/// quiet and the red. A runaway agent that writes a notice for each of a million rounds of a loop would give the Thread a row for each, and the
/// window a list to draw and a server a history to keep; a real turn has a handful. The red ones are counted apart, so that a flood of quiet notes never
/// hides an error and a flood of errors is still bounded. Past the bound one line says that the rest are left out, once for the turn, as it does for the
/// tools (`MOST_TOOLS`), and the count begins anew with the next turn.
pub(super) const MOST_NOTES: usize = 2000;

/// What a note of the agent's own comes to once it is counted for its turn (`Transcript::count_note`).
pub(super) enum Counted {
    /// A row of the Thread.
    Row,
    /// The first one past the bound: the line that says the rest are left out.
    LeftOutLine,
    /// One past the bound after that line was said: nothing.
    Nothing,
}

/// The line that says the notes past `MOST_NOTES` in a turn are left out.
pub(super) fn notes_left_out_words() -> String {
    format!("\u{2026} notes beyond {MOST_NOTES} in this turn are left out")
}

/// How many lines of a plan are shown; it is long, and what is shown of it is to judge by.
pub(super) const MOST_PLAN: usize = 40;
pub(super) const MOST_LINE: usize = 160;
/// How long the line of a kept picture may be: the address of a file in the folder of the user's own data (at most a path, which percent-encoding can triple).
const MOST_PICTURE_LINE: usize = 4096;

/// Whether this line of what a tool gave back is only the address of a picture that was kept (`picture_text` wrote it). It is not cut at
/// `MOST_LINE` like the words are: a home folder that is long, or a folder with spaces in its name (`Application Support` is one), makes the address longer than a line of a
/// card, and the card then has no picture and a line of words that begins with `![image](file:///`.
fn is_kept_picture(line: &str) -> bool {
    let line = line.trim_end();
    line.len() <= MOST_PICTURE_LINE && line.starts_with("![image](file://") && line.ends_with(')') && !line.contains(char::is_whitespace)
}

/// A block of content as text.
pub(super) fn block_text(content: Option<&Value>) -> String {
    let Some(content) = content else {
        return String::new();
    };
    match text(content, "type") {
        Some("text") | None => text(content, "text").unwrap_or_default().to_string(),
        Some("image") => picture_text(content),
        Some("audio") => "[audio]".to_string(),
        Some("resource_link") => {
            let what = text(content, "name").or_else(|| text(content, "uri")).unwrap_or("link");
            format!("[{what}]")
        }
        Some("resource") => {
            let resource = content.get("resource").unwrap_or(&Value::Null);
            resource
                .get("text")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("[{}]", text(resource, "uri").unwrap_or("resource")))
        }
        Some(_) => String::new(),
    }
}

/// How many letters of a name, a kind or an address a line about a block holds at most: a longer one is cut at a whole letter.
const MOST_BLOCK_WORDS: usize = 80;
/// How long the address of a link may be: a longer one is no address to open, and the link is its name alone.
const MOST_LINK_ADDRESS: usize = 2048;
/// The kinds of block that the window has words for; any other is left out, and a line says so (`left_out`).
const BLOCK_KINDS: [&str; 5] = ["text", "image", "audio", "resource_link", "resource"];

/// What the agent's answer gets from one of its blocks. Words and a kept picture are `block_text`; a block that is neither
/// was a bracket with a name in it, the bare text of a file or nothing at all, and is now what a person can read and use: a link to a file or a page is a link, a
/// sound says what it is and how big, a file that came with the answer is its text under its address (its name, kind and size when it is bytes), and a kind that
/// the window has no words for says that it was left out.
fn answer_words(content: Option<&Value>) -> String {
    let Some(block) = content else { return String::new() };
    match text(block, "type") {
        Some("audio") => quiet(&["Audio".to_string(), marked_out(text(block, "mimeType").unwrap_or_default()), size_of(block.get("data"))]),
        Some("resource_link") => link_words(block),
        Some("resource") => file_words(block.get("resource").unwrap_or(&Value::Null)),
        Some("text" | "image") | None => block_text(content),
        Some(kind) => {
            let kind = marked_out(kind);
            format!("*A block of kind {} is not shown*", if kind.is_empty() { "unknown" } else { &kind })
        }
    }
}

/// The kind that a block says it is.
fn kind_of(content: Option<&Value>) -> Option<&str> {
    content.and_then(|block| text(block, "type"))
}

/// Whether a block is told on a paragraph of its own: what is not words that run on. A link is a word of the line it stands in, and a picture is told by its
/// address (`separated`).
fn stands_alone(content: Option<&Value>) -> bool {
    kind_of(content).is_some_and(|kind| !matches!(kind, "text" | "image" | "resource_link"))
}

/// Whether a block is of a kind that the window has no words for.
fn left_out(content: Option<&Value>) -> bool {
    kind_of(content).is_some_and(|kind| !BLOCK_KINDS.contains(&kind))
}

/// A name, a kind or an address as it stands in a line of Markdown: on one line, cut at `MOST_BLOCK_WORDS` letters, and with what Markdown reads as a mark
/// written as a letter.
fn marked_out(words: &str) -> String {
    let one_line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for letter in crate::graphemes::head(&one_line, MOST_BLOCK_WORDS).chars().filter(|letter| !letter.is_control()) {
        if matches!(letter, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// A line of words about a block that is shown as what it is and no more: quiet, in italics, the parts that say something joined by a dot.
fn quiet(parts: &[String]) -> String {
    let said: Vec<&str> = parts.iter().map(String::as_str).filter(|part| !part.is_empty()).collect();
    format!("*{}*", said.join(" \u{b7} "))
}

/// How big the bytes of a base64 string are, in words (`12 KB`), from its length alone: a sound can be megabytes and is not decoded. Nothing where there is no
/// string or nothing in it.
fn size_of(data: Option<&Value>) -> String {
    let Some(data) = data.and_then(Value::as_str).map(str::trim_end) else { return String::new() };
    let padding = data.bytes().rev().take_while(|byte| *byte == b'=').count().min(2);
    match (data.len() / 4 * 3).saturating_sub(padding) {
        0 => String::new(),
        bytes => crate::figures::size_words(bytes),
    }
}

/// The last part of an address or a path, which is what a person calls the file by: an address has `/` between its names, and so has a path of a Unix, while a
/// path that an agent of Windows tells has `\` as well (`os_paths::name_of`).
fn last_part(address: &str) -> Option<String> {
    let part = marked_out(crate::os_paths::name_of(address));
    (!part.is_empty()).then_some(part)
}

/// A link to a file or a page that an agent pointed at, as a Markdown link with the address it was given (it was `[name]`, with the address lost). A link with
/// no name is named by the last part of its address, and one with no address that can be opened is its name as it was.
fn link_words(block: &Value) -> String {
    let uri = text(block, "uri").map(str::trim).unwrap_or_default();
    let name = text(block, "name").map(marked_out).filter(|name| !name.is_empty()).or_else(|| last_part(uri)).unwrap_or_else(|| "link".to_string());
    match link_address(uri) {
        Some(address) => format!("[{name}]({address})"),
        None => format!("[{name}]"),
    }
}

/// An address as the end of a Markdown link: the letters that would end or break it are written as percent codes. None where there is no address, where it is
/// too long to be one to open, or where it has a line break (or any control letter) in it.
fn link_address(uri: &str) -> Option<String> {
    if uri.is_empty() || uri.len() > MOST_LINK_ADDRESS || uri.chars().any(char::is_control) {
        return None;
    }
    let mut out = String::with_capacity(uri.len());
    for letter in uri.chars() {
        match letter {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '\\' => out.push_str("%5C"),
            '`' => out.push_str("%60"),
            other => out.push(other),
        }
    }
    Some(out)
}

/// A file that came with the answer: its text as a fence titled with its address (the library draws the title in the head of the block), or its name, kind and
/// size when it is bytes. The fence is one tick longer than the longest run of ticks in the text, so that no line of the text closes it.
fn file_words(resource: &Value) -> String {
    let uri = text(resource, "uri").map(str::trim).unwrap_or_default();
    if let Some(body) = resource.get("text").and_then(Value::as_str) {
        let longest = body.split(|letter| letter != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        let body = body.strip_suffix('\n').unwrap_or(body);
        return format!("{fence}{}\n{body}\n{fence}", fence_title(uri));
    }
    let name = last_part(uri).unwrap_or_else(|| "resource".to_string());
    quiet(&[name, marked_out(text(resource, "mimeType").unwrap_or_default()), size_of(resource.get("blob"))])
}

/// The address of a file as what a fence says of its language: the end of it (the file's name is there), with no space and no tick in it, which would end the
/// line of the fence (`code_blocks::fence_open`).
fn fence_title(uri: &str) -> String {
    let title: String = uri
        .chars()
        .filter(|letter| !letter.is_control())
        .map(|letter| match letter {
            ' ' => "%20".to_string(),
            '`' => "%60".to_string(),
            other => other.to_string(),
        })
        .collect();
    crate::graphemes::tail(&title, MOST_BLOCK_WORDS).to_string()
}

/// A picture that an agent sent inside what it said (a base64 `image` block) as Markdown that points at a file that holds it, which is
/// what a window shows in its place. A picture that cannot be kept (see `kept_picture`), or whose place no address tells (`wire::escaped_file_uri`), is `[image]`, as it always was.
fn picture_text(content: &Value) -> String {
    match kept_picture(content).and_then(|path| super::wire::escaped_file_uri(&path)) {
        Some(address) => format!("![image]({address})"),
        None => "[image]".to_string(),
    }
}

/// How many pictures of one message of the user's are kept as files of it when the agent tells it again; the others are `[image]` in its words.
const MOST_ASKED_PICTURES: usize = 16;
/// How many pictures at most go with one question or permission request.
const MOST_ASK_PICTURES: usize = 4;
/// How large a picture file referenced from a question prompt may be (10 MiB).
const MOST_ASK_IMAGE: u64 = 10 << 20;
/// How long an inline `data:image/...;base64,...` string on `AskPicture` may be (128 KiB).
const MOST_DATA_URI: usize = 128 * 1024;

/// Where the pictures that a tool or an agent gave are kept: in the folder of Cursio's own data, which nothing clears but the cap of
/// `kept_pictures`. They were among the temporary files, which the system clears in time, and a Thread that was loaded from its history, or
/// that was open a week, showed an empty sign where a picture had been (b449). A test build keeps them in the data folder of the test process,
/// which goes when it ends.
fn images_dir() -> std::path::PathBuf {
    crate::kept_pictures::images_dir()
}

/// `more` put after the files of a message that was told again, each of them once: the same chips are not a second set of chips however often their block is told.
fn add_files(files: &mut Vec<String>, more: Vec<String>) {
    for file in more {
        if !files.contains(&file) {
            files.push(file);
        }
    }
}

/// The file that the picture of an `image` block is kept in. A picture is kept only if it says that it is a kind that is shown as it is
/// (a drawing can ask for more files, and so is not), is base64, is not empty and weighs no more than `MOST_IMAGE`.
fn kept_picture(content: &Value) -> Option<std::path::PathBuf> {
    let (extension, _, bytes) = decoded_picture_block(content)?;
    keep_picture(&bytes, extension, &images_dir()).ok()
}

/// An `AskPicture` from a base64 `image` content block, saved in the folder of the pictures (`images_dir`) with a bounded `data_uri`.
fn kept_ask_picture(content: &Value) -> Option<crate::chat::AskPicture> {
    let (extension, mime, bytes) = decoded_picture_block(content)?;
    let path = keep_picture(&bytes, extension, &images_dir()).ok()?;
    Some(crate::chat::AskPicture {
        alt: "image".to_string(),
        uri: super::wire::file_uri(&path),
        data_uri: bounded_data_uri(&bytes, mime),
    })
}

fn decoded_picture_block(content: &Value) -> Option<(&'static str, &'static str, Vec<u8>)> {
    let (extension, mime) = match text(content, "mimeType")?.to_ascii_lowercase().as_str() {
        "image/png" => ("png", "image/png"),
        "image/jpeg" | "image/jpg" => ("jpg", "image/jpeg"),
        "image/gif" => ("gif", "image/gif"),
        "image/webp" => ("webp", "image/webp"),
        _ => return None,
    };
    let data = text(content, "data")?;
    // What weighs `MOST_IMAGE` is a third more as base64: a longer text is not read at all.
    if data.len() as u64 > super::wire::MOST_IMAGE / 3 * 4 + 4 {
        return None;
    }
    let bytes = crate::term_images::decode_base64(data.as_bytes())?;
    if bytes.is_empty() || bytes.len() as u64 > super::wire::MOST_IMAGE {
        return None;
    }
    Some((extension, mime, bytes))
}

/// Scans `text` for Markdown images `![alt](target)` that resolve to a safe local raster picture inside `cwd` or
/// the folder of the pictures (`images_dir`, or the one that held them before), strips the valid tokens from the returned text, and returns at most four `AskPicture`s.
pub fn extract_pictures(text: &str, cwd: &std::path::Path) -> (String, Vec<crate::chat::AskPicture>) {
    let mut kept = String::with_capacity(text.len());
    let mut pictures = Vec::new();
    let mut stripped_any = false;
    let mut pos = 0;
    let mut closers: Option<std::collections::HashMap<usize, usize>> = None;

    while let Some(rel_start) = text[pos..].find("![") {
        let start = pos + rel_start;
        let after_bang = start + 2;
        // The words of a picture end at the first bracket or line end, and the picture is there only when that is the `]` of `](`. Looking for the next `](` anywhere
        // in the text, for every `![`, read to the end of the text each time: a text of `![` run together took seconds at a quarter of a megabyte.
        let tail = &text[after_bang..];
        let Some(rel_mid) = tail.find(['\n', '[', ']']).filter(|at| tail[*at..].starts_with("](")) else {
            kept.push_str(&text[pos..after_bang]);
            pos = after_bang;
            continue;
        };
        let alt = &tail[..rel_mid];
        let target_start = after_bang + rel_mid + 2;
        // The target ends at the `)` that closes its `(`, with the pairs of parentheses in it counted (a path has them: `Program Files (x86)`, `shot (1).png`), on the same
        // line. A target that is not closed that way has a `(` or a line end before its first `)`, and is no picture.
        let Some(&close) = closers.get_or_insert_with(|| paren_pairs(text)).get(&(target_start - 1)) else {
            kept.push_str(&text[pos..target_start]);
            pos = target_start;
            continue;
        };
        let rel_end = close - target_start;
        let raw_target = &text[target_start..target_start + rel_end];
        let token_end = target_start + rel_end + 1;
        if let Some(pic) = resolve_ask_picture(alt, raw_target.trim(), cwd) {
            kept.push_str(&text[pos..start]);
            if pictures.len() < MOST_ASK_PICTURES {
                pictures.push(pic);
            }
            pos = token_end;
            stripped_any = true;
        } else {
            kept.push_str(&text[pos..token_end]);
            pos = token_end;
        }
    }
    if pos < text.len() {
        kept.push_str(&text[pos..]);
    }
    if !stripped_any {
        return (text.to_string(), pictures);
    }
    (tidy_stripped_text(&kept), pictures)
}

/// Where the `)` of each `(` of `text` is, for the `(` that a `)` on its own line closes, with each `(` and its `)` counted as a pair, as CommonMark has it for the target of an image
/// (the `\` of a path is no escape here, for it is the separator of Windows). A `(` that no `)` of its line closes has none. One pass, so that a text of many openers is read once.
fn paren_pairs(text: &str) -> std::collections::HashMap<usize, usize> {
    let (mut pairs, mut open) = (std::collections::HashMap::new(), Vec::new());
    for (at, letter) in text.char_indices() {
        match letter {
            '\n' => open.clear(),
            '(' => open.push(at),
            ')' => {
                if let Some(from) = open.pop() {
                    pairs.insert(from, at);
                }
            }
            _ => {}
        }
    }
    pairs
}

fn tidy_stripped_text(text: &str) -> String {
    let mut out_lines: Vec<&str> = Vec::new();
    let mut prev_blank = true;
    for raw_line in text.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            if !prev_blank {
                out_lines.push("");
                prev_blank = true;
            }
        } else {
            out_lines.push(line);
            prev_blank = false;
        }
    }
    while out_lines.last().is_some_and(|line| line.is_empty()) {
        out_lines.pop();
    }
    out_lines.join("\n")
}

fn resolve_ask_picture(alt: &str, target: &str, cwd: &std::path::Path) -> Option<crate::chat::AskPicture> {
    let target = target.strip_prefix('<').and_then(|s| s.strip_suffix('>')).unwrap_or(target).trim();
    if target.is_empty() {
        return None;
    }
    let raw_path = if target.len() >= 7 && target.as_bytes()[..7].eq_ignore_ascii_case(b"file://") {
        std::path::PathBuf::from(crate::osc::file_path(target.as_bytes())?)
    } else if target.contains("://")
        || target.starts_with("data:")
        || target.starts_with("javascript:")
        || target.starts_with("mailto:")
        || target.starts_with("blob:")
        || target.starts_with("about:")
    {
        return None;
    } else {
        std::path::PathBuf::from(target)
    };
    if raw_path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return None;
    }
    let joined = if raw_path.is_absolute() { raw_path } else { cwd.join(&raw_path) };
    // The folder of the pictures, and the one that held them before (an old message may still point at a picture there).
    let pictures = [images_dir(), crate::kept_pictures::old_images_dir()];
    // The target is a word of the agent's: a share or a device of Windows that is not below the folder of the Thread or one of these is not asked of the disk, which would be the network, with the name of the person.
    if crate::os_fs::is_far_from(&joined, Some(cwd)) && pictures.iter().all(|dir| crate::os_fs::is_far_from(&joined, Some(dir))) {
        return None;
    }
    let ext = joined.extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
    let (kind, mime) = match ext.as_str() {
        "png" => ("png", "image/png"),
        "jpg" | "jpeg" | "jfif" | "jpe" => ("jpg", "image/jpeg"),
        "gif" => ("gif", "image/gif"),
        "webp" => ("webp", "image/webp"),
        _ => return None,
    };
    let canonical = crate::os_fs::canonical(&joined).ok()?;
    let in_cwd = crate::os_fs::canonical(cwd).is_ok_and(|base| crate::os_fs::is_within(&canonical, &base));
    let in_images = pictures.iter().any(|dir| crate::os_fs::canonical(dir).is_ok_and(|base| crate::os_fs::is_within(&canonical, &base)));
    if !in_cwd && !in_images {
        return None;
    }
    let meta = std::fs::metadata(&canonical).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MOST_ASK_IMAGE {
        return None;
    }
    let bytes = std::fs::read(&canonical).ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MOST_ASK_IMAGE || magic_format(&bytes) != Some(kind) {
        return None;
    }
    Some(crate::chat::AskPicture {
        alt: alt.to_string(),
        uri: super::wire::file_uri(&canonical),
        data_uri: bounded_data_uri(&bytes, mime),
    })
}

fn magic_format(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn bounded_data_uri(bytes: &[u8], mime: &str) -> Option<String> {
    let prefix_len = "data:;base64,".len() + mime.len();
    let b64_len = bytes.len().div_ceil(3) * 4;
    if prefix_len + b64_len <= MOST_DATA_URI {
        let uri = format!("data:{mime};base64,{}", crate::mcp::base64(bytes));
        if uri.len() <= MOST_DATA_URI {
            return Some(uri);
        }
    }
    downscale_to_data_uri(bytes)
}

fn downscale_to_data_uri(bytes: &[u8]) -> Option<String> {
    let (width, height, rgba) = decode_rgba(bytes)?;
    if width == 0 || height == 0 {
        return None;
    }
    let total = (width as usize).saturating_mul(height as usize);
    for max_pixels in [28_000usize, 20_000, 12_000, 6_000, 2_500] {
        let scale = if total > max_pixels { ((max_pixels as f64) / (total as f64)).sqrt() } else { 1.0 };
        let dst_w = ((width as f64 * scale).floor() as u32).max(1);
        let dst_h = ((height as f64 * scale).floor() as u32).max(1);
        let mut rgb = Vec::with_capacity((dst_w as usize) * (dst_h as usize) * 3);
        for dy in 0..dst_h {
            let sy = ((u64::from(dy) * u64::from(height)) / u64::from(dst_h)) as usize;
            for dx in 0..dst_w {
                let sx = ((u64::from(dx) * u64::from(width)) / u64::from(dst_w)) as usize;
                let idx = (sy * (width as usize) + sx) * 4;
                rgb.extend_from_slice(&rgba[idx..idx + 3]);
            }
        }
        let Some(png) = crate::term_images::encode_uncompressed_png(dst_w, dst_h, 2, &rgb) else {
            continue;
        };
        if "data:image/png;base64,".len() + png.len().div_ceil(3) * 4 <= MOST_DATA_URI {
            let uri = format!("data:image/png;base64,{}", crate::mcp::base64(&png));
            if uri.len() <= MOST_DATA_URI {
                return Some(uri);
            }
        }
    }
    None
}

pub(super) fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(decoded) = decode_png_rgba(bytes) {
        return Some(decoded);
    }
    crate::host::decode_image(bytes)
}

fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut pos = 8;
    let mut header: Option<(u32, u32, u8, u8, u8)> = None;
    let mut plte: &[u8] = &[];
    let mut idat = Vec::new();
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len)?;
        let chunk_end = data_end.checked_add(4)?;
        if chunk_end > bytes.len() {
            return None;
        }
        let data = &bytes[data_start..data_end];
        match kind {
            b"IHDR" => {
                if len < 13 {
                    return None;
                }
                let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                header = Some((w, h, data[8], data[9], data[12]));
            }
            b"PLTE" => plte = data,
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        pos = chunk_end;
    }
    let (width, height, bit_depth, color_type, interlace) = header?;
    if width == 0 || height == 0 || bit_depth != 8 || interlace != 0 {
        return None;
    }
    let bpp: usize = match color_type {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => return None,
    };
    let stride = (width as usize).checked_mul(bpp)?;
    let row_raw = stride.checked_add(1)?;
    let expected = (height as usize).checked_mul(row_raw)?;
    if expected > (64 << 20) {
        return None;
    }
    let raw = crate::term_images::decompress_zlib(&idat, expected)?;
    if raw.len() < expected {
        return None;
    }
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height as usize {
        let row = &raw[y * row_raw..(y + 1) * row_raw];
        let filter = row[0];
        let src = &row[1..];
        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            cur[i] = match filter {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => src[i].wrapping_add(paeth(a, b, c)),
                _ => return None,
            };
        }
        for px in cur.chunks_exact(bpp) {
            match color_type {
                0 => rgba.extend_from_slice(&[px[0], px[0], px[0], 255]),
                2 => rgba.extend_from_slice(&[px[0], px[1], px[2], 255]),
                3 => {
                    let idx = (px[0] as usize) * 3;
                    if idx + 3 > plte.len() {
                        return None;
                    }
                    rgba.extend_from_slice(&[plte[idx], plte[idx + 1], plte[idx + 2], 255]);
                }
                4 => rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]),
                6 => rgba.extend_from_slice(px),
                _ => return None,
            }
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    Some((width, height, rgba))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let pa = (p - i32::from(a)).abs();
    let pb = (p - i32::from(b)).abs();
    let pc = (p - i32::from(c)).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// A picture as a file in `dir`, named by what it is made of so that the same picture twice is the one file, and the user's alone: what
/// an agent shows may be private. `dir` is the user's own folder as a rule; one that is not, or that others can write in (another user can
/// make a folder among the temporary files first), is refused before anything is written in it. The file is written to a name of its own
/// and renamed, so that what is there under its name is whole. It is then the newest picture of its folder, which is held to its cap
/// (`kept_pictures`).
fn keep_picture(bytes: &[u8], extension: &str, dir: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    use crate::os_fs::DirBuilderExt as _;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let folder = std::fs::symlink_metadata(dir)?;
    if !crate::os_fs::is_own_private_folder(&folder) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the folder for pictures is not the user's alone"));
    }
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    let path = dir.join(format!("image-{:x}-{hash:016x}.{extension}", bytes.len()));
    if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64) {
        crate::scrollsave::write_atomic_file(&path, bytes, 0o600)?;
    }
    crate::kept_pictures::kept(&path, dir);
    Ok(path)
}

/// A line cut to what can be shown of it.
pub(super) fn cut(line: &str, most: usize) -> String {
    let line = line.trim_end();
    if line.chars().count() <= most {
        return line.to_string();
    }
    let mut short = crate::graphemes::head(line, most.saturating_sub(1)).to_string();
    short.push('\u{2026}');
    short
}

/// A line of what a call printed, as the Thread holds it: the state of it that stands (a bar that was drawn a hundred times is longer than a line of a card in states that were written
/// over, and is cut after the state that stands and not before it, as a whole result is: `wire::last_state`), then cut to what can be shown of it, but for the line of a picture that was
/// kept, which is the way to it (`MOST_PICTURE_LINE`). One rule for the lines of a call on every path that tells one (the bridge's, and the terminal's of `omp_rpc`), so that a long line is
/// held the same on both, and what `chat_tools::binary_words` says of how big a call's output was (the least that it was, by the same cut) is the same on both.
pub(super) fn held_line(line: &str) -> String {
    let line = if line.contains('\r') { super::wire::last_state(line) } else { line };
    cut(line, if is_kept_picture(line) { MOST_PICTURE_LINE } else { MOST_LINE })
}

/// What the content of a tool call shows: its words, and the changes of its files, all of them (`cap` is what a card
/// shows of them).
pub(super) fn details_of(content: &[Value], diff_shown: bool) -> Vec<Detail> {
    let mut details = Vec::new();
    for entry in content {
        match text(entry, "type") {
            Some("diff") if diff_shown => {}
            Some("diff") => {
                let path = text(entry, "path").unwrap_or("a file");
                details.push(Detail::File(path.to_string()));
                details.extend(block_lines(entry));
            }
            Some("content") => {
                let said = block_text(entry.get("content"));
                for line in said.lines().filter(|line| !line.trim().is_empty()) {
                    details.push(Detail::Output(held_line(line)));
                }
            }
            _ => {}
        }
    }
    details
}

/// What a tool of a server printed as JSON on one line, set out over lines (`json_fold::spread`), so that a card of the window can fold it into entries that open. A text that is
/// not one object or list of JSON, or would not fit the lines of a card, is left as it was said.
fn spread_json(content: &mut [Value]) {
    for entry in content {
        if text(entry, "type") != Some("content") {
            continue;
        }
        let Some(block) = entry.get_mut("content") else { continue };
        if !matches!(text(block, "type"), Some("text") | None) {
            continue;
        }
        let Some(spread) = text(block, "text").and_then(crate::json_fold::spread) else { continue };
        block["text"] = Value::String(spread);
    }
}

/// What the card of an agent makes of the words of the answer of its read tool, block by block (`VendorAcpQuirks::read_result_without_numbers`): a block that the card says nothing of is left as it was said.
fn leave_out_numbers(content: &mut [Value], card: &dyn crate::vendors::VendorAcpQuirks) {
    for entry in content {
        if text(entry, "type") != Some("content") {
            continue;
        }
        let Some(block) = entry.get_mut("content") else { continue };
        if !matches!(text(block, "type"), Some("text") | None) {
            continue;
        }
        let Some(kept) = text(block, "text").and_then(|words| card.read_result_without_numbers(words)) else { continue };
        block["text"] = Value::String(kept);
    }
}

/// What the card of an agent makes of the words of a command's result, block by block (`VendorAcpQuirks::command_result`): a block says what the command printed, and a block that is left with nothing is no block.
/// The code that the words said is returned, the first one; a block that the card says nothing of is left as it was said.
fn leave_out_command_marks(content: &mut Vec<Value>, card: &dyn crate::vendors::VendorAcpQuirks) -> Option<i32> {
    let mut exit = None;
    content.retain_mut(|entry| {
        if text(entry, "type") != Some("content") {
            return true;
        }
        let Some(block) = entry.get_mut("content") else { return true };
        if !matches!(text(block, "type"), Some("text") | None) {
            return true;
        }
        let Some(made) = text(block, "text").and_then(|words| card.command_result(words)) else { return true };
        exit = exit.or(made.exit);
        if made.printed.trim().is_empty() {
            return false;
        }
        block["text"] = Value::String(made.printed);
        true
    });
    exit
}

/// The lines of one `diff` block: from the exact patch of its file where it carries one that is read (`air::diff_patch_of`, `patch::lines`), which tells where in the file the first of them
/// is, and from the text of its snippet where it does not. A block whose patch is not read has text fields that a bridge puts in to satisfy the schema, and they say nothing, so it is
/// the name of a file with no lines and never an empty file.
fn block_lines(entry: &Value) -> Vec<Detail> {
    air::diff_patch_of(entry).and_then(patch::lines).unwrap_or_else(|| {
        let (old, new) = (text(entry, "oldText").unwrap_or_default(), text(entry, "newText").unwrap_or_default());
        let lines = diff_lines(old, new);
        // A file whose line ends, last line break or blanks at the ends of its lines alone changed has no line that differs (`same` takes those for nothing), and a file with no lines
        // would be told as a file that did not change: the row says what did change instead (`Detail::ends_only`).
        if lines.is_empty() && old != new { vec![Detail::ends_only()] } else { lines }
    })
}

/// What the content of a tool call that asks for permission shows: any `image` block that can be kept becomes an
/// `AskPicture` on the permission request (and is not also put as `![image](file:///...)` text in `details`), while a
/// picture block that cannot be kept stays `[image]` text in `details`.
pub(super) fn ask_details_of(content: &[Value]) -> (Vec<Detail>, Vec<crate::chat::AskPicture>) {
    let mut details = Vec::new();
    let mut pictures = Vec::new();
    let push_image = |block: &Value, details: &mut Vec<Detail>, pictures: &mut Vec<crate::chat::AskPicture>| match kept_ask_picture(block) {
        Some(pic) => {
            if pictures.len() < MOST_ASK_PICTURES {
                pictures.push(pic);
            }
        }
        None => details.push(Detail::Output("[image]".to_string())),
    };
    for entry in content {
        match text(entry, "type") {
            Some("diff") => {
                let path = text(entry, "path").unwrap_or("a file");
                details.push(Detail::File(path.to_string()));
                // The lines of a permission are shown with no numbers: where the change is in its file is for the Thread's card of it.
                details.extend(block_lines(entry).into_iter().filter(|line| !matches!(line, Detail::At(_))));
            }
            Some("content") => {
                let inner = entry.get("content");
                if inner.and_then(|block| text(block, "type")) == Some("image") {
                    if let Some(block) = inner {
                        push_image(block, &mut details, &mut pictures);
                    }
                } else {
                    let said = block_text(inner);
                    for line in said.lines().filter(|line| !line.trim().is_empty()) {
                        details.push(Detail::Output(cut(line, MOST_LINE)));
                    }
                }
            }
            Some("image") => push_image(entry, &mut details, &mut pictures),
            _ => {}
        }
    }
    (details, pictures)
}

/// How many unchanged lines are kept on each side of a change.
const CONTEXT: usize = 2;
/// Texts that have more lines than this where they differ are not compared line by line whole: they are cut into stretches at the lines that stand once on each side (`compare_long`), and
/// a stretch that is still longer than this is shown as gone and as new.
const MOST_COMPARED: usize = 400;
/// Texts that have more lines than this where they differ are not looked at for lines that stand once on each side: that takes a table of their lines, and a rewrite of a file this long is a
/// rewrite whatever lines it keeps.
const MOST_ANCHORED: usize = 50_000;
/// How many times a stretch is cut again at the lines that stand once in it: a line that is twice in a long text can be once in a part of it.
const MOST_NESTED: usize = 16;

/// Two lines are the same unless more than the ends of them differ.
fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Same,
    Gone,
    New,
}

/// How the lines of two texts go with each other, as the longest run of lines that both have in order says: for each
/// line, whether it is in both, or only in the old one (gone), or only in the new one.
fn compare<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(Mark, &'a str)> {
    let (n, m) = (old.len(), new.len());
    // How many lines `old[i..]` and `new[j..]` have in common, in order.
    let mut table = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[at(i, j)] = if same(old[i], new[j]) {
                table[at(i + 1, j + 1)] + 1
            } else {
                table[at(i + 1, j)].max(table[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::with_capacity(n.max(m)));
    while i < n || j < m {
        if i < n && j < m && same(old[i], new[j]) {
            lines.push((Mark::Same, old[i]));
            i += 1;
            j += 1;
        } else if j >= m || (i < n && table[at(i + 1, j)] >= table[at(i, j + 1)]) {
            lines.push((Mark::Gone, old[i]));
            i += 1;
        } else {
            lines.push((Mark::New, new[j]));
            j += 1;
        }
    }
    lines
}

/// The lines that stand once in `old` and once in `new` (as `same` reads two lines), as the places of each, in the order that they are in on both sides: the longest run of such lines that
/// goes the same way in both. They are where a long text that was changed in a few places is known to be the same, so what lies between two of them can be compared alone.
fn anchors_of(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    // For each line: how many times it is in `old` and where it was last seen there, and the same for `new`.
    let mut seen: std::collections::HashMap<&str, (usize, usize, usize, usize)> = std::collections::HashMap::new();
    for (at, line) in old.iter().enumerate() {
        let entry = seen.entry(line.trim_end()).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 = at;
    }
    for (at, line) in new.iter().enumerate() {
        let entry = seen.entry(line.trim_end()).or_insert((0, 0, 0, 0));
        entry.2 += 1;
        entry.3 = at;
    }
    let mut pairs: Vec<(usize, usize)> = seen.values().filter(|entry| entry.0 == 1 && entry.2 == 1).map(|entry| (entry.1, entry.3)).collect();
    pairs.sort_unstable();
    // The longest run that goes up on both sides: for each length, the pair that ends the best run of that length so far (patience sorting), and for each pair the one before it.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; pairs.len()];
    for (at, (_, place)) in pairs.iter().enumerate() {
        let length = ends.partition_point(|&end| pairs[end].1 < *place);
        before[at] = length.checked_sub(1).map(|shorter| ends[shorter]);
        if length == ends.len() {
            ends.push(at);
        } else {
            ends[length] = at;
        }
    }
    let mut run = Vec::new();
    let mut at = ends.last().copied();
    while let Some(pair) = at {
        run.push(pairs[pair]);
        at = before[pair];
    }
    run.reverse();
    run
}

/// How the lines of two texts go with each other where they differ over more lines than `compare` takes: the lines both texts begin and end with are the same, and what is between is cut at the
/// lines that stand once on each side, which are the same wherever the change is, and each stretch is compared alone (cut again where it is still long). Two edits at the two ends of a
/// file that is sent whole are two edits, and not the whole of what lies between them taken out and put in. A stretch that has no such line, or is too long to look for them in, is gone and new.
fn compare_long<'a>(old: &[&'a str], new: &[&'a str], nested: usize) -> Vec<(Mark, &'a str)> {
    let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let mut lines: Vec<(Mark, &'a str)> = old[..start].iter().map(|line| (Mark::Same, *line)).collect();
    let (gone, fresh) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    let longest = gone.len().max(fresh.len());
    if longest <= MOST_COMPARED {
        lines.extend(compare(gone, fresh));
    } else {
        let anchors = if nested < MOST_NESTED && longest <= MOST_ANCHORED { anchors_of(gone, fresh) } else { Vec::new() };
        if anchors.is_empty() {
            lines.extend(gone.iter().map(|line| (Mark::Gone, *line)));
            lines.extend(fresh.iter().map(|line| (Mark::New, *line)));
        } else {
            let (mut taken_old, mut taken_new) = (0, 0);
            for (at_old, at_new) in anchors {
                lines.extend(compare_long(&gone[taken_old..at_old], &fresh[taken_new..at_new], nested + 1));
                lines.push((Mark::Same, gone[at_old]));
                (taken_old, taken_new) = (at_old + 1, at_new + 1);
            }
            lines.extend(compare_long(&gone[taken_old..], &fresh[taken_new..], nested + 1));
        }
    }
    lines.extend(old[old.len() - end..].iter().map(|line| (Mark::Same, *line)));
    lines
}

/// What differs between two texts: the lines that are gone and the ones that are new, each in its place among the lines
/// that are the same, of which a few next to a change are kept, and the others are counted.
pub(super) fn diff_lines(old: &str, new: &str) -> Vec<Detail> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let start = old.iter().zip(&new).take_while(|(a, b)| same(a, b)).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (gone, fresh) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if gone.is_empty() && fresh.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<Row> = old[..start].iter().map(|line| Row::Line(Mark::Same, line)).collect();
    if gone.len().max(fresh.len()) <= MOST_COMPARED {
        rows.extend(compare(gone, fresh).into_iter().map(|(mark, line)| Row::Line(mark, line)));
    } else {
        rows.extend(compare_long(gone, fresh, 0).into_iter().map(|(mark, line)| Row::Line(mark, line)));
    }
    rows.extend(old[old.len() - end..].iter().map(|line| Row::Line(Mark::Same, line)));
    lines_around_changes(&rows).0
}

/// One row of a change that is read, in order: a line and what it is on the two sides, or the lines of the file that an exact patch has between two of its hunks and does not tell
/// (`patch::lines`), which are as many on both sides.
enum Row<'a> {
    Line(Mark, &'a str),
    Gap(usize),
}

/// The lines of a change as a card keeps them, from all of its rows: each change in its place among the lines that are the same, of which a few next to a change are kept, and the
/// others counted in a `Skip`. With it, how many rows came before the first line that is kept, which are all lines that are the same on both sides: a reader that knows what line
/// the rows begin at knows what line the card does.
fn lines_around_changes(rows: &[Row]) -> (Vec<Detail>, usize) {
    let is_change = |row: &Row| matches!(row, Row::Line(mark, _) if *mark != Mark::Same);
    let changed = |at: usize| rows.get(at).is_some_and(is_change);
    let first = rows.iter().position(is_change).unwrap_or(0);
    let last = rows.iter().rposition(is_change).unwrap_or(0);
    let mut lines = Vec::new();
    let (mut left_out, mut before) = (0usize, 0usize);
    for (at, row) in rows.iter().enumerate() {
        let (mark, line) = match row {
            Row::Line(mark, line) => (*mark, *line),
            // Lines that the patch has between two hunks are between two changes: they are counted with the ones that are left out.
            Row::Gap(count) => {
                left_out = left_out.saturating_add(*count);
                continue;
            }
        };
        let line = cut(line, MOST_LINE);
        let detail = match mark {
            Mark::Gone => Detail::Removed(line),
            Mark::New => Detail::Added(line),
            Mark::Same => {
                let near = (at.saturating_sub(CONTEXT)..=at + CONTEXT).any(changed);
                if !near {
                    // Between two changes it is counted; beyond the first and the last it is not shown at all.
                    if at > first && at < last {
                        left_out += 1;
                    } else if lines.is_empty() {
                        before += 1;
                    }
                    continue;
                }
                Detail::Same(line)
            }
        };
        if left_out > 0 {
            lines.push(Detail::Skip(left_out));
            left_out = 0;
        }
        lines.push(detail);
    }
    (lines, before)
}

/// Whether some of the lines are changes to a file.
fn changes(details: &[Detail]) -> bool {
    details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)))
}

/// Few enough lines to be read at a glance. A change to a file is let have more, as it is what is looked for, and is cut stretch by stretch, so
/// that a rewrite keeps the first lines of what it took away and of what it put in, and says what is left out of each (`change_cut`,
/// `Detail::Cut`); what was printed is cut in its middle, which is said (`Detail::Left`), and has its first lines and its last.
pub(super) fn cap(details: Vec<Detail>) -> Vec<Detail> {
    if !changes(&details) {
        return ends(details, HEAD, TAIL);
    }
    change_cut::cut_change(details)
}

/// What `cap` leaves out of the lines: only what was printed, and only when it is more than it keeps.
pub(super) fn is_cut(details: &[Detail]) -> bool {
    details.len() > HEAD + TAIL + 1 && !changes(details)
}

/// The first `head` lines and the last `tail` of them, with how many are between, when there are more. A line that is
/// left out alone is shown instead: it would take as much room to say that it is not there.
fn ends(mut lines: Vec<Detail>, head: usize, tail: usize) -> Vec<Detail> {
    if lines.len() <= head + tail + 1 {
        return lines;
    }
    let left = lines.len() - head - tail;
    let last = lines.split_off(lines.len() - tail);
    lines.truncate(head);
    lines.push(Detail::Left(left));
    lines.extend(last);
    lines
}

/// What a card can be opened to show of what was printed: far more than it shows, and still not all of what a build or a
/// test run can print. A line that is full of what a terminal is told with is long as JSON, so what is kept is made less
/// until an event of it is short enough for a window to take.
pub(super) fn whole_of(printed: &[Detail]) -> Vec<Detail> {
    let (mut head, mut tail) = (WHOLE_HEAD, WHOLE_TAIL);
    loop {
        let whole = ends(printed.to_vec(), head, tail);
        if (head, tail) == (HEAD, TAIL) || serde_json::to_string(&whole).is_ok_and(|json| json.len() <= MOST_WHOLE) {
            return whole;
        }
        head = (head / 2).max(HEAD);
        tail = (tail / 2).max(TAIL);
    }
}

/// What a terminal shows of the details of a step: what changed or was printed, and not what is around it, as many of
/// them as can be read at a glance; and how many there are beyond them.
pub(super) fn glance(details: &[Detail]) -> Vec<Detail> {
    let mut hidden = 0;
    let mut shown: Vec<Detail> = details
        .iter()
        .filter(|detail| match detail {
            Detail::More(count) => {
                hidden += count;
                false
            }
            Detail::Cut { added, removed, .. } => {
                hidden += added + removed;
                false
            }
            Detail::Same(_) | Detail::Skip(_) | Detail::At(_) | Detail::Exit(_) => false,
            _ => true,
        })
        .cloned()
        .collect();
    // What was printed is cut in its middle already, and the line that says so is not one of those that are counted.
    let most = MOST_DETAIL * 2 + shown.iter().filter(|detail| matches!(detail, Detail::Left(_))).count();
    hidden += shown.len().saturating_sub(most);
    shown.truncate(most);
    if hidden > 0 {
        shown.push(Detail::More(hidden));
    }
    // How a command ended is the last line, whatever of what it printed is not shown.
    shown.extend(details.iter().filter(|detail| matches!(detail, Detail::Exit(code) if *code != 0)).cloned());
    shown
}

pub(super) fn command_of(input: &Value) -> Option<String> {
    // Antigravity names the arguments of its tools with a capital (`CommandLine`, as `Path` and `Content`), and the other agents `command` or `cmd`.
    let command = input.get("command").or_else(|| input.get("cmd")).or_else(|| input.get("CommandLine"))?;
    match command {
        Value::String(text) => Some(text.clone()),
        Value::Array(words) => Some(
            words
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

impl Transcript {
    /// A transcript for a session that begins where this one stands: none of this one's talk, and the same words of the agent's card and the same folder.
    pub(super) fn begun_again(&self) -> Transcript {
        Transcript { kindless: self.kindless, quirks: self.quirks, folder: self.folder.clone(), ..Transcript::default() }
    }

    /// Parses a `usage_update`, `task_done`, or `omp` usage metadata payload into `chat::Event::Usage`.
    pub fn usage_of(update: &Value) -> Option<chat::Event> {
        super::wire::usage_of(update)
    }

    /// What a `session/update` is to show.
    pub fn update(&mut self, update: &Value) -> Vec<Draw> {
        if text(update, "sessionUpdate") == Some("user_message_chunk") {
            return self.user_chunk(update);
        }
        // What the user said is whole when something else is told.
        let mut draws = self.whole_asked();
        draws.extend(self.told(update));
        draws
    }

    /// A piece of what the user said, told again.
    fn user_chunk(&mut self, update: &Value) -> Vec<Draw> {
        let id = text(update, "messageId").map(str::to_string);
        // Another message than the one that was told: that one is whole.
        let mut draws = Vec::new();
        if self.asked.as_ref().is_some_and(|(was, ..)| id.is_some() && was.is_some() && *was != id) {
            draws = self.whole_asked();
        }
        let content = update.get("content");
        // A picture that was kept is a file of the message, as it was when it was sent, and not the address of a file among the words of it.
        let picture = content.is_some_and(|content| text(content, "type") == Some("image"));
        let room = self.asked.as_ref().map_or(0, |(_, _, files)| files.len()) < MOST_ASKED_PICTURES;
        if picture && room && let Some(file) = content.and_then(kept_picture).and_then(|path| path.to_str().map(str::to_string)) {
            let (_, said, files) = self.asked.get_or_insert((id, String::new(), Vec::new()));
            files.push(file);
            // Where an agent keeps the order of the blocks, the words that came before this one are where it stood among them.
            if self.keeps_order {
                self.asked_pictures.push((said.len(), files.len() - 1));
            }
            return draws;
        }
        let piece = if picture && !room { "[image]".to_string() } else { block_text(content) };
        if piece.is_empty() {
            return draws;
        }
        let words = matches!(content.and_then(|content| text(content, "type")), Some("text") | None);
        // The passages that this computer sent as the chips of the message come back as the block of words that the agent was given, and are the chips again, not words (`cited::sent`: only a block that
        // was written down as sent, from files that make it still). A chunk that is nothing but the block is the rest of the message that stands before it, as a picture is (the engine sends it right
        // after the person's words, in the same prompt), whether or not the chunks name their message; one that has words with it goes on as those words, and the files are put on the message below.
        let mut piece = piece;
        let mut chips = Vec::new();
        if words && let Some(back) = crate::cited::sent::restore(&piece, &crate::chat::context_dir()) {
            if back.words.trim().is_empty() {
                let (_, said, files) = self.asked.get_or_insert((id, String::new(), Vec::new()));
                add_files(files, back.files);
                if self.keeps_order {
                    self.asked_blocks.push((said.len(), self.asked_pictures.len()));
                }
                return draws;
            }
            piece = back.words;
            chips = back.files;
        }
        // The context that an agent writes at the head of its own sessions, where its card says so (`VendorAcpQuirks::is_replay_preamble`: Gemini CLI's), is no message of the person, and with no id on
        // its chunks it would be glued to the words of the first message that is. Seeing it says whose replay this is.
        if words && self.quirks.is_some_and(|card| card.is_replay_preamble(&piece)) {
            self.replay = true;
            return draws;
        }
        // What the same program writes for a part of a record that is no words, the answer of a tool (`is_replay_tool_answer`), is no message of the person either, and
        // the words before it are whole: they were typed, and the answer came after them.
        if words && self.quirks.is_some_and(|card| card.is_replay_tool_answer(&piece)) {
            draws.extend(self.whole_asked());
            return draws;
        }
        // A record of that program's replay is one chunk with no id, so a chunk with none that follows another is another message: two that the person typed one after the other
        // (a Stop before the answer, a second line while a tool ran) were joined into one.
        if words && id.is_none() && self.replay {
            draws.extend(self.whole_asked());
        }
        // A load tells a record at a time, and a record that names no message is a message of its own: two of them are two messages. What names its message joins the
        // one of that name, and the pieces of a turn of ours (the words that were sent come back in pieces, which the window holds against the whole) join as they did.
        if words && id.is_none() && !self.turned && self.asked.as_ref().is_some_and(|(was, said, _)| was.is_none() && !said.is_empty()) {
            draws.extend(self.whole_asked());
        }
        // The standing instructions that went before the person's words, as a block of their own (`system_paragraph::first_turn_note`), are no message of the person: the block that
        // begins a message and begins with the note is left out, and the words that follow it are the message. A later block that says the same words is part of what was said. An agent that tells the two
        // blocks of the first prompt as ONE chunk (pi's adapter, with no separator at all: b4360) is cut at the last line of the note, and what follows that line is the message.
        if words && super::system_paragraph::begins_with_the_note(&piece) && self.asked.as_ref().is_none_or(|(_, said, files)| said.is_empty() && files.is_empty()) {
            let after = super::system_paragraph::after_the_note(&piece).filter(|rest| !rest.trim().is_empty()).map(str::to_string);
            match after {
                Some(rest) => piece = rest,
                None => {
                    // The note stood alone with the block that went after it: what is left of the message is its chips.
                    if !chips.is_empty() {
                        add_files(&mut self.asked.get_or_insert((id, String::new(), Vec::new())).2, chips);
                    }
                    return draws;
                }
            }
        }
        let (_, said, files) = self.asked.get_or_insert((id, String::new(), Vec::new()));
        add_files(files, chips);
        // What is not words (a picture, a file) is on a line of its own.
        if !said.is_empty() && !words {
            said.push('\n');
        }
        // Only the start of it is ever shown (`MOST_ASKED` characters of at most four bytes): the rest is not kept.
        let mut upto = piece.len().min((MOST_ASKED * 4).saturating_sub(said.len()));
        while !piece.is_char_boundary(upto) {
            upto -= 1;
        }
        said.push_str(&piece[..upto]);
        // Where the person's own words end: a line that an adapter wrote for a file that came along is not among them (`inline_media::is_file_text`).
        if words && !piece.trim().is_empty() && !crate::inline_media::is_file_text(&piece) {
            self.asked_words_end = said.len();
        }
        draws
    }

    /// What the user said, as far as it was told, as one message.
    pub fn whole_asked(&mut self) -> Vec<Draw> {
        let (stood, words_end, blocks) = (std::mem::take(&mut self.asked_pictures), std::mem::take(&mut self.asked_words_end), std::mem::take(&mut self.asked_blocks));
        match self.asked.take() {
            Some((_, said, mut files)) if !said.trim().is_empty() || !files.is_empty() => {
                // A block that was told in pieces, so that no one chunk held all of it, is the chips again as well (`user_chunk`): the files that a chunk gave already are not given twice.
                let said = match crate::cited::sent::restore(&said, &crate::chat::context_dir()) {
                    Some(back) => {
                        add_files(&mut files, back.files);
                        back.words
                    }
                    None => said,
                };
                // An agent that takes the words whole was given the block of passages right after them and the pictures after that (`Engine::blocks_of`), so the chips came back before the pictures; the
                // labels of the words count the pictures first (`inline_media::said`). Where the words have labels that make sense for the files, the chips go behind the other files again, and each
                // label names the picture it did. Words with no labels leave the files as they came.
                if crate::inline_media::pieces(&said, files.len()).is_some() {
                    let context = crate::chat::context_dir();
                    files.sort_by_key(|file| crate::cited::is_file(file, &context));
                }
                // An agent that keeps the order of the blocks it saved told the pictures where they stood among the words (`Engine::blocks_of` cut the words at their labels), with no label of any: each
                // picture that the words or a block of passages after it place goes back to the paragraph it was in, and a picture whose place the record does not tell stays a file of the message.
                let said = crate::inline_media::put_back(&said, &stood, words_end, &blocks, files.len()).unwrap_or(said);
                // A new turn begins: drop ended tools from prior turns so a long session replay
                // does not hit the per-turn MOST_TOOLS cap across the whole conversation.
                self.tools.retain(|_, tool| !tool.ended);
                self.reused.retain(|_, (live, _)| self.tools.contains_key(live));
                self.recount();
                // A line of the session that nobody typed is no message of the person: the wake report of a helper, and the stop that Claude Code
                // wrote where the person stopped it (a message with a picture is a message, whatever its words say).
                if is_subagent_wake_prompt(&said) || (files.is_empty() && crate::sessions::is_stop_marker(&said)) {
                    Vec::new()
                } else {
                    vec![Draw::Asked(cut(&said, MOST_ASKED), files)]
                }
            }
            _ => Vec::new(),
        }
    }

    /// What the agent says next, set apart from what it said before where it is a picture or a block that stands alone (`stands_alone`), or follows one: the
    /// Thread draws a picture only where it stands in a paragraph of its own (`chat::picture_address`), and a picture that came after words was part of their line
    /// and drew nothing; a fence has to begin a line, and a line about a sound is not part of a sentence (5.3). The blank
    /// line goes in front of it and in front of the words that come after it, and only where there is something before them and no blank line already: a piece that
    /// begins a message is told as it was.
    fn separated(&mut self, piece: String, alone: bool) -> String {
        let is_apart = alone || crate::chat::picture_address(piece.trim()).is_some();
        let set_apart = (is_apart || self.apart_last) && !self.said.is_empty();
        self.apart_last = is_apart;
        if !set_apart {
            return piece;
        }
        // As many line breaks as are missing of the two that part paragraphs, counting those that end what was said and those that begin the piece.
        let before = self.said.chars().rev().take_while(|c| *c == '\n').count().min(2);
        let after = piece.chars().take_while(|c| *c == '\n').count().min(2);
        format!("{}{piece}", "\n".repeat(2usize.saturating_sub(before + after)))
    }

    /// What the agent said is kept to its end, and trimmed at twice that, so that a message that never ends costs little at each piece.
    fn trim_said(&mut self) {
        if self.said.len() > 2 * MOST_SAID {
            let mut from = self.said.len() - MOST_SAID;
            while !self.said.is_char_boundary(from) {
                from += 1;
            }
            self.said.drain(..from);
        }
    }

    /// A plan as a list of steps, told whole each time it changes: `plan` has always been this, and so has the `plan_update` of omp (`dialect::steps_of`),
    /// and the typed `plan_update` of the kind `items` is read by the same lines (`plan_document`, b747).
    fn steps_update(&mut self, update: &Value) -> Vec<Draw> {
        let steps: Vec<Step> = update
            .get("entries")
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .take(MOST_STEPS)
                    .map(|entry| Step {
                        what: cut(text(entry, "content").unwrap_or_default(), MOST_STEP),
                        status: match text(entry, "status") {
                            Some("completed") => StepStatus::Done,
                            Some("in_progress") => StepStatus::Doing,
                            _ => StepStatus::Pending,
                        },
                    })
                    .collect()
            })
            .or_else(|| dialect::steps_of(update))
            .unwrap_or_default();
        if steps == self.plan {
            return Vec::new();
        }
        self.plan = steps.clone();
        vec![Draw::Plan(steps)]
    }

    fn told(&mut self, update: &Value) -> Vec<Draw> {
        let kind = text(update, "sessionUpdate");
        // What is drawn after a plan that was sent as a document is no part of its row (`plan_document`).
        self.document.after(kind);
        match kind {
            Some("agent_message_chunk") => {
                let content = update.get("content");
                let piece = answer_words(content);
                if piece.is_empty() {
                    return Vec::new();
                }
                let id = text(update, "messageId").map(str::to_string);
                // The words that follow a plan that was sent as a document are a message of their own, whether or not the agent names the message.
                // The question is asked of every piece, so that the answer is given once and a message that goes on is not cut in two.
                let apart = self.document.begin_apart();
                let fresh = (id.is_some() && id != self.message) || apart;
                if id.is_some() {
                    self.message = id;
                }
                if fresh {
                    self.said.clear();
                    self.apart_last = false;
                }
                // A kind that is left out says so once in a message, and not once for each of its blocks.
                if left_out(content) && self.said.contains(&piece) {
                    return Vec::new();
                }
                let piece = self.separated(piece, stands_alone(content));
                self.said.push_str(&piece);
                self.trim_said();
                vec![Draw::Said { text: piece, fresh }]
            }
            Some("agent_thought_chunk" | "compaction_summary_chunk") => {
                let piece = block_text(update.get("content"));
                let piece = if piece.is_empty() {
                    text(update, "text").unwrap_or_default().to_string()
                } else {
                    piece
                };
                if piece.is_empty() { Vec::new() } else { vec![Draw::Thought(piece)] }
            }
            Some("tool_call") => self.tool_call(update),
            Some("tool_call_update") => self.tool_call(update),
            Some("plan") => self.steps_update(update),
            Some("plan_update") => self.plan_update(update),
            Some("todo_reminder" | "todo_state" | "todo_auto_clear") => {
                let Some(phases) = dialect::todo_phases_of(update, "") else {
                    return Vec::new();
                };
                let steps = crate::tsp::phases_to_plan(&phases);
                if steps == self.plan {
                    return Vec::new();
                }
                self.plan = steps.clone();
                vec![Draw::Plan(steps)]
            }
            Some("plan_removed") => {
                // The removal of a plan that was drawn as a document takes nothing out of the Thread and touches no steps (`plan_document`), and nor does
                // the removal of a helper's checklist, which the Thread never drew as its list (`is_helpers_plan`), or of a plan that the Thread has not (`is_unknown_plan`).
                if self.document_removed(text(update, "planId")) || is_helpers_plan(text(update, "planId")) || self.is_unknown_plan(text(update, "planId")) || self.plan.is_empty() {
                    return Vec::new();
                }
                self.plan.clear();
                self.list_id = None;
                vec![Draw::Plan(Vec::new())]
            }
            Some("subagent_progress") => {
                let fallback = self.last_subagent.clone();
                let Some((parent_id, agents)) = dialect::task_agents_of(update, fallback.as_deref()) else {
                    return Vec::new();
                };
                let mut draws = Vec::new();
                self.sync_subagents(&parent_id, &agents, &mut draws);
                draws
            }
            // A kind that no arm here draws, and that the engine counted by name when it came in if nothing in the program has a name for it (`engine/unheard.rs`).
            _ => Vec::new(),
        }
    }

    /// A call that is called something else from now on, by what the engine knows of it better than its agent's words (a read of the file that
    /// Cursio kept for the message is `Read the pasted text`, not a path of the temporary folder). A window is told once, as it is of a call that
    /// became better known, and the end of the call says the same; the agent's later words for the title are left as they are. Nothing for a call
    /// that is not known, or is called so already.
    pub(super) fn retitle(&mut self, id: &str, title: &str) -> Vec<Draw> {
        let Some(tool) = self.tools.get_mut(id) else {
            return Vec::new();
        };
        if tool.title == title && tool.retitled {
            return Vec::new();
        }
        tool.title = title.to_string();
        tool.retitled = true;
        if tool.ended {
            return Vec::new();
        }
        let facts = tool.facts();
        tool.told = Some(facts.clone());
        let (title, kind, parent, agent, args) = facts;
        vec![Draw::Info { id: id.to_string(), title, kind, parent, agent, args }]
    }

    /// A tool call, new or told of again: only what it says changes it.
    pub(super) fn tool_call(&mut self, update: &Value) -> Vec<Draw> {
        let Some(announced) = text(update, "toolCallId") else {
            return Vec::new();
        };
        // A call that begins again under the id of one that is there is a call of its own, kept under an id of its own (`call_key`).
        let key = self.call_key(announced, update);
        let id = key.as_str();
        // A bare word for a call that this turn never saw begin makes no call: it is the echo of a call of the turn before (an agent says again how it stands once the
        // person's next message has begun another turn), and a word with nothing in it of what the call is could only draw a card called "tool call" in a turn that did
        // not make the call. Nor does a word that has the call's words in it but says nothing that the call did not say in an earlier turn (`Said::covers`): the same title, input and
        // output again are the call told again, and a card for it in this turn would say that this turn made it. Nor does a late word that names nothing of a call that the person's Stop cut
        // (`Said::is_late_word_of_stopped`). A call that BEGINS is never taken for an echo: an agent may number its calls afresh in each turn and run the same command twice.
        if !self.tools.contains_key(id) && (is_bare_word(update) || self.earlier.get(id).is_some_and(|said| said.covers(update) || said.is_late_word_of_stopped(update))) {
            return Vec::new();
        }
        // A call (and the question that is asked about one: it comes this way too) is drawn after a plan that was sent as a document.
        self.document.close();
        let mut draws = Vec::new();
        let new = !self.tools.contains_key(id);
        if new && self.tools.len() >= MOST_TOOLS {
            self.left_out_tools += 1;
            if self.left_out_tools == 1 {
                draws.push(Draw::Said {
                    text: format!("\u{2026} tool calls beyond {MOST_TOOLS} in this turn are left out\n"),
                    fresh: true,
                });
            }
            return draws;
        }
        let kindless = self.kindless;
        let quirks = self.quirks;
        if new {
            self.began_calls += 1;
        }
        let tool = self.tools.entry(id.to_string()).or_default();
        if new {
            tool.began_at = self.began_calls;
        }
        // What the live tail of a command is read from, as it stood before this telling, and whether the telling says more of it than the call held:
        // an agent that says the whole of what a command printed in each of its updates says the same words again and again, and neither a copy of them
        // nor a reading of the whole of them is owed for a telling that changes none of it (b2714).
        let stood = (tool.kind.clone(), tool.status.clone(), tool.live, tool.streamed_output.len());
        let exit_before = tool.exit_code;
        let mut said_more = new;
        // The lines that the agent said in colour, as `wire::parse` found them: what the card of the call is drawn in when it ends.
        if let Some(table) = update.get(super::wire::INK) {
            tool.take_inks(table);
        }
        if let Some(title) = text(update, "title") {
            tool.said.title = hash_of_text(title);
        }
        if let Some(name) = text(update, "name") {
            tool.said.name = hash_of_text(name);
        }
        if let Some(title) = text(update, "title").or_else(|| text(update, "name"))
            && !tool.retitled
            && (new
                || dialect::is_bare_tool_title(&tool.title, tool.name.as_deref())
                || !dialect::is_bare_tool_title(title, tool.name.as_deref()))
            // The title that says the same words again with a word in front that names no kind is no better one (b782).
            && (new || !dialect::is_kindless_echo(&tool.title, title, kindless))
        {
            tool.title = title.to_string();
        }
        // A kind that the agent says again is no news: the call was read as the kind it said (`canonical_kind` below made it of the title and the input), and the title that the call has by now says no more
        // which kind it is, so taking the same word over again would take the call back to `other`, which is what an agent that names every call by its tool says of them all.
        if let Some(kind) = text(update, "kind")
            && tool.said.kind != hash_of_text(kind)
        {
            tool.kind = kind.to_string();
            tool.said.kind = hash_of_text(kind);
        }
        if let Some(status) = text(update, "status") {
            tool.status = status.to_string();
        }
        if let Some(content) = update.get("content").and_then(Value::as_array) {
            if tool.content != *content {
                tool.content = content.clone();
                tool.said.content = if content.is_empty() { 0 } else { update.get("content").map_or(0, hash_of_words) };
                said_more = true;
            }
            tool.live |= !new && !content.is_empty() && tool.has_begun();
        }
        if let Some(input) = update.get("rawInput").filter(|input| !input.is_null())
            && tool.input.as_ref() != Some(input)
        {
            tool.input = Some(input.clone());
            tool.said.input = hash_of_words(input);
            said_more = true;
        }
        if tool.input.as_ref().is_none_or(|v| v.as_object().is_some_and(|m| m.is_empty()))
            && let Some(echoed) = dialect::echoed_command_input_in_content(&tool.content, tool.input.as_ref())
        {
            tool.input = Some(echoed);
            said_more = true;
        }
        if let Some(output) = update.get("rawOutput").filter(|output| !output.is_null()) {
            if tool.output.as_ref() != Some(output) {
                tool.output = Some(output.clone());
                tool.said.output = hash_of_words(output);
                said_more = true;
            }
            tool.live |= !new;
        }
        // A review that the agent makes of one of its own calls (`VendorAcpQuirks::review_of`) has no row while its verdict is awaited and none when it approved: nothing of it is told below. One that comes to
        // any other verdict is told whole at the telling that says it (`began_late`), as a call that begins and ends, and its later tellings are a call's as any other.
        let review = quirks.map_or(crate::vendors::Review::NotOne, |card| {
            card.review_of(&crate::vendors::CallReview { id: announced, status: &tool.status, input: tool.input.as_ref(), output: tool.output.as_ref() })
        });
        let began_late = tool.quiet && !review.is_quiet();
        tool.quiet = review.is_quiet();
        if let Some(helper) = child::helper_began_by(update)
            && (self.helper_calls.len() < MOST_TOOLS || self.helper_calls.contains_key(helper))
        {
            self.helper_calls.insert(helper.to_string(), id.to_string());
        }
        if let Some(locs) = update.get("locations").and_then(Value::as_array).filter(|locs| !locs.is_empty()) {
            // Only the first places are copied and the rest are counted: a list is never copied whole (`MOST_PLACES`).
            tool.locations = Some(json!({"locations": locs.iter().take(MOST_PLACES).collect::<Vec<_>>()}));
            tool.places_left_out = locs.len().saturating_sub(MOST_PLACES);
            tool.said.places = update.get("locations").map_or(0, hash_of_words);
        }
        if let Some(meta) = update.get("_meta").and_then(Value::as_object) {
            if let Some(chunk) = ["terminal_output_delta", "terminal_output", "mcp_output_delta"]
                .iter()
                .find_map(|key| meta.get(*key))
                .and_then(|val| val.as_str().or_else(|| text(val, "data")).or_else(|| text(val, "output")))
                .filter(|chunk| !chunk.is_empty())
                && tool.streamed_output.len() < MOST_SAID
            {
                tool.streamed_output.push_str(chunk);
            }
            if let Some(exit) = meta
                .get("terminal_exit")
                .and_then(|val| val.get("exit_code").or_else(|| val.get("exitCode")))
                .and_then(dialect::whole)
            {
                tool.exit_code = Some(exit);
            }
        }
        if tool.title.is_empty() {
            tool.title = "tool call".to_string();
        }
        if tool.kind.is_empty() {
            tool.kind = "other".to_string();
        }
        // What is known of the child agents: which call this is a step of, and whether it starts one. Once known it stays (a later
        // update may leave it out), and what a child was sent to do is what its row is called where the agent only names the tool.
        if let Some(name) = child::name_of(update) {
            tool.name = Some(name);
        }
        if update.get("_meta").and_then(|meta| meta.get("claudeCode")).is_some_and(|code| text(code, "toolName").is_some()) {
            tool.claude_named = true;
        }
        if tool.kind == "other" || text(update, "kind").is_some() {
            tool.kind = dialect::canonical_kind(Some(&tool.kind), tool.name.as_deref(), &tool.title, tool.input.as_ref());
        }
        let span_in = tool.input.as_ref().or(tool.locations.as_ref());
        let span_out = tool.output.as_ref().or(tool.locations.as_ref());
        if new
            || text(update, "title").is_some()
            || dialect::file_span_of(span_in, span_out).is_some()
            || (dialect::is_bare_tool_title(&tool.title, tool.name.as_deref()) && (span_in.is_some() || span_out.is_some()))
        {
            tool.title = dialect::normalize_title(&tool.title, &tool.kind, tool.name.as_deref(), span_in, span_out);
        }
        // A call that the card of the agent words in a way of its own is said as the window reads it (`VendorAcpQuirks::reword_call`): the first words that the card gave stay, so that a later frame that
        // puts the agent's own title back, or says nothing of what the call is, leaves the row as it was said.
        let said = quirks.and_then(|card| {
            card.reword_call(&crate::vendors::CallWords {
                title: &tool.title,
                kind: &tool.kind,
                meta: update.get("_meta"),
                input: tool.input.as_ref(),
                places: tool.locations.as_ref(),
            })
        });
        if said.is_some() {
            tool.reworded = said;
        }
        if let Some(said) = &tool.reworded
            && tool.title != said.title
        {
            tool.title = said.title.clone();
        }
        // A call that saves the plan as a file, for an agent that has no plan update to say it in (`VendorAcpQuirks::plan_in_file`): it has no row of its own below, the plan is drawn in its place (`plan_written`).
        let plan_file = quirks.and_then(|card| {
            card.plan_in_file(
                &crate::vendors::CallWords { title: &tool.title, kind: &tool.kind, meta: update.get("_meta"), input: tool.input.as_ref(), places: tool.locations.as_ref() },
                tool.name.as_deref(),
            )
        });
        let plan_first = plan_file.is_some() && tool.plan_file.is_none();
        if plan_first {
            tool.plan_file = Some(if new { PlanFile::Hidden } else { PlanFile::Shown });
        }
        if let Some(parent) = child::parent_of(update) {
            tool.parent = Some(parent);
        }
        // The report of a helper of Claude Code is the message of its `SubagentHandback` call, a step of the helper: kept for the helper's card.
        if let Some(parent) = tool.parent.as_deref()
            && let Some(report) = child::handback_report(tool.name.as_deref(), &tool.title, tool.input.as_ref())
            && (self.handbacks.len() < MOST_TOOLS || self.handbacks.contains_key(parent))
        {
            self.handbacks.insert(parent.to_string(), report);
        }
        let task_agents = dialect::task_agents_of(update, Some(id));
        if let Some(agent) = child::agent_of(tool.name.as_deref(), &tool.title, tool.input.as_ref()) {
            if !agent.is_empty() || tool.agent.is_none() {
                tool.agent = Some(agent);
            }
        } else if tool.agent.is_none()
            && let Some((_, agents)) = &task_agents
        {
            tool.agent = Some(agents.first().map(|sub| sub.agent.clone()).unwrap_or_default());
        }
        if tool.agent.as_deref().is_none_or(str::is_empty)
            && let Some(sub_type) = update
                .get("_meta")
                .and_then(|meta| meta.get("claudeCode"))
                .and_then(|cc| cc.get("toolResponse"))
                .and_then(|resp| text(resp, "subagentType").or_else(|| text(resp, "subagent_type")))
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            tool.agent = Some(cut(sub_type, 40));
        }
        if tool.agent.is_some()
            && child::is_generic(&tool.title, tool.name.as_deref())
            && let Some(about) = child::about_of(tool.input.as_ref())
        {
            tool.title = about;
        }
        let is_root_subagent = tool.parent.is_none() && (tool.agent.is_some() || tool.kind == child::KIND);
        let facts = tool.facts();
        let upgraded_from_bare = tool
            .told
            .as_ref()
            .is_some_and(|prev| dialect::is_bare_tool_title(&prev.0, tool.name.as_deref()) && prev.0 != facts.0);
        if new || began_late {
            // What it is called on its first mention is what it is shown as (a review that was awaited is first mentioned when it is decided).
            tool.told = Some(facts.clone());
            let (title, kind, parent, agent, args) = facts;
            draws.push(Draw::Began { id: id.to_string(), title, kind, parent, agent, args });
        } else if !tool.ended
            && (facts.2.is_some() || facts.3.is_some() || facts.4.is_some() || upgraded_from_bare)
            && tool.told.as_ref() != Some(&facts)
        {
            // A call of a child agent, or that starts one, or of a tool of a server, or whose first mention had only a
            // bare placeholder title, is told again when it becomes better known: the window shows it as a tree, with
            // what it was given, or with its real command. Any other is not: what it was called on its first mention is what it is.
            tool.told = Some(facts.clone());
            let (title, kind, parent, agent, args) = facts;
            draws.push(Draw::Info { id: id.to_string(), title, kind, parent, agent, args });
        }
        // What a file that this call writes whole held before it, or that it makes (`Tool::look_before`).
        if let Some(path) = tool.look_before(&self.folder, self.turned) {
            draws.push(Draw::Made { id: id.to_string(), path });
        }
        // The same for the files that a patch in its input adds and deletes.
        for path in tool.look_before_patch(&self.folder, self.turned) {
            draws.push(Draw::Made { id: id.to_string(), path });
        }
        // The files that this call makes (b2595): told when their diffs are first told, which is before the agent writes them.
        if let Some(content) = update.get("content").and_then(Value::as_array) {
            for path in tool.made_in(content, &self.folder) {
                draws.push(Draw::Made { id: id.to_string(), path });
            }
        }
        // What a command that is at work has printed so far is told as its last lines, after the call that began it and before the one that ends it. A telling that
        // leaves what the tail is read from as it was has the tail that a window was told: it is not read again.
        if (said_more || stood != (tool.kind.clone(), tool.status.clone(), tool.live, tool.streamed_output.len()))
            && let Some(lines) = tool.tail_to_tell()
        {
            draws.push(Draw::Output { id: id.to_string(), lines });
        }
        // What a child was sent to do is told whole, for the card of its row: when the input is first known, and again when it changes (an
        // agent may say the input of a call a little after the call, and again with each update).
        if tool.agent.is_some()
            && (new || update.get("rawInput").is_some_and(|input| !input.is_null()))
            && let Some(words) = child::assignment_of(tool.input.as_ref())
            && tool.assigned.as_deref() != Some(words.as_str())
        {
            tool.assigned = Some(words.clone());
            draws.push(Draw::Assigned { id: id.to_string(), text: words });
        }
        // What a command is FOR, where the agent said it (a `description` beside the command), is told the same way and as the same event, in every state of the call: the row of
        // the command says it, and the live line says it while the command runs, in place of a command line that is long or says little. A call that is already over (a session
        // that is replayed has all of its calls so) is told it too, so that a Thread told again has the words of one that was at work.
        if tool.kind == "execute"
            && tool.agent.is_none()
            && (new || update.get("rawInput").is_some_and(|input| !input.is_null()))
            && let Some(words) = child::purpose_of(tool.input.as_ref())
            && tool.assigned.as_deref() != Some(words.as_str())
        {
            tool.assigned = Some(words.clone());
            draws.push(Draw::Assigned { id: id.to_string(), text: words });
        }
        let parent_ended = matches!(tool.status.as_str(), "completed" | "failed") && !tool.ended;
        let parent_ok = tool.status == "completed";
        // A command that the person stopped says `failed` once the Stop has ended its row (Codex: the code of the signal that ended it; Hermes: `[Command interrupted]`). The row stays stopped and takes those
        // words, told as the call's end is told, so that it says what a session that is loaded says of the same command.
        let after_stop = tool.stopped && !tool.stop_word_told && tool.kind == "execute" && tool.status == "failed";
        // A call that ended with nothing under it and says what it printed in a telling AFTER its end is told to end once more, with what it printed. A session that is told again says a command so: Codex's adapter
        // tells the call as completed and the command's output in the next update (`_meta.terminal_output_delta`, SEEN in `codex-2026-12-10-history-reopen`), and Droid tells the output of a command in the update
        // after the call (`droid-2026-12-10-history-reopen`). A helper's card and a call that the agent only closed keep what they had: only a call whose own end was told bare is told again, and only when it has words or a code of exit now (the roster's end of a job comes before the call's own word, which carries the code).
        let retell = !parent_ended
            && tool.ended_with.is_some()
            && !is_root_subagent
            && tool.agent.is_none()
            && ((said_more && !new) || tool.streamed_output.len() != stood.3 || tool.exit_code != exit_before);
        if parent_ended || after_stop || retell {
            if parent_ended {
                tool.ended = true;
                self.ended_calls += 1;
                tool.ended_at = self.ended_calls;
            } else if after_stop {
                tool.stop_word_told = true;
            }
            let mut shown = dialect::shown_of(tool.told_content(), tool.output.as_ref(), tool.input.as_ref(), &tool.status);
            // A call that failed made no change. The diff that the call was first told with is the change that was asked for, and an agent that says only `failed` in its last telling, with no
            // content, leaves it where it was: a card at the end of the turn that counted it would list a file that is as it was, and `Undo all` would be asked to put back what never came.
            if !parent_ok {
                shown.content.retain(|entry| text(entry, "type") != Some("diff"));
            }
            // A file that was written whole by an agent that tells no change of its own is told by the text that it was handed (`Tool::told_as_diff`), and over the one that was there as the lines that differ
            // (`Tool::look_before`).
            let mut left_out = 0;
            if parent_ok {
                left_out = tool.told_as_diff(&mut shown.content);
                tool.told_deleted(&mut shown.content);
            }
            tool.fill_before(&mut shown.content, &self.folder);
            // The end of a helper's card that Claude Code's adapter worded for the model is the helper's report, or nothing (`child::without_model_words`).
            if is_root_subagent {
                child::without_model_words(&mut shown.content, self.handbacks.remove(id));
            }
            // The same where the content has only the block that names the call's terminal: the words that the call streamed are what it printed (SEEN on `codex-acp` 2.13.0, told that the client takes them).
            let mut from_stream = false;
            if details_of(&shown.content, false).is_empty() && !tool.streamed_output.trim().is_empty() {
                from_stream = true;
                shown.content.push(json!({
                    "type": "content",
                    "content": {"type": "text", "text": tool.streamed_output.trim_matches(['\r', '\n'])}
                }));
            }
            // A call of a kind that nothing here has a word for, that printed no words, is shown by what it gave back, or where it gave back nothing by what it was asked, as its agent said
            // it and set out over lines: a row that has only its title says that something ran and not what it did (`dialect::is_unheard_kind`).
            if dialect::is_unheard_kind(&tool.kind)
                && details_of(&shown.content, false).is_empty()
                && let Some(said) = [tool.output.as_ref(), tool.input.as_ref()].into_iter().flatten().find_map(dialect::said_as_text)
            {
                shown.content.push(json!({"type": "content", "content": {"type": "text", "text": crate::graphemes::head(&said, 4000)}}));
                spread_json(&mut shown.content);
            }
            // The change that the agent asked to be let make in another call is the change that this call made (`VendorAcpQuirks::asked_change_is_made_by_another_call`): taken once, by the
            // file, and only for a call that was made: one that was refused changed nothing.
            if parent_ok
                && tool.kind == "edit"
                && !shown.content.iter().any(|entry| text(entry, "type") == Some("diff"))
                && let Some(changes) = tool.named_file().and_then(|file| Self::take_asked_change(&mut self.asked_changes, &self.folder, &file))
            {
                shown.content.extend(changes);
            }
            if shown.exit.is_none() {
                shown.exit = tool.exit_code;
            }
            // A change that was asked about was printed with the question, so the screen leaves it out here (`diff_shown`). The card of a window is
            // gone when the person answers, and the finished row is the one place where he can see what was changed and open it: when the edit was
            // made, the window has the change too (b729). One that was refused changed nothing, and its row says no more than the screen does.
            if child::is_mcp(&tool.title, tool.name.as_deref()) {
                spread_json(&mut shown.content);
            }
            // What a read gave back, where the card says that the agent numbers the lines of the file in a fence (`read_result_without_numbers`, b4737): the row keeps what was read and not a copy of the file.
            if tool.kind == "read"
                && let Some(card) = quirks
            {
                leave_out_numbers(&mut shown.content, card);
            }
            // What a command printed, where the card says that the agent writes marks of its own around it for its model, and the code that those marks say (`VendorAcpQuirks::command_result`): the row keeps what was
            // printed, and a command that failed says so, as one of an agent that tells its code in a field does.
            if tool.kind == "execute"
                && let Some(card) = quirks
                && let Some(code) = leave_out_command_marks(&mut shown.content, card)
            {
                shown.exit = shown.exit.or(Some(code));
            }
            let on_screen = details_of(&shown.content, tool.diff_shown);
            let in_window = (tool.diff_shown && parent_ok).then(|| details_of(&shown.content, false));
            // What a card leaves out of what was printed can be had by opening it. What one event cannot hold of it is filed, whole, and a window that has the file opens to more of it.
            let (whole, filed) = {
                let seen = in_window.as_deref().unwrap_or(&on_screen);
                let whole = is_cut(seen).then(|| whole_of(seen));
                let filed = whole
                    .as_deref()
                    .filter(|whole| whole.iter().any(|detail| matches!(detail, Detail::Left(_))))
                    .and_then(|_| crate::chat::filed_output::file_away(seen));
                (whole, filed)
            };
            // A task must distinguish a check that exited successfully from one that merely stopped reporting.
            // A known zero stays out of the printed lines and the card. Never manufacture one from completed.
            let passed = shown.exit == Some(0) && parent_ok && !tool.stopped && tool.kind == "execute"
                && crate::assistant_tasks::evidence::check_command(&tool.title, tool.args.as_deref()).is_some();
            let exit: Vec<Detail> = shown.exit.filter(|code| *code != 0 || passed).map(Detail::Exit).into_iter().collect();
            // A command that the agent called done and told no code of, whose last lines are the words of a shell that could not run it (`activity::says_it_failed`), did not go well: the call ends as failed, as one
            // that the agent said failed does. A code that the agent told wins over any word (a 0 is known here, though it is not drawn), and a call that is no command is not read.
            let ended_ok = parent_ok && !(tool.kind == "execute" && tool.agent.is_none() && shown.exit.is_none() && crate::activity::says_it_failed(&on_screen));
            let mut details = cap(in_window.clone().unwrap_or_else(|| on_screen.clone()));
            // The lines of a text that was too long to be told whole are said as left out, after the lines of it that are told (a change of that size is cut so).
            let cut = (left_out > 0).then_some(Detail::Cut { added: left_out, removed: 0, files: 0 });
            details.extend(cut.clone());
            details.extend(exit.iter().cloned());
            let printed = in_window.map(|_| {
                let mut lines = cap(on_screen);
                lines.extend(cut);
                lines.extend(exit);
                lines
            });
            // What it printed in colour, for the lines that the card shows or opens to (`Draw::Ink`): told after them.
            let inked = tool.inked_in(&details, whole.as_deref());
            // The end stays open to what comes after it while it has said nothing, or only what the call streamed.
            let told_before = tool.ended_with.take();
            tool.ended_with = (details.is_empty() || matches!(details.as_slice(), [Detail::Exit(0)]) || from_stream).then(|| details.clone());
            // An end that is told again and has nothing more to say than the one before is not told.
            if !(retell && told_before.as_ref() == Some(&details)) {
                draws.push(Draw::Ended { id: id.to_string(), title: tool.title.clone(), ok: ended_ok, details, printed });
                if let Some(lines) = whole {
                    draws.push(Draw::Output { id: id.to_string(), lines });
                    if let Some((name, lines)) = filed {
                        draws.push(Draw::Filed { id: id.to_string(), name, lines });
                    }
                }
                if !inked.is_empty() {
                    draws.push(Draw::Ink { id: id.to_string(), lines: inked });
                }
            }
        }
        if is_root_subagent {
            self.last_subagent = Some(id.to_string());
        }
        if let Some((parent_id, agents)) = task_agents {
            self.sync_subagents(&parent_id, &agents, &mut draws);
        }
        if parent_ended {
            let prefix = format!("{id}:");
            let open_children: Vec<String> = self
                .tools
                .iter()
                .filter(|(key, child)| key.starts_with(&prefix) && !child.ended)
                .map(|(key, _)| key.clone())
                .collect();
            for child_id in open_children {
                if let Some(child) = self.tools.get_mut(&child_id) {
                    child.ended = true;
                    child.status = if parent_ok { "completed" } else { "failed" }.to_string();
                    draws.push(Draw::Ended {
                        id: child_id,
                        title: child.title.clone(),
                        ok: parent_ok,
                        details: Vec::new(),
                        printed: None,
                    });
                }
            }
        }
        // The call by which the agent lets a helper go can be what ends that helper's card, for an agent that never ends the card itself (`VendorAcpQuirks::helper_over_by`).
        if parent_ended
            && parent_ok
            && let Some(card) = self.quirks
            && self.tools.get(id).is_some_and(|tool| card.helper_over_by(&tool.title, tool.input.as_ref()))
        {
            draws.extend(self.end_oldest_open_helper());
        }
        let call_title = self.tools.get(id).map(|tool| tool.title.clone()).unwrap_or_default();
        // The checklist that a helper keeps is the helper's: the plan of the Thread is not taken from a call that is a step of another.
        let of_helper = self.tools.get(id).is_some_and(|tool| tool.parent.is_some());
        if !of_helper && let Some(phases) = dialect::todo_phases_of(update, &call_title) {
            let steps = crate::tsp::phases_to_plan(&phases);
            if steps != self.plan {
                self.plan = steps.clone();
                draws.push(Draw::Plan(steps));
            }
        }
        // The file that holds the plan has no row, and what the Thread tells of it instead is the plan (`plan_document::plan_written`).
        if self.tools.get(id).is_some_and(|tool| tool.plan_file == Some(PlanFile::Hidden) || tool.quiet) {
            draws.retain(|draw| !plan_document::is_of_call(draw, id));
        }
        if plan_first && let Some(words) = plan_file {
            draws.extend(self.plan_written(id, words));
        }
        draws
    }

    /// The card of the oldest helper that a call of this turn began and that nothing ended, ended as done: a call that says its helper is over (`VendorAcpQuirks::helper_over_by`) does not say which helper it is, and the order
    /// in which the helpers began is what there is to go by. A step of a helper, the stages that Codex's older adapter tells of one (`child::stage_of`: they say their own ends) and a card made by a roster are none of these.
    /// Nothing where no such card is at work.
    fn end_oldest_open_helper(&mut self) -> Option<Draw> {
        let id = self
            .tools
            .iter()
            .filter(|(_, tool)| {
                !tool.ended && tool.began_at > 0 && tool.parent.is_none() && (tool.agent.is_some() || tool.kind == child::KIND) && child::stage_of(&tool.title).is_none()
            })
            .min_by_key(|(_, tool)| tool.began_at)
            .map(|(id, _)| id.clone())?;
        let tool = self.tools.get_mut(&id)?;
        tool.ended = true;
        tool.status = "completed".to_string();
        Some(Draw::Ended { id, title: tool.title.clone(), ok: true, details: Vec::new(), printed: None })
    }

    /// The call `id` ended by a word that is not its own, as `ok`: a job of the roster that names it is over (`VendorAcpQuirks::task_end_ends_its_call`). It ends as the agent's own bare word `completed` or `failed`
    /// would end it, with what the call printed. Nothing where no call of this turn bears the id, or one that has ended already (its own end said how it went).
    pub(super) fn end_call(&mut self, id: &str, ok: bool) -> Vec<Draw> {
        if self.tools.get(&self.live_id(id)).is_none_or(|tool| tool.ended) {
            return Vec::new();
        }
        self.tool_call(&json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": if ok { "completed" } else { "failed" }}))
    }

    pub(super) fn tool_title(&self, id: &str) -> Option<&str> {
        self.tools.get(&self.live_id(id)).map(|tool| tool.title.as_str())
    }

    /// The steps of the helper whose card is the call `call`, that no frame of their own ended, end with the helper: `ok` is how the helper went. Devin's helper makes its calls and never says that
    /// one is over (SEEN on 3000.14.30821, `traces/devin/devin_helper.jsonl`: its read has a beginning and nothing after it, and the helper's own end comes frames later), so the row of such a step
    /// went on working to the end of the turn and was then settled as stopped. A step that ended already is left as it ended.
    pub(super) fn end_steps_of(&mut self, call: &str, ok: bool) -> Vec<Draw> {
        let mut open: Vec<String> = self.tools.iter().filter(|(_, step)| step.parent.as_deref() == Some(call) && !step.ended).map(|(id, _)| id.clone()).collect();
        open.sort();
        let mut draws = Vec::new();
        for id in open {
            if let Some(step) = self.tools.get_mut(&id) {
                step.ended = true;
                step.status = if ok { "completed" } else { "failed" }.to_string();
                draws.push(Draw::Ended { id, title: step.title.clone(), ok, details: Vec::new(), printed: None });
            }
        }
        draws
    }

    /// The call `id` as a card may read it after a telling of it (`StoppedCall`), with its kind: everything the agent has said of it so far, put together. For the card that is asked whether the telling says that a
    /// command went to the background (`VendorAcpQuirks::background_command`).
    pub(super) fn call_words(&self, id: &str) -> Option<(&str, crate::vendors::StoppedCall<'_>)> {
        let tool = self.tools.get(&self.live_id(id))?;
        Some((tool.kind.as_str(), crate::vendors::StoppedCall { title: &tool.title, input: tool.input.as_ref(), results: tool.result_texts() }))
    }

    /// The words that the LAST call of this transcript to write the file `path` left in it, as the call told them (the added text of its diff, whole): the calls that wrote it are the ones that ended in their own telling, and
    /// the last is the one that ended last. None where no such call wrote that file (the disk is never asked: a file that this session did not write has no words here), and for a call that is not an edit.
    pub(super) fn last_written_to(&self, path: &str) -> Option<String> {
        self.tools
            .values()
            .filter(|tool| tool.ended_at > 0 && tool.kind == "edit")
            .filter_map(|tool| {
                let shown = dialect::shown_of(&tool.content, tool.output.as_ref(), tool.input.as_ref(), &tool.status);
                let words = shown.content.iter().find(|block| text(block, "type") == Some("diff") && text(block, "path") == Some(path)).and_then(|block| text(block, "newText"))?;
                Some((tool.ended_at, words.to_string()))
            })
            .max_by_key(|(at, _)| *at)
            .map(|(_, words)| words)
    }

    /// The id under which the call that the agent means by `id` is kept: `id` itself, or `id#2`, `id#3` where the agent began another call under it. A call that is
    /// told of with the id that the agent gave it, after another began under the same one, is the one that is at work now.
    pub(super) fn live_id(&self, id: &str) -> String {
        self.reused.get(id).map_or_else(|| id.to_string(), |(live, _)| live.clone())
    }

    /// The key of the call that `update` is about, and a new one where it says that a call began again under an id that one has: the first call stays as it was, left
    /// to end by the end of the turn if it has not ended (the agent no longer says anything of it by this id), and the row of the second is a row of its own.
    fn call_key(&mut self, announced: &str, update: &Value) -> String {
        let live = self.live_id(announced);
        let Some(tool) = self.tools.get(&live) else {
            return live;
        };
        if !begins_again(tool, update) {
            return live;
        }
        let count = self.reused.get(announced).map_or(1, |(_, count)| *count) + 1;
        let key = format!("{announced}#{count}");
        self.reused.insert(announced.to_string(), (key.clone(), count));
        key
    }

    fn sync_subagents(&mut self, parent_id: &str, agents: &[plan::Subagent], draws: &mut Vec<Draw>) {
        if let Some(parent_tool) = self.tools.get_mut(parent_id)
            && parent_tool.agent.is_none()
        {
            parent_tool.agent = Some(agents.first().map(|sub| sub.agent.clone()).unwrap_or_default());
            let facts = parent_tool.facts();
            if !parent_tool.ended && parent_tool.told.as_ref() != Some(&facts) {
                parent_tool.told = Some(facts.clone());
                let (title, kind, parent, agent, args) = facts;
                draws.push(Draw::Info { id: parent_id.to_string(), title, kind, parent, agent, args });
            }
        }
        let parent_title = self.tools.get(parent_id).map(|tool| tool.title.clone()).unwrap_or_default();
        for sub in agents {
            let child_id = format!("{parent_id}:{}", sub.id);
            if !self.tools.contains_key(&child_id) && self.tools.len() >= MOST_TOOLS {
                continue;
            }
            let child = self.tools.entry(child_id.clone()).or_default();
            child.parent = Some(parent_id.to_string());
            child.kind = child::KIND.to_string();
            if !sub.agent.is_empty() {
                child.agent = Some(sub.agent.clone());
            } else if child.agent.is_none() {
                child.agent = Some(String::new());
            }
            // A telling with no words of the work (the end of Grok Build's helper call has none) leaves the title that the row had; a row that had none is called what the call that began it is called.
            let desc = if !sub.description.is_empty() {
                sub.description.as_str()
            } else if !sub.task.is_empty() {
                sub.task.as_str()
            } else if !child.title.is_empty() {
                child.title.as_str()
            } else if !parent_title.is_empty() {
                parent_title.as_str()
            } else {
                sub.id.as_str()
            };
            if !desc.is_empty() {
                child.title = desc.to_string();
            }
            child.args = dialect::subagent_args_of(sub);
            let facts = child.facts();
            if child.told.as_ref() != Some(&facts) {
                child.told = Some(facts.clone());
                let (title, kind, parent, agent, args) = facts;
                draws.push(Draw::Info { id: child_id.clone(), title, kind, parent, agent, args });
            }
            if sub.status.is_over() && !child.ended {
                child.ended = true;
                child.status = match sub.status {
                    plan::AgentStatus::Completed => "completed",
                    plan::AgentStatus::Failed => "failed",
                    plan::AgentStatus::Aborted => "aborted",
                    _ => "completed",
                }
                .to_string();
                draws.push(Draw::Ended {
                    id: child_id,
                    title: child.title.clone(),
                    ok: sub.status == plan::AgentStatus::Completed,
                    details: Vec::new(),
                    printed: None,
                });
            }
        }
    }

    /// What an agent said since it last did something: what it would say
    /// of how it went.
    pub fn answer(&self) -> &str {
        &self.said
    }

    /// What changes a call makes were shown, and are not to be again.
    pub(super) fn shown_diff_of(&mut self, call: &str) {
        if let Some(tool) = self.tools.get_mut(call) {
            tool.diff_shown = tool.content.iter().any(|entry| text(entry, "type") == Some("diff"));
        }
    }

    /// A step was taken: what was said before it is not the answer.
    pub(super) fn stepped(&mut self) {
        self.said.clear();
        self.document.close();
    }

    /// Gives back what the agent said last (`answer`, read before) where rows that the engine told in its own time took it away (`stepped`) and the agent said nothing since: those rows are no step of the
    /// agent's. Words that the agent said after them stay as they are.
    pub(super) fn keep_answer(&mut self, said: String) {
        if self.said.is_empty() {
            self.said = said;
        }
    }

    /// The change that an agent asked to be let make, kept for the call that makes it (`VendorAcpQuirks::asked_change_is_made_by_another_call`): the changes that the call `id` holds, by the
    /// file each is of. Nothing is kept for an agent whose card does not say it.
    pub(super) fn keep_asked_change(&mut self, id: &str) {
        if !self.quirks.is_some_and(|card| card.asked_change_is_made_by_another_call()) {
            return;
        }
        let live = self.live_id(id);
        let Some(tool) = self.tools.get(&live) else {
            return;
        };
        if tool.kind != "edit" {
            return;
        }
        let mut held: HashMap<String, Vec<Value>> = HashMap::new();
        for entry in tool.content.iter().filter(|entry| text(entry, "type") == Some("diff")) {
            if let Some(file) = text(entry, "path") {
                held.entry(file.to_string()).or_default().push(entry.clone());
            }
        }
        for (file, changes) in held {
            if self.asked_changes.len() < MOST_TOOLS || self.asked_changes.contains_key(&file) {
                self.asked_changes.insert(file, changes);
            }
        }
    }

    /// What the call `id` has said in `content`, as the hash of its words (0 where it has said none) and the key that it is kept under: read before a request for leave is told as the call (`set_aside_asked_words`).
    /// None for a call that nothing has said yet.
    pub(super) fn content_said(&self, id: &str) -> Option<(String, u64)> {
        let key = self.live_id(id);
        self.tools.get(&key).map(|tool| (key, tool.said.content))
    }

    /// A request for leave that was told as the call `id` (`Ask::of`) has said words that the call had not said before: the reason that the agent asks for, which Cursor Agent puts in the `content` of the
    /// request (`Not in allowlist: sleep`) and ends the call with a `rawOutput` that holds what the command printed. They are for the card that asks and no print of the call, and a row that took them for
    /// its output would show the reason where the command's own lines are (`Tool::told_content`). `before` is what `content_said` gave before the request was told. Only a request that came to a call that had
    /// begun and that adds words and nothing else (a diff is the change that the call goes on to make, and stays) is set aside; a call that the request itself began is left as it was.
    pub(super) fn set_aside_asked_words(&mut self, id: &str, before: (String, u64)) {
        let key = self.live_id(id);
        if key != before.0 {
            return;
        }
        let Some(tool) = self.tools.get_mut(&key) else { return };
        let only_words = !tool.content.is_empty() && tool.content.iter().all(|block| text(block, "type") == Some("content"));
        if tool.said.content != before.1 && only_words {
            tool.asked_words = Some(tool.content.clone());
        }
    }

    /// The change that was asked about, for the call that makes it, taken once. The call and the question may name the file in two ways (SEEN on Hermes Agent 1.0.0: the write is `write_file: big.txt`, with the file
    /// in its `locations` as `big.txt`, and the question it asked is about `/tmp/work/big.txt`), so a name is the same file as another when both stand at one place under the folder of the Thread.
    fn take_asked_change(asked: &mut HashMap<String, Vec<Value>>, folder: &std::path::Path, file: &str) -> Option<Vec<Value>> {
        let place = folder.join(file);
        let key = asked.keys().find(|key| folder.join(key.as_str()) == place)?.clone();
        asked.remove(&key)
    }

    /// A turn begins: what an agent numbers its tools by is its own, and may begin again with
    /// this one; the tools of the last are not the tools of this, and are not to be kept for ever.
    pub(super) fn began_turn(&mut self) {
        self.turned = true;
        self.stepped();
        self.document = plan_document::Held::default();
        // What the calls of the turn that ends said of themselves is kept for the next (`Said::covers`), and what is older than the newest `MOST_EARLIER` is let go together.
        if self.earlier.len() + self.tools.len() > MOST_EARLIER {
            self.earlier.clear();
        }
        let said = self.tools.iter().filter(|(_, tool)| tool.said != Said::default()).take(MOST_EARLIER).map(|(id, tool)| (id.clone(), Said { stopped: tool.stopped, ..tool.said }));
        self.earlier.extend(said);
        self.tools.clear();
        self.reused.clear();
        self.handbacks.clear();
        self.asked_changes.clear();
        self.recount();
        self.last_subagent = None;
    }

    /// What was counted of the last turn (what it left out, how many notes it told) is not what is counted of this one.
    fn recount(&mut self) {
        self.left_out_tools = 0;
        self.left_out_frames = 0;
        self.notes = 0;
        self.bad_notes = 0;
        self.left_out_notes = 0;
    }

    /// What a note of the agent's own comes to in this turn: a row up to `MOST_NOTES` of its kind (the quiet and the red are counted apart), then
    /// the one line that says the rest are left out, then nothing. The line is said once for the turn whichever kind passed its bound.
    pub(super) fn count_note(&mut self, bad: bool) -> Counted {
        let told = if bad { &mut self.bad_notes } else { &mut self.notes };
        if *told < MOST_NOTES {
            *told += 1;
            return Counted::Row;
        }
        self.left_out_notes += 1;
        if self.left_out_notes == 1 { Counted::LeftOutLine } else { Counted::Nothing }
    }

    /// What OpenCode 2 leaves out of an update, put back from what this transcript knows: the step of a helper says the helper only in its `_meta` or its id, so it is told as a step of the call
    /// that began that helper; and the last update of that call says the helper's session and none of the input that its first updates said, which is what names the helper's agent and what it
    /// was sent to do, so the input is put back. None where nothing is missing (every other agent's update, and a step of a helper that no call here began).
    pub(super) fn filled_in(&self, update: &Value) -> Option<Value> {
        let kind = text(update, "sessionUpdate")?;
        if !matches!(kind, "tool_call" | "tool_call_update") {
            return None;
        }
        let mut filled: Option<serde_json::Map<String, Value>> = None;
        if child::parent_of(update).is_none()
            && let Some(call) = child::helper_session_of(update).and_then(|session| self.helper_calls.get(session))
        {
            filled.get_or_insert_with(|| update.as_object().cloned().unwrap_or_default()).insert("parentToolCallId".to_string(), json!(call));
        }
        if kind == "tool_call_update"
            && update.get("rawInput").is_none_or(Value::is_null)
            && child::helper_began_by(update).is_some()
            && let Some(input) = text(update, "toolCallId").and_then(|id| self.tools.get(&self.live_id(id))).and_then(|tool| tool.input.as_ref())
        {
            filled.get_or_insert_with(|| update.as_object().cloned().unwrap_or_default()).insert("rawInput".to_string(), input.clone());
        }
        filled.map(Value::Object)
    }

    /// The call that is the card of helper `helper`, where one was named to it: OpenCode 2's call says it in its last update, and Cursor Agent's helper is given the call that its brief names
    /// (`name_helper_call`).
    pub(super) fn helper_call(&self, helper: &str) -> Option<&str> {
        self.helper_calls.get(helper).map(String::as_str)
    }

    /// Names the card of helper `helper` where the helper's own session says which call began it (Cursor Agent: the `taskCallId` in the `_meta` of the brief that the session opens with, the same as the id
    /// of the call that waits for it): that call, if it is one of this turn's. The helper's words and steps go to that card from then on; the end of the call names the helper too, and the roster's row follows
    /// that. A call that is not known leaves the helper without a card, which leaves its words out as they were. A helper that has a card keeps it.
    pub(super) fn name_helper_call(&mut self, helper: &str, call: &str) {
        if self.helper_calls.contains_key(helper) || self.helper_calls.len() >= MOST_TOOLS || !self.tools.contains_key(call) {
            return;
        }
        self.helper_calls.insert(helper.to_string(), call.to_string());
    }

    /// Whether a call of this turn has begun and has not ended: a turn of the agent's own, of which no frame says the end, is not over while one is open (`engine::own_turn`).
    pub(super) fn calls_open(&self) -> bool {
        self.tools.values().any(|tool| !tool.ended)
    }

    /// Whether a shell command is running now: a call of the kind that runs one, told as begun (`in_progress`) and not ended. One that
    /// waits to be allowed (`pending`) has not run, and a Stop that gives its question up ends it for good.
    pub(super) fn command_runs(&self) -> bool {
        self.tools.values().any(|tool| !tool.ended && tool.kind == "execute" && tool.status == "in_progress")
    }

    /// What the shell commands of this turn gave back, as the agent told it: the words of `rawOutput` and the text of `content` of each call of
    /// the kind that runs one, in no order (the calls of the turns before were let go as this one began: `began_turn`). For a card that knows the
    /// words of its agent for a command that a Stop leaves running (`stop_leaves_commands_note`) and looks for them there; the calls of other
    /// kinds are not read, so that a file that holds the words is never taken for the agent's saying them.
    pub(super) fn command_results(&self) -> Vec<&str> {
        self.tools.values().filter(|tool| tool.kind == "execute").flat_map(Tool::result_texts).collect()
    }

    /// Every call of this turn as a card may read it for a Stop (`StoppedCall`, `VendorAcpQuirks::stop_left_jobs`): its title, its input and the words it gave
    /// back, read as `command_results` reads them but for calls of every kind, because a card that looks for a job that went on after its call ended must read the
    /// calls that are not commands too. The calls are in no order (`tools` keeps none). The calls of the turns before were let go as this one began
    /// (`began_turn`), so a job that an earlier turn started is not among them: its id is in `jobs`, which the card is given with these (`keep_jobs`).
    pub(super) fn stopped_calls(&self) -> Vec<crate::vendors::StoppedCall<'_>> {
        self.tools.values().map(|tool| crate::vendors::StoppedCall { title: &tool.title, input: tool.input.as_ref(), results: tool.result_texts() }).collect()
    }

    /// What goes on from this turn into the next: the jobs that the card says were begun and are not shown over by the calls of this turn or before it
    /// (`VendorAcpQuirks::jobs_kept`), the newest `MOST_JOBS`. Asked as the next turn begins, before `began_turn` lets the calls of the one that ended go.
    pub(super) fn keep_jobs(&mut self, card: &dyn crate::vendors::VendorAcpQuirks) {
        let mut kept = card.jobs_kept(&self.stopped_calls(), &self.jobs);
        self.jobs = kept.split_off(kept.len().saturating_sub(MOST_JOBS));
    }

    /// Whether the person's Stop ended the call `id` (`cancel_all_but`): the words that the agent says of it afterwards are the words of a call that was stopped.
    pub(super) fn was_stopped(&self, id: &str) -> bool {
        self.tools.get(id).is_some_and(|tool| tool.stopped)
    }

    /// Every call that is not ended is, now: a turn was cancelled. Which they
    /// were is given back, as `Draw::Ended` would have said it. The calls in `keep` and the steps under them stay at work: they are the calls that began helpers that a Stop did not end
    /// (`VendorAcpQuirks::stop_leaves_helpers`).
    pub(super) fn cancel_all_but(&mut self, keep: &[String]) -> Vec<Draw> {
        let mut ended = Vec::new();
        for (id, tool) in self.tools.iter_mut() {
            if !tool.ended && !keep.contains(id) && !tool.parent.as_ref().is_some_and(|call| keep.contains(call)) {
                tool.status = "cancelled".to_string();
                tool.ended = true;
                tool.stopped = true;
                // A review that has no row (`Tool::quiet`) was never told of, so no end is told of it.
                if !tool.quiet {
                    ended.push(Draw::Ended { id: id.clone(), title: tool.title.clone(), ok: false, details: Vec::new(), printed: None });
                }
            }
        }
        ended
    }
}

/// Whether `update` is a bare word for a call: an update of a call (not its beginning, and not the call that a question names, which says no `sessionUpdate`) that
/// names the call and how it stands and has nothing else in it, no title, kind, input, output, content, place or note of its own. The adapter's note that a call went to the
/// background (`is_task_note`) says how the call stands and nothing of what it is, so it is no note of the call's own.
fn is_bare_word(update: &Value) -> bool {
    text(update, "sessionUpdate") == Some("tool_call_update")
        && update.as_object().is_some_and(|fields| {
            fields.iter().all(|(key, value)| matches!(key.as_str(), "sessionUpdate" | "toolCallId" | "status") || is_empty_word(value) || (key == "_meta" && is_task_note(value)))
        })
}

/// Whether a `_meta` holds nothing but the note of the async tasks that the adapters of Codex and Claude Code write (`jetbrains.air.asyncTasks`, the extension that a card names in
/// `VendorSpec::air`). Codex says `backgrounded` so of a shell that its helper put in the background, in a word for a call of the helper's own session that this Thread never saw
/// begin: the job itself is told by the roster (`async_task_spawned`), and a card of the call would only be called "tool call".
fn is_task_note(meta: &Value) -> bool {
    /// What an object says under `key`, where `key` is all that it says.
    fn only<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
        value.as_object().filter(|fields| fields.len() == 1).and_then(|fields| fields.get(key))
    }
    only(meta, "jetbrains").and_then(|vendor| only(vendor, "air")).is_some_and(|air| only(air, "asyncTasks").is_some())
}

/// Whether a field of an update says nothing: it is null, or an empty text, list or object.
fn is_empty_word(value: &Value) -> bool {
    value.is_null() || value.as_str().is_some_and(str::is_empty) || value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(serde_json::Map::is_empty)
}

/// What a call said of itself, word for word, as a hash of each thing that an update of a call says (0 where it did not say it): the words of a call are let go with its turn, and this is what
/// they are known again by when an agent says them once another turn has begun (`Said::covers`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Said {
    title: u64,
    name: u64,
    kind: u64,
    input: u64,
    output: u64,
    content: u64,
    places: u64,
    /// Whether the person's Stop ended the call. Set when the call goes into `Transcript::earlier` with its turn, never on the call's own record.
    stopped: bool,
}

impl Said {
    /// Whether `update` is a late word of a call that the person's Stop cut in a turn before: an update of the call that says nothing of what the call is (no title, name, kind, input or place). What a
    /// command says as it dies can come after the Stop, and by then the person's next message may have begun another turn, which did not make the call: a card for the word would be called "tool call"
    /// in the middle of that turn. A word that names the call still makes it, as does the beginning of a call under the same id.
    fn is_late_word_of_stopped(&self, update: &Value) -> bool {
        self.stopped
            && text(update, "sessionUpdate") == Some("tool_call_update")
            && ["title", "name", "kind", "rawInput", "locations"].iter().all(|key| update.get(*key).is_none_or(is_empty_word))
    }

    /// Whether `update` is a word of a call with words in it and each of them is, word for word, what the call said of itself: it says again how the call stands and nothing that is new.
    /// A word that is not an update of a call, one that has a field that the call did not say (a note of its own, a field that is not known here), and one that says another title, input,
    /// output or content than the call had, is not that; and nor is one with no words in it at all, which is `is_bare_word`'s to know.
    fn covers(&self, update: &Value) -> bool {
        if text(update, "sessionUpdate") != Some("tool_call_update") {
            return false;
        }
        let Some(fields) = update.as_object() else {
            return false;
        };
        let mut words = false;
        for (key, value) in fields {
            if matches!(key.as_str(), "sessionUpdate" | "toolCallId" | "status") || key == super::wire::INK || is_empty_word(value) {
                continue;
            }
            let (told, said) = match (key.as_str(), value.as_str()) {
                ("title", Some(title)) => (hash_of_text(title), self.title),
                ("name", Some(name)) => (hash_of_text(name), self.name),
                ("kind", Some(kind)) => (hash_of_text(kind), self.kind),
                ("rawInput", _) => (hash_of_words(value), self.input),
                ("rawOutput", _) => (hash_of_words(value), self.output),
                ("content", _) => (hash_of_words(value), self.content),
                ("locations", _) => (hash_of_words(value), self.places),
                _ => return false,
            };
            if told != said {
                return false;
            }
            words = true;
        }
        words
    }
}

/// A hash of a text that is the same in every run and is never 0 (0 is a call that did not say the thing).
fn hash_of_text(text: &str) -> u64 {
    use std::hash::Hasher as _;
    let mut state = std::collections::hash_map::DefaultHasher::new();
    state.write(text.as_bytes());
    state.finish() | 1
}

/// A hash of a field of an update, from its JSON as it is written out: nothing of it is copied, whatever its size.
fn hash_of_words(value: &Value) -> u64 {
    use std::hash::Hasher as _;
    struct Feed(std::collections::hash_map::DefaultHasher);
    impl std::io::Write for Feed {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.write(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut feed = Feed(std::collections::hash_map::DefaultHasher::new());
    // Writing into a hasher cannot fail, and a value that cannot be written out is hashed by what was written before it failed.
    let _ = serde_json::to_writer(&mut feed, value);
    feed.0.finish() | 1
}

/// Whether `update` says that a call began again under the id of `tool`: it is told as the beginning of a call (`tool_call`; the updates of a call and the question
/// that is asked about it say the same of the call at work), and it says another tool or an input that the first does not lead to. The same call told again is
/// not another (the same words twice, the end told as a call, a title that was a bare word and an input that comes after it, an input that comes in pieces, each
/// the beginning of the next): only what disagrees with the call that is there makes one.
fn begins_again(tool: &Tool, update: &Value) -> bool {
    if text(update, "sessionUpdate") != Some("tool_call") {
        return false;
    }
    if let (Some(then), Some(now)) = (tool.name.as_deref(), child::name_of(update))
        && !then.eq_ignore_ascii_case(&now)
    {
        return true;
    }
    match (tool.input.as_ref(), update.get("rawInput")) {
        (Some(then), Some(now)) => !now.is_null() && !input_follows(then, now),
        _ => false,
    }
}

/// Whether `now` is the input of the call that `then` is the input of: each text of it is the beginning of the other (an input is told in pieces, and corrected
/// at its end), and what one says and the other does not is said later.
fn input_follows(then: &Value, now: &Value) -> bool {
    match (then, now) {
        (Value::String(a), Value::String(b)) => a.starts_with(b.as_str()) || b.starts_with(a.as_str()),
        (Value::Array(a), Value::Array(b)) => a.iter().zip(b).all(|(a, b)| input_follows(a, b)),
        (Value::Object(a), Value::Object(b)) => a.iter().all(|(key, a)| b.get(key).is_none_or(|b| input_follows(a, b))),
        (Value::Null, _) | (_, Value::Null) => true,
        (a, b) if std::mem::discriminant(a) != std::mem::discriminant(b) => true,
        (a, b) => a == b,
    }
}

/// How a report of a helper to its Manager ends when it is not a `(read ... cursio read N)` pointer, in the words of EVERY build that wrote one: a
/// session that was saved by an older build is replayed by a newer one, so a closing is never taken out of this list, only added (the first is
/// the one that every build before the wait was told by its kind ended a wait report in). The new ones are what `server::wait_kind::wait_clause`
/// and `server::ends::ending_words` end in; a test of the server pins that every clause it writes is known here.
const WAKE_CLOSINGS: [&str; 7] = [
    // A wait, before it was told by its kind: one closing for every wait.
    "Do not answer it yourself; tell the user.",
    // A question, a permission, a sign-in, and a wait of a kind that is not known.
    "If you cannot answer it, tell the user.",
    "Never allow it yourself.",
    "Tell the user; you cannot sign in for them.",
    "if you cannot tell which it is, tell the user.",
    // A helper that was closed, and one that was lost.
    "It is gone: nothing more will come from it.",
    "It is gone: the user can bring it back from the Board.",
];

/// The two pointers a report ends in: `(read all of it: cursio read N)` for what a helper said, and `(read what it printed: cursio read N)` for a
/// helper that ended without a word.
const WAKE_POINTERS: [&str; 2] = ["(read all of it: cursio read ", "(read what it printed: cursio read "];

/// Whether `text` has the shape of a `[cursio]` child wake report (`format_single_child_report`
/// or `format_merged_child_reports`), so replaying a saved session does not draw a duplicate user bubble for it.
pub fn is_subagent_wake_prompt(text: &str) -> bool {
    let text = text.trim();
    let Some(rest) = text.strip_prefix("[cursio] ") else {
        return false;
    };
    let starts_as_wake = rest.starts_with("pane ")
        || rest
            .split_once(" agents finished: pane ")
            .is_some_and(|(count, _)| !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit()));
    if !starts_as_wake {
        return false;
    }
    let body = strip_dropped_suffix(rest);
    WAKE_CLOSINGS.iter().any(|closing| body.ends_with(closing))
        || WAKE_POINTERS.iter().any(|pointer| {
            body.rsplit_once(pointer).is_some_and(|(_, tail)| {
                tail.strip_suffix(')').is_some_and(|pane| !pane.is_empty() && pane.bytes().all(|b| b.is_ascii_digit()))
            })
        })
}

fn strip_dropped_suffix(text: &str) -> &str {
    if let Some(before) = text.strip_suffix(" (+1 earlier report dropped)") {
        return before;
    }
    if let Some(before) = text.strip_suffix(" earlier reports dropped)")
        && let Some((head, num)) = before.rsplit_once(" (+")
        && !num.is_empty()
        && num.bytes().all(|b| b.is_ascii_digit())
    {
        return head;
    }
    text
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod made_files_tests;
#[cfg(test)]
mod far_apart_tests;
#[cfg(test)]
mod overwrite_told_tests;
#[cfg(test)]
mod patch_files_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replaying_saved_session_suppresses_subagent_wake_reports_and_keeps_user_messages() {
        let mut transcript = Transcript::default();

        // 1. Single Done wake report -> suppressed on replay.
        let single_done = "[cursio] pane 7 (codex) finished in 12s. Its last answer: \"Done 1\" (read all of it: cursio read 7)";
        let mut draws = transcript.update(&json!({
            "sessionUpdate": "user_message_chunk",
            "messageId": "m-1",
            "content": { "type": "text", "text": single_done }
        }));
        draws.extend(transcript.whole_asked());
        assert!(draws.is_empty(), "single Done wake report must not emit Draw::Asked: {draws:?}");

        // 2. Single Waiting wake report, in every wording a build has written -> suppressed on replay. The first is the one that sessions saved before
        // the wait was told by its kind carry; the others say what the helper waits for and what the Manager may do about it.
        let waiting_words = [
            "[cursio] pane 8 (claude) is waiting for the person: \"Allow bash?\". Do not answer it yourself; tell the user.",
            "[cursio] pane 8 (claude) asks: \"Which database?\". You may answer it: cursio answer 8 lists its options and cursio answer 8 NUMBER picks one. If you cannot answer it, tell the user.",
            "[cursio] pane 8 (claude) needs permission: \"Allow bash?\". Only the user can allow it, on the Board or in pane 8: tell the user. You may refuse it: cursio answer 8 NUMBER with the number of the option that says no, then one line of why with cursio send 8 --when idle \"REASON\". Never allow it yourself.",
            "[cursio] pane 8 (claude) needs the user to sign in: \"Run /login\". Tell the user; you cannot sign in for them.",
            "[cursio] pane 8 (claude) is waiting for the person: \"Allow bash?\". A plain question you may answer (cursio answer 8); a permission only the user can allow, though you may refuse it with a reason; if you cannot tell which it is, tell the user.",
        ];
        for (at, single_waiting) in waiting_words.into_iter().enumerate() {
            let mut draws = transcript.update(&json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": format!("m-2-{at}"),
                "content": { "type": "text", "text": single_waiting }
            }));
            draws.extend(transcript.whole_asked());
            assert!(draws.is_empty(), "single Waiting wake report must not emit Draw::Asked: {single_waiting}: {draws:?}");
        }

        // 2b. A helper that was closed, whose program ended, or that was lost -> suppressed on replay too, also with the notice of dropped reports.
        let ending_words = [
            "[cursio] pane 9 (builder) was closed before it finished; it last said it was doing: \"cargo build\". It is gone: nothing more will come from it.",
            "[cursio] pane 9 (builder) exited with code 1 before it finished (read what it printed: cursio read 9)",
            "[cursio] pane 9 (builder) exited with code 0 without saying it was done (read what it printed: cursio read 9)",
            "[cursio] pane 9 (builder) stopped before it finished: the agent is no longer running and its shell is back (read what it printed: cursio read 9)",
            "[cursio] pane 9 (builder) was lost before it finished: the server that held it stopped; its last words were \"cargo build\". It is gone: the user can bring it back from the Board.",
            "[cursio] pane 9 (builder) was closed before it finished. It is gone: nothing more will come from it. (+1 earlier report dropped)",
        ];
        for (at, ending) in ending_words.into_iter().enumerate() {
            let mut draws = transcript.update(&json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": format!("m-2b-{at}"),
                "content": { "type": "text", "text": ending }
            }));
            draws.extend(transcript.whole_asked());
            assert!(draws.is_empty(), "an ending's report must not emit Draw::Asked: {ending}: {draws:?}");
        }

        // 3. Merged wake report with dropped notice -> suppressed on replay.
        let merged = "[cursio] 2 agents finished: pane 7 (codex) finished in 12s. Its last answer: \"Done 1\" (read all of it: cursio read 7); pane 9 (pi) failed in 5s: \"exit 1\" (read all of it: cursio read 9) (+2 earlier reports dropped)";
        let mut draws = transcript.update(&json!({
            "sessionUpdate": "user_message_chunk",
            "messageId": "m-3",
            "content": { "type": "text", "text": merged }
        }));
        draws.extend(transcript.whole_asked());
        assert!(draws.is_empty(), "merged wake report must not emit Draw::Asked: {draws:?}");

        // 4. A person's own message that starts with `[cursio]` (or even `[cursio] pane 7`) is still drawn.
        for user_text in [
            "[cursio] why did pane 7 fail?",
            "[cursio] pane 7 (codex) took too long — please inspect its diff",
            "[cursio] pane 7 (codex) asks: please tell me which database",
            "[cursio] pane 7 (codex) was closed by mistake, bring it back",
        ] {
            let mut draws = transcript.update(&json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": "m-user",
                "content": { "type": "text", "text": user_text }
            }));
            draws.extend(transcript.whole_asked());
            assert_eq!(draws, vec![Draw::Asked(user_text.to_string(), Vec::new())]);
        }
    }
}
