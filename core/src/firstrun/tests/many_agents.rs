//! A Mac with many agents: the first look asks their programs `MOST_AT_ONCE` at a time, the agents used lately first, and tells each answer as it comes; what the session already knows is told at
//! once and not asked again. The programs are stand-ins that wait until the test lets them go (a channel: nothing here sleeps or reads a clock), and the session is the test's own.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// The programs of this test's look: each says which agent it was asked of, counts how many are being asked at once, and goes on when the test sends a token.
struct Waiting {
    started: Mutex<mpsc::Sender<Agent>>,
    gate: Mutex<mpsc::Receiver<()>>,
    in_it: AtomicUsize,
    most_in_it: AtomicUsize,
}

fn here(agents: &[Agent]) -> Vec<Row> {
    agents
        .iter()
        .map(|agent| Row { agent: *agent, here: true, program: Some(PathBuf::from(format!("/stand-in/{}", agent.word()))), probe: Probe::Pending, hooks: Standing::Done })
        .collect()
}

/// A look at `rows` that asks with what the test gives: no shell has anything, `program` is asked of each, `used` says when each agent was last used and `known` is the session.
fn look(rows: &[Row], program: AskProgram, used: LastUsed, known: &Known) -> mpsc::Receiver<Found> {
    let asking = Asking { shell: Arc::new(|_: &[String]| agents::ShellHas::default()), program, used, known: known.clone() };
    let (told_tx, told) = mpsc::channel();
    let told_tx = Mutex::new(told_tx);
    probe_in_background_with(rows, None, asking, move |found| {
        let _ = told_tx.lock().unwrap().send(found);
    });
    told
}

/// What is told up to `Done`.
fn told_to_the_end(told: &mpsc::Receiver<Found>) -> Vec<Found> {
    let mut all = Vec::new();
    loop {
        match told.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done") {
            Found::Done => return all,
            found => all.push(found),
        }
    }
}

fn a_session() -> Known {
    Arc::new(Mutex::new(HashMap::new()))
}

#[test]
fn programs_are_asked_a_few_at_a_time_in_the_order_of_use_and_each_answer_is_told_as_it_comes() {
    let agents: Vec<Agent> = Agent::all().iter().copied().take(10).collect();
    assert!(agents.len() > MOST_AT_ONCE + 2, "there are more cards than a first wave");
    // The eighth card was used last, the fourth before it and the sixth before that; nothing is known of the others.
    let (newest, then, then_too) = (agents[7], agents[3], agents[5]);
    let used: LastUsed = Arc::new(move |agent: Agent| {
        let seconds = if agent == newest {
            30
        } else if agent == then {
            20
        } else if agent == then_too {
            10
        } else {
            return None;
        };
        Some(std::time::UNIX_EPOCH + Duration::from_secs(seconds))
    });
    let mut order = vec![newest, then, then_too];
    order.extend(agents.iter().copied().filter(|agent| ![newest, then, then_too].contains(agent)));

    let (started_tx, started) = mpsc::channel();
    let (let_go, gate) = mpsc::channel();
    let waiting = Arc::new(Waiting { started: Mutex::new(started_tx), gate: Mutex::new(gate), in_it: AtomicUsize::new(0), most_in_it: AtomicUsize::new(0) });
    let program: AskProgram = {
        let waiting = waiting.clone();
        Arc::new(move |agent: Agent, _: &Path, _: Option<&Path>| {
            let now = waiting.in_it.fetch_add(1, Ordering::SeqCst) + 1;
            waiting.most_in_it.fetch_max(now, Ordering::SeqCst);
            waiting.started.lock().unwrap().send(agent).unwrap();
            waiting.gate.lock().unwrap().recv().unwrap();
            waiting.in_it.fetch_sub(1, Ordering::SeqCst);
            Probe::Answered { version: Some(agent.word().to_string()), signed_in: None }
        })
    };
    let session = a_session();
    let told = look(&here(&agents), program, used, &session);

    // The first wave is as many as the look allows, and they are the agents used lately.
    let mut first_wave: Vec<Agent> = (0..MOST_AT_ONCE).map(|_| started.recv_timeout(Duration::from_secs(60)).expect("a program is asked")).collect();
    first_wave.sort_by_key(|agent| order.iter().position(|each| each == agent));
    assert_eq!(first_wave, order[..MOST_AT_ONCE], "the agents used lately are asked first");
    // Each program that is let go makes room for exactly the next one of the list, and for no other.
    for next in &order[MOST_AT_ONCE..] {
        let_go.send(()).unwrap();
        assert_eq!(started.recv_timeout(Duration::from_secs(60)).expect("the next program is asked"), *next, "the rest wait for a place, in order");
    }
    for _ in 0..MOST_AT_ONCE {
        let_go.send(()).unwrap();
    }
    let told = told_to_the_end(&told);
    assert_eq!(told.len(), agents.len(), "every answer is told once: {told:?}");
    assert!(agents.iter().all(|agent| session.lock().unwrap().contains_key(agent)), "and kept for the session");
    assert_eq!(waiting.most_in_it.load(Ordering::SeqCst), MOST_AT_ONCE, "as many at once as are allowed, and no more");
}

#[test]
fn what_the_session_knows_is_told_at_once_and_not_asked_again_and_only_the_rest_is_asked() {
    let agents: Vec<Agent> = Agent::all().iter().copied().take(5).collect();
    let kept = |agent: Agent| Probe::Answered { version: Some(format!("{} kept", agent.word())), signed_in: Some(true) };
    let session = a_session();
    // Mended to the new shape of the session: what it keeps is the answer with the file that gave it, and the rows that are looked at are at those files.
    for agent in &agents[..2] {
        session.lock().unwrap().insert(*agent, Kept { program: PathBuf::from(format!("/stand-in/{}", agent.word())), probe: kept(*agent) });
    }
    let asked = Arc::new(Mutex::new(Vec::<Agent>::new()));
    let program: AskProgram = {
        let asked = asked.clone();
        Arc::new(move |agent: Agent, _: &Path, _: Option<&Path>| {
            asked.lock().unwrap().push(agent);
            Probe::Silent
        })
    };
    let told = look(&here(&agents), program, Arc::new(|_: Agent| None::<SystemTime>), &session);
    let told = told_to_the_end(&told);
    assert_eq!(told[..2], [Found::Probed(agents[0], kept(agents[0])), Found::Probed(agents[1], kept(agents[1]))], "what the session knows is told first, before any program is asked");
    let mut asked = asked.lock().unwrap().clone();
    asked.sort_by_key(|agent| agents.iter().position(|each| each == agent));
    assert_eq!(asked, agents[2..], "only the agents that nothing is known of are asked");
    assert_eq!(told.len(), agents.len());
}

#[test]
fn a_program_that_could_not_be_run_is_asked_again_at_the_next_look_and_an_answer_is_kept() {
    let broken = Probe::Broken("it ended with exit code 127".into());
    let works = Probe::Answered { version: Some("pi 1.0".into()), signed_in: None };
    // The program ends badly the first time (its Node was not there) and well the second (the person installed it).
    let says = Arc::new(Mutex::new(vec![works.clone(), broken.clone()]));
    let program: AskProgram = {
        let says = says.clone();
        Arc::new(move |_: Agent, _: &Path, _: Option<&Path>| says.lock().unwrap().pop().expect("it is asked no more than twice"))
    };
    let session = a_session();
    let no_use: LastUsed = Arc::new(|_: Agent| None::<SystemTime>);
    let rows = here(&[Agent::Pi]);
    let first = told_to_the_end(&look(&rows, program.clone(), no_use.clone(), &session));
    assert_eq!(first, [Found::Probed(Agent::Pi, broken)]);
    assert!(session.lock().unwrap().is_empty(), "a failure is not kept for the session");
    let second = told_to_the_end(&look(&rows, program.clone(), no_use.clone(), &session));
    assert_eq!(second, [Found::Probed(Agent::Pi, works.clone())], "it is asked again, and now it says what it is");
    assert_eq!(session.lock().unwrap().get(&Agent::Pi).map(|kept| &kept.probe), Some(&works), "an answer is kept");
    // The third look does not ask at all: the pop above would have found the list empty.
    let third = told_to_the_end(&look(&rows, program, no_use, &session));
    assert_eq!(third, [Found::Probed(Agent::Pi, works)]);
}

#[test]
fn the_agents_used_most_lately_are_first_and_those_that_nothing_is_known_of_keep_their_order() {
    let agents: Vec<Agent> = Agent::all().iter().copied().take(5).collect();
    let asks: Vec<(Agent, PathBuf)> = agents.iter().map(|agent| (*agent, PathBuf::from(agent.word()))).collect();
    let at = |seconds| Some(std::time::UNIX_EPOCH + Duration::from_secs(seconds));
    let used = |agent: Agent| if agent == agents[3] { at(5) } else if agent == agents[1] { at(9) } else { None };
    let order: Vec<Agent> = used_lately_first(asks, &used).into_iter().map(|(agent, _)| agent).collect();
    assert_eq!(order, [agents[1], agents[3], agents[0], agents[2], agents[4]]);
}

#[test]
fn the_commands_of_the_page_are_asked_a_few_at_a_time_and_answered_in_the_order_of_the_asks() {
    let asks: Vec<usize> = (0..MOST_AT_ONCE + 3).collect();
    let (started_tx, started) = mpsc::channel();
    let started_tx = Mutex::new(started_tx);
    let (let_go, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let (in_it, most_in_it) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let answered = std::thread::scope(|scope| {
        let all = scope.spawn(|| {
            asked_a_few_at_a_time(asks.clone(), |ask| {
                let now = in_it.fetch_add(1, Ordering::SeqCst) + 1;
                most_in_it.fetch_max(now, Ordering::SeqCst);
                started_tx.lock().unwrap().send(ask).unwrap();
                gate.lock().unwrap().recv().unwrap();
                in_it.fetch_sub(1, Ordering::SeqCst);
                ask * 10
            })
        });
        // The first wave is as many as the page allows, and each ask that is let go makes room for exactly the next one of the list.
        let mut wave: Vec<usize> = (0..MOST_AT_ONCE).map(|_| started.recv_timeout(Duration::from_secs(60)).expect("an ask is begun")).collect();
        wave.sort_unstable();
        assert_eq!(wave, asks[..MOST_AT_ONCE], "the first of the list are asked first");
        for next in MOST_AT_ONCE..asks.len() {
            let_go.send(()).unwrap();
            assert_eq!(started.recv_timeout(Duration::from_secs(60)).expect("the next ask is begun"), next, "the rest wait for a place, in order");
        }
        for _ in 0..MOST_AT_ONCE {
            let_go.send(()).unwrap();
        }
        all.join().unwrap()
    });
    assert_eq!(answered, asks.iter().map(|ask| ask * 10).collect::<Vec<_>>(), "the answers are in the order of the asks, whichever was let go first");
    assert_eq!(most_in_it.load(Ordering::SeqCst), MOST_AT_ONCE, "as many at once as are allowed, and no more");
    assert!(asked_a_few_at_a_time(Vec::<usize>::new(), |ask| ask).is_empty(), "no ask, no answer");
}
