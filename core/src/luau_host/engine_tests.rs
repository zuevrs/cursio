//! The engine is in the build and speaks Luau, and what having it costs in time: a VM to make, a plugin to load, a call into it.
//!
//! The numbers are read with `CURSIO_LUAU_TIMINGS=1 cargo test --locked --release --features offscreen luau_host::engine_tests::timings -- --nocapture`.
//! Without the variable that test returns at once (an `#[ignore]` would be counted by the Windows list of ignored tests, which only goes down).

use std::time::{Duration, Instant};

use mlua::{Function, Lua, LuaOptions, StdLib, Table};

/// The libraries a plugin is given. Luau has no `io` and no `package`; `debug`, `buffer` and `vector` are left out.
fn plugin_libs() -> StdLib {
    StdLib::COROUTINE | StdLib::TABLE | StdLib::OS | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH
}

fn new_vm() -> Lua {
    Lua::new_with(plugin_libs(), LuaOptions::default()).expect("a VM")
}

#[test]
fn the_engine_runs_luau_and_not_plain_lua() {
    let lua = new_vm();
    // `+=` and a type on a local are Luau's own: Lua 5.4 stops at both.
    let sum: i64 = lua.load("local total: number = 0 for i = 1, 10 do total += i end return total").eval().expect("the chunk runs");
    assert_eq!(sum, 55);
    let version: String = lua.globals().get("_VERSION").expect("a version");
    assert!(version.starts_with("Luau"), "{version}");
}

#[test]
fn the_engine_is_asked_for_with_luau_alone() {
    // `luau-jit` makes native code and needs memory that may be executed; `send`, `async` and `serialize` bring crates (and threads of a VM) that no plugin needs.
    let manifest = include_str!("../../../Cargo.toml");
    let line = manifest.lines().find(|line| line.starts_with("mlua = ")).expect("the engine is a dependency");
    assert!(line.contains(r#"features = ["luau"]"#) && line.contains("default-features = false"), "{line}");
}

const BLOCK: &str = "function card_{n}(ctx)
    local rows = {}
    for i = 1, 8 do
        rows[#rows + 1] = { label = string.format('item %d of %s', i, ctx.name), value = (i * 3) % 7, hot = i % 2 == 0 }
    end
    table.sort(rows, function(a, b) return a.value > b.value end)
    local out = {}
    for _, row in ipairs(rows) do
        out[#out + 1] = row.label .. ': ' .. tostring(row.value)
    end
    return table.concat(out, '\\n')
end
";

/// A plugin of `blocks` * 11 lines: functions that build tables, sort them and join strings, the way a plugin that draws a card does.
fn plugin_source(blocks: usize) -> String {
    let mut source = String::new();
    for n in 0..blocks {
        source.push_str(&BLOCK.replace("{n}", &n.to_string()));
    }
    source.push_str("function tick(ctx) return card_0(ctx) end\n");
    source
}

#[test]
fn the_plugin_of_the_timings_runs() {
    let lua = new_vm();
    lua.load(plugin_source(3)).set_name("=plugin").exec().expect("the plugin loads");
    let tick: Function = lua.globals().get("tick").expect("tick");
    let ctx = lua.create_table().expect("a table");
    ctx.set("name", "probe").expect("a name");
    let text: String = tick.call(ctx).expect("tick runs");
    assert_eq!(text.lines().count(), 8);
    assert!(text.starts_with("item 2 of probe: 6\nitem 4 of probe: 5\nitem 6 of probe: 4\n"), "{text}");
}

/// The time `work` takes for each of `runs` runs, where `work` times the part that it means and returns it.
fn measured(runs: usize, mut work: impl FnMut() -> Duration) -> String {
    let mut taken: Vec<Duration> = (0..runs).map(|_| work()).collect();
    taken.sort();
    format!("median {:>8.1?}, worst {:>8.1?} ({} runs)", taken[taken.len() / 2], taken[taken.len() - 1], taken.len())
}

fn timed<T>(work: impl FnOnce() -> T) -> Duration {
    let start = Instant::now();
    std::hint::black_box(work());
    start.elapsed()
}

#[test]
fn timings() {
    if std::env::var_os("CURSIO_LUAU_TIMINGS").is_none() {
        return;
    }
    println!("Luau engine:");
    println!("  Lua::new() (every safe library)            {}", measured(200, || timed(Lua::new)));
    println!("  Lua::new_with(the plugin libraries)        {}", measured(200, || timed(new_vm)));
    println!("  sandbox(true) on a fresh VM                {}", measured(200, || {
        let lua = new_vm();
        timed(|| lua.sandbox(true).expect("the sandbox"))
    }));
    println!("  memory of a VM with no plugin              {} bytes", new_vm().used_memory());
    for blocks in [1usize, 40] {
        let source = plugin_source(blocks);
        println!(
            "  load of a plugin of {:>3} lines, {:>5} bytes   {}",
            source.lines().count(),
            source.len(),
            measured(100, || {
                let lua = new_vm();
                timed(|| lua.load(source.as_str()).set_name("=plugin").exec().expect("the plugin loads"))
            })
        );
        let lua = new_vm();
        lua.load(source.as_str()).set_name("=plugin").exec().expect("the plugin loads");
        println!("    memory of that VM after the load         {} bytes", lua.used_memory());
        let tick: Function = lua.globals().get("tick").expect("tick");
        let ctx: Table = lua.create_table().expect("a table");
        ctx.set("name", "probe").expect("a name");
        println!("    one call of tick(ctx)                    {}", measured(2000, || {
            timed(|| tick.call::<String>(&ctx).expect("tick runs"))
        }));
    }
    // The same loop is run by the host with its deadline watching (`natives_tests::what_a_start_and_a_call_cost`): the difference is what the watch costs.
    let lua = new_vm();
    lua.sandbox(true).expect("the sandbox");
    lua.load(SPIN).exec().expect("the loop loads");
    let spin: Function = lua.globals().get("spin").expect("spin");
    println!("  a loop of 1,000,000 turns, sandboxed         {}", measured(20, || timed(|| spin.call::<i64>(()).expect("the loop runs"))));
}

/// A million turns of a loop that does a little arithmetic in each.
pub(super) const SPIN: &str = "function spin() local n = 0 for i = 1, 1000000 do n = n + i % 7 end return n end";
