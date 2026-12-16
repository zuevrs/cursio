//! What a call asks of a server before it is started, with nothing that spends: whether the Thread is one that a call may be put on, who the server says it is, which version, on what system, with whose
//! sign-in, under which settings and rules (a provider or an address that sends a call elsewhere, a managed install), and what it says of voices. Anything that is missing or is not as it should be turns the call off, with words that say why, and nothing is sent that could cost.

use super::stand_in::{Profile, StandIn, ADAPTER, CWD, VERSION};
use super::wire::{self, Heard};
use crate::vendors::native_live::{Need, Record, Refusal, Shown};
use crate::vendors::VendorId;
use serde_json::Value;

/// The name that this program gives itself to the server, and so the originator that the server must report. A call is never placed under another name.
pub const OUR_NAME: &str = "cursio";

/// Where the Thread's server runs: a private one that the relay started for this Thread, whose only connection is the adapter's, or the shared server of the machine, which other screens may listen to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Private,
    Shared,
}

/// What the relay has read of the lines it carries for the connection of the adapter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub experimental: Option<bool>,
    pub client_name: Option<String>,
    pub user_agent: Option<String>,
    pub platform_os: Option<String>,
    /// The folder that the Thread was started or resumed in, as the adapter said it: the settings that apply to the Thread are the ones seen from there.
    pub cwd: Option<String>,
}

/// Why a call is off.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// Something stops the surface of the agent for good, whatever is shown of the rest.
    Refused(Refusal),
    /// The things that were never shown (`vendors::native_live`): until they are, nothing else is asked.
    NotShown(Vec<Need>),
    SharedServer,
    NoThread,
    NoExperimentalApi,
    ForeignIdentity(String),
    UnreadableVersion,
    UnverifiedVersion(String),
    UnsupportedHost(String),
    NoAccount,
    ApiKeyAccount,
    /// The server does not say (or does not answer) something that a call needs.
    Absent(&'static str),
    /// Something that was true when the call was negotiated is not now.
    Changed(&'static str),
    /// The settings of Codex send something other than the vendor's own service (a provider, an address), so a call would not go where the record was made.
    Rerouted(&'static str),
    /// A managed install requires something that no call was shown to meet.
    Managed(&'static str),
}

impl Why {
    /// What a person is told. Each reason has words of its own, so that one is never taken for another.
    pub fn words(&self) -> String {
        match self {
            Why::Refused(Refusal::PresentsAsAnotherClient) => "The call is off: the only call this agent has is made under another program's name.".into(),
            Why::Refused(Refusal::NoPublicSurface) => "The call is off: this agent has no call that a program like this one may place.".into(),
            Why::NotShown(needs) => format!("The voice call of this agent is off until this is shown: {}.", needs.iter().map(|need| need.words()).collect::<Vec<_>>().join("; ")),
            Why::SharedServer => "The call is off: this Thread runs on a Codex server that other screens share, and a call on it could not be the only one to hear its questions.".into(),
            Why::NoThread => "The call is off: this Thread is not one that the server holds yet.".into(),
            Why::NoExperimentalApi => "The call is off: this connection to Codex did not ask for its experimental interface.".into(),
            Why::ForeignIdentity(name) => format!("The call is off: the Codex server says it is `{name}`, and a call is never placed under another program's name."),
            Why::UnreadableVersion => "The call is off: the Codex server does not say which version it is.".into(),
            Why::UnverifiedVersion(version) => format!("The call is off: Codex {version} was never run through a whole call."),
            Why::UnsupportedHost(os) => format!("The call is off: Codex runs on `{os}`, which no call was run on."),
            Why::NoAccount => "The call is off: Codex is not signed in.".into(),
            Why::ApiKeyAccount => "The call is off: Codex is used with an API key, and a call would be billed by the token.".into(),
            Why::Absent(what) => format!("The call is off: the Codex server does not tell {what}."),
            Why::Changed(what) => format!("The call is off: {what} changed since it was checked."),
            Why::Rerouted(what) => format!("The call is off: Codex is set to use another provider or address (`{what}`), and a call is placed only on the vendor's own service."),
            Why::Managed(what) => format!("The call is off: this Codex is managed, and its rules name {what}, which no call was shown to meet."),
        }
    }
}

/// What a negotiation read, to be read again before a call starts: a difference is a change of policy.
#[derive(Clone, Debug, PartialEq)]
pub struct Print {
    pub originator: String,
    pub version: String,
    pub plan: String,
    pub voices: Vec<String>,
}

/// A negotiation that found everything as a call needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub thread: String,
    /// The count of changes of account and of line that the controller had when this was read: a start with an older count is a start on what is no longer known.
    pub epoch: u64,
    pub print: Print,
}

impl Ready {
    /// What differs between what was read then and what is read later, if anything.
    pub fn changed_since(&self, later: &Ready) -> Option<&'static str> {
        let (then, now) = (&self.print, &later.print);
        [
            (then.originator != now.originator, "the name the server reports"),
            (then.version != now.version, "the version of Codex"),
            (then.plan != now.plan, "the plan of the account"),
            (then.voices != now.voices, "the voices that the server offers"),
            (self.thread != later.thread, "the Thread"),
        ]
        .into_iter()
        .find_map(|(differs, what)| differs.then_some(what))
    }
}

/// The originator and the version in a user agent: `ORIGINATOR/VERSION (system; arch) terminal`. The originator may have a space in it (`Codex Desktop`), so the line is cut at its first ` (`.
pub fn originator_and_version(user_agent: &str) -> Option<(&str, &str)> {
    let product = user_agent.split(" (").next()?;
    let (originator, version) = product.rsplit_once('/')?;
    (!originator.is_empty() && !version.is_empty()).then_some((originator, version))
}

/// Systems that a Codex server runs on and that have a name in what it says.
const SYSTEMS: [&str; 3] = ["macos", "windows", "linux"];

/// How many reads a negotiation makes, all of them free and none of them changing anything: who is signed in, the settings seen from the Thread's folder, what a managed install requires, and the
/// voices that the build has.
pub const READS: u64 = 4;

/// The settings that send a call somewhere other than the vendor's own service, as the keys of `config.toml` name them.
pub const REALTIME_OVERRIDES: [&str; 3] = ["experimental_realtime_ws_base_url", "experimental_realtime_webrtc_call_base_url", "experimental_realtime_ws_model"];

pub struct Negotiation {
    thread: String,
    epoch: u64,
    originator: String,
    version: String,
    cwd: String,
    /// The number of the first read; the others follow it.
    first: u64,
    asked: u64,
    /// The answers, in the order that the reads are made: account, settings, requirements, voices.
    answers: [Option<Result<Value, String>>; READS as usize],
}

impl Negotiation {
    /// Checks what is known without asking: the record of what was shown, the place the Thread runs, the opt-in, the name, the version, the system and the folder. A call that fails here has sent nothing.
    pub fn begin(record: &Record, client_os: &str, mode: Mode, thread: Option<&str>, seen: &Seen, epoch: u64, first_id: u64) -> Result<Negotiation, Why> {
        if let Some(refusal) = record.refusal {
            return Err(Why::Refused(refusal));
        }
        if !record.allows(client_os) {
            return Err(Why::NotShown(record.missing(client_os)));
        }
        if mode == Mode::Shared {
            return Err(Why::SharedServer);
        }
        let thread = thread.filter(|thread| !thread.is_empty()).ok_or(Why::NoThread)?;
        if seen.experimental != Some(true) {
            return Err(Why::NoExperimentalApi);
        }
        let user_agent = seen.user_agent.as_deref().ok_or(Why::UnreadableVersion)?;
        let (originator, version) = originator_and_version(user_agent).ok_or(Why::UnreadableVersion)?;
        if originator != OUR_NAME {
            return Err(Why::ForeignIdentity(originator.to_string()));
        }
        match seen.client_name.as_deref() {
            Some(OUR_NAME) => {}
            Some(other) => return Err(Why::ForeignIdentity(other.to_string())),
            None => return Err(Why::Absent("who this connection says it is")),
        }
        if !record.versions(client_os).contains(&version) {
            return Err(Why::UnverifiedVersion(version.to_string()));
        }
        let host = seen.platform_os.as_deref().unwrap_or_default();
        if !SYSTEMS.contains(&host) {
            return Err(Why::UnsupportedHost(host.to_string()));
        }
        let cwd = seen.cwd.as_deref().filter(|cwd| std::path::Path::new(cwd).is_absolute()).ok_or(Why::Absent("the folder of the Thread"))?;
        Ok(Negotiation {
            thread: thread.to_string(),
            epoch,
            originator: originator.to_string(),
            version: version.to_string(),
            cwd: cwd.to_string(),
            first: first_id,
            asked: 0,
            answers: Default::default(),
        })
    }

    /// The next read to send. Each is a read that costs nothing and changes nothing.
    pub fn next_request(&mut self) -> Option<Value> {
        let request = match self.asked {
            0 => wire::account_read_request(self.first),
            1 => wire::config_read_request(self.first + 1, &self.cwd),
            2 => wire::requirements_read_request(self.first + 2),
            3 => wire::list_voices_request(self.first + 3),
            _ => return None,
        };
        self.asked += 1;
        Some(request)
    }

    /// Which of its reads an answer is to, by the number that it was sent with.
    fn slot(&self, id: &Value) -> Option<usize> {
        (0..READS).find(|n| *id == wire::live_id(self.first + n)).map(|n| n as usize)
    }

    /// Whether a line is the answer to one of its reads, and to nothing else that has a number of the same kind.
    pub fn owns(&self, line: &Value) -> bool {
        line.get("method").is_none() && self.slot(&line["id"]).is_some()
    }

    /// Takes in a line from the server; what is not the answer to one of its reads is left alone.
    pub fn hear(&mut self, line: &Value) {
        let Heard::Reply { id, outcome } = wire::hear(line) else { return };
        if let Some(slot) = self.slot(&id) {
            self.answers[slot] = Some(outcome);
        }
    }

    /// What was found, once every read is answered.
    pub fn outcome(&self) -> Option<Result<Ready, Why>> {
        self.answers.iter().all(Option::is_some).then(|| self.judge())
    }

    fn judge(&self) -> Result<Ready, Why> {
        let [Some(account), Some(config), Some(requirements), Some(voices)] = &self.answers else { return Err(Why::Absent("an answer")) };
        let account = account.as_ref().map_err(|_| Why::Absent("who is signed in"))?;
        let plan = match account.pointer("/account/type").and_then(Value::as_str) {
            None => return Err(Why::NoAccount),
            Some("apiKey") => return Err(Why::ApiKeyAccount),
            Some("chatgpt") => account.pointer("/account/planType").and_then(Value::as_str).filter(|plan| !plan.is_empty()).ok_or(Why::Absent("the plan of the account"))?,
            Some(_) => return Err(Why::Absent("what kind of account this is")),
        };
        settings(config)?;
        managed(requirements)?;
        let voices = voices.as_ref().map_err(|_| Why::Absent("which voices it has"))?;
        let v3: Vec<String> = voices.pointer("/voices/v3").and_then(Value::as_array).map(|list| list.iter().filter_map(|voice| voice.as_str().map(str::to_string)).collect()).unwrap_or_default();
        if v3.is_empty() {
            return Err(Why::Absent("any voice of the version that a call uses"));
        }
        Ok(Ready {
            thread: self.thread.clone(),
            epoch: self.epoch,
            print: Print { originator: self.originator.clone(), version: self.version.clone(), plan: plan.to_string(), voices: v3 },
        })
    }
}

/// The settings of Codex seen from the folder of the Thread: the provider is the vendor's own and not redefined, no address or model of the realtime service is overridden, and the sign-in is not
/// forced to anything but the person's own account. A setting that is not what a call was recorded on is a reason, and a server that cannot say is one too.
fn settings(answer: &Result<Value, String>) -> Result<(), Why> {
    let unsaid = || Why::Absent("the settings of Codex");
    let config = answer.as_ref().map_err(|_| unsaid())?.get("config").filter(|config| config.is_object()).ok_or_else(unsaid)?;
    if config["model_provider"].as_str().is_some_and(|provider| provider != "openai") {
        return Err(Why::Rerouted("model_provider"));
    }
    if config["model_providers"]["openai"].is_object() {
        return Err(Why::Rerouted("model_providers.openai"));
    }
    if let Some(key) = REALTIME_OVERRIDES.into_iter().find(|key| !config[*key].is_null()) {
        return Err(Why::Rerouted(key));
    }
    if config["forced_login_method"].as_str().is_some_and(|method| method != "chatgpt") {
        return Err(Why::Rerouted("forced_login_method"));
    }
    Ok(())
}

/// What a managed install requires (`null` where nothing is managed): the sign-in methods and the providers that it allows must include the person's own account and the vendor's own service, and a
/// requirement of where data may be kept is one that no call was shown to meet.
fn managed(answer: &Result<Value, String>) -> Result<(), Why> {
    let answer = answer.as_ref().map_err(|_| Why::Absent("what a managed install requires"))?;
    let Some(rules) = answer.get("requirements").filter(|rules| !rules.is_null()) else { return Ok(()) };
    let leaves_out = |key: &str, word: &str| rules[key].as_array().is_some_and(|list| !list.iter().any(|item| item == word));
    if leaves_out("allowedLoginMethods", "chatgpt") {
        return Err(Why::Managed("the sign-in methods that it allows"));
    }
    if leaves_out("allowedModelProviders", "openai") {
        return Err(Why::Managed("the providers that it allows"));
    }
    if rules["modelProvider"].as_str().is_some_and(|provider| provider != "openai") {
        return Err(Why::Managed("the provider that it requires"));
    }
    if !rules["enforceResidency"].is_null() {
        return Err(Why::Managed("where its data may be kept"));
    }
    Ok(())
}

/// A record in which everything is shown, for the systems and the version of the synthetic server: what the real records will be when a person has shown it all, and no real one is.
pub const ALL_SHOWN: Record = Record {
    agent: VendorId::Codex,
    refusal: None,
    shown: &[
        Shown { need: Need::Entitlement, os: None, versions: &[], source: "synthetic: a page that does not exist" },
        Shown { need: Need::Spend, os: None, versions: &[], source: "synthetic: a page that does not exist" },
        Shown { need: Need::Compatibility, os: Some("macos"), versions: &[VERSION], source: "synthetic: a run that did not happen" },
        Shown { need: Need::Media, os: Some("macos"), versions: &[], source: "synthetic: a component that does not exist" },
        Shown { need: Need::Device, os: Some("macos"), versions: &[], source: "synthetic: a microphone that is not there" },
        Shown { need: Need::Account, os: Some("macos"), versions: &[], source: "synthetic: an account that is not one" },
    ],
};

/// What the relay sees of a good server.
pub fn seen_of(profile: &Profile, experimental: bool) -> Seen {
    Seen {
        experimental: Some(experimental),
        client_name: Some(OUR_NAME.into()),
        user_agent: Some(profile.user_agent.clone()),
        platform_os: Some(profile.platform_os.into()),
        cwd: Some(CWD.into()),
    }
}

/// Runs a negotiation against a synthetic server: the reads are sent, and what it says is heard.
pub fn run(server: &mut StandIn, negotiation: Result<Negotiation, Why>) -> Result<Ready, Why> {
    let mut negotiation = negotiation?;
    while let Some(request) = negotiation.next_request() {
        server.handle(ADAPTER, &request);
        // Only the answers to its own reads are taken; what else is waiting to be said stays, in its order.
        let (ours, rest): (Vec<Value>, Vec<Value>) = server.outbox.drain(..).partition(|line| negotiation.owns(line));
        server.outbox.extend(rest);
        for line in ours {
            negotiation.hear(&line);
        }
    }
    negotiation.outcome().unwrap_or(Err(Why::Absent("an answer")))
}

fn good_server() -> StandIn {
    let mut server = StandIn::new(Profile::good(), "t1");
    server.initialize(ADAPTER, true);
    server.resume(ADAPTER);
    server
}

fn negotiate(server: &mut StandIn, mode: Mode, thread: Option<&str>, seen: &Seen) -> Result<Ready, Why> {
    run(server, Negotiation::begin(&ALL_SHOWN, "macos", mode, thread, seen, 0, 1))
}

#[test]
fn a_server_that_is_what_a_call_needs_is_negotiated_with_reads_that_cost_nothing() {
    let mut server = good_server();
    let seen = seen_of(&server.profile, true);
    let ready = negotiate(&mut server, Mode::Private, Some("t1"), &seen).expect("a good server");
    assert_eq!(ready.thread, "t1");
    assert_eq!(ready.print.version, VERSION);
    assert_eq!(ready.print.originator, OUR_NAME);
    assert_eq!(ready.print.plan, "plus");
    assert_eq!(ready.print.voices, ["juniper", "marin", "cove"]);
    // Who is signed in, the settings seen from the Thread's folder, what a managed install requires, and the voices that the build has (answered from the build, asking no account): nothing that
    // begins a call, feeds one or changes the Thread.
    assert_eq!(server.asked, ["account/read", "config/read", "configRequirements/read", "thread/realtime/listVoices"]);
    assert_eq!(server.received[1]["params"]["cwd"], CWD, "the settings were read from another folder than the Thread's");
    assert!(server.received[2].get("params").is_none(), "the request for the requirements takes no parameters");
    assert_eq!((server.starts, server.stops), (0, 0));
    assert!(!server.paid_path);
}

#[test]
fn what_nobody_has_shown_turns_a_call_off_before_a_word_is_sent() {
    // The record of Codex, as it is: nothing is shown, so no server is asked anything, whatever it says it is, and each system is told the same six things.
    let mut server = good_server();
    let seen = seen_of(&server.profile, true);
    let record = crate::vendors::native_live::record_of(VendorId::Codex).expect("the record of Codex");
    for os in ["macos", "windows", "linux"] {
        let negotiation = Negotiation::begin(record, os, Mode::Private, Some("t1"), &seen, 0, 1);
        assert_eq!(run(&mut server, negotiation), Err(Why::NotShown(Need::ALL.to_vec())), "{os}");
    }
    assert!(server.asked.is_empty(), "a call that is off asked {:?}", server.asked);
    // A record that shows all but one thing is not enough either, and says which.
    for missing in Need::ALL {
        let shown: Vec<Shown> = ALL_SHOWN.shown.iter().filter(|shown| shown.need != missing).map(|shown| Shown { need: shown.need, os: shown.os, versions: shown.versions, source: shown.source }).collect();
        let record = Record { agent: VendorId::Codex, refusal: None, shown: shown.leak() };
        assert_eq!(run(&mut server, Negotiation::begin(&record, "macos", Mode::Private, Some("t1"), &seen, 0, 1)), Err(Why::NotShown(vec![missing])), "{missing:?}");
    }
    // And a record that stops the surface for good stops it with everything shown.
    let stopped = Record { agent: VendorId::Omp, refusal: Some(Refusal::PresentsAsAnotherClient), shown: ALL_SHOWN.shown };
    assert_eq!(run(&mut server, Negotiation::begin(&stopped, "macos", Mode::Private, Some("t1"), &seen, 0, 1)), Err(Why::Refused(Refusal::PresentsAsAnotherClient)));
    assert!(server.asked.is_empty());
}

#[test]
fn what_the_relay_knows_without_asking_turns_a_call_off_and_nothing_is_sent() {
    let profile = Profile::good();
    let good = seen_of(&profile, true);
    let with = |change: &dyn Fn(&mut Seen)| {
        let mut seen = good.clone();
        change(&mut seen);
        seen
    };
    let cases: Vec<(&str, Mode, Option<&str>, Seen, Why)> = vec![
        ("a shared server", Mode::Shared, Some("t1"), good.clone(), Why::SharedServer),
        ("no Thread yet", Mode::Private, None, good.clone(), Why::NoThread),
        ("a blank Thread", Mode::Private, Some(""), good.clone(), Why::NoThread),
        ("no opt-in to the experimental interface", Mode::Private, Some("t1"), with(&|seen| seen.experimental = Some(false)), Why::NoExperimentalApi),
        ("an opt-in that was never seen", Mode::Private, Some("t1"), with(&|seen| seen.experimental = None), Why::NoExperimentalApi),
        ("a server that is another client's", Mode::Private, Some("t1"), with(&|seen| seen.user_agent = Some("Codex Desktop/0.1.0 (Mac OS 26.5.1; arm64) Codex".into())), Why::ForeignIdentity("Codex Desktop".into())),
        ("a client that named itself otherwise", Mode::Private, Some("t1"), with(&|seen| seen.client_name = Some("zed".into())), Why::ForeignIdentity("zed".into())),
        ("a client that was never heard to name itself", Mode::Private, Some("t1"), with(&|seen| seen.client_name = None), Why::Absent("who this connection says it is")),
        ("no user agent", Mode::Private, Some("t1"), with(&|seen| seen.user_agent = None), Why::UnreadableVersion),
        ("a user agent with no version", Mode::Private, Some("t1"), with(&|seen| seen.user_agent = Some("cursio (Mac OS)".into())), Why::UnreadableVersion),
        ("a version that was never run", Mode::Private, Some("t1"), with(&|seen| seen.user_agent = Some("cursio/0.174.0 (Mac OS; arm64)".into())), Why::UnverifiedVersion("0.174.0".into())),
        ("a system with no name", Mode::Private, Some("t1"), with(&|seen| seen.platform_os = Some("freebsd".into())), Why::UnsupportedHost("freebsd".into())),
        ("no system said", Mode::Private, Some("t1"), with(&|seen| seen.platform_os = None), Why::UnsupportedHost(String::new())),
        ("no folder of the Thread", Mode::Private, Some("t1"), with(&|seen| seen.cwd = None), Why::Absent("the folder of the Thread")),
        ("a folder that is not a whole path", Mode::Private, Some("t1"), with(&|seen| seen.cwd = Some("project".into())), Why::Absent("the folder of the Thread")),
    ];
    for (what, mode, thread, seen, why) in cases {
        let mut server = good_server();
        assert_eq!(negotiate(&mut server, mode, thread, &seen), Err(why), "{what}");
        assert!(server.asked.is_empty(), "{what}: a call that is off sent {:?}", server.asked);
    }
}

#[test]
fn the_account_and_the_voices_that_the_server_answers_turn_a_call_off_when_they_are_not_what_it_needs() {
    let seen = seen_of(&Profile::good(), true);
    let account = |value: Value| Profile { account: value, ..Profile::good() };
    let voices = |value: Option<Value>| Profile { voices: value, ..Profile::good() };
    let cases: Vec<(&str, Profile, Why)> = vec![
        ("an API key", account(serde_json::json!({"account": {"type": "apiKey"}, "requiresOpenaiAuth": false})), Why::ApiKeyAccount),
        ("nobody signed in", account(serde_json::json!({"account": null, "requiresOpenaiAuth": true})), Why::NoAccount),
        ("an account with no plan", account(serde_json::json!({"account": {"type": "chatgpt", "email": null}})), Why::Absent("the plan of the account")),
        ("a kind of account of a later version", account(serde_json::json!({"account": {"type": "somethingnew"}})), Why::Absent("what kind of account this is")),
        ("a server with no list of voices", voices(None), Why::Absent("which voices it has")),
        ("no voice of the version that a call uses", voices(Some(serde_json::json!({"voices": {"v1": ["cove"], "v2": ["marin"], "defaultV1": "cove", "defaultV2": "marin"}}))), Why::Absent("any voice of the version that a call uses")),
        ("an empty list for it", voices(Some(serde_json::json!({"voices": {"v1": [], "v2": [], "v3": [], "defaultV1": "cove", "defaultV2": "marin"}}))), Why::Absent("any voice of the version that a call uses")),
    ];
    for (what, profile, why) in cases {
        let mut server = StandIn::new(profile, "t1");
        server.initialize(ADAPTER, true);
        assert_eq!(negotiate(&mut server, Mode::Private, Some("t1"), &seen), Err(why), "{what}");
        // The reads were all that was sent, and a start never was.
        assert!(server.asked.iter().all(|method| READS_MADE.contains(&method.as_str())), "{what}: {:?}", server.asked);
        assert_eq!(server.starts, 0, "{what}");
    }
}

/// The requests that a negotiation makes, and no others.
const READS_MADE: [&str; 4] = ["account/read", "config/read", "configRequirements/read", "thread/realtime/listVoices"];

#[test]
fn settings_that_send_a_call_elsewhere_and_rules_that_a_managed_install_makes_turn_a_call_off() {
    let seen = seen_of(&Profile::good(), true);
    let config = |value: Value| Profile { config: Some(serde_json::json!({"config": value, "origins": {}})), ..Profile::good() };
    let requirements = |value: Value| Profile { requirements: Some(serde_json::json!({"requirements": value})), ..Profile::good() };
    let cases: Vec<(&str, Profile, Why)> = vec![
        ("another provider", config(serde_json::json!({"model_provider": "azure"})), Why::Rerouted("model_provider")),
        ("the vendor's own provider, redefined", config(serde_json::json!({"model_provider": "openai", "model_providers": {"openai": {"base_url": "http://proxy.invalid"}}})), Why::Rerouted("model_providers.openai")),
        ("another address for the stream", config(serde_json::json!({"experimental_realtime_ws_base_url": "wss://elsewhere.invalid"})), Why::Rerouted("experimental_realtime_ws_base_url")),
        ("another address for the call", config(serde_json::json!({"experimental_realtime_webrtc_call_base_url": "https://elsewhere.invalid"})), Why::Rerouted("experimental_realtime_webrtc_call_base_url")),
        ("another model for it", config(serde_json::json!({"experimental_realtime_ws_model": "other"})), Why::Rerouted("experimental_realtime_ws_model")),
        ("a sign-in forced to an API key", config(serde_json::json!({"forced_login_method": "api"})), Why::Rerouted("forced_login_method")),
        ("a sign-in forced to a method of a later version", config(serde_json::json!({"forced_login_method": "somethingnew"})), Why::Rerouted("forced_login_method")),
        ("settings that are not an object", Profile { config: Some(serde_json::json!({"config": null})), ..Profile::good() }, Why::Absent("the settings of Codex")),
        ("settings that cannot be read", Profile { config: None, ..Profile::good() }, Why::Absent("the settings of Codex")),
        ("sign-in methods that leave the account out", requirements(serde_json::json!({"allowedLoginMethods": ["api"]})), Why::Managed("the sign-in methods that it allows")),
        ("no sign-in method at all", requirements(serde_json::json!({"allowedLoginMethods": []})), Why::Managed("the sign-in methods that it allows")),
        ("providers that leave the vendor's out", requirements(serde_json::json!({"allowedModelProviders": ["azure"]})), Why::Managed("the providers that it allows")),
        ("a provider that is required", requirements(serde_json::json!({"modelProvider": "azure"})), Why::Managed("the provider that it requires")),
        ("a place where data may be kept", requirements(serde_json::json!({"enforceResidency": "us"})), Why::Managed("where its data may be kept")),
        ("requirements that cannot be read", Profile { requirements: None, ..Profile::good() }, Why::Absent("what a managed install requires")),
    ];
    for (what, profile, why) in cases {
        let mut server = StandIn::new(profile, "t1");
        server.initialize(ADAPTER, true);
        assert_eq!(negotiate(&mut server, Mode::Private, Some("t1"), &seen), Err(why), "{what}");
        assert!(server.asked.iter().all(|method| READS_MADE.contains(&method.as_str())), "{what}: {:?}", server.asked);
        assert_eq!(server.starts, 0, "{what}");
    }
    // What a managed install allows that includes the person's account and the vendor's service, or that says nothing of them, is no reason.
    let allowing = serde_json::json!({"allowedLoginMethods": ["chatgpt", "api"], "allowedModelProviders": ["openai"], "modelProvider": "openai", "allowedSandboxModes": ["read-only"]});
    for (what, profile) in [("rules that allow it", requirements(allowing)), ("nothing managed", requirements(Value::Null)), ("an empty set of rules", requirements(serde_json::json!({})))] {
        let mut server = StandIn::new(profile, "t1");
        server.initialize(ADAPTER, true);
        assert!(negotiate(&mut server, Mode::Private, Some("t1"), &seen).is_ok(), "{what}");
    }
}

#[test]
fn an_answer_that_is_not_to_one_of_its_reads_is_not_taken_for_one() {
    let seen = seen_of(&Profile::good(), true);
    let mut negotiation = Negotiation::begin(&ALL_SHOWN, "macos", Mode::Private, Some("t1"), &seen, 10, 5).expect("a good start");
    let first = negotiation.next_request().unwrap();
    assert_eq!(first["id"], "cursio-live-5");
    // The adapter's own request numbers, a number of ours that was not asked, and a notification: none is an answer.
    for stray in [serde_json::json!({"id": 5, "result": {"account": null}}), serde_json::json!({"id": "cursio-live-9", "result": {}}), serde_json::json!({"method": "account/updated", "params": {}})] {
        negotiation.hear(&stray);
    }
    assert_eq!(negotiation.outcome(), None);
    // One true answer of four is no outcome: the others are waited for.
    negotiation.hear(&serde_json::json!({"id": "cursio-live-5", "result": Profile::good().account}));
    assert_eq!(negotiation.outcome(), None, "a call was judged on one answer of four");
    for (number, method) in [(6, "config/read"), (7, "configRequirements/read"), (8, "thread/realtime/listVoices")] {
        let request = negotiation.next_request().unwrap();
        assert_eq!((request["id"].clone(), request["method"].as_str()), (serde_json::json!(format!("cursio-live-{number}")), Some(method)));
    }
    assert!(negotiation.next_request().is_none(), "four reads and no more");
}

#[test]
fn a_change_between_the_negotiation_and_the_start_is_found_and_names_what_changed() {
    let mut server = good_server();
    let seen = seen_of(&server.profile, true);
    let ready = negotiate(&mut server, Mode::Private, Some("t1"), &seen).unwrap();
    // The same server, asked again: nothing changed.
    assert_eq!(ready.changed_since(&negotiate(&mut server, Mode::Private, Some("t1"), &seen).unwrap()), None);
    // The plan of the account, the voices that are offered and the name of the server each move, one at a time. (The version is the one that was shown, so a new one is refused at the start of a
    // negotiation, `UnverifiedVersion`, and a change of it is only seen by a negotiation that began with the old one.)
    let mut plan = good_server();
    plan.profile.account = serde_json::json!({"account": {"type": "chatgpt", "planType": "pro"}});
    assert_eq!(ready.changed_since(&negotiate(&mut plan, Mode::Private, Some("t1"), &seen).unwrap()), Some("the plan of the account"));
    let mut fewer = good_server();
    fewer.profile.voices = Some(serde_json::json!({"voices": {"v1": [], "v2": [], "v3": ["cove"], "defaultV1": "cove", "defaultV2": "marin"}}));
    assert_eq!(ready.changed_since(&negotiate(&mut fewer, Mode::Private, Some("t1"), &seen).unwrap()), Some("the voices that the server offers"));
    let mut moved = ready.clone();
    moved.print.version = "9.9.8".into();
    assert_eq!(ready.changed_since(&moved), Some("the version of Codex"));
    moved.print.version = ready.print.version.clone();
    moved.print.originator = "Codex Desktop".into();
    assert_eq!(ready.changed_since(&moved), Some("the name the server reports"));
}

#[test]
fn every_reason_that_turns_a_call_off_has_words_of_its_own() {
    let reasons = [
        Why::Refused(Refusal::PresentsAsAnotherClient),
        Why::Refused(Refusal::NoPublicSurface),
        Why::NotShown(vec![Need::Spend, Need::Device]),
        Why::SharedServer,
        Why::NoThread,
        Why::NoExperimentalApi,
        Why::ForeignIdentity("Codex Desktop".into()),
        Why::UnreadableVersion,
        Why::UnverifiedVersion("0.174.0".into()),
        Why::UnsupportedHost("freebsd".into()),
        Why::NoAccount,
        Why::ApiKeyAccount,
        Why::Absent("which voices it has"),
        Why::Changed("the plan of the account"),
        Why::Rerouted("experimental_realtime_ws_base_url"),
        Why::Managed("where its data may be kept"),
    ];
    let words: Vec<String> = reasons.iter().map(Why::words).collect();
    for (reason, said) in reasons.iter().zip(&words) {
        assert!(said.starts_with("The ") && said.ends_with('.') && said.len() > 30, "{reason:?}: {said}");
    }
    let mut sorted = words.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), words.len(), "two reasons say the same words");
    // What is named in a reason is in its words.
    assert!(words[2].contains(Need::Spend.words()) && words[2].contains(Need::Device.words()));
    assert!(words[6].contains("Codex Desktop") && words[8].contains("0.174.0") && words[9].contains("freebsd"));
    assert!(words[14].contains("experimental_realtime_ws_base_url") && words[15].contains("where its data may be kept"));
}

#[test]
fn the_originator_and_the_version_are_read_from_a_user_agent_that_has_a_space_in_its_name() {
    assert_eq!(originator_and_version("cursio/0.174.0 (Mac OS 26.5.1; arm64) iTerm.app/3.5"), Some(("cursio", "0.174.0")));
    assert_eq!(originator_and_version("Codex Desktop/1.2.3 (Windows 11; x86_64) x"), Some(("Codex Desktop", "1.2.3")));
    assert_eq!(originator_and_version("codex_cli_rs/0.9.0"), Some(("codex_cli_rs", "0.9.0")));
    for none in ["", "cursio", "cursio/ (x)", "/1.0 (x)", " (x)"] {
        assert_eq!(originator_and_version(none), None, "{none:?}");
    }
}
