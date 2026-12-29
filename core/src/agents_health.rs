//! How each agent stands on this computer, as data: the model behind the quiet second line of a row of the Agents page, behind the dots of
//! the first screen and behind `cursio doctor --agents` (`build231_agents_page_health`, the owner's A703).
//!
//! For every card of `vendors::all()` there are six facts, each `Ok`, `Attention(why)`, `Missing(why)` or `Unknown`: whether the program is
//! installed, whether it is signed in, whether Cursio's hooks (or its extension) are in it, whether the adapter that its Thread speaks through
//! is on this computer, how many sessions of it Cursio can read, and whether the check of updates says that a newer version is out. A fact
//! carries at most ONE `Fix`, and only one of the five things that the window already knows how to do (sign in at a terminal, put the hooks
//! in, type the card's update line, put the adapter this Cursio uses in place, open a folder).
//!
//! `Unknown` is the card (or the computer) not saying, never a guess: a file that is not there does not say "signed out", because a secret
//! may be in the Keychain. The agent is NEVER run here, and nothing is asked of the network: what the program is is read from where it
//! lies (the folder names of its path, the package file beside it), and what the feed says is what the last check of updates kept.
//!
//! `judge` is a pure function of the card and of what was found (`Found`), so that a table tests it for every card; `read_all` finds out, by
//! looking at files only (`found.rs`), and takes the places to look in as a value (`Where`) so that a test gives its own.

use crate::adapters::{self, OnDisk};
use crate::vendors::{VendorId, VendorSpec};
use crate::welcome;
use std::path::PathBuf;

mod found;
pub use found::{Where, read_all};
#[cfg(test)]
mod tests;
#[cfg(test)]
mod windows_tests;
// The version of an agent that npm put on Windows, read from the package that its shim names.
#[cfg(test)]
mod npm_shim_tests;
// What the page says of the sessions of an agent that keeps no list that Cursio can read.
#[cfg(test)]
mod gemini_sessions_tests;
#[cfg(test)]
mod absent_adapter_tests;
// Where the sign-in of pi is looked for when the person moved pi's folder, and that every reader of it says the same.
#[cfg(test)]
mod pi_folder_tests;

/// The six things that are told of an agent, in the order they are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Installed,
    SignedIn,
    Hooks,
    Adapter,
    Sessions,
    Update,
}

impl Kind {
    /// The six kinds in the order of a `Health`'s facts: what the tests walk to say that every card answers all six, in that order.
    #[cfg(any(test, test_support))]
    pub const ALL: [Kind; 6] = [Kind::Installed, Kind::SignedIn, Kind::Hooks, Kind::Adapter, Kind::Sessions, Kind::Update];

    /// The name of the line in the details and in the table.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Installed => "Installed",
            Kind::SignedIn => "Signed in",
            Kind::Hooks => "Hooks",
            Kind::Adapter => "Adapter",
            Kind::Sessions => "Sessions",
            Kind::Update => "Update",
        }
    }

    /// The word of the JSON of the doctor.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Installed => "installed",
            Kind::SignedIn => "signed_in",
            Kind::Hooks => "hooks",
            Kind::Adapter => "adapter",
            Kind::Sessions => "sessions",
            Kind::Update => "update",
        }
    }
}

/// How one fact stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grade {
    Ok,
    /// Something is off: the agent may still work (a version that is old), or not (a program that is here and does not start).
    Attention(String),
    /// Something that the agent needs is not there.
    Missing(String),
    /// The card or the computer does not say.
    Unknown,
}

impl Grade {
    /// What is wrong, in the words of the quiet line: none for `Ok` and `Unknown`.
    pub fn why(&self) -> Option<&str> {
        match self {
            Grade::Attention(why) | Grade::Missing(why) => Some(why),
            Grade::Ok | Grade::Unknown => None,
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            Grade::Ok => "ok",
            Grade::Attention(_) => "attention",
            Grade::Missing(_) => "missing",
            Grade::Unknown => "unknown",
        }
    }
}

/// What a fact offers to do about itself: one of the five things that the window already knows how to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    /// The card's own sign-in, at a terminal.
    SignIn,
    /// Cursio's hooks (or its extension) put into the agent's own folder, and nothing else of what Set up does.
    InstallHooks,
    /// The card's line that updates the agent, typed into a terminal for the person to send.
    ShowUpdateLine,
    /// A folder of the agent's, shown in the file manager.
    OpenFolder(PathBuf),
    /// The adapter this Cursio uses put in place beside the one that is there, at once and in the background (`adapters::move_to_pin`): no terminal, no line to
    /// send, and no Thread needed. The next start of a Thread tries it.
    MoveAdapter,
}

impl Fix {
    /// The word of the JSON of the doctor.
    pub fn key(&self) -> &'static str {
        match self {
            Fix::SignIn => "sign_in",
            Fix::InstallHooks => "install_hooks",
            Fix::ShowUpdateLine => "show_update_line",
            Fix::OpenFolder(_) => "open_folder",
            Fix::MoveAdapter => "move_adapter",
        }
    }

    /// The words of the button that does it.
    pub fn label(&self, card: &VendorSpec) -> &'static str {
        match self {
            Fix::SignIn => "Sign in",
            Fix::InstallHooks if is_extension(card) => "Install extension",
            Fix::InstallHooks => "Install hooks",
            Fix::ShowUpdateLine => "Update",
            Fix::OpenFolder(_) => "Show folder",
            Fix::MoveAdapter => "Move now",
        }
    }

    /// What to do by hand, in words that name the card's own lines (`claude auth login`, `cursio hooks install claude`): what the doctor
    /// prints for a person who has no window to press a button in.
    pub fn says(&self, card: &VendorSpec) -> String {
        match self {
            Fix::SignIn => format!("sign in with `{}`", card.sign_in),
            Fix::InstallHooks => format!("run `cursio hooks install {}`", card.key),
            Fix::ShowUpdateLine => format!("run `{}`", card.update_line.unwrap_or_default()),
            Fix::OpenFolder(_) => "look at its folder".to_string(),
            Fix::MoveAdapter => format!("run `cursio adapters update {}`", card.key),
        }
    }
}

/// One fact of one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub kind: Kind,
    pub grade: Grade,
    /// What was found, in a few words, for the details: `2.1.310`, `3 of 5`, `It lists them when Cursio asks`.
    pub note: String,
    pub fix: Option<Fix>,
    /// Why it is so, in a clause that follows the words of the line in the details, where the words alone do not say it.
    pub because: Option<&'static str>,
    /// Where the program lies, for the fact `Installed` of an agent that is here: the details say it, and the doctor's table does not (it is pasted into reports and
    /// names no folder of the person's).
    pub place: Option<Place>,
}

impl Fact {
    fn new(kind: Kind, grade: Grade, note: impl Into<String>) -> Fact {
        Fact { kind, grade, note: note.into(), fix: None, because: None, place: None }
    }

    fn with(self, fix: Option<Fix>) -> Fact {
        Fact { fix, ..self }
    }

    fn because(self, because: &'static str) -> Fact {
        Fact { because: Some(because), ..self }
    }

    fn attention(kind: Kind, why: impl Into<String>, note: impl Into<String>) -> Fact {
        Fact::new(kind, Grade::Attention(why.into()), note)
    }

    fn missing(kind: Kind, why: impl Into<String>, note: impl Into<String>) -> Fact {
        Fact::new(kind, Grade::Missing(why.into()), note)
    }

    /// The words of the line in the details: what is wrong where something is, else what was found.
    pub fn line(&self) -> &str {
        self.grade.why().unwrap_or(&self.note)
    }

    /// The words of the line in the details: where the program was read and where its other copies lie (`Place::said`) for the fact `Installed`, and after them why it
    /// is so where the fact says: what a person asks first of a version that is not the one they expect.
    pub fn details(&self) -> String {
        let line = match &self.place {
            Some(place) => place.said(self.line()),
            None => self.line().to_string(),
        };
        match self.because {
            Some(because) => format!("{line}: {because}"),
            None => line,
        }
    }
}

/// How one agent stands: its six facts, in the order of `Kind` (the order of the page's details and of the doctor's table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    pub vendor: VendorId,
    pub facts: [Fact; 6],
}

impl Health {
    pub fn fact(&self, kind: Kind) -> &Fact {
        &self.facts[kind as usize]
    }

    /// The fact to say first: the first one that is missing, else the first that needs attention. None where every fact is `Ok` or
    /// `Unknown`: an agent that nothing is wrong with has no second line.
    pub fn worst(&self) -> Option<&Fact> {
        self.worst_where(|_| true)
    }

    /// The same among the facts that `says` allows: a place that tells some of them in its own words asks for the worst of the others.
    pub fn worst_where(&self, says: impl Fn(Kind) -> bool) -> Option<&Fact> {
        let among = || self.facts.iter().filter(|fact| says(fact.kind));
        among().find(|fact| matches!(fact.grade, Grade::Missing(_))).or_else(|| among().find(|fact| matches!(fact.grade, Grade::Attention(_))))
    }
}

/// The newest version that the last check of updates kept for an agent, the version that ran when it looked, and what can be given to that copy (`give::can_give`): the page says `is out` only where
/// something can bring it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newest {
    pub installed: String,
    pub newest: String,
    pub give: crate::update_check::give::Give,
}

/// What of an adapter was found on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterFound {
    /// What Cursio's own folder of adapters holds.
    pub disk: OnDisk,
    /// The version that npm's cache of `npx` holds of the package, where there is one: a Thread that starts through `npx` finds it there.
    pub cached: Option<String>,
}

/// How many sessions of an agent Cursio can read from its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sessions {
    /// So many files of sessions; `more` says that the count stopped at its limit.
    Counted { n: usize, more: bool },
    /// The folder is there and cannot be listed: why, in the words of `io_words::why`.
    Unreadable { why: String, folder: PathBuf },
}

/// Where the program of an agent lies: the folder of the copy that a start finds, which is the first folder of the programs' search path that has one, and the
/// copies that lie in the folders after it (the owner's A741: Claude Code was on his Mac twice, installed by npm and by its own installer, and the page named
/// neither).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The folder of the copy that is read: the one a start finds first.
    pub folder: PathBuf,
    /// The other copies, in the order of the folders. A second copy is a fact and not a fault: it has no grade and no fix.
    pub others: Vec<Another>,
}

/// A copy of an agent's program in a folder that comes after the one that a start finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Another {
    pub folder: PathBuf,
    /// The version that its own place says, as for the first copy; None where nothing says.
    pub version: Option<String>,
}

impl Place {
    /// `what` (the version that was read, or `Found`) with the folder it was read in, and after it each other copy: `2.1.295 in ~/.local/bin; another copy:
    /// ~/.npm-global/bin, 2.1.284`. The folders are told as a person reads them (`os_paths::shown`: the home is `~`). A copy whose own place says no version is told
    /// by its folder alone. Where the copy that is read and the first other copy say two versions that are not the same, the two are told in one clause that says which one runs and which one
    /// stands: `2.5.1 runs from ~/.opencode/bin, 1.19.6 stands in /opt/homebrew/bin`; a copy that is read is the one that Cursio starts, which is the one that the person's shell runs where it has said.
    pub fn said(&self, what: &str) -> String {
        let shown = |folder: &std::path::Path| crate::os_paths::shown(folder);
        let (mut words, rest) = match self.others.split_first() {
            Some((other, rest)) if crate::update_version::is_version(what) && other.version.as_deref().is_some_and(|version| version != what) => (
                tr_f!(
                    "{version} runs from {folder}, {other_version} stands in {other_folder}",
                    version = what,
                    folder = shown(&self.folder),
                    other_version = other.version.as_deref().unwrap_or_default(),
                    other_folder = shown(&other.folder)
                ),
                rest,
            ),
            _ => (format!("{what} in {}", shown(&self.folder)), &self.others[..]),
        };
        for other in rest {
            words.push_str("; another copy: ");
            words.push_str(&crate::os_paths::shown(&other.folder));
            if let Some(version) = &other.version {
                words.push_str(", ");
                words.push_str(version);
            }
        }
        words
    }
}

/// What was found of one agent on one computer. A fact that was not looked at is `None` and is judged `Unknown`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Whether its program is on this computer.
    pub here: bool,
    /// Its program is here and cannot be run, and why, as the first run's asking of it said (`firstrun::Probe::Broken`) or the page's own asking of its version (`firstrun::runs`, which also says that it
    /// did not answer in time): `Installed` is then not `Ok`, for a green word over a program that does not start was false. None where it ran, or was not asked.
    pub broken: Option<String>,
    /// The version that its own place says (nothing is run here). Where the place says none and another copy says a version that is not the same, the version that the look at the updates read out
    /// of this very file, so that the line can say which of the two copies runs.
    pub version: Option<String>,
    /// Where its program lies and what other copies of it there are; None where the look at the programs' folders found none (the page may know better).
    pub place: Option<Place>,
    /// `Some(true)` where a file or a variable of its card says so, or the agent said so when it was asked; `Some(false)` where it said it
    /// is signed out; None where nothing says.
    pub signed_in: Option<bool>,
    /// The agent said that there is no sign-in for a person to make (it answered `not_required`, or it lists no way to sign in), and no file or variable of its card
    /// found one: `signed_in` is `Some(true)` then, for there is nothing left to do, and the fact says that none is needed, which is not that one was found.
    pub no_sign_in_needed: bool,
    /// How its hooks stand, as the first run says it.
    pub hooks: Option<welcome::Standing>,
    pub adapter: Option<AdapterFound>,
    pub sessions: Option<Sessions>,
    pub update: Option<Newest>,
    /// The agent's own folder, where a fix opens it.
    pub folder: Option<PathBuf>,
}

impl Found {
    /// What the first run found of an agent: whether its program is here, what it said when it was asked (its version, and whether it is signed
    /// in where it can say), and how its hooks stand. The first screen reads its dots from the model through this (`welcome::plan::Dot::of_row`).
    pub fn of_row(row: &crate::firstrun::Row) -> Found {
        let (version, signed_in) = match &row.probe {
            crate::firstrun::Probe::Answered { version, signed_in } => (version.clone(), *signed_in),
            crate::firstrun::Probe::Pending | crate::firstrun::Probe::Silent | crate::firstrun::Probe::Broken(_) | crate::firstrun::Probe::NotAsked => (None, None),
        };
        let broken = match &row.probe {
            crate::firstrun::Probe::Broken(why) => Some(why.clone()),
            _ => None,
        };
        Found { here: row.here, broken, version, signed_in, hooks: Some(row.hooks.clone()), ..Found::default() }
    }
}

/// The adapter that an agent's Thread goes through where it has one: a package that `npx` fetches at the card's pin (`adapters::known`). The
/// model's adapter fact, what it reads of the computer and the first screen's `Plan::adapters` all ask here, so there is one list of them.
pub fn adapter_of(card: &VendorSpec) -> Option<adapters::Adapter> {
    adapters::known().into_iter().find(|adapter| adapter.name == card.key)
}

/// Whether the agent tells Cursio how it is by itself (omp): nothing is written into its folder to watch it. The card says; the model's hooks
/// fact and the first screen's word `Watching::Itself` are both read from here.
pub fn tells_itself(card: &VendorSpec) -> bool {
    card.first_screen.tells_by_itself
}

/// The six facts of `card` from what was found. `windows` is whether this is a Windows computer: the card's slice for it (`vendors::windows`)
/// says what is not installed there.
pub fn judge(card: &VendorSpec, found: &Found, windows: bool) -> Health {
    Health {
        vendor: card.id,
        facts: [installed(card, found, windows), signed_in(card, found), hooks(card, found), adapter(card, found), sessions(card, found), update(card, found)],
    }
}

/// A fact that is moot because the program is not here.
fn not_here(kind: Kind) -> Fact {
    Fact::new(kind, Grade::Unknown, "It is not installed")
}

fn installed(card: &VendorSpec, found: &Found, windows: bool) -> Fact {
    if found.here {
        // The program is there and does not run: the reason is the line (it is already in the words of the window), and the folder is still told.
        if let Some(why) = &found.broken {
            return Fact { place: found.place.clone(), ..Fact::attention(Kind::Installed, why.clone(), "Found") };
        }
        // Where it was read, and the other copies: a fact for the details and never a fault, so the grade is `Ok` and there is no fix (the owner's A741: Claude Code was on his Mac
        // twice, installed by npm and by its own installer, and the page said `Installed` and one version). The note stays the version, so the doctor's table names no folder.
        let fact = Fact::new(Kind::Installed, Grade::Ok, found.version.clone().unwrap_or_else(|| "Found".to_string()));
        return Fact { place: found.place.clone(), ..fact };
    }
    // What the card knows of the agent on Windows (`vendors::windows`, the slice that the first screen and the Agents page read too) is what is missing there: an agent with no
    // native way says so in the card's own words, and does not look as if a line would get it; one that asks something of the computer says what.
    let why = match (windows, card.windows.words(), card.windows.needs) {
        (true, Some(words), _) => words.to_string(),
        (true, None, Some(needs)) => format!("Not installed. It needs {needs}"),
        _ => "Not installed".to_string(),
    };
    Fact::missing(Kind::Installed, why, "Not found where Cursio looks for programs")
}

fn signed_in(card: &VendorSpec, found: &Found) -> Fact {
    if !found.here {
        return not_here(Kind::SignedIn);
    }
    match found.signed_in {
        // Nothing is left to do, and nothing was found: the agent said that none is needed, so the line does not claim a sign-in that is not there.
        Some(true) if found.no_sign_in_needed => Fact::new(Kind::SignedIn, Grade::Ok, "No sign-in is needed"),
        Some(true) => Fact::new(Kind::SignedIn, Grade::Ok, "A sign-in was found"),
        Some(false) => Fact::missing(Kind::SignedIn, "Signed out", "It said so when it was asked").with((!card.sign_in.is_empty()).then_some(Fix::SignIn)),
        None => {
            let check = card.first_screen.signed_in;
            let nothing = check.files.is_empty() && check.vars.is_empty() && check.command.is_none();
            let note = if nothing { "Its card names nothing that says it" } else { "No sign-in was found, which does not say it is signed out" };
            Fact::new(Kind::SignedIn, Grade::Unknown, note)
        }
    }
}

/// Whether what Cursio puts into this agent is an extension that it loads (pi, OpenCode) and not hooks.
pub fn is_extension(card: &VendorSpec) -> bool {
    crate::plugins::Which::from_word(card.key).is_some()
}

/// What a line calls what Cursio puts into an agent, and the verb that goes with it: the extension that pi and OpenCode load, or the hooks of the others. The three words
/// are the start of a sentence, the middle of one, and `is` or `are`. They live here, with the other words of the facts.
pub fn hooks_words(extension: bool) -> (&'static str, &'static str, &'static str) {
    if extension { ("The extension", "extension", "is") } else { ("Hooks", "hooks", "are") }
}

/// What the line under a row says while the button of the hooks puts them in (or the extension that pi and OpenCode load). The sentence is whole for each of the two
/// cases, so that a language that bends the noun and the verb says it right. It lives here with `hooks_words` because the window's own files do not carry the
/// word `hooks` (the words test); the page that shows the sentence (`catalogue_page::health::told_of`) takes it from here.
pub fn hooks_going(extension: bool) -> &'static str {
    if extension { tr!("Installing the extension") } else { tr!("Installing hooks") }
}

/// What the line says when that press has ended (`hooks_going`).
pub fn hooks_done(extension: bool) -> &'static str {
    if extension { tr!("The extension is installed") } else { tr!("Hooks are installed") }
}

/// A line of a fact of the hooks, in the words of the window. The facts say it in English: it is what the doctor's table and its JSON hold (pasted into reports), so the window says it again
/// from here, each sentence whole for each of the two cases (`hooks_words`), as `hooks_going` does. A line that is none of these (what another fact says, with a number or a name in it) is
/// shown as the fact worded it.
pub fn window_words(line: &str) -> String {
    match line {
        "It is not installed" => tr!("It is not installed"),
        "Not looked at" => tr!("Not looked at"),
        "Cursio's hooks are in place" => tr!("Cursio's hooks are in place"),
        "Cursio's extension is in place" => tr!("Cursio's extension is in place"),
        "It tells Cursio how it is by itself" => tr!("It tells Cursio how it is by itself"),
        "Its folder is not on this computer" => tr!("Its folder is not on this computer"),
        "Hooks are not installed" => tr!("Hooks are not installed"),
        "The extension is not installed" => tr!("The extension is not installed"),
        "Hooks are partly installed" => tr!("Hooks are partly installed"),
        "The extension is partly installed" => tr!("The extension is partly installed"),
        "Hooks are installed and not trusted yet" => tr!("Hooks are installed and not trusted yet"),
        "The extension is installed and not trusted yet" => tr!("The extension is installed and not trusted yet"),
        "An older Cursio's extension is installed" => tr!("An older Cursio's extension is installed"),
        "Its settings file cannot be read" => tr!("Its settings file cannot be read"),
        "Signed out" => tr!("Signed out"),
        other => other,
    }
    .to_string()
}

fn hooks(card: &VendorSpec, found: &Found) -> Fact {
    use welcome::Standing as Is;
    if !found.here {
        return not_here(Kind::Hooks);
    }
    let Some(standing) = &found.hooks else { return Fact::new(Kind::Hooks, Grade::Unknown, "Not looked at") };
    // What Cursio puts in, as the line says it: hooks, or the extension of pi and OpenCode.
    let (subject, thing, is) = hooks_words(is_extension(card));
    let in_place = Some(Fix::InstallHooks);
    match standing {
        Is::Done => Fact::new(Kind::Hooks, Grade::Ok, format!("Cursio's {thing} {is} in place")),
        Is::Itself => Fact::new(Kind::Hooks, Grade::Ok, "It tells Cursio how it is by itself"),
        Is::Absent => Fact::new(Kind::Hooks, Grade::Unknown, "Its folder is not on this computer"),
        Is::Open => Fact::missing(Kind::Hooks, format!("{subject} {is} not installed"), "Cursio is not told when it works or waits").with(in_place),
        Is::Some(have, all) => Fact::attention(Kind::Hooks, format!("{subject} {is} partly installed"), format!("{have} of {all}")).with(in_place),
        Is::Untrusted => Fact::attention(Kind::Hooks, format!("{subject} {is} installed and not trusted yet"), "It has not been told to trust all of them").with(in_place),
        Is::Old => Fact::attention(Kind::Hooks, "An older Cursio's extension is installed", "Set up puts the newer one in").with(in_place),
        Is::Trouble(problem) => Fact::attention(Kind::Hooks, "Its settings file cannot be read", problem.clone()).with(found.folder.clone().map(Fix::OpenFolder)),
    }
}

fn adapter(card: &VendorSpec, found: &Found) -> Fact {
    let Some(wanted) = adapter_of(card) else {
        return Fact::new(Kind::Adapter, Grade::Ok, "Not needed: it starts its own program");
    };
    // An agent that is not on this computer has no Thread to go through an adapter, and none is put on the computer for one: an adapter that an older Cursio left here, or that a window
    // put ahead for it, is no sign that the agent is, and the row of the agent does not say that it is ready.
    if !found.here {
        return not_here(Kind::Adapter);
    }
    let Some(on) = &found.adapter else { return Fact::new(Kind::Adapter, Grade::Unknown, "Not looked at") };
    match (&on.disk, &on.cached) {
        (OnDisk::Installed { version, trial }, _) => match (&wanted.pin, version) {
            (Some(pin), Some(have)) if have != pin => {
                Fact::attention(Kind::Adapter, format!("The adapter is {have}, this Cursio uses {pin}"), "It moves to the pinned one a moment after a window starts")
                    .with(Some(Fix::MoveAdapter))
                    .because("another release of Cursio put it here, and each release uses the adapter it was tried with")
            }
            (_, Some(have)) if *trial => Fact::new(Kind::Adapter, Grade::Ok, format!("Version {have}, a newer one is on trial")),
            (_, Some(have)) => Fact::new(Kind::Adapter, Grade::Ok, format!("Version {have}")),
            (_, None) => Fact::new(Kind::Adapter, Grade::Ok, "Installed"),
        },
        (OnDisk::DidNotStart, _) => Fact::attention(Kind::Adapter, "The adapter that was installed did not start", "A start does not put it in again"),
        (OnDisk::Nothing, Some(cached)) => Fact::new(Kind::Adapter, Grade::Ok, format!("Not put on this computer yet: npm has {cached} in its cache")),
        // Not fetched yet is how every agent stands until its first Thread (the first screen's Continue puts it in, and so does the first Thread): no fault.
        (OnDisk::Nothing, None) => Fact::new(Kind::Adapter, Grade::Ok, "Not fetched yet: the first Thread gets it from npm"),
    }
}

fn sessions(card: &VendorSpec, found: &Found) -> Fact {
    match (card.sessions.is_some(), card.asked_sessions.is_some(), &found.sessions) {
        (true, _, Some(Sessions::Counted { n, more })) => {
            let plus = if *more { "+" } else { "" };
            let note = match n {
                0 => "None yet".to_string(),
                1 => "1 session file".to_string(),
                n => format!("{}{plus} session files", crate::diff::thousands_en(*n)),
            };
            Fact::new(Kind::Sessions, Grade::Ok, note)
        }
        (true, _, Some(Sessions::Unreadable { why, folder })) => {
            Fact::attention(Kind::Sessions, format!("Its sessions cannot be read: {why}"), "Its folder of sessions is there and cannot be listed").with(Some(Fix::OpenFolder(folder.clone())))
        }
        (true, _, None) => Fact::new(Kind::Sessions, Grade::Unknown, "Not looked at"),
        // Asked all the same, and answered `Method not found` (Gemini CLI, seen on a real 0.68.0): what is listed is what Cursio kept of the Threads that it began.
        (false, true, _) if card.asked_sessions.is_some_and(|store| !store.lists_when_asked()) => {
            Fact::new(Kind::Sessions, Grade::Ok, tr!("It keeps no list of its sessions that Cursio can read: Cursio shows the Threads it began"))
        }
        (false, true, _) => Fact::new(Kind::Sessions, Grade::Ok, "It lists them when Cursio asks"),
        (false, false, _) => Fact::new(Kind::Sessions, Grade::Unknown, "Cursio does not read its sessions"),
    }
}

fn update(card: &VendorSpec, found: &Found) -> Fact {
    if !found.here {
        return not_here(Kind::Update);
    }
    match &found.update {
        Some(Newest { installed, newest, give }) if give.is_offered() => {
            Fact::attention(Kind::Update, format!("{newest} is out"), format!("{newest} is out, you have {installed}")).with(card.update_line.map(|_| Fix::ShowUpdateLine))
        }
        // Behind, and nothing that this copy comes by has the newest yet: the fact says where it stands and asks nothing of the person.
        Some(Newest { give, .. }) if give.words().is_some() => Fact::new(Kind::Update, Grade::Ok, give.words().unwrap_or_default()),
        Some(Newest { installed, .. }) => Fact::new(Kind::Update, Grade::Ok, format!("{installed} is the newest")),
        None if card.update_feed.is_asked_here() => Fact::new(Kind::Update, Grade::Unknown, "Not looked at yet, or the check is off"),
        None => Fact::new(Kind::Update, Grade::Unknown, "Its card names no place to ask"),
    }
}
