//! How busy the computer is that an agent is started on, and how much longer its start is given because of it.
//!
//! A start is the computer's work before it is the agent's: a Node program that needs 0.3 s of processor time took 11 s of the clock on a Mac at a load of 36 to 70, and the agents that were
//! tried there (omp, Claude Code, Codex, OpenCode, pi) were ready only after 30 to 66 s. An agent that is slow because the computer is busy is not one that is dead, so the wait for its
//! `initialize` grows with the load (`start_factor`). The load is read once, where the options of a Thread are made (`cli::command`), and carried in them (`Options::start_factor`): the engine itself asks the
//! computer nothing, so a test, a replay and a recording keep the usual wait. The window's line of a silent start says the same fact in words (`chat_ui::cards`), by the same rule.

/// How many times its cores the one-minute load of a computer must be above for the computer to be busy. A start that has said nothing for what its card calls a typical wait is most
/// often a start on a machine that has more to do than it can: omp's session comes 14 to 17 s after the request on a loaded Mac. The load is a number the system already keeps
/// (`getloadavg` is a call, not a program that is started), so it can be asked for nothing.
pub(crate) const BUSY_TIMES_CORES: f64 = 1.5;

/// The most that a busy computer lengthens the wait for `initialize`: the usual wait times this, and no more, so that an agent that never answers is given up on in a bounded time
/// however high the load goes.
pub(crate) const MOST_START_FACTOR: u32 = 4;

/// Whether a computer of `cores` cores with the one-minute load `load` is busy: the load is more than `BUSY_TIMES_CORES` times the cores. A load that is not a number, and a
/// count of no cores, say nothing.
pub(crate) fn is_busy(load: f64, cores: usize) -> bool {
    cores > 0 && load.is_finite() && load > BUSY_TIMES_CORES * cores as f64
}

/// How many times the usual wait for `initialize` an agent is given on a computer of `cores` cores with the one-minute load `load`: the load for each core, rounded up to a whole
/// number and held at `MOST_START_FACTOR`. A computer that is not busy (`is_busy`: a load of 1.5 for each core or less is an ordinary day), a load that is not a number and a count
/// of no cores are the usual wait, 1.
pub(crate) fn start_factor(load: f64, cores: usize) -> u32 {
    if !is_busy(load, cores) {
        return 1;
    }
    // A busy computer has more than 1.5 for each core, so the rounded-up count is at least 2 here, and a huge one is held at the most.
    (load / cores as f64).ceil().min(f64::from(MOST_START_FACTOR)) as u32
}

/// The one-minute load of this computer and its cores, none where the system does not say (a call that fails, and Windows, which keeps no such number). A test never reads the
/// computer that runs it: it is none there, so what a test says of a load is what the test told.
pub(crate) fn machine_load() -> Option<(f64, usize)> {
    #[cfg(all(unix, not(test)))]
    {
        let mut average = [0.0_f64];
        // SAFETY: `getloadavg` writes at most as many numbers as it is asked for, and one is asked for into a buffer of one.
        let got = unsafe { libc::getloadavg(average.as_mut_ptr(), 1) };
        let cores = std::thread::available_parallelism().ok()?.get();
        (got == 1).then_some((average[0], cores))
    }
    #[cfg(not(all(unix, not(test))))]
    {
        None
    }
}

/// `start_factor` for this computer as it is now: 1 where it says no load.
pub(crate) fn start_factor_here() -> u32 {
    machine_load().map_or(1, |(load, cores)| start_factor(load, cores))
}
