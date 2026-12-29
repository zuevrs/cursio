//! One capture for the test of Settings: the thread of a capture that a conversation's captures have (`worker`), and a thread that carries what it says to the channel that the page reads. The page
//! asks for the microphone, the recognizer and the way (`decide`) through this exactly as a conversation does, so that what the test hears and what it refuses is what a conversation would.
//!
//! No yes to the online dictation of Windows is given here (it is asked for in a conversation, and held for that window only): where the language can only be heard that way, the first and last thing
//! the page is told is why, in words, and nothing was opened. A trial that nobody reads any more (the page was left, the handle was dropped) closes what it opened.

use super::capture::Limits;
use super::facts::Policy;
use super::port::next_stamp;
use super::provider::Provider;
use super::tag::Tag;
use super::worker::{Ask, Told, Worker};
use crate::speech::{Ear, Heard, Sink};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

/// How long the carrying thread waits between two looks at what the capture has said.
const BEAT: Duration = Duration::from_millis(20);

enum Word {
    /// Close the microphone, and have the recognizer give its last words.
    Stop,
    /// Close everything and drop what was heard.
    Cancel,
}

/// The open microphone of the test. It is closed when the last words were said, when it is cancelled, and when it is dropped.
pub struct Trial {
    words: Sender<Word>,
}

impl Trial {
    /// Begins a capture in `language` (empty: Windows' own), staying on this PC where `on_device`, and has what it says come to `sink`: the words so far, the levels, and one last word that says
    /// the words (`Heard::Said`) or why not (`Heard::Failed`). It returns at once: the thread of the capture reads the PC, decides the way and opens the microphone.
    pub fn open(provider: Arc<dyn Provider>, language: &str, on_device: bool, sink: Sink) -> Result<Trial, String> {
        let ask = Ask { input: None, language: Tag::parse(language), policy: Policy { local_only: on_device, consent: None }, continues: false, watches: false };
        let worker = Worker::spawn(provider, next_stamp(), ask, Limits::default())?;
        let (words, told) = channel();
        std::thread::Builder::new()
            .name("speech-windows-trial".to_string())
            .spawn(move || carry(worker, &told, &sink))
            .map_err(|error| tr_f!("The microphone would not open: {why}", why = crate::io_words::why(&error)))?;
        Ok(Trial { words })
    }
}

impl Ear for Trial {
    fn stop(&self) {
        let _ = self.words.send(Word::Stop);
    }

    fn cancel(&self) {
        let _ = self.words.send(Word::Cancel);
    }
}

impl Drop for Trial {
    /// A trial that is let go of while its microphone is open closes it.
    fn drop(&mut self) {
        let _ = self.words.send(Word::Cancel);
    }
}

/// Carries what the capture says to the page until its last word, a cancel, or nobody to tell.
fn carry(worker: Worker, told: &Receiver<Word>, sink: &Sink) {
    loop {
        match told.try_recv() {
            Ok(Word::Stop) => worker.stop(),
            Ok(Word::Cancel) | Err(TryRecvError::Disconnected) => {
                worker.abort();
                return;
            }
            Err(TryRecvError::Empty) => {}
        }
        loop {
            match worker.try_recv() {
                Ok(Told::Heard(heard)) => {
                    let last = matches!(heard, Heard::Said(_) | Heard::Failed(_));
                    if sink.unbounded_send(heard).is_err() {
                        worker.abort();
                        return;
                    }
                    if last {
                        return;
                    }
                }
                // A recognizer that ended by itself said its last words, as `Said` does. The page asks for no watch of the microphone after it (`Ask::watches`), so it is not told this; where it were, the page
                // is done with the capture all the same, and letting go of it ends the watch.
                Ok(Told::Ended(said)) => {
                    let _ = sink.unbounded_send(Heard::Said(said));
                    return;
                }
                // The page has no word for a microphone that went: it is told as the failure that it is, once, and the capture is over. What the talk had said is not a message of the page's.
                Ok(Told::Lost { why, .. }) => {
                    let _ = sink.unbounded_send(Heard::Failed(why));
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // It ended without a last word: it was cut off, and another try is all that it asks for.
                    let _ = sink.unbounded_send(Heard::Failed(tr!(crate::speech::INTERRUPTED).to_string()));
                    return;
                }
            }
        }
        std::thread::sleep(BEAT);
    }
}
