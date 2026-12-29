//! What a person needs in the first hour of an agent, as slices at the end of its card (`fix164_first_hour_agents`): how to get it
//! (`InstallWay`), the line that signs in to it, and the versions that are known not to work with Cursio. Every place that tells a person one
//! of these reads the card, so the first screen, the Thread's band of an agent that is not installed and the Agents page say the same thing
//! in the same order, and a new fact about one agent is one line in ITS card and no other table.

/// One way to get an agent. The line is only ever SHOWN, copied, or typed into a terminal for the person to send: Cursio never runs an install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallWay {
    /// The word that heads the line on the Agents page: the tool that runs it (`curl`, `npm`, `bun`, `brew`).
    pub label: &'static str,
    /// The line, whole and on one line, with no Return at its end.
    pub line: &'static str,
    /// ONE plain sentence that stands beside THIS line wherever it is shown (the first screen, the band of a Thread whose agent is not installed, the Agents page): what the line
    /// needs of the computer and does not say itself, as an npm line that asks for a Node.js that a computer may not have. A way that is a `curl` or a `brew` line has none.
    /// Written with `tr_const!` where it is a text. Shown and never typed; empty where there is nothing to add.
    pub note: &'static str,
}

/// A window of versions of an agent's own program that is known not to work with Cursio, and what a person is told about it (A3). The program's own
/// `--version` is read once (`catalogue::known_bad_with`) and the words are shown, as one dim line, only when the version is inside the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownBad {
    /// The first version in the window (it is in it).
    pub from: &'static str,
    /// The first version that is out of it: every version from `from` up to just below this one is in.
    pub before: &'static str,
    /// What is wrong and what to do, in one sentence on one line.
    pub words: &'static str,
    /// The line that mends it, on ONE line with no Return at its end, or none (`""`). The Agents page types it into a new tab for the person to
    /// send, as the line of an install is typed, and Cursio never runs it (`fix292_pi_card_honest`).
    pub fix_line: &'static str,
}

impl KnownBad {
    /// Whether `version` is in the window.
    pub fn covers(&self, version: &str) -> bool {
        // `is_newer(a, b)` is `b > a`, and a text that is no version is neither above nor below any: so it is in no window.
        !crate::update_version::is_newer(version, self.from) && crate::update_version::is_newer(version, self.before)
    }
}

/// What says that an agent is signed in, without reading anything it keeps secret (`firstrun::signed_in_from` reads it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedIn {
    /// Files under the home folder whose being there says so (they are not opened, and one with next to nothing in it, such as `{}`, does not
    /// count: `firstrun::sign_in_file_there`). Where the card says that they stand in the agent's own folder (`VendorSpec::sign_in_is_in_its_folder`), they are looked for in the folder that the agent
    /// reads, which the person may have moved (`firstrun::sign_in_file_in`).
    pub files: &'static [&'static str],
    /// Variables of the environment whose being set says so (their values are not read).
    pub vars: &'static [&'static str],
    /// The agent's own command for it, and `reads` says how its answer is read: by default exit 0 says signed in, exit 1 says not, and anything else says nothing.
    pub command: Option<&'static [&'static str]>,
    /// How the answer of `command` is read.
    pub reads: Reads,
}

impl SignedIn {
    /// Nothing says it: not a file, not a variable, not a command.
    pub const NOTHING: SignedIn = SignedIn { files: &[], vars: &[], command: None, reads: Reads::ExitCode };
}

/// How the answer of an agent's status command is read. A card names the reader of its own agent here; the readers sit in `sign_in_status`, each with the
/// source of the words it knows and a typed sample of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    /// By the exit code: 0 is signed in, 1 is not, anything else says nothing.
    ExitCode,
    /// By the words of the answer, for a command that ends 0 whether the person is signed in or not (`sign_in_status::cursor`).
    Cursor,
    /// By the words of the answer (`sign_in_status::devin`).
    Devin,
}

impl Reads {
    /// What the words of a command that ended with exit code 0 say: Some(true) signed in, Some(false) not, None where they say neither. Never asked of `ExitCode`.
    pub fn says(self, text: &str) -> Option<bool> {
        match self {
            Reads::ExitCode => None,
            Reads::Cursor => super::sign_in_status::cursor(text),
            Reads::Devin => super::sign_in_status::devin(text),
        }
    }
}

/// What the first screen says of an agent beside the rest of its card (`welcome.rs`, `firstrun.rs`): a card that says nothing here is
/// `FirstScreen::STANDARD`, which is what most agents are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstScreen {
    /// What setting it up gives, in one sentence.
    pub gives: &'static str,
    /// Whether what it tells says when it asks the user. Cursor has no event for that, so what its screen shows of a question is believed over
    /// what it says of working.
    pub tells_when_it_asks: bool,
    /// Whether its folder is not enough to say it is here: Cursor's is the editor's, which people have without the agent.
    pub needs_its_program: bool,
    /// What is in its folder that is its own, where another program keeps things in the same folder (Gemini CLI's `~/.gemini` holds Antigravity's `antigravity-cli`): names of
    /// files or folders inside it that this agent writes and no other program does, taken from what its card says it keeps there. A folder that exists is its home where it holds
    /// one of them (`VendorSpec::folder_is_its_own`); empty where the folder is the agent's alone, and then a folder that exists is its home.
    pub home_marks: &'static [&'static str],
    /// Whether it tells Cursio how it is by itself (omp): there is nothing to set up for it, and it stands as `Itself` where its program is or
    /// its folder has been used.
    pub tells_by_itself: bool,
    /// Whether it has no account of its own to sign in to: what it takes is the person's own keys or subscriptions of the model providers (OpenCode, pi, omp, Hermes Agent). Its page in
    /// Settings, Agents has no sign-in row for it until the agent itself says that it needs one, and says nothing of an account that it does not have.
    pub takes_provider_keys: bool,
    /// What says that it is signed in.
    pub signed_in: SignedIn,
}

impl FirstScreen {
    /// What most cards are: its hooks are set up, it says when it asks, its folder says it is here, and nothing says it is signed in.
    pub const STANDARD: FirstScreen = FirstScreen {
        gives: "Shows when it works, waits for you or asks",
        tells_when_it_asks: true,
        needs_its_program: false,
        home_marks: &[],
        tells_by_itself: false,
        takes_provider_keys: false,
        signed_in: SignedIn::NOTHING,
    };
}
