//! The VM a plugin runs in: which libraries it has, which names it can see, where `print` goes, how it is stopped and what it can call.
//!
//! Everything is put in place before `Lua::sandbox`, which turns the library tables and the table of globals read-only and gives the plugin's own globals a table of their
//! own: a plugin that assigns a global (`function tick() end`) writes to that table, which the host reads its entry points from, and cannot change what it shares with the
//! host's code.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mlua::{Error, Function, Lua, LuaOptions, StdLib, Value, Variadic, VmState};

use super::convert::{self, DataCaps};
use super::modules::{self, Folder, Source};
use super::vm_thread::failure;
use super::{Failure, Limits, Native, Shared, Spec, locked, ui};

/// The libraries a plugin is given. Luau has no `io` and no `package`; `debug` (which could read the host's functions), `buffer` and `vector` are left out. The base
/// library is always there and is cut down by `GLOBALS` below.
fn plugin_libs() -> StdLib {
    StdLib::COROUTINE | StdLib::TABLE | StdLib::OS | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH
}

/// Every global a plugin can see. The VM keeps these and takes the rest away (the engine puts in `loadstring`, `collectgarbage` and the functions of the environment,
/// and the base library has `newproxy` and `gcinfo`), so a new function in a new version of the engine is not in a plugin's reach until it is written here.
pub(super) const GLOBALS: &[&str] = &[
    "_G", "_VERSION", "assert", "bit32", "coroutine", "cursio", "error", "getmetatable", "ipairs", "math", "next", "os", "pairs", "pcall", "print", "rawequal", "rawget",
    "rawlen", "rawset", "require", "select", "setmetatable", "string", "table", "tonumber", "tostring", "type", "typeof", "ui", "unpack", "utf8", "xpcall",
];

/// How often the interrupt reads the clock: once in this many safepoints. A safepoint is a few nanoseconds apart, a clock read is not.
const CLOCK_EVERY: u32 = 256;

/// What the interrupt reads: the deadline of what runs now, and whether it has been passed. The VM's thread is the only one that touches it.
pub(super) struct Clock {
    deadline: Cell<Option<Instant>>,
    tripped: Cell<bool>,
    ticks: Cell<u32>,
}

impl Clock {
    pub(super) fn new() -> Rc<Clock> {
        Rc::new(Clock { deadline: Cell::new(None), tripped: Cell::new(false), ticks: Cell::new(0) })
    }

    /// Starts the clock for what runs next: it has `budget` from now.
    pub(super) fn arm(&self, budget: Duration) {
        self.ticks.set(0);
        self.tripped.set(false);
        self.deadline.set(Instant::now().checked_add(budget));
    }

    pub(super) fn disarm(&self) {
        self.deadline.set(None);
    }

    /// Whether the deadline passed while it was armed (or the VM was told to stop).
    pub(super) fn tripped(&self) -> bool {
        self.tripped.get()
    }
}

/// The VM, and the function that loads a module: the thread loads the entry file through it.
pub(super) struct Opened {
    pub(super) lua: Lua,
    pub(super) require: Function,
}

/// Makes the VM of a plugin: libraries, limits, `require`, `print`, the natives, the node builders (`ui`), the cut-down globals and the sandbox.
pub(super) fn open(spec: &Spec, shared: &Arc<Shared>, clock: &Rc<Clock>) -> Result<Opened, Failure> {
    // The code of a plugin that a window runs was read once and is served from memory; one that was not is read from its folder as a module is asked for.
    let folder = match &spec.bundle {
        Some(bundle) => Source::Bundle { bundle: bundle.clone(), most_bytes: spec.limits.source_bytes },
        None => Source::Folder(Folder::open(&spec.folder, spec.limits.source_bytes).map_err(Failure::Files)?),
    };
    folder.find(&spec.entry).map_err(Failure::Files)?;
    let lua = Lua::new_with(plugin_libs(), LuaOptions::new()).map_err(|error| failure(&error))?;
    lua.set_memory_limit(spec.limits.memory).map_err(|error| failure(&error))?;
    guard(&lua, clock.clone(), shared.clone());
    let require = modules::install(&lua, folder, shared.clone()).map_err(|error| failure(&error))?;
    install_print(&lua, shared.clone(), &spec.limits).map_err(|error| failure(&error))?;
    install_natives(&lua, &spec.natives, &spec.limits.data).map_err(|error| failure(&error))?;
    ui::install(&lua).map_err(|error| failure(&error))?;
    prune_globals(&lua).map_err(|error| failure(&error))?;
    lua.sandbox(true).map_err(|error| failure(&error))?;
    Ok(Opened { lua, require })
}

/// Stops script code at the deadline, and when the VM is told to stop. Once it has fired it fires at every safepoint after, so that a `pcall` (or a coroutine) that
/// catches the error is stopped again by the next call or the next turn of its loop, and nothing the plugin does keeps it running.
fn guard(lua: &Lua, clock: Rc<Clock>, shared: Arc<Shared>) {
    lua.set_interrupt(move |_| {
        if clock.tripped.get() {
            return Err(Error::runtime("the plugin ran out of time"));
        }
        if shared.stop.load(Ordering::Relaxed) {
            clock.tripped.set(true);
            return Err(Error::runtime("the plugin was stopped"));
        }
        let ticks = clock.ticks.get().wrapping_add(1);
        clock.ticks.set(ticks);
        if ticks.is_multiple_of(CLOCK_EVERY)
            && let Some(deadline) = clock.deadline.get()
            && Instant::now() >= deadline
        {
            clock.tripped.set(true);
            return Err(Error::runtime("the plugin ran out of time"));
        }
        Ok(VmState::Continue)
    });
}

/// `print` writes to the VM's log, not to the program's output: the newest `Limits::log_lines` lines, each cut to `Limits::log_line_chars` characters.
fn install_print(lua: &Lua, shared: Arc<Shared>, limits: &Limits) -> mlua::Result<()> {
    let (lines, chars) = (limits.log_lines, limits.log_line_chars);
    let print = lua.create_function(move |_, arguments: Variadic<Value>| {
        let mut line = String::new();
        for (at, argument) in arguments.iter().enumerate() {
            if at > 0 {
                line.push('\t');
            }
            line.push_str(&shown(argument));
            // A line is cut anyway: a long text that was printed is not copied to its end.
            if line.len() > chars.saturating_mul(4) {
                break;
            }
        }
        let line = crate::graphemes::head(&line, chars).to_string();
        let mut log = locked(&shared.log);
        while lines > 0 && log.len() >= lines {
            log.pop_front();
        }
        if lines > 0 {
            log.push_back(line);
            // Counted under the lock that the log is read under, so that a reader never sees a line without its count.
            shared.printed.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    })?;
    lua.globals().raw_set("print", print)
}

/// What `print` writes for a value: a string as it is (bytes that are not UTF-8 are replaced), anything else as `tostring` would.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.to_string_lossy(),
        other => other.to_string().unwrap_or_else(|_| other.type_name().to_string()),
    }
}

/// The table `cursio`: the natives the program gave and `null`, read-only. A native takes one value and answers one; both cross as JSON (`convert`).
fn install_natives(lua: &Lua, natives: &[Native], caps: &DataCaps) -> mlua::Result<()> {
    let table = lua.create_table()?;
    table.raw_set("null", Value::NULL)?;
    for native in natives {
        let (name, run, caps) = (native.name, native.run.clone(), caps.clone());
        let function = lua.create_function(move |lua, argument: Value| {
            let argument = convert::to_json(&argument, &caps).map_err(|refused| refused.into_error(name))?;
            let answer = run(argument).map_err(|why| Error::runtime(format!("{name}: {why}")))?;
            convert::from_json(lua, &answer, &caps).map_err(|refused| refused.into_error(name))
        })?;
        table.raw_set(name, function)?;
    }
    table.set_readonly(true);
    lua.globals().raw_set("cursio", table)
}

/// Takes from the globals every name that is not in `GLOBALS`.
fn prune_globals(lua: &Lua) -> mlua::Result<()> {
    let globals = lua.globals();
    let mut doomed = Vec::new();
    for pair in globals.pairs::<Value, Value>() {
        let (key, _) = pair?;
        let keep = match &key {
            Value::String(name) => name.to_str().map(|name| GLOBALS.contains(&&*name)).unwrap_or(false),
            _ => false,
        };
        if !keep {
            doomed.push(key);
        }
    }
    for key in doomed {
        globals.raw_set(key, Value::Nil)?;
    }
    Ok(())
}
