use super::*;
use crate::speech::{local::catalogue::Platform, providers};
use crate::voice::turns::Pause;

pub(super) fn can_switch(snapshot: &Snapshot) -> bool {
    snapshot.kept.is_none() && snapshot.saying.is_none()
        && matches!(snapshot.phase, Phase::Idle | Phase::Paused(Pause::Device | Pause::Permission | Pause::Person))
}

pub(super) fn row(current: Provider, cloud: Option<&crate::config::voice_provider::CloudInput>, enabled: bool) -> Row {
    let choices = providers::registry(Platform::this()).filter(|p| p.selectable_input(cloud)).map(|to| {
        let label = to.label();
        Choice {
            name: name_of("input", label),
            label: if matches!(to, Provider::External(_)) { tr_f!("Send audio to {provider}", provider = label) } else { label.to_owned() },
            ticked: Some(to == current),
            enabled,
            note: (!enabled).then(|| tr!("When idle")),
            event: CallPanelEvent::Choose(CallChoice::Input { from: current, to }),
        }
    }).collect();
    Row::List { name: "input", label: tr_f!("Transcribe with {provider}", provider = current.label()), choices }
}

#[cfg(test)]
mod provider_tests;
