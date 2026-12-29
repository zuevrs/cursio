//! The selected input can change independently of the output. A lost
//! connection stays invalid until the driver explicitly selects a new one.
type Endpoint = (String, Option<u32>);

#[derive(Default)]
pub(in crate::voice::turns) struct Selection {
    read: Option<Box<dyn Fn() -> Option<Endpoint>>>,
    #[cfg(target_os = "macos")]
    routes: Option<super::mac::InputRoutes>,
    #[cfg(windows)]
    order: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    selected: Option<Endpoint>,
}

impl Selection {
    pub fn system() -> Self {
        #[cfg(target_os = "macos")]
        if !cfg!(feature = "offscreen") {
            let routes = super::mac::InputRoutes::default();
            let order = routes.order.clone();
            let read = Box::new(move || super::input_id(&order.borrow()));
            return Self { read: Some(read), routes: Some(routes), selected: None };
        }
        #[cfg(windows)]
        if !cfg!(feature = "offscreen") {
            let mut selection = Self::default();
            let order = selection.order.clone();
            selection.read = Some(Box::new(move || super::input_id(&order.borrow())));
            return selection;
        }
        Self::default()
    }

    #[cfg(test)]
    pub fn new(read: fn() -> Option<Endpoint>) -> Self {
        Self { read: Some(Box::new(read)), ..Self::default() }
    }

    #[cfg(target_os = "macos")]
    pub fn routes(&self) -> Option<Box<dyn super::Routes>> {
        Some(Box::new(self.routes.clone()?))
    }

    #[cfg(target_os = "macos")]
    pub fn set_priority(&mut self, order: &[String]) {
        let Some(routes) = &self.routes else { return };
        let mut saved = routes.order.borrow_mut();
        if saved.as_slice() != order { *saved = order.to_vec(); }
    }

    #[cfg(windows)]
    pub fn set_priority(&mut self, order: &[String]) {
        let mut saved = self.order.borrow_mut();
        if saved.as_slice() != order { *saved = order.to_vec(); }
    }

    pub fn select(&mut self) {
        self.selected = self.read.as_ref().and_then(|read| read());
    }

    pub fn check(&mut self) -> bool {
        let Some(read) = &self.read else { return true };
        let Some(selected) = &self.selected else { return false };
        if read().as_ref() == Some(selected) {
            return true;
        }
        self.disconnect();
        false
    }

    pub fn disconnect(&mut self) {
        self.selected = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::Heard;
    use crate::voice::turns::tests::fixtures::{AGENTS, Rig, hands_free_config};
    use crate::voice::turns::{MicEvent, Pause, Phase};
    use std::cell::RefCell;

    thread_local! {
        static DEVICE: RefCell<Option<Endpoint>> = const { RefCell::new(None) };
    }

    fn current() -> Option<Endpoint> {
        DEVICE.with(|device| device.borrow().clone())
    }

    #[test]
    fn a_ready_fallback_and_returning_usb_each_require_a_fresh_capture() {
        use crate::voice::turns::Notice;
        let mut rig = Rig::new(AGENTS[0], hands_free_config());
        DEVICE.replace(Some(("11:usb".into(), None)));
        rig.turns.input = Selection::new(current);
        rig.turns.listen(rig.at(0));
        for (ms, device) in [(100, "4:laptop"), (400, "35:usb")] {
            let old = rig.mic.borrow().last();
            DEVICE.replace(Some((device.into(), None)));
            rig.mic.borrow_mut().events.push(MicEvent::Heard(old, Heard::Said("old".into())));
            assert!(rig.turns.tick(rig.at(ms)).is_none());
            let paused = rig.snap(ms);
            assert_eq!(paused.phase, Phase::Paused(Pause::Device));
            assert_eq!(paused.notice, Some(Notice::Failed(crate::voice::turns::mic::gone())));
            assert!(paused.kept.is_none());
            assert_eq!(rig.mic.borrow().last(), old);
            assert!(rig.turns.replacement_ready());
            rig.turns.resume(rig.at(ms + 100));
            rig.turns.tick(rig.at(ms + 150));
            assert_ne!(rig.mic.borrow().last(), old);
            assert_eq!(rig.snap(ms + 150).phase, Phase::Listening);
            assert_eq!(rig.turns.input.selected, current());
        }
        rig.turns.end(rig.at(800));
    }

    #[test]
    fn changing_input_rejects_the_final_batch_and_resume_uses_a_fresh_capture() {
        for agent in AGENTS {
            DEVICE.replace(Some(("dock".into(), Some(7))));
            let mut rig = Rig::new(agent, hands_free_config());
            rig.turns.input = Selection::new(current);
            rig.turns.listen(rig.at(0));
            for (round, replacement) in [Some(("dock".into(), Some(12))), None, Some(("headset".into(), None))].into_iter().enumerate() {
                let at = 1000 * round as u64;
                assert_eq!(rig.snap(at).phase, Phase::Listening);
                let old = rig.mic.borrow().last();
                DEVICE.replace(replacement);
                rig.mic.borrow_mut().events.extend([
                    MicEvent::Heard(old, Heard::Words("unverified".into())),
                    MicEvent::Heard(old, Heard::Said("unverified".into())),
                ]);
                assert!(rig.turns.tick(rig.at(at + 100)).is_none());
                assert_eq!(rig.snap(at + 100).phase, Phase::Paused(Pause::Device));
                assert!(rig.snap(at + 100).kept.is_none());
                let count = rig.mic.borrow().opened.len();
                DEVICE.replace(Some((format!("selected-{round}"), None)));
                assert!(rig.turns.tick(rig.at(at + 400)).is_none());
                assert_eq!(rig.mic.borrow().opened.len(), count);
                rig.turns.resume(rig.at(at + 500));
                rig.turns.tick(rig.at(at + 600));
                assert_ne!(old, rig.mic.borrow().last());
                rig.mic.borrow_mut().events.push(MicEvent::Heard(old, Heard::Said("late".into())));
                assert!(rig.turns.tick(rig.at(at + 700)).is_none());
            }
            let words = format!("Review section {}", rig.mic.borrow().last().number());
            assert!(rig.hear(3500, Heard::Words(words.clone())).is_none());
            assert!(rig.turns.tick(rig.at(4700)).is_none());
            assert!(rig.turns.tick(rig.at(6700)).is_none());
            let sent = rig.hear(6800, Heard::Said(words.clone())).expect("new input");
            assert_eq!(sent.text, words);
            assert!(rig.turns.tick(rig.at(6900)).is_none());
            rig.turns.end(rig.at(7000));
        }
    }

    #[test]
    fn an_automatic_reopen_cannot_authorize_a_replacement_input() {
        for agent in AGENTS {
            DEVICE.replace(Some(("desk".into(), None)));
            let mut rig = Rig::new(agent, hands_free_config());
            rig.turns.input = Selection::new(current);
            rig.turns.listen(rig.at(0));
            let old = rig.mic.borrow().last();
            rig.turns.mic_taken(true, rig.at(350));
            assert!(!rig.snap(350).listening);
            DEVICE.replace(Some(("monitor".into(), None)));
            // Dictation released the device. The armed call normally
            // reopens on its own, without a new press from the person.
            rig.turns.mic_taken(false, rig.at(1250));
            assert!(rig.turns.tick(rig.at(1750)).is_none());
            assert_eq!(rig.snap(1750).phase, Phase::Paused(Pause::Device));
            assert_eq!(rig.mic.borrow().opened, [old]);
            assert!(rig.turns.tick(rig.at(5000)).is_none());
            rig.turns.end(rig.at(6000));
        }
    }

    #[test]
    fn a_new_press_after_loss_does_not_extend_the_previous_key_hold() {
        for agent in AGENTS {
            let mut rig = Rig::new(agent, Default::default());
            DEVICE.replace(Some(("first".into(), None)));
            rig.turns.input = Selection::new(current);
            rig.turns.key_down(false, false, rig.at(0));
            let first = rig.mic.borrow().last();
            DEVICE.replace(None);
            rig.turns.key_up(rig.at(800));
            assert!(rig.hear(900, Heard::Said("old".into())).is_none());
            DEVICE.replace(Some(("replacement".into(), None)));
            rig.turns.key_down(true, false, rig.at(950));
            assert_eq!(rig.mic.borrow().opened, [first]);
            rig.turns.key_down(false, false, rig.at(1200));
            assert_ne!(rig.mic.borrow().last(), first);
            let answer = format!("Inspect {}", rig.mic.borrow().last().number());
            rig.hear(1600, Heard::Words(answer.clone()));
            assert!(rig.turns.key_up(rig.at(2200)).is_none());
            let sent = rig.hear(2300, Heard::Said(answer.clone())).unwrap();
            assert_eq!(sent.text, answer);
            rig.turns.end(rig.at(2500));
        }
    }

    #[test]
    fn retry_without_an_input_stays_paused_and_a_new_binding_rejects_the_previous_call() {
        use crate::voice::turns::tests::fixtures::{binding, open_look};

        for (i, agent) in AGENTS.into_iter().enumerate() {
            let mut rig = Rig::new(agent, hands_free_config());
            rig.turns.input = Selection::new(current);
            DEVICE.replace(None);
            rig.turns.listen(rig.at(0));
            assert_eq!(rig.snap(0).phase, Phase::Paused(Pause::Device));
            rig.turns.resume(rig.at(120));
            assert!(rig.turns.tick(rig.at(300)).is_none());
            assert_eq!(rig.snap(300).phase, Phase::Paused(Pause::Device));
            assert!(rig.mic.borrow().opened.is_empty());
            DEVICE.replace(Some(("line".into(), None)));
            assert!(rig.turns.tick(rig.at(900)).is_none());
            assert!(rig.mic.borrow().opened.is_empty());
            rig.turns.resume(rig.at(1000));
            rig.turns.tick(rig.at(1200));
            let old = rig.mic.borrow().last();
            let next = AGENTS[(i + 1) % AGENTS.len()];
            DEVICE.replace(Some(("array".into(), Some(2))));
            rig.turns.start(binding(next), hands_free_config(), open_look(next), rig.at(2000)).unwrap();
            rig.turns.listen(rig.at(2100));
            let new = rig.mic.borrow().last();
            assert_ne!(new.call(), old.call());
            rig.mic.borrow_mut().events.extend([
                MicEvent::Lost(old, String::new()),
                MicEvent::Heard(old, Heard::Said("late".into())),
            ]);
            assert!(rig.turns.tick(rig.at(2300)).is_none());
            assert_eq!(rig.snap(2300).phase, Phase::Listening);
            assert!(rig.snap(2300).kept.is_none());
            assert_eq!(rig.turns.binding(), Some(&binding(next)));
            rig.turns.end(rig.at(2400));
        }
    }

    #[test]
    fn a_loss_from_the_driver_blocks_a_same_id_reopen_even_after_a_fast_reconnect() {
        for agent in AGENTS {
            DEVICE.replace(Some(("wired".into(), None)));
            let mut rig = Rig::new(agent, hands_free_config());
            rig.turns.input = Selection::new(current);
            rig.turns.listen(rig.at(0));
            let old = rig.mic.borrow().last();
            rig.mic.borrow_mut().events.push(MicEvent::Lost(old, crate::voice::turns::mic::gone()));
            assert!(rig.turns.tick(rig.at(800)).is_none());
            assert_eq!(rig.snap(800).phase, Phase::Paused(Pause::Device));
            assert!(!rig.turns.input.check());
            assert!(rig.turns.tick(rig.at(2900)).is_none());
            assert_eq!(rig.mic.borrow().opened, [old]);
            rig.turns.resume(rig.at(3100));
            rig.turns.tick(rig.at(3300));
            assert_ne!(rig.mic.borrow().last(), old);
            assert_eq!(rig.snap(3300).phase, Phase::Listening);
            rig.turns.end(rig.at(3500));
        }
    }

    #[test]
    fn a_missing_selection_cannot_follow_the_default_or_borrow_another_calls_retry() {
        DEVICE.replace(None);
        let mut first = Selection::new(current);
        first.select();
        DEVICE.replace(Some(("line".into(), None)));
        let mut other = Selection::new(current);
        other.select();
        assert!(!first.check());
        assert!(other.check());
        first.select();
        assert!(first.check());
        first.disconnect();
        assert!(!first.check());
        assert!(other.check());
    }
}
