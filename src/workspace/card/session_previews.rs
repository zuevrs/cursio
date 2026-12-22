//! The previews of the rows of the Sessions list (what a session used and how it ended), read from the session's file out of the way of the window. The files of the rows that are in view are
//! read first, then the row that has the ring, then the rows near the view: pinned rows, a filter and the rows that `Show N more` brought are what the list shows, so they are what is read for.
//! What a go at the files found is shown before the next go is made, so that the rows in view do not wait for the rest, and a read that goes on for rows that are not in view any more
//! stops after the go it is at.

use super::*;

/// How many files a go at them reads before what it found is shown.
const BATCH: usize = 6;

/// The most files that are read at once for the rows in view, when more rows than `session_rows::DIGESTS` are in view.
const IN_VIEW_MOST: usize = 64;

/// Which of the rows of the list have their files read, in the order they are wanted. `has_file` says for each row, in the order the list shows them, whether it has a file of its own to
/// read (an agent that keeps none has not); `seen` is the run of rows that the last frame drew (none where no frame has drawn the list: its top is in view then); `ring` is the row that has the
/// keys. The rows in view come first, in their order, then the ring's row, then the rows under the view and last the ones over it, nearest first. At most `most` rows are wanted, and every
/// row in view up to `IN_VIEW_MOST`.
pub(super) fn digests_wanted(has_file: &[bool], seen: Option<(usize, usize)>, ring: Option<usize>, most: usize) -> Vec<usize> {
    let count = has_file.len();
    let (from, to) = match seen {
        Some((from, to)) => (from.min(count), to.min(count)),
        None => (0, most.min(count)),
    };
    let to = to.max(from);
    let in_view = (from..to).filter(|at| has_file.get(*at) == Some(&true)).count();
    let limit = most.max(in_view.min(IN_VIEW_MOST));
    let mut wanted: Vec<usize> = Vec::new();
    for at in (from..to).chain(ring).chain(to..count).chain((0..from).rev()) {
        if wanted.len() >= limit {
            break;
        }
        if has_file.get(at) == Some(&true) && !wanted.contains(&at) {
            wanted.push(at);
        }
    }
    wanted
}

impl Workspace {
    /// The sessions whose files are read for the previews now, in the order they are wanted (`digests_wanted`): the rows of the list as it shows them, so that the pinned rows, the words of a
    /// filter and the rows that were asked for with `Show N more` are what is read for. The ring counts after the rows at work, which stand before the earlier ones in the walk.
    pub(super) fn digests_to_ask(&self, root: &Path, cx: &gpui_kit::App) -> Vec<sessions::Past> {
        let shown = self.shown_earlier_rows(root, cx);
        let has_file: Vec<bool> = shown.iter().map(|(_, seen)| matches!(seen, Seen::File(past) if past.file.is_some())).collect();
        let card = &self.files.card;
        let ring = if card.ring_engaged { card.session_pick.checked_sub(self.running_shown(root, cx).len()) } else { None };
        digests_wanted(&has_file, card.rows_seen.get(), ring, session_rows::DIGESTS)
            .into_iter()
            .filter_map(|at| match &shown[at].1 {
                Seen::File(past) => Some(past.clone()),
                Seen::Said(_) => None,
            })
            .collect()
    }

    /// Reads the files of the sessions that are listed, out of the way of the window, for what each used and how it ended: the rows that are in view first, a few files at a time, each go shown
    /// as soon as it is read. A file that was read and has not changed is not read again. It is asked for when a list lands and by the frame that finds other rows in view than the last asking was
    /// for. One that is going on is not asked again; when it ends it asks once more if the list or the rows in view have moved on since it began.
    pub(super) fn card_read_digests(&mut self, cx: &mut Context<Self>) {
        if self.files.card.digesting.is_some() {
            return;
        }
        let Some(earlier) = self.files.card.earlier.as_ref() else { return };
        let (root, listed, empty) = (earlier.root.clone(), earlier.id, earlier.list.is_empty());
        let seen = self.files.card.rows_seen.get();
        // The files of another computer are read there: it is asked what each session used and how it ended.
        let far = self.far.clone().filter(|_| !empty);
        let asked = if far.is_some() { Vec::new() } else { self.digests_to_ask(&root, cx) };
        self.files.card.digests_for = Some((listed, seen));
        if asked.is_empty() && far.is_none() {
            return;
        }
        self.files.card.digesting = Some(cx.spawn(async move |this, cx| {
            match far {
                Some(far) => {
                    let asked_of = root.clone();
                    let read = cx
                        .background_executor()
                        .spawn(async move {
                            far.ask(Question::Used { roots: vec![far::text_of(&asked_of)], most: session_rows::DIGESTS, days: 0 })
                                .map(|told| told.used.into_iter().map(|row| (row.id.clone(), row.digest())).collect::<Vec<_>>())
                                // An older Cursio there says what it cannot tell in the foot of the sessions.
                                .unwrap_or_default()
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| this.digests_arrived(&root, listed, seen, read, cx));
                }
                None => {
                    let mut rest = asked;
                    while !rest.is_empty() {
                        let go: Vec<sessions::Past> = rest.drain(..BATCH.min(rest.len())).collect();
                        let read = cx
                            .background_executor()
                            .spawn(async move {
                                let read = go.into_iter().filter_map(|past| sessions::digest(&past).map(|digest| (past.id, digest))).collect::<Vec<_>>();
                                sessions::keep_digests();
                                read
                            })
                            .await;
                        // The next go is for the rows that are in view: when the list or the view has moved on since this one began, it is not made, and the asking that ends this read makes it.
                        let on = this.update(cx, |this, cx| this.digests_arrived(&root, listed, seen, read, cx)).unwrap_or(false);
                        if !on {
                            break;
                        }
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.files.card.digesting = None;
                let moved = this.files.card.earlier.as_ref().is_some_and(|now| (now.id, this.files.card.rows_seen.get()) != (listed, seen));
                if moved {
                    this.card_read_digests(cx);
                }
            });
        }));
    }

    /// What a go at the files said, kept for the sessions of the list that is shown (the files are named by the session, so a list that was read again since keeps it), and the rows are drawn
    /// again when it says something new. Says whether the next go is still for the list and the rows in view that this read began with.
    pub(super) fn digests_arrived(&mut self, root: &Path, listed: u64, seen: Option<(usize, usize)>, read: Vec<(String, sessions::Digest)>, cx: &mut Context<Self>) -> bool {
        let Some(earlier) = self.files.card.earlier.as_mut().filter(|earlier| earlier.root == root) else {
            return false;
        };
        let mut changed = false;
        for (id, digest) in read {
            if earlier.digests.get(&id) != Some(&digest) {
                earlier.digests.insert(id, digest);
                changed = true;
            }
        }
        let same_list = earlier.id == listed;
        if changed {
            cx.notify();
        }
        same_list && self.files.card.rows_seen.get() == seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(count: usize) -> Vec<bool> {
        vec![true; count]
    }

    #[test]
    fn the_rows_in_view_come_first_in_their_order_and_the_rows_under_them_fill_the_rest() {
        let wanted = digests_wanted(&all(100), Some((40, 52)), None, 24);
        assert_eq!(wanted, (40..64).collect::<Vec<_>>());
    }

    #[test]
    fn the_row_with_the_ring_comes_after_the_rows_in_view_and_before_the_rows_near_them() {
        let wanted = digests_wanted(&all(100), Some((0, 10)), Some(80), 24);
        assert_eq!(&wanted[..11], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 80]);
        assert_eq!(wanted.len(), 24);
        assert_eq!(wanted[11], 10, "the rows under the view follow the ring's row");
    }

    #[test]
    fn a_ring_in_view_is_asked_for_once() {
        let wanted = digests_wanted(&all(100), Some((10, 20)), Some(15), 12);
        assert_eq!(wanted, (10..22).collect::<Vec<_>>());
    }

    #[test]
    fn rows_that_have_no_file_are_left_out_and_take_no_place() {
        let has_file: Vec<bool> = (0..40).map(|at| at % 2 == 1).collect();
        let wanted = digests_wanted(&has_file, Some((0, 6)), None, 4);
        assert_eq!(wanted, vec![1, 3, 5, 7]);
    }

    #[test]
    fn the_rows_over_the_view_come_last_and_nearest_first() {
        let wanted = digests_wanted(&all(54), Some((50, 52)), None, 6);
        assert_eq!(wanted, vec![50, 51, 52, 53, 49, 48]);
    }

    #[test]
    fn a_tall_view_is_read_whole_up_to_the_most_that_are_in_view() {
        assert_eq!(digests_wanted(&all(200), Some((0, 40)), None, 24).len(), 40, "every row in view is read, though more than the usual number");
        assert_eq!(digests_wanted(&all(200), Some((0, 100)), None, 24).len(), IN_VIEW_MOST, "and no more than the most");
    }

    #[test]
    fn a_list_that_no_frame_drew_has_its_top_in_view() {
        assert_eq!(digests_wanted(&all(100), None, None, 24), (0..24).collect::<Vec<_>>());
    }

    #[test]
    fn a_view_or_a_ring_past_the_end_of_the_list_is_held_to_the_list() {
        let wanted = digests_wanted(&all(100), Some((90, 120)), Some(500), 24);
        assert_eq!(wanted[..10].to_vec(), (90..100).collect::<Vec<_>>());
        assert_eq!(digests_wanted(&all(10), Some((90, 120)), Some(500), 4), vec![9, 8, 7, 6], "with no row in view the rows over it are read, nearest first");
        assert!(digests_wanted(&[], Some((0, 10)), Some(0), 24).is_empty());
    }
}
