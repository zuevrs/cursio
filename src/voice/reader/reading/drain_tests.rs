use super::*;

#[derive(Default)]
struct Delayed {
    live: Option<SpeechId>,
    receipt: Option<(SpeechId, Spoke)>,
}

impl Speaker for Delayed {
    fn speak(&mut self, id: SpeechId, _: &str, _: &str) -> Result<(), NoVoice> {
        assert!(self.live.replace(id).is_none());
        self.receipt = Some((id, Spoke::Finished));
        Ok(())
    }
    fn stop(&mut self, id: SpeechId) { assert_eq!(self.live.take(), Some(id)); }
    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> { self.receipt.take().into_iter().collect() }
    fn busy(&self) -> bool { self.live.is_some() }
}

#[test]
fn the_reader_waits_for_the_device_after_synthesis_and_restarts_a_cut_tail() {
    let mut voice = Delayed::default();
    let mut reading = Reading::new(&Passage::of("Готово, обе кнопки нажаты.", ""), 0).unwrap();
    reading.begin(&mut voice);
    let old = voice.live.unwrap();
    assert!(!reading.tick(&mut voice));
    reading.pause(&mut voice);
    assert_eq!(reading.stage(), &Stage::Paused);
    reading.resume(&mut voice);
    assert_ne!(voice.live, Some(old));
    assert!(!reading.tick(&mut voice));
    voice.live = None;
    assert!(reading.tick(&mut voice));
    assert!(reading.is_over());
}
