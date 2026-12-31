//! Resolve an SSH destination from the named Computer. Only the remote side
//! can check the actual directory and grant access at launch.
use super::{boundary, id::AssistantId, snapshot::Snapshot};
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
pub enum RemoteFault { UnconfiguredMachine, Offline, Paused, NoRemoteFolder, LocalOnlyBot }

impl std::fmt::Display for RemoteFault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::UnconfiguredMachine => tr!("Computer unavailable"),
            Self::Offline => tr!("Check that the other computer is on and can be reached, then look at it in Settings."),
            Self::Paused => tr!("This assistant is paused"),
            Self::NoRemoteFolder => tr!("Type a folder on that computer"),
            Self::LocalOnlyBot => tr!("On this computer"),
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
    let one = snapshot.get(id).ok_or(RemoteFault::LocalOnlyBot)?;
    if !one.is_active() || paused { return Err(RemoteFault::Paused) }
    if one.host.is_empty() { return Err(RemoteFault::LocalOnlyBot) }
    let mut matching = machines.iter().filter(|m| m.name == one.host);
    let machine = matching.next().filter(|m| crate::remote::is_place(&m.host) && matching.next().is_none())
        .ok_or(RemoteFault::UnconfiguredMachine)?;
    if !reachable { return Err(RemoteFault::Offline) }
    // Multiple grants have no implicit priority. Never pick an arbitrary Project.
    let [place] = one.allowed.as_slice() else { return Err(RemoteFault::NoRemoteFolder) };
    let path = &place.root;
    if !boundary::names_its_folder(&one.host, place) || one.scope.project().is_some_and(|p| p != &place.project)
        || !path.starts_with('/') || path.len() > 4096 || path.contains('\\') || path.chars().any(char::is_control)
        || path[1..].split('/').any(|part| matches!(part, "" | "." | ".."))
    { return Err(RemoteFault::NoRemoteFolder) }
    Ok(RemotePlan { host: machine.host.clone(), machine_name: machine.name.clone(), remote_cwd: path.clone(),
        agent: one.talks.agent.clone(), model: one.talks.model.clone(), assistant_id: id.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{fixtures::{empty, personal}, id::ProjectId, record::Allowed};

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
}
