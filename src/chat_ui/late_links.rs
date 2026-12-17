//! The files that a Thread names, when the folder that holds them answers late. The chips of the files that its answers name are decided when the words are read, and the chips of the files that it offers at
//! every frame, and both wait a moment for the disk (`stuck_disk::files_among`) and go on without it: a folder on a share that is slow shows code and no chip for now. What the folder says after the
//! moment is kept, and the Thread is drawn again to hear it: the words are read again when it has said something (`file_chip::with_files` reads how many times it has), and the chips of the offers
//! ask again. Nothing here waits for a disk, and nothing is drawn again for a folder that has said all that it has.

use super::*;

/// How long after a frame that found a folder out the Thread is drawn again, to look at what the folder has said since: the first time, and the unit of the waits after it (`WAITS`).
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// How many times of `LOOK_AGAIN` the Thread waits before it is drawn again, one after the other for a folder that stays out: a share that comes back a moment later is heard at once, and one that is gone
/// is looked at less and less (twelve times in half a minute), and then not at all until a frame finds it back, which begins again.
const WAITS: [u32; 12] = [1, 1, 1, 1, 4, 4, 4, 4, 20, 20, 20, 20];

impl ChatView {
    /// Looks at what the links of the Thread wait for once the frame is over (`watch_late_links`): the words of an answer are read, and the offers are asked, in the middle of the frame, and it is after
    /// it that a folder is found out, or found to have said something that came too late for it. Called by each frame.
    pub(super) fn look_again_for_late_links(&mut self, cx: &mut Context<Self>) {
        let door = cx.weak_entity();
        cx.defer(move |cx| {
            door.update(cx, |this, cx| this.watch_late_links(cx)).ok();
        });
    }

    /// Draws the Thread again when a folder that its links or its offers depend on has said something since the frame that asked it (that frame did not hear it), and soon when a question is still out
    /// for it (`stuck_disk::is_out`): nothing else would draw the Thread to show an answer that comes after the frame.
    fn watch_late_links(&mut self, cx: &mut Context<Self>) {
        let root = file_chip::root_of(cx.entity_id());
        let base = self.suggestion_base(cx);
        let heard = root.as_ref().map_or(0, |root| crate::stuck_disk::late_answers("chip", root))
            + base.as_ref().map_or(0, |base| crate::stuck_disk::late_answers("suggest", base));
        if heard != self.links_heard {
            self.links_heard = heard;
            cx.notify();
        }
        let out = root.as_ref().is_some_and(|root| crate::stuck_disk::is_out("chip", root))
            || base.as_ref().is_some_and(|base| crate::stuck_disk::is_out("suggest", base));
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
