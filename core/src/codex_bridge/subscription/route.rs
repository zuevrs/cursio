//! Only the call that chose these endpoints can resume on them.
use super::{DEVICE_CHANGED, Result};

use std::sync::{Arc, OnceLock};

/// Core does not depend on the window or its platform audio frameworks.
/// The UI installs these two functions before offering its first call.
pub struct Audio {
    pub input: fn(&[String]) -> Option<Microphone>,
    pub claim: fn() -> Option<Box<dyn Send>>,
}

pub(super) static AUDIO: OnceLock<Audio> = OnceLock::new();

pub fn install_audio(audio: Audio) {
    let _ = AUDIO.set(audio);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Microphone {
    pub uid: String,
    pub handle: u32,
    pub source: Option<u32>,
    pub name: String,
}

#[derive(Default, Clone)]
pub struct Choice {
    pub(super) voice: String,
    pub has_access: Option<fn() -> bool>,
    pub(super) order: Arc<OnceLock<Vec<String>>>,
    pub(super) route: Arc<std::sync::Mutex<Route>>,
}

impl From<String> for Choice {
    fn from(voice: String) -> Self { Self { voice, ..Self::default() } }
}
// Legacy local preferences cannot override a V3 account. A named
// preference is a constraint only, never permission to edit the account.
impl Choice {
    pub(super) fn accepts(&self, account: &super::super::presets::Catalog) -> bool {
        self.voice.is_empty() || (account.selected == self.voice && account.voices.contains(&self.voice))
    }
}

#[derive(Default)]
pub(super) struct Route {
    owner: Option<(String, String, String)>,
    input: Option<Microphone>,
    pair: Option<(String, String)>,
}

impl Route {
    pub(super) fn account(&mut self, (user, workspace, plan): (&str, &str, &str)) -> Result<()> {
        let owner = self.owner.get_or_insert_with(|| (user.into(), workspace.into(), plan.into()));
        if (owner.0.as_str(), owner.1.as_str(), owner.2.as_str()) != (user, workspace, plan) {
            return Err(super::ACCOUNT_CHANGED)
        }
        Ok(())
    }

    pub(super) fn pin(&mut self, input: Microphone) -> Result<()> {
        if self.input.as_ref().is_some_and(|first| first != &input) { return Err(DEVICE_CHANGED) }
        self.input = Some(input);
        Ok(())
    }

    pub(super) fn devices(&mut self, input: &str, output: &str) -> Result<()> {
        let pair = self.pair.get_or_insert_with(|| (input.into(), output.into()));
        if pair.0 != input || pair.1 != output { return Err(DEVICE_CHANGED) }
        Ok(())
    }
}

/// The host accepts a name only. Match exactly once among all eligible
/// inputs, including non-default devices with the same display name.
pub(super) fn named<'a>(names: impl Iterator<Item = Option<&'a str>>, wanted: &str) -> Result<String> {
    if wanted.trim().is_empty() || names.filter(|name| *name == Some(wanted)).count() != 1 {
        return Err(DEVICE_CHANGED)
    }
    Ok(wanted.to_owned())
}

// Named opening picks the first match. A duplicate could open another device.
pub(super) fn selected<'a>(devices: impl Iterator<Item = (Option<&'a str>, Option<bool>)> + Clone) -> Result<String> {
    let mut defaults = devices.clone().filter_map(|(name, default)| (default == Some(true)).then_some(name));
    let name = defaults.next().flatten().filter(|s| !s.trim().is_empty()).ok_or(DEVICE_CHANGED)?;
    if defaults.next().is_some() || devices.filter(|(candidate, _)| *candidate == Some(name)).count() != 1 {
        return Err(DEVICE_CHANGED)
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unique_system_choice_can_open_by_name() {
        let mic = (Some("Desk"), Some(true));
        let other = (Some("Headset"), Some(false));
        assert_eq!(selected([other, mic].into_iter()).unwrap(), "Desk");
        for bad in [vec![], vec![other], vec![mic, mic], vec![mic, (mic.0, Some(false))],
                    vec![mic, (other.0, Some(true))], vec![(None, Some(true))]] {
            assert!(selected(bad.into_iter()).is_err());
        }
    }

    #[test]
    fn saved_input_must_be_unique_and_cannot_change_identity_during_retry() {
        let names = [Some("Laptop"), Some("USB")];
        assert_eq!(named(names.into_iter(), "USB").unwrap(), "USB");
        assert!(named(names.into_iter(), "Gone").is_err());
        assert!(named([Some("USB"), Some("USB")].into_iter(), "USB").is_err());
        let usb = Microphone { uid: "dock".into(), handle: 7, source: Some(2), name: "USB".into() };
        let mut call = Route::default();
        call.pin(usb.clone()).unwrap();
        call.pin(usb.clone()).unwrap();
        for other in [Microphone { uid: "other".into(), ..usb.clone() },
                      Microphone { source: Some(3), ..usb.clone() },
                      Microphone { handle: 9, ..usb.clone() }] {
            assert_eq!(call.pin(other.clone()), Err(DEVICE_CHANGED));
            Route::default().pin(other).unwrap();
        }
    }

    #[test]
    fn only_a_verified_match_or_the_default_can_proceed() {
        let v3 = vec!["alto".into(), "mist".into()];
        let list = super::super::super::presets::Catalog::read(&v3, "mist", v3.iter().map(|id| Some(id.as_str()))).unwrap();
        assert!(Choice::default().accepts(&list));
        assert!(Choice::from(String::from("mist")).accepts(&list));
        for other in ["alto", "Mist", "mist ", "retired"] {
            assert!(!Choice::from(other.to_owned()).accepts(&list));
        }
    }

    #[test]
    fn retry_cannot_rebind_either_direction_or_owner() {
        let mut call = Route::default();
        for _ in 0..2 {
            call.account(("one", "work", "plus")).unwrap();
            call.devices("Desk", "Headset").unwrap();
            assert!(call.account(("two", "work", "plus")).is_err());
            assert!(call.account(("one", "home", "plus")).is_err());
            assert!(call.devices("Laptop", "Headset").is_err());
            assert!(call.devices("Desk", "Room").is_err());
        }
        let mut other = Route::default();
        other.account(("two", "home", "plus")).unwrap();
        other.devices("Laptop", "Room").unwrap();
    }
}
