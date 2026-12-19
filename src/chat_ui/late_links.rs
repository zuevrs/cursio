//! The files that a Thread names, when the folder that holds them answers late. The chips of the files that its answers name are decided when the words are read, and the chips of the files that it offers at
//! every frame, and both wait a moment for the disk (`stuck_disk::files_among`) and go on without it: a folder on a share that is slow shows code and no chip for now. What the folder says after the
//! moment is kept, and the Thread is drawn again to hear it: the words are read again when it has said something (`file_chip::with_files` reads how many times each folder it asks has), and the chips of the offers
//! ask again. Nothing here waits for a disk, and nothing is drawn again for a folder that has said all that it has.
//!
//! The Thread is drawn again by what the folder does, and by a clock only as a net. The thread of the disk that keeps a late answer tells the Thread (`stuck_disk::hear_late`), so that a share that answers
//! a minute after the question, when the Thread has long since stopped looking and nobody is typing, is heard at once and not at the next key. The clock looks a few times in the first half minute
//! of a question that is out and then stops, so that a share that never answers costs the Thread no frames. What the Thread does with an answer is the same either way: it draws again, the words of the
//! rows that are in view are read again where they stand, and the list keeps its place by the row that is at its top and how far into it the list stands, which a chip does not change.

use super::*;

/// How long after a frame that found a folder out the Thread is drawn again, to look at what the folder has said since: the first time, and the unit of the waits after it (`WAITS`).
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// How many times of `LOOK_AGAIN` the Thread waits before it is drawn again, one after the other for a folder that stays out: a share that comes back a moment later is heard at once, and one that is gone
/// is looked at less and less (twelve times in half a minute), and then not at all until a frame finds it back, which begins again. What it says after that is heard by the ear (`Ears`), not by this.
const WAITS: [u32; 12] = [1, 1, 1, 1, 4, 4, 4, 4, 20, 20, 20, 20];

/// What the Thread listens to, to be drawn again when a folder that its links depend on says something late: the places it is set on, the ear on them, and the task that draws the Thread when the ear is told.
#[derive(Default)]
pub(super) struct Ears {
    /// The places that the ear was last set on (the kind of the look, and its folder): it is set again when they are others.
    places: Vec<(&'static str, PathBuf)>,
    /// The ear on them (`stuck_disk::hear_late`): it is let go with the Thread, and with the places that the Thread leaves.
    ear: Option<crate::stuck_disk::Hearing>,
    /// What the ear sends to the task that draws the Thread: made with the first ear.
    wake: Option<futures::channel::mpsc::UnboundedSender<()>>,
    _task: Option<gpui_kit::Task<()>>,
}

#[cfg(test)]
thread_local! {
    /// Whether a Thread of the test that runs on this thread is told by the thread of the disk when a folder says something late. It is not, by default: the wake would come from a thread that the test
    /// platform's scheduler does not know and it calls that "not deterministic". A test that means a real thread to wake its window says so (`hear_the_disk_in_this_test`).
    static HEARS_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The Thread of this test is told by the thread of the disk, as it is in the app, until this is dropped. The test says to the executor that a thread that is no part of it may wake it (`allow_parking`)
/// before it asks for this.
#[cfg(test)]
pub(super) struct HearsTheDisk;

#[cfg(test)]
impl Drop for HearsTheDisk {
    fn drop(&mut self) {
        HEARS_HERE.with(|hears| hears.set(false));
    }
}

#[cfg(test)]
pub(super) fn hear_the_disk_in_this_test() -> HearsTheDisk {
    HEARS_HERE.with(|hears| hears.set(true));
    HearsTheDisk
}

impl ChatView {
    /// Looks at what the links of the Thread wait for once the frame is over (`watch_late_links`): the words of an answer are read, and the offers are asked, in the middle of the frame, and it is after
    /// it that a folder is found out, or found to have said something that came too late for it. Called by each frame.
    pub(super) fn look_again_for_late_links(&mut self, cx: &mut Context<Self>) {
        let door = cx.weak_entity();
        cx.defer(move |cx| {
            door.update(cx, |this, cx| this.watch_late_links(cx)).ok();
        });
    }

    /// Whether the Thread has looked at a folder that stays out as many times as it will (`WAITS`) and none is on its way: a test reads it to be sure that what it does next is later than that.
    #[cfg(test)]
    pub(super) fn link_polls_are_spent(&self) -> bool {
        self.link_wake.is_none() && self.link_tries as usize >= WAITS.len()
    }

    /// The folders that the Thread is told by when they say something late, as its last frame set them: a test reads it to say that a folder that the Thread has left is not one of them.
    #[cfg(test)]
    pub(super) fn link_folders_heard(&self) -> Vec<PathBuf> {
        self.link_ears.places.iter().map(|(_, folder)| folder.clone()).collect()
    }

    /// The places that what the Thread draws of its files depends on: the folder that it looks for files in and the folders that its agent has besides it (the chips of its words, each asked under a place of
    /// its own), and the folder that its offers are made of.
    fn link_places(&self, cx: &Context<Self>) -> Vec<(&'static str, PathBuf)> {
        let mut places: Vec<(&'static str, PathBuf)> = file_chip::chip_folders_of(cx.entity_id()).into_iter().map(|folder| ("chip", folder)).collect();
        places.extend(self.suggestion_base(cx).map(|base| ("suggest", base)));
        places
    }

    /// Sets the ear on `places`, and lets go of the one that was on others: a folder that the Thread has left says its words to no one that draws them. The ear sends a message to a task of the Thread, which
    /// draws it; answers that come together are one drawing.
    fn hear_late_links(&mut self, places: &[(&'static str, PathBuf)], cx: &mut Context<Self>) {
        if self.link_ears.places == places {
            return;
        }
        self.link_ears.places = places.to_vec();
        self.link_ears.ear = None;
        #[cfg(test)]
        if !HEARS_HERE.with(std::cell::Cell::get) {
            return;
        }
        if places.is_empty() {
            return;
        }
        if self.link_ears.wake.is_none() {
            let (wake, mut woken) = futures::channel::mpsc::unbounded::<()>();
            self.link_ears._task = Some(cx.spawn(async move |this, cx| {
                use futures::StreamExt as _;
                while woken.next().await.is_some() {
                    while woken.try_recv().is_ok() {}
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }));
            self.link_ears.wake = Some(wake);
        }
        let Some(wake) = self.link_ears.wake.clone() else { return };
        self.link_ears.ear = Some(crate::stuck_disk::hear_late(places, move || {
            wake.unbounded_send(()).ok();
        }));
    }

    /// Draws the Thread again when a folder that its links or its offers depend on has said something since the frame that asked it (that frame did not hear it), and soon when a question is still out
    /// for it (`stuck_disk::is_out`): nothing else would draw the Thread to show an answer that comes after the frame, once the ear is not told (a folder that says it after the clock has stopped looking is
    /// heard by the ear, and the count read here is what a frame that comes first finds).
    fn watch_late_links(&mut self, cx: &mut Context<Self>) {
        let places = self.link_places(cx);
        // The ear is set before the counts are read, so that an answer that comes between the two is heard by one of them.
        self.hear_late_links(&places, cx);
        let heard: u64 = places.iter().map(|(kind, folder)| crate::stuck_disk::late_answers(kind, folder)).sum();
        if heard != self.links_heard {
            self.links_heard = heard;
            cx.notify();
        }
        let out = places.iter().any(|(kind, folder)| crate::stuck_disk::is_out(kind, folder));
        if !out {
            self.link_tries = 0;
            return;
        }
        let Some(&waits) = WAITS.get(self.link_tries as usize) else { return };
        if self.link_wake.is_some() {
            return;
        }
        self.link_tries += 1;
        self.link_wake = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOK_AGAIN * waits).await;
            this.update(cx, |this, cx| {
                this.link_wake = None;
                cx.notify();
            })
            .ok();
        }));
    }
}
