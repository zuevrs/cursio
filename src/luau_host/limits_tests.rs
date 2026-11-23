//! What a script is held to: the deadline for a call and for the load, the cap on memory, and the caller that is never held. The tests that expect a deadline give
//! the kind of failure and an upper bound on the wait that only a hang would break, never a tight time (a loaded machine takes any time it likes).

use serde_json::{Value as Json, json};

use super::support::{quick, start_with};
use super::{Failure, Limits, Vm};

/// A VM with the quick limits, from a script.
fn quick_vm(name: &str, main: &str) -> Vm {
    start_with(name, main, quick(), Vec::new()).expect("the plugin starts")
}

/// What a call answers. It never waits longer than the deadline and the grace after it, so a script that nothing stops shows as a failure and not as a hang.
fn answer_of(vm: &Vm, function: &str) -> Result<Json, Failure> {
    vm.call(function, Json::Null)
}

#[test]
fn an_endless_loop_is_stopped_at_the_deadline_and_the_vm_goes_on() {
    let vm = quick_vm("spin", "function spin() while true do end end function ok() return 7 end");
    assert_eq!(answer_of(&vm, "spin"), Err(Failure::Deadline));
    assert_eq!(answer_of(&vm, "ok"), Ok(json!(7)));
    assert_eq!(answer_of(&vm, "spin"), Err(Failure::Deadline), "and again");
    assert_eq!(answer_of(&vm, "ok"), Ok(json!(7)));
}

#[test]
fn a_script_cannot_hide_from_the_deadline_in_a_pcall_or_a_coroutine() {
    let vm = quick_vm(
        "hide",
        "function in_pcall() while true do pcall(function() while true do end end) end end
         function swallowed() local ok = pcall(function() while true do end end) return 'survived' end
         function in_coroutine() local run = coroutine.wrap(function() while true do end end) run() end
         function in_resume() local co = coroutine.create(function() while true do end end) while true do coroutine.resume(co) end end
         function in_xpcall() xpcall(function() while true do end end, function(e) while true do end end) return 1 end
         function ok() return 'fine' end",
    );
    for function in ["in_pcall", "swallowed", "in_coroutine", "in_resume", "in_xpcall"] {
        assert_eq!(answer_of(&vm, function), Err(Failure::Deadline), "{function}");
    }
    assert_eq!(answer_of(&vm, "ok"), Ok(json!("fine")));
}

#[test]
fn the_deadline_reaches_loops_that_run_inside_the_engines_own_functions() {
    let vm = quick_vm(
        "inside",
        "function sorting() local t = {} for i = 1, 100 do t[i] = i end table.sort(t, function(a, b) while true do end end) end
         function replacing() return (('x'):rep(100):gsub('x', function() while true do end end)) end
         function metamethod() local t = setmetatable({}, { __index = function() while true do end end }) return t.x end
         function waiting() while os.clock() < 1e9 do end end
         function matching() return (('a'):rep(60):find('.-.-.-.-.-.-.-.-b')) end
         function ok() return 1 end",
    );
    for function in ["sorting", "replacing", "metamethod", "waiting", "matching"] {
        assert_eq!(answer_of(&vm, function), Err(Failure::Deadline), "{function}");
    }
    assert_eq!(answer_of(&vm, "ok"), Ok(json!(1)));
}

#[test]
fn a_load_that_never_ends_is_a_deadline_and_leaves_no_vm() {
    let started = start_with("loadspin", "while true do end", quick(), Vec::new());
    assert!(matches!(started, Err(Failure::Deadline)));
}

#[test]
fn memory_runs_out_at_the_cap_and_the_vm_goes_on() {
    let limits = Limits { memory: 8 << 20, ..Limits::default() };
    let vm = start_with(
        "hog",
        "function strings() local t = {} for i = 1, 1e9 do t[i] = string.rep('x', 1000) .. i end return #t end
         function numbers() local t = {} for i = 1, 1e9 do t[i] = i end return #t end
         function doubling() local s = 'x' while true do s = s .. s end end
         function big() return string.rep('x', 100 * 1024 * 1024) end
         function ok() return 1 end",
        limits,
        Vec::new(),
    )
    .expect("the plugin starts");
    for function in ["strings", "numbers", "doubling", "big"] {
        assert_eq!(answer_of(&vm, function), Err(Failure::Memory), "{function}");
        assert!(vm.memory() < 8 << 20, "{function}: {} bytes are still held", vm.memory());
        assert_eq!(answer_of(&vm, "ok"), Ok(json!(1)), "after {function}");
    }
}

#[test]
fn a_script_that_catches_the_memory_error_and_goes_on_meets_the_deadline() {
    let limits = Limits { memory: 8 << 20, ..quick() };
    let vm = start_with(
        "stubborn",
        "function stubborn() while true do pcall(function() local t = {} for i = 1, 1e9 do t[i] = i end end) end end function ok() return 2 end",
        limits,
        Vec::new(),
    )
    .expect("the plugin starts");
    assert_eq!(answer_of(&vm, "stubborn"), Err(Failure::Deadline));
    assert_eq!(answer_of(&vm, "ok"), Ok(json!(2)));
}

#[test]
fn a_load_that_fills_memory_is_a_memory_failure_and_so_is_a_cap_below_the_engine() {
    let limits = Limits { memory: 8 << 20, ..Limits::default() };
    assert!(matches!(start_with("loadhog", "local t = {} for i = 1, 1e9 do t[i] = i end", limits, Vec::new()), Err(Failure::Memory)));
    let tiny = Limits { memory: 50 << 10, ..Limits::default() };
    assert!(matches!(start_with("tiny", "x = 1", tiny, Vec::new()), Err(Failure::Memory)));
}

#[test]
fn a_very_deep_recursion_is_an_error_of_the_script_and_not_a_crash() {
    let vm = quick_vm("deep", "function deep(n) return 1 + deep((n or 0) + 1) end function ok() return 3 end");
    match answer_of(&vm, "deep") {
        Err(Failure::Script(why)) => assert!(why.contains("overflow"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(answer_of(&vm, "ok"), Ok(json!(3)));
}

#[test]
fn a_source_nested_beyond_reason_is_a_syntax_error_and_not_a_crash() {
    let depth = 100_000;
    let parens = format!("return {}1{}", "(".repeat(depth), ")".repeat(depth));
    let tables = format!("return {}{}", "{".repeat(depth), "}".repeat(depth));
    let functions = format!("{}return 1{}", "return function() ".repeat(depth), " end".repeat(depth));
    for (what, source) in [("parentheses", parens), ("tables", tables), ("functions", functions)] {
        let limits = Limits { source_bytes: 4 << 20, ..Limits::default() };
        match start_with("nested", &format!("{source}\nfunction ok() return 1 end"), limits, Vec::new()) {
            Err(Failure::Script(why)) => assert!(!why.is_empty(), "{what}"),
            other => panic!("{what}: {:?}", other.map(|_| ())),
        }
    }
}
