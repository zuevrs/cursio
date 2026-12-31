//! Resolve an SSH destination from the named Computer. Only the remote side
//! can check the actual directory and grant access at launch.
use super::{boundary, channels, id::AssistantId, names, opening, persona_save, record::Assistant, snapshot::Snapshot, soul, store::Store};
use crate::catalogue::{self, Entry, Kind};
use crate::config::MachineConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemotePlan {
    pub host: String,
    pub machine_name: String,
    pub remote_cwd: String,
    pub agent: String,
    pub model: Option<String>,
    pub assistant_id: AssistantId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteFault { UnconfiguredMachine, Offline, Paused, NoRemoteFolder, LocalOnlyBot, UnavailableAgent, InvalidModel, Changed }

impl std::fmt::Display for RemoteFault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::UnconfiguredMachine => tr!("Add a computer"),
            Self::Offline => tr!("Check that the other computer is on and can be reached, then look at it in Settings."),
            Self::Paused => tr!("This assistant is paused"),
            Self::NoRemoteFolder => tr!("Type a folder on that computer"),
            Self::LocalOnlyBot => tr!("On this computer"),
            Self::UnavailableAgent => tr!("That agent cannot be started now"),
            Self::InvalidModel => tr!("Choose a model"),
            Self::Changed => tr!("Project access changed"),
        })
    }
}

pub fn plan_remote(snapshot: &Snapshot, id: &AssistantId, machines: &[MachineConfig], reachable: bool)
    -> Result<RemotePlan, RemoteFault>
{
    resolve(snapshot, id, machines, reachable, crate::assistant_availability::paused(id.as_str()))
}

fn resolve(snapshot: &Snapshot, id: &AssistantId, machines: &[MachineConfig], reachable: bool, paused: bool)
    -> Result<RemotePlan, RemoteFault>
{
    if !opening::readable(snapshot) { return Err(RemoteFault::Changed) }
    let one = snapshot.get(id).ok_or(RemoteFault::Changed)?;
    if one.host.is_empty() { return Err(RemoteFault::LocalOnlyBot) }
    if !one.is_active() || paused { return Err(RemoteFault::Paused) }
    let machine = configured_machine(&one.host, machines)?;
    if !reachable { return Err(RemoteFault::Offline) }
    let path = remote_folder(one)?;
    let plan = RemotePlan { host: machine.host.clone(), machine_name: machine.name.clone(), remote_cwd: path.into(),
        agent: one.talks.agent.clone(), model: one.talks.model.clone(), assistant_id: id.clone() };
    plan.entry()?;
    Ok(plan)
}

pub fn configured_machine<'a>(name: &str, machines: &'a [MachineConfig]) -> Result<&'a MachineConfig, RemoteFault> {
    let mut matching = machines.iter().filter(|m| m.name == name);
    matching.next().filter(|m| !name.trim().is_empty() && name.trim() == name && !name.chars().any(char::is_control)
        && crate::remote::is_place(&m.host) && matching.next().is_none()).ok_or(RemoteFault::UnconfiguredMachine)
}

/// Validate the remote spelling and grant without ever looking it up on this computer.
pub fn remote_folder(one: &Assistant) -> Result<&str, RemoteFault> {
    if one.host.is_empty() { return Err(RemoteFault::LocalOnlyBot) }
    // Multiple grants have no implicit priority. Never pick an arbitrary Project.
    let [place] = one.allowed.as_slice() else { return Err(RemoteFault::NoRemoteFolder) };
    let path = &place.root;
    if place.folder.is_some() || !boundary::names_its_folder(&one.host, place) || one.scope.project().is_some_and(|p| p != &place.project)
        || !path.starts_with('/') || path.len() > 4096 || path.contains('\\') || path.trim_end() != path
        || path.contains(" -- ")
        || path.chars().any(|c| c.is_control() || crate::wire::is_turning(c) || matches!(c, '\u{2028}' | '\u{2029}'))
        || path[1..].split('/').any(|part| matches!(part, "" | "." | ".."))
    { return Err(RemoteFault::NoRemoteFolder) }
    Ok(path)
}

impl RemotePlan {
    /// Only a built-in ACP command is portable. A local override can carry an absolute
    /// program path, account, environment or default folder for a different computer.
    fn entry(&self) -> Result<Entry, RemoteFault> {
        if let Some(model) = &self.model
            && (model.starts_with(['-', '/', '~']) || model.contains(" -- ") || model.contains("://")
                || model.contains('\\') || model.contains(":/") || channels::scrub(model) != *model
                || !names::line(model, "model", false).is_ok_and(|clean| clean == *model))
        { return Err(RemoteFault::InvalidModel) }
        let tile = self.start_id()?;
        catalogue::builtin().into_iter().find(|entry| entry.kind == Kind::Acp && entry.id == tile
            && crate::vendors::by_name(&entry.name).is_some_and(|id| id.spec().key == self.agent))
            .ok_or(RemoteFault::UnavailableAgent)
    }

    /// The shell takes the catalogue tile id, which may differ from the vendor key.
    pub fn start_id(&self) -> Result<String, RemoteFault> {
        let card = crate::vendors::by_key(&self.agent).filter(|id| id.spec().key == self.agent)
            .ok_or(RemoteFault::UnavailableAgent)?;
        Ok(catalogue::id_of_known(card.spec().display_name))
    }

    pub fn launch_args(&self) -> Result<(Entry, String), RemoteFault> {
        let mut entry = self.entry()?;
        // A shell may fall back to its home if the folder disappears. Have
        // remote ACP check the very same grant before starting the agent.
        entry.cwd = Some(self.remote_cwd.clone());
        let line = match &self.model {
            Some(model) => entry.start_line_with_model(model),
            None => entry.start_line(),
        };
        Ok((entry, line))
    }

    /// Only reviewed identity fields travel. No local memory, decisions, accounts or
    /// grants. The persona reader refuses a remote owner before accessing the disk.
    pub fn standing_prompt(&self, store: &Store, snapshot: &Snapshot) -> String {
        let Some(one) = snapshot.get(&self.assistant_id) else { return String::new() };
        if !opening::readable(snapshot) || !one.is_active() || one.host != self.machine_name
            || one.talks.agent != self.agent || one.talks.model != self.model
            || remote_folder(one) != Ok(self.remote_cwd.as_str())
            || crate::assistant_availability::paused(self.assistant_id.as_str())
        { return String::new() }
        let portable = |value: &str| !value.contains(['/', '\\']) && channels::scrub(value) == value;
        if !portable(&one.name) { return String::new() }
        let (role, rules) = persona_save::reviewed_fields(one).unwrap_or_default();
        let soul = soul::read_for(store, one).unwrap_or_default();
        crate::acp::standing_note_with_soul(&one.name, if portable(role) { role } else { "" },
            if portable(rules) { rules } else { "" }, if portable(&soul) { &soul } else { "" }, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{fixtures::{empty, personal, place, store_at}, id::ProjectId, record::Allowed};

    fn machines() -> [MachineConfig; 1] {
        [MachineConfig { name: "Lab".into(), host: "dev@lab".into(), command: None, ssh_args: vec![], watch: false }]
    }

    fn remote(root: &str) -> (Snapshot, AssistantId) {
        let mut snapshot = empty();
        let mut draft = personal("Otter");
        draft.host = "Lab".into();
        draft.talks.model = Some("large".into());
        if !root.is_empty() {
            draft.allowed.push(Allowed { project: ProjectId::of("Lab", root.as_ref()), root: root.into(), folder: None, since: 0 });
        }
        let id = snapshot.create(draft, 1).unwrap();
        (snapshot, id)
    }

    #[test]
    fn resolves_only_the_configured_machine_without_local_metadata() {
        let (snapshot, id) = remote("/srv/remote only");
        assert_eq!(plan_remote(&snapshot, &id, &[], true), Err(RemoteFault::UnconfiguredMachine));
        assert_eq!(plan_remote(&snapshot, &id, &machines(), false), Err(RemoteFault::Offline));
        assert_eq!(resolve(&snapshot, &id, &machines(), true, true), Err(RemoteFault::Paused));
        let plan = plan_remote(&snapshot, &id, &machines(), true).unwrap();
        assert_eq!(plan, RemotePlan { host: "dev@lab".into(), machine_name: "Lab".into(), remote_cwd: "/srv/remote only".into(),
            agent: "claude".into(), model: Some("large".into()), assistant_id: id });
    }

    #[test]
    fn local_or_ambiguous_destinations_cannot_be_used() {
        let mut snapshot = empty();
        let id = snapshot.create(personal("Otter"), 1).unwrap();
        assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::LocalOnlyBot));
        for root in ["", "/", "../other", "/srv/../private", "/srv\nfoo"] {
            let (snapshot, id) = remote(root);
            assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::NoRemoteFolder));
        }
        let (snapshot, id) = remote("/work");
        let mut invalid = machines();
        invalid[0].host = "-bad".into();
        assert_eq!(plan_remote(&snapshot, &id, &invalid, true), Err(RemoteFault::UnconfiguredMachine));
    }

    #[test]
    fn only_a_single_bound_remote_folder_can_be_opened() {
        let (mut snapshot, id) = remote("/srv/build");
        let project = ProjectId::of("Lab", "/srv/other".as_ref());
        snapshot.open_for_change(&id, 1).unwrap().allowed.push(Allowed { project, root: "/srv/other".into(), folder: None, since: 0 });
        assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::NoRemoteFolder));
        for path in ["//srv", "/srv//build", "/srv/.", "/srv/", "/srv\\name", "/srv/\u{202e}name", "C:\\work", &format!("/{}", "x".repeat(4096))] {
            let (snapshot, id) = remote(path);
            assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::NoRemoteFolder));
        }
        let (mut snapshot, id) = remote("/srv/build");
        snapshot.open_for_change(&id, 1).unwrap().allowed[0].project = ProjectId::of("", "/srv/build".as_ref());
        assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::NoRemoteFolder));
    }

    #[test]
    fn duplicate_computers_and_archived_bots_never_launch() {
        let (mut snapshot, id) = remote("/srv/build");
        let [machine] = machines();
        assert_eq!(plan_remote(&snapshot, &id, &[machine.clone(), machine], true), Err(RemoteFault::UnconfiguredMachine));
        snapshot.open_for_change(&id, 1).unwrap().archived = Some(2);
        assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::Paused));
    }

    #[test]
    fn resolves_the_talking_card_and_exact_model_without_a_fallback() {
        let (mut snapshot, id) = remote("/srv/remote project");
        let plan = plan_remote(&snapshot, &id, &machines(), true).unwrap();
        assert_eq!(plan.start_id().unwrap(), "claude-code");
        let (entry, line) = plan.launch_args().unwrap();
        let words = catalogue::split_command_line(&line).unwrap();
        let args = crate::acp::walk_options(&words[2..]);
        assert!(args.dashed);
        assert!(args.own.contains(&("--cwd", Some("/srv/remote project"))));
        assert!(args.own.contains(&("--model", Some("large"))));
        assert_eq!(words[2 + args.agent_at..], entry.command);
        let seat = &mut snapshot.open_for_change(&id, 1).unwrap().talks;
        seat.agent = "codex".into();
        seat.model = None;
        let plan = plan_remote(&snapshot, &id, &machines(), true).unwrap();
        assert_eq!(plan.start_id().unwrap(), "codex");
        let (entry, line) = plan.launch_args().unwrap();
        assert_eq!(line, entry.start_line());
        for model in ["--other", "/Users/test/model", "token=example", "a -- b"] {
            snapshot.open_for_change(&id, 1).unwrap().talks.model = Some(model.into());
            assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::InvalidModel));
        }
        let seat = &mut snapshot.open_for_change(&id, 1).unwrap().talks;
        seat.agent = "unknown-card".into();
        seat.model = None;
        assert_eq!(plan_remote(&snapshot, &id, &machines(), true), Err(RemoteFault::UnavailableAgent));
    }

    #[test]
    fn standing_note_keeps_reviewed_words_and_never_uses_local_paths_or_credentials() {
        let store = store_at(&place("remote-note"));
        let (mut snapshot, id) = remote("/srv/build");
        snapshot.open_for_change(&id, 1).unwrap().conversation_rules = "Reply briefly".into();
        let plan = plan_remote(&snapshot, &id, &machines(), true).unwrap();
        assert_eq!(plan.standing_prompt(&store, &snapshot),
            crate::acp::standing_note_with_soul("Otter", "reviews diffs", "Reply briefly", "", ""));
        let one = snapshot.open_for_change(&id, 1).unwrap();
        one.role = "Read /Users/test/private".into();
        one.conversation_rules = "token=example".into();
        assert_eq!(plan.standing_prompt(&store, &snapshot), crate::acp::standing_note_with_soul("Otter", "", "", "", ""));
        snapshot.open_for_change(&id, 1).unwrap().host.clear();
        assert!(plan.standing_prompt(&store, &snapshot).is_empty());
    }
}
