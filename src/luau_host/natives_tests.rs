//! The VM as a thread: one for each plugin, calls one at a time, a caller that is never held, and the functions of the program that a plugin may call.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::support::{Gate, answer_of, patient, quick, spec, start, start_with, wait_until};
use super::{Failure, Limits, Native, Vm};

fn this_thread() -> String {
    format!("{:?}", thread::current().id())
}

fn thread_native() -> Native {
    Native::new("thread", |_| Ok(json!(this_thread())))
}

#[test]
fn each_vm_runs_on_a_thread_of_its_own_and_keeps_it() {
    let script = "function who() return cursio.thread() end";
    let a = start_with("own_a", script, Limits::default(), vec![thread_native()]).expect("starts");
    let b = start_with("own_b", script, Limits::default(), vec![thread_native()]).expect("starts");
    let (in_a, in_b) = (a.call("who", Json::Null).expect("answers"), b.call("who", Json::Null).expect("answers"));
    assert_ne!(in_a, json!(this_thread()), "not the caller's thread");
    assert_ne!(in_a, in_b, "not each other's");
    assert_eq!(a.call("who", Json::Null), Ok(in_a), "the same thread for every call");
}

#[test]
fn the_thread_ends_with_the_vm_and_takes_what_it_held_with_it() {
    let token = Arc::new(());
    let held = token.clone();
    let native = Native::new("held", move |_| Ok(json!(Arc::strong_count(&held))));
    let vm = start_with("ends", "function count() return cursio.held() end", Limits::default(), vec![native]).expect("starts");
    assert!(Arc::strong_count(&token) >= 2);
    assert!(vm.call("count", Json::Null).is_ok());
    drop(vm);
    assert_eq!(Arc::strong_count(&token), 1, "the natives and the VM that held them are gone");
}

#[test]
fn a_vm_that_fails_to_start_leaves_nothing_behind() {
    let token = Arc::new(());
    let held = token.clone();
    let native = Native::new("held", move |_| Ok(json!(Arc::strong_count(&held))));
    let started = start_with("nostart", "this is not luau", Limits::default(), vec![native]);
    assert!(matches!(started, Err(Failure::Script(_))));
    assert_eq!(Arc::strong_count(&token), 1);
}

#[test]
fn a_native_takes_json_and_answers_json_and_its_error_is_the_plugins_to_catch() {
    let natives = vec![
        Native::new("echo", Ok),
        Native::new("fail", |_| Err("no place for that".to_string())),
        Native::new("count", |value| Ok(json!(value.as_array().map_or(0, Vec::len)))),
    ];
    let vm = start_with(
        "natives",
        "function run(x) return cursio.echo(x) end
         function counted() return cursio.count({ 1, 2, 3 }) end
         function nothing() return cursio.echo() end
         function caught() local ok, err = pcall(cursio.fail, {}) return { ok = ok, err = tostring(err) } end
         function uncaught() cursio.fail({}) end
         function wrong() return cursio.echo(print) end
         function names() local out = {} for k in pairs(cursio) do out[#out + 1] = k end table.sort(out) return out end",
        Limits::default(),
        natives,
    )
    .expect("starts");
    let document = json!({ "a": [1, 2, { "b": "c" }], "d": 0.5 });
    assert_eq!(vm.call("run", document.clone()), Ok(document));
    assert_eq!(vm.call("counted", Json::Null), Ok(json!(3)));
    assert_eq!(vm.call("nothing", Json::Null), Ok(Json::Null));
    let caught = vm.call("caught", Json::Null).expect("answers");
    assert_eq!(caught["ok"], json!(false));
    assert!(caught["err"].as_str().expect("text").contains("fail: no place for that"), "{caught}");
    match vm.call("uncaught", Json::Null) {
        Err(Failure::Script(why)) => assert!(why.contains("no place for that"), "{why}"),
        other => panic!("{other:?}"),
    }
    match vm.call("wrong", Json::Null) {
        Err(Failure::Script(why)) => assert!(why.contains("echo: value: a function cannot be sent"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(vm.call("names", Json::Null), Ok(json!(["count", "echo", "fail", "null"])));
}

#[test]
fn a_vm_takes_one_call_at_a_time() {
    let gate = Gate::new();
    let vm = start_with("busy", "function wait() cursio.gate() return 'done' end function ok() return 1 end", patient(), vec![gate.native("gate")]).expect("starts");
    let running = vm.submit("wait", Json::Null).expect("sent");
    assert_eq!(vm.submit("ok", Json::Null).err(), Some(Failure::Busy));
    gate.open();
    assert_eq!(running.wait(), Ok(json!("done")));
    assert_eq!(vm.call("ok", Json::Null), Ok(json!(1)), "and the next call is taken once the answer is in");
}

#[test]
fn poll_never_waits_and_hands_over_the_answer_once() {
    let gate = Gate::new();
    let vm = start_with("poll", "function wait() cursio.gate() return 'done' end", patient(), vec![gate.native("gate")]).expect("starts");
    let mut pending = vm.submit("wait", Json::Null).expect("sent");
    assert!(gate.wait_entered(), "the call is running");
    // The call is held shut: a poll that waited for it would not come back.
    assert!(pending.poll().is_none(), "the call is still running");
    assert!(pending.poll().is_none());
    gate.open();
    assert_eq!(answer_of(&mut pending), Some(Ok(json!("done"))));
    assert!(pending.poll().is_none(), "the answer is handed over once");
}

#[test]
fn a_call_that_cannot_be_stopped_does_not_hold_the_caller() {
    // The engine stops Luau code at the deadline. A native that does not return is where it cannot, and the caller gives it up after the grace.
    let gate = Gate::new();
    let limits = Limits { call: Duration::from_millis(100), grace: Duration::from_millis(200), ..Limits::default() };
    let vm = start_with("stuck", "function hang() cursio.gate() return 'late' end function ok() return 1 end", limits, vec![gate.native("gate")]).expect("starts");
    assert_eq!(vm.call("hang", Json::Null), Err(Failure::Deadline));
    assert!(!gate.passed(), "the caller was given its answer while the native was still held");
    assert!(vm.is_gone());
    assert_eq!(vm.call("ok", Json::Null), Err(Failure::Gone), "a VM that was given up takes no more work");
    assert_eq!(vm.submit("ok", Json::Null).err(), Some(Failure::Gone));
    drop(vm);
    assert!(!gate.passed(), "dropping the VM did not wait for the native");
    gate.open();
    assert!(wait_until(|| gate.passed()), "the native returns once it is let go");
}

#[test]
fn dropping_a_vm_in_the_middle_of_a_call_stops_the_script() {
    let started = Arc::new(AtomicBool::new(false));
    let flag = started.clone();
    let announce = Native::new("started", move |_| {
        flag.store(true, Ordering::SeqCst);
        Ok(Json::Null)
    });
    let vm = start_with("dropped", "function spin() cursio.started() while true do end end", patient(), vec![announce]).expect("starts");
    let shared = vm.shared.clone();
    let _pending = vm.submit("spin", Json::Null).expect("sent");
    assert!(wait_until(|| started.load(Ordering::SeqCst)), "the script is running");
    drop(vm);
    assert!(wait_until(|| shared.gone.load(Ordering::SeqCst)), "the script was stopped and its thread ended");
}

#[test]
fn a_caller_that_drops_the_pending_call_leaves_the_vm_free_once_it_ends() {
    let vm = start_with("abandon", "function spin() while true do end end function ok() return 1 end", quick(), Vec::new()).expect("starts");
    drop(vm.submit("spin", Json::Null).expect("sent"));
    let mut taken = None;
    assert!(
        wait_until(|| match vm.call("ok", Json::Null) {
            Err(Failure::Busy) => false,
            other => {
                taken = Some(other);
                true
            }
        }),
        "the VM stayed busy"
    );
    assert_eq!(taken, Some(Ok(json!(1))));
}

#[test]
fn a_calls_arguments_and_the_reply_are_held_to_the_caps() {
    let limits = Limits { data: super::DataCaps { values: 50, ..super::DataCaps::default() }, ..Limits::default() };
    let vm = start_with("caps", "function echo(x) return x end function grow() local t = {} for i = 1, 100 do t[i] = i end return t end", limits, Vec::new()).expect("starts");
    let many: Vec<u32> = (0..100).collect();
    match vm.call("echo", json!(many)) {
        Err(Failure::Data(why)) => assert!(why.contains("more than 50 values"), "{why}"),
        other => panic!("{other:?}"),
    }
    match vm.call("grow", Json::Null) {
        Err(Failure::Data(why)) => assert!(why.contains("more than 50 values"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(vm.call("echo", json!([1, 2, 3])), Ok(json!([1, 2, 3])));
}

#[test]
fn many_vms_at_once_each_with_its_own_state() {
    thread::scope(|scope| {
        let handles: Vec<_> = (0..16)
            .map(|n| {
                scope.spawn(move || {
                    let vm = start(&format!("many{n}"), "total = 0 function add(x) total = total + x return total end");
                    let mut last = Json::Null;
                    for step in 1..=5 {
                        last = vm.call("add", json!(n + step)).expect("answers");
                    }
                    (n, last)
                })
            })
            .collect();
        for handle in handles {
            let (n, last) = handle.join().expect("the thread ends");
            let expected: i64 = (1..=5).map(|step| n + step).sum();
            assert_eq!(last, json!(expected), "VM {n} kept its own total");
        }
    });
}

#[test]
fn a_native_that_panics_ends_the_vm_and_not_the_caller() {
    let panics = Native::new("panics", |_| panic!("a native went wrong"));
    let vm = start_with("panicking", "function go() cursio.panics() return 1 end function ok() return 1 end", Limits::default(), vec![panics]).expect("starts");
    assert_eq!(vm.call("go", Json::Null), Err(Failure::Gone));
    assert!(wait_until(|| vm.is_gone()), "the VM has ended");
    assert_eq!(vm.call("ok", Json::Null), Err(Failure::Gone));
}

#[test]
fn a_vm_can_be_held_by_the_window_and_moved_between_threads() {
    fn sendable<T: Send>() {}
    fn shareable<T: Send + Sync>() {}
    shareable::<Vm>();
    sendable::<super::Pending>();
    sendable::<Failure>();
}

#[test]
fn a_spec_has_the_defaults_of_a_plugin_that_draws_a_card() {
    let spec = spec("defaults", "x = 1");
    assert_eq!(spec.entry, "main");
    assert!(spec.natives.is_empty());
    assert_eq!(spec.limits.memory, 64 << 20);
    assert_eq!(spec.limits.call, Duration::from_secs(2));
}

#[test]
fn what_a_start_and_a_call_cost() {
    if std::env::var_os("CURSIO_LUAU_TIMINGS").is_none() {
        return;
    }
    let mut starts = Vec::new();
    let mut calls = Vec::new();
    let mut busiest = Vec::new();
    for round in 0..50 {
        let spec = spec(
            &format!("cost{round}"),
            "function tick(x) return { n = x.n + 1, label = 'card ' .. x.n } end function busy() local t = {} for i = 1, 2000 do t[#t + 1] = i * 2 end return #t end",
        );
        let began = Instant::now();
        let vm = Vm::start(spec).expect("starts");
        starts.push(began.elapsed());
        for _ in 0..20 {
            let began = Instant::now();
            vm.call("tick", json!({ "n": 1 })).expect("answers");
            calls.push(began.elapsed());
        }
        let began = Instant::now();
        vm.call("busy", Json::Null).expect("answers");
        busiest.push(began.elapsed());
    }
    let describe = |mut taken: Vec<Duration>| {
        taken.sort();
        format!("median {:>8.1?}, worst {:>8.1?} ({} runs)", taken[taken.len() / 2], taken[taken.len() - 1], taken.len())
    };
    println!("Luau host:");
    println!("  Vm::start (thread, VM, sandbox, a 2-line plugin)  {}", describe(starts));
    println!("  call of tick(x), a small document each way        {}", describe(calls));
    println!("  call of busy(), 2000 loop turns and a list        {}", describe(busiest));
    let vm = start("spin", super::engine_tests::SPIN);
    let mut spins = Vec::new();
    for _ in 0..20 {
        let began = Instant::now();
        vm.call("spin", Json::Null).expect("answers");
        spins.push(began.elapsed());
    }
    println!("  a loop of 1,000,000 turns, the deadline watching  {}", describe(spins));
}
