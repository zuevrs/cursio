//! What a plugin can name, and what it cannot: no file, no program, no network, no way to load code that the plugin's folder does not hold, nothing of the host's
//! to change. The list of globals is exact, so a function that a new version of the engine brings is not in a plugin's reach until it is written down.

use serde_json::{Value as Json, json};

use super::support::{start, start_with};
use super::vm_thread::MOST_SCRIPT_TEXT;
use super::{Failure, Limits, Vm};
use crate::testkit::hostile;

/// The names of a table of the VM, sorted, as the plugin sees them.
fn names_in(vm: &Vm, table: &str) -> Vec<String> {
    let answer = vm.call("names", json!(table)).expect("the names come back");
    answer.as_array().expect("a list").iter().map(|name| name.as_str().expect("text").to_string()).collect()
}

const NAMES: &str = "function names(table_name)
    local source = _G
    if table_name ~= '_G' then source = _G[table_name] end
    local out = {}
    for key in pairs(source) do out[#out + 1] = tostring(key) end
    table.sort(out)
    return out
end";

#[test]
fn the_globals_are_exactly_these() {
    let vm = start("globals", NAMES);
    assert_eq!(
        names_in(&vm, "_G"),
        [
            "_G", "_VERSION", "assert", "bit32", "coroutine", "cursio", "error", "getmetatable", "ipairs", "math", "next", "os", "pairs", "pcall", "print", "rawequal",
            "rawget", "rawlen", "rawset", "require", "select", "setmetatable", "string", "table", "tonumber", "tostring", "type", "typeof", "ui", "unpack", "utf8", "xpcall"
        ]
    );
}

#[test]
fn os_has_the_clock_and_the_date_and_nothing_that_touches_the_system() {
    let vm = start("os", NAMES);
    assert_eq!(names_in(&vm, "os"), ["clock", "date", "difftime", "time"]);
}

#[test]
fn what_reaches_outside_is_not_there() {
    let vm = start(
        "outside",
        "function gone()
            local missing = {}
            for _, name in ipairs({ 'io', 'package', 'debug', 'loadstring', 'load', 'dofile', 'loadfile', 'getfenv', 'setfenv', 'collectgarbage', 'newproxy', 'gcinfo',
                                    'fetch', 'http', 'socket', 'net', 'jit', 'ffi', 'buffer', 'vector', 'bit', 'module', 'shell', 'process' }) do
                if _G[name] == nil then missing[#missing + 1] = name end
            end
            for _, name in ipairs({ 'execute', 'exit', 'getenv', 'remove', 'rename', 'tmpname', 'setlocale' }) do
                if os[name] == nil then missing[#missing + 1] = 'os.' .. name end
            end
            return #missing
        end",
    );
    assert_eq!(vm.call("gone", Json::Null), Ok(json!(24 + 7)));
}

#[test]
fn a_plugin_cannot_load_a_library_or_a_file_by_name() {
    let vm = start(
        "nolibs",
        "function try(name) local ok, err = pcall(require, name) return { ok = ok, err = tostring(err) } end",
    );
    for name in ["io", "os", "socket", "debug", "ffi", "string"] {
        let answer = vm.call("try", json!(name)).expect("pcall answers");
        assert_eq!(answer["ok"], json!(false), "{name}");
        assert!(answer["err"].as_str().expect("text").contains("no module"), "{name}: {answer}");
    }
}

#[test]
fn a_plugin_cannot_change_what_it_shares_with_the_host() {
    let vm = start(
        "readonly",
        "function change(what)
            if what == 'string' then string.rep = nil
            elseif what == 'math' then math.floor = function() return 0 end
            elseif what == 'table' then table.insert = nil
            elseif what == 'globals' then _G.extra = 1
            elseif what == 'metatable' then setmetatable(_G, {})
            elseif what == 'cursio' then cursio.null = 1
            elseif what == 'stringmeta' then getmetatable('').__index = {}
            elseif what == 'os' then os.time = nil end
            return 'changed'
        end",
    );
    for what in ["string", "math", "table", "globals", "metatable", "cursio", "stringmeta", "os"] {
        match vm.call("change", json!(what)) {
            Err(Failure::Script(why)) => assert!(why.contains("readonly"), "{what}: {why}"),
            other => panic!("{what}: {other:?}"),
        }
    }
}

#[test]
fn a_plugin_defines_its_own_globals_and_the_host_calls_them() {
    let vm = start("own", "counter = 0 function bump(by) counter = counter + by return counter end");
    assert_eq!(vm.call("bump", json!(2)), Ok(json!(2)));
    assert_eq!(vm.call("bump", json!(3)), Ok(json!(5)), "the VM keeps its state between calls");
}

#[test]
fn the_functions_of_the_base_library_are_not_entry_points() {
    let vm = start("entry", "function ok() return 1 end");
    for name in ["print", "pcall", "require", "string", "nope", "bad name", "", "a.b", "1abc"] {
        assert_eq!(vm.call(name, Json::Null), Err(Failure::Missing(name.to_string())), "{name:?}");
    }
    assert_eq!(vm.call("ok", Json::Null), Ok(json!(1)));
}

#[test]
fn print_goes_to_the_log_of_the_vm() {
    let vm = start("print", "print('loaded', 1, true, nil) function say(x) print('said', x) print(string.rep('y', 3), { }) end");
    assert_eq!(vm.log(), ["loaded\t1\ttrue\tnil"]);
    vm.call("say", json!("hello")).expect("runs");
    let log = vm.log();
    assert_eq!(log[1], "said\thello");
    assert!(log[2].starts_with("yyy\ttable"), "{}", log[2]);
}

#[test]
fn the_log_keeps_the_newest_lines_and_cuts_a_long_one() {
    let limits = Limits { log_lines: 5, log_line_chars: 12, ..Limits::default() };
    let vm = start_with(
        "log",
        "function many() for i = 1, 100 do print('line ' .. i) end print(string.rep('é', 50)) print(string.rep('x', 10000000)) end",
        limits,
        Vec::new(),
    )
    .expect("starts");
    vm.call("many", Json::Null).expect("runs");
    let log = vm.log();
    assert_eq!(log.len(), 5);
    assert_eq!(log[..3], ["line 98", "line 99", "line 100"]);
    assert_eq!(log[3], "é".repeat(12), "cut at 12 characters, not 12 bytes");
    assert_eq!(log[4], "x".repeat(12));
}

#[test]
fn a_line_of_print_is_cut_between_whole_clusters() {
    let limits = Limits { log_line_chars: 12, ..Limits::default() };
    let vm = start_with("cluster", "function say(text) print(text) end", limits, Vec::new()).expect("starts");
    hostile::each_cluster_at_the_cut(12, "tail", |what, line, kept| {
        vm.call("say", json!(line)).expect("runs");
        assert_eq!(vm.log().pop().as_deref(), Some(kept), "{what}: {line:?}");
    });
}

#[test]
fn the_text_of_a_script_error_is_cut_between_whole_clusters() {
    let vm = start("longerror", "function fail(text) error(text, 0) end");
    hostile::each_cluster_at_the_cut(MOST_SCRIPT_TEXT, "tail", |what, line, kept| match vm.call("fail", json!(line)) {
        Err(Failure::Script(why)) => assert_eq!(why, kept, "{what}"),
        other => panic!("{what}: {other:?}"),
    });
}

#[test]
fn what_a_script_does_wrong_is_a_failure_that_names_the_file_and_the_line() {
    let started = start_with("syntax", "local x = \nfunction (", Limits::default(), Vec::new());
    match started {
        Err(Failure::Script(why)) => assert!(why.contains("main.luau:"), "{why}"),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("a syntax error started"),
    }
    let vm = start("errors", "function boom() error('boom') end function table_error() error({ code = 1 }) end function nothing() local x = nil return x.y end");
    match vm.call("boom", Json::Null) {
        Err(Failure::Script(why)) => assert!(why.contains("main.luau:1:") && why.contains("boom"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(vm.call("table_error", Json::Null), Err(Failure::Script(_))));
    match vm.call("nothing", Json::Null) {
        Err(Failure::Script(why)) => assert!(why.contains("main.luau:1:") && why.contains("index"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_a_function_returns_must_be_data() {
    let vm = start("reply", "function fn() return print end function nested() return { rows = { { run = print } } } end function fine() return { rows = { 1, 2 } } end");
    match vm.call("fn", Json::Null) {
        Err(Failure::Data(why)) => assert!(why.starts_with("value: a function cannot be sent"), "{why}"),
        other => panic!("{other:?}"),
    }
    match vm.call("nested", Json::Null) {
        Err(Failure::Data(why)) => assert!(why.starts_with("value.rows[1].run:"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(vm.call("fine", Json::Null), Ok(json!({ "rows": [1, 2] })));
}

#[test]
fn a_bytecode_chunk_cannot_be_run_through_the_vm() {
    // Text only: Luau does not check the bytecode that it is given, so a file of it is refused at the load.
    let folder = super::support::plugin("bytecode", &[("main.luau", "x = 1")]);
    std::fs::write(folder.join("main.luau"), b"\x05\x00junk that is not source").expect("a file");
    let spec = super::Spec::new("bytecode", folder);
    assert!(matches!(Vm::start(spec), Err(Failure::Script(_))));
}
