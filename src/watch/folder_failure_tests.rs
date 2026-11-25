//! What the listening of the folder of looks (`start_schemes`) and of a plugin's folder (`start_plugin`) does when the system's own side of it fails, as the listening of a project does (`failure_tests`):
//! the error that the backend says in place of an event is heard as a failure and not dropped, the panel is woken once for it, and the listening is started again after the first pause of `Backoff`
//! and heard as the first was. The system is stood in for by a listening that keeps the callback it was given, so that the test says what the system says; and the test keeps its own clock: every time
//! is a stretch from one instant, handed to the sorting, so nothing here waits for time to pass.

use super::*;

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// The system's listening as a test stands in for it: it keeps the callback that each start was given, so that the test says what the listening that was started `at`th says.
#[derive(Clone, Default)]
struct StandIn {
    calls: Arc<Mutex<Vec<Callback>>>,
}

impl StandIn {
    /// What starts it: it is started again each time the listening gave out, and has no system's watcher to keep.
    fn listen(&self) -> impl FnMut(Callback) -> Result<Option<RecommendedWatcher>, String> + Send + 'static {
        let calls = Arc::clone(&self.calls);
        move |callback| {
            calls.lock().unwrap().push(callback);
            Ok(None)
        }
    }

    /// How many times it was started.
    fn starts(&self) -> usize {
        self.calls.lock().unwrap().len()
    }

    fn says(&self, at: usize, said: ::notify::Result<Event>) {
        let mut calls = self.calls.lock().unwrap();
        (calls[at])(said);
    }
}

/// What the sorting does with all that was said so far, at `now`: how many things it heard.
fn hear_all<F: FnMut(&Event) -> bool>(begun: &mut Begun<F>, now: Instant) -> usize {
    let mut count = 0;
    while let Ok(said) = begun.sorted.try_recv() {
        begun.sorting.hear(said, now);
        count += 1;
    }
    count
}

/// The whole of what a failure of the listening does, for a folder whose news is `news` (an event that wakes the panel) and `not_news` (one that does not), and whose quiet before a wake is `quiet`.
fn a_failure_is_heard_wakes_once_and_the_listening_is_started_again<F: FnMut(&Event) -> bool>(
    stand: &StandIn,
    mut begun: Begun<F>,
    quiet: Duration,
    news: &Event,
    not_news: &Event,
) {
    assert_eq!(stand.starts(), 1, "the listening is started once, to begin with");
    let began = Instant::now();
    // The system says that it failed, where it was to say a change.
    stand.says(0, Err(::notify::Error::generic("the limit of watches is reached")));
    assert_eq!(hear_all(&mut begun, began), 1, "the failure is heard, and not dropped");
    // It is news as a change is: the panel is woken once, when the quiet has passed.
    assert!(!begun.sorting.tick(began + quiet - ms(1)), "not before the quiet");
    assert!(begun.sorting.tick(began + quiet), "the failure wakes the panel");
    assert!(!begun.sorting.tick(began + quiet + ms(1)), "once");
    // The listening is started again after the first pause and not before it, and the panel looks once more, for what was said while nothing listened is not known.
    assert!(!begun.sorting.tick(began + FIRST_PAUSE - ms(1)));
    assert_eq!(stand.starts(), 1, "not before the pause");
    assert!(!begun.sorting.tick(began + FIRST_PAUSE));
    assert_eq!(stand.starts(), 2, "after the pause the listening is started again");
    assert!(begun.sorting.tick(began + FIRST_PAUSE + quiet), "the panel looks once more");
    // The listening that is back is heard as the first was: what is not news is not, and what is news wakes the panel.
    let later = began + FIRST_PAUSE + quiet + ms(10);
    stand.says(1, Ok(not_news.clone()));
    assert_eq!(hear_all(&mut begun, later), 1);
    assert_eq!(begun.sorting.due(), None, "that was no news");
    stand.says(1, Ok(news.clone()));
    assert_eq!(hear_all(&mut begun, later), 1);
    let due = begun.sorting.due().expect("the change waits to wake the panel");
    assert!(begun.sorting.tick(due), "the change wakes the panel");
}

#[test]
fn the_folder_of_looks_hears_a_failure_wakes_the_panel_once_and_is_listened_to_again() {
    let (stand, folder) = (StandIn::default(), PathBuf::from("/looks"));
    let begun = schemes_listening(folder.clone(), stand.listen()).expect("the listening begins");
    let saved = Event::new(EventKind::Any).add_path(folder.join("night.toml"));
    let editors = Event::new(EventKind::Any).add_path(folder.join("night.toml~"));
    a_failure_is_heard_wakes_once_and_the_listening_is_started_again(&stand, begun, QUIET, &saved, &editors);
}

#[test]
fn a_plugins_folder_hears_a_failure_wakes_the_panel_once_and_is_listened_to_again() {
    let (stand, root) = (StandIn::default(), PathBuf::from("/plugins/mine"));
    let begun = plugin_listening(root.clone(), stand.listen()).expect("the listening begins");
    let source = Event::new(EventKind::Any).add_path(root.join("src").join("lib.rs"));
    let build = Event::new(EventKind::Any).add_path(root.join("target").join("debug").join("mine"));
    a_failure_is_heard_wakes_once_and_the_listening_is_started_again(&stand, begun, ms(300), &source, &build);
}
