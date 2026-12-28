//! The order of one reading: which piece is said, what a pause keeps, and how it ends. It is given a voice (`Speaker`) at each step and keeps no clock, no
//! window and no handle of the system, so it runs the same with a stand-in voice that completes when a test says it does.
//!
//! A reading says one piece (about a sentence, `passage`) at a time and goes on to the next when the voice says the piece is over. A pause stops the voice and
//! keeps the place; a continue says the piece that was cut from its start, and the ones after it: the reply is never said again from the top. A stop ends the
//! reading. What the voice says of a piece that it was not asked about now (an old one, or one that this reading stopped) is nothing, because every piece
//! has a number of its own that is not used again (`SpeechId::in_reading`).

use super::passage::{LeftOut, Passage, Piece};
use crate::voice::turns::{Call, NoVoice, Speaker, SpeechId, Spoke};

/// Why a reading is over, as the person is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The reply was read to its end. `skipped` are the languages of the pieces that were passed over because no voice that is installed speaks them.
    Done { skipped: Vec<String> },
    /// The person stopped it.
    Stopped,
    /// Another reading has the voice now, or a conversation began.
    Taken,
    /// What it was read from is gone: the Thread, its session, the reply itself.
    Closed,
    /// It could not be said.
    Failed(Why),
}

/// What could not be done at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// From the chosen paragraph to the end the reply has no words: it is code, a table or the output of a program (and what it left out is told).
    NothingToRead(LeftOut),
    /// The voice could not say it: no voice that is installed speaks its language, or there is none on this computer.
    Voice(NoVoice),
}

/// Where a reading stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// A piece is being said.
    Reading,
    /// Stopped where it was: the place is kept, and a continue goes on from it.
    Paused,
    Over(End),
}

/// One reading, from a unit of a reply to its end.
pub(crate) struct Reading {
    pieces: Vec<Piece>,
    /// The piece that is being said, or the one a continue says first.
    at: usize,
    stage: Stage,
    /// The speech that is live: only what is told of it is taken for the reading's.
    speaking: Option<SpeechId>,
    draining: bool,
    series: Call,
    said: u32,
    /// Whether anything was said, and what the first thing that could not be was: a reading whose every piece fails says why.
    spoke: bool,
    refused: Option<NoVoice>,
    skipped: Vec<String>,
}

impl Reading {
    /// A reading of `passage` from the first unit at or after `unit` that has words. It is not begun: `begin` is. Where there is nothing to read from there, why.
    pub(crate) fn new(passage: &Passage, unit: usize) -> Result<Reading, Why> {
        let pieces = passage.pieces_from(unit);
        if pieces.is_empty() {
            return Err(Why::NothingToRead(passage.left_out()));
        }
        Ok(Reading {
            pieces,
            at: 0,
            stage: Stage::Paused,
            speaking: None,
            draining: false,
            series: Call::next(),
            said: 0,
            spoke: false,
            refused: None,
            skipped: Vec::new(),
        })
    }

    /// Says the first piece. A reading that cannot say anything is over at once, with the reason.
    pub(crate) fn begin(&mut self, voice: &mut dyn Speaker) {
        voice.prepare();
        self.say(voice);
    }

    /// The voice stops, and the place is kept: the piece that was being said is the first one said again by `resume`. A reading that was at the very end of its
    /// last piece is over, and not paused where there is nothing left to say.
    pub(crate) fn pause(&mut self, voice: &mut dyn Speaker) {
        if self.stage != Stage::Reading {
            return;
        }
        let result = self.result(voice);
        if let Some(id) = self.speaking.filter(|_| result.is_none()) {
            voice.stop(id);
        }
        self.interrupted(result);
    }

    /// The floor has already stopped the device for a call. Only a result
    /// available at the instant of interruption can complete this piece.
    pub(super) fn interrupted(&mut self, result: Option<(SpeechId, Spoke)>) {
        if self.stage != Stage::Reading {
            return;
        }
        if let Some((id, how)) = result
            && self.speaking == Some(id)
        {
            self.accept(how);
            if self.is_over() {
                return;
            }
            if self.at >= self.pieces.len() {
                self.complete();
                return;
            }
        }
        self.speaking = None;
        self.stage = Stage::Paused;
    }

    /// Goes on from the piece that the pause cut, saying it again from its first word.
    pub(crate) fn resume(&mut self, voice: &mut dyn Speaker) {
        if self.stage == Stage::Paused {
            self.say(voice);
        }
    }

    /// The person stopped it.
    pub(crate) fn stop(&mut self, voice: &mut dyn Speaker) {
        self.end(End::Stopped, voice);
    }

    /// It is over for a reason that is not the voice's: it is silenced at once, and what the voice says of it afterwards is nothing. Not told twice.
    pub(crate) fn end(&mut self, how: End, voice: &mut dyn Speaker) {
        if self.is_over() {
            return;
        }
        if let Some(id) = self.speaking.take() {
            voice.stop(id);
        }
        self.finish(how);
    }

    /// What the voice said since it was last asked, taken up: when the piece that is being said is over the next one is begun. Whether anything changed.
    pub(crate) fn tick(&mut self, voice: &mut dyn Speaker) -> bool {
        if self.stage != Stage::Reading {
            return false;
        }
        if !self.advance(voice) {
            return false;
        }
        if !self.is_over() {
            self.say(voice);
        }
        true
    }

    fn result(&mut self, voice: &mut dyn Speaker) -> Option<(SpeechId, Spoke)> {
        let current = self.speaking?;
        let event = voice.poll().into_iter().find(|(id, _)| *id == current);
        match event {
            Some((_, Spoke::Finished)) => self.draining = true,
            Some(other) => return Some(other),
            None => {}
        }
        // Some engines finish synthesis before the output has drained.
        (self.draining && !voice.busy()).then_some((current, Spoke::Finished))
    }

    fn advance(&mut self, voice: &mut dyn Speaker) -> bool {
        let Some((_, how)) = self.result(voice) else { return false };
        self.accept(how);
        true
    }

    fn accept(&mut self, how: Spoke) {
        self.speaking = None;
        match how {
            Spoke::Finished => {
                self.spoke = true;
                self.at += 1;
            }
            Spoke::Cut => self.finish(End::Taken),
            Spoke::Failed(no) => {
                if self.pass_over(no) {
                    self.at += 1;
                }
            }
        }
    }

    pub(crate) fn stage(&self) -> &Stage {
        &self.stage
    }

    pub(crate) fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Over(_))
    }

    /// Whether the reading needs to be asked about the voice (`tick`): it is saying something.
    #[cfg(test)]
    pub(crate) fn is_reading(&self) -> bool {
        self.stage == Stage::Reading
    }

    /// The unit of the reply that the reading is in, while it is not over.
    #[cfg(test)]
    pub(crate) fn unit(&self) -> Option<usize> {
        self.pieces.get(self.at).map(|piece| piece.unit)
    }

    /// How many pieces are said, and how many there are.
    #[cfg(test)]
    pub(crate) fn progress(&self) -> (usize, usize) {
        (self.at.min(self.pieces.len()), self.pieces.len())
    }

    /// The words of the piece that is said now or goes on.
    #[cfg(test)]
    pub(crate) fn piece(&self) -> Option<&str> {
        self.pieces.get(self.at).map(|piece| piece.text.as_str())
    }

    /// Gives the voice the piece at `at`, or the next one that it can say; ends the reading where there is none.
    fn say(&mut self, voice: &mut dyn Speaker) {
        self.draining = false;
        while let Some(piece) = self.pieces.get(self.at) {
            self.said += 1;
            let id = SpeechId::in_reading(self.series, self.said);
            match voice.speak(id, &piece.text, &piece.language) {
                Ok(()) => {
                    self.speaking = Some(id);
                    self.stage = Stage::Reading;
                    return;
                }
                Err(no) => {
                    if !self.pass_over(no) {
                        return;
                    }
                    self.at += 1;
                }
            }
        }
        self.complete();
    }

    fn complete(&mut self) {
        let how = match (self.spoke, self.refused.take()) {
            (false, Some(no)) => End::Failed(Why::Voice(no)),
            _ => End::Done { skipped: self.skipped.clone() },
        };
        self.finish(how);
    }

    /// A piece that the voice could not say. Where only this language is missing the piece is passed over and the language is told at the end; where the voice
    /// is missing altogether (or failed) there is no use in asking it again, and the reading is over with the reason. Whether the reading goes on.
    fn pass_over(&mut self, no: NoVoice) -> bool {
        match no {
            NoVoice::Language(language) => {
                if !self.skipped.contains(&language) {
                    self.skipped.push(language.clone());
                }
                if self.refused.is_none() {
                    self.refused = Some(NoVoice::Language(language));
                }
                true
            }
            other => {
                self.finish(End::Failed(Why::Voice(other)));
                false
            }
        }
    }

    fn finish(&mut self, how: End) {
        self.speaking = None;
        self.stage = Stage::Over(how);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod drain_tests;
