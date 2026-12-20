//! The last answer of a move, and what is said of it when that answer is late, lost or ended by a hangup (`send`, `after_lost_answer`, `fetch`): the far end puts a sent file in place with one rename, and what is at
//! the place afterwards (once the far end is done with the file), not what came back about it, says what became of the file; a file that is fetched is held to the size and the sum that the far end said. The real far script runs in the far home of a test
//! world and only the end of the connection is put round it. What each case did is read from the disk (the file at the place, that very file, and what lies beside it) and from how many files the far end was given.

use super::tests::World;
use super::*;
use std::cell::Cell;
use std::os::unix::fs::MetadataExt as _;

static NOT: AtomicBool = AtomicBool::new(false);

const HOST: &str = "me@devbox";
const LOST: &str = "client_loop: send disconnect: Broken pipe";
const OLD: &[u8] = b"the old words";
const NEW: &[u8] = b"the new words";

/// An ssh of a test world that lets `on_put` say what a receive ends with, and counts what the far end was asked and given. `on_put` is handed the ssh of the world and what the receive is given: it may run the script there for
/// real (`put`) or read the file and leave it, and it may do anything else that happens at the same time (a person who presses Cancel).
struct Hooked<'a> {
    over: crate::remote::Over,
    on_put: Box<dyn Fn(&crate::remote::Over, &str, &mut dyn Read) -> Result<Executed, String> + 'a>,
    runs: Cell<usize>,
    puts: Cell<usize>,
}

impl<'a> Hooked<'a> {
    fn new(world: &World, on_put: impl Fn(&crate::remote::Over, &str, &mut dyn Read) -> Result<Executed, String> + 'a) -> Hooked<'a> {
        Hooked { over: world.over(), on_put: Box::new(on_put), runs: Cell::new(0), puts: Cell::new(0) }
    }
}

impl Ssh for Hooked<'_> {
    fn run(&self, script: &str) -> Result<Executed, String> {
        self.runs.set(self.runs.get() + 1);
        self.over.run(script)
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        self.puts.set(self.puts.get() + 1);
        (self.on_put)(&self.over, script, body)
    }

    fn get(&self, script: &str, sink: &mut dyn Write) -> Result<Executed, String> {
        self.over.get(script, sink)
    }
}

/// What tells a file from another at the same place: where it is kept, when it was last written, and how long it is.
fn mark(path: &Path) -> (u64, i64, i64, u64) {
    let meta = std::fs::metadata(path).unwrap();
    (meta.ino(), meta.mtime(), meta.mtime_nsec(), meta.len())
}

#[test]
fn a_cancel_that_comes_too_late_does_not_hide_a_file_that_the_far_end_put_in_place() {
    let world = World::new("final-late-cancel-put");
    std::fs::write(world.here("a.txt"), NEW).unwrap();
    std::fs::write(world.there("inbox/a.txt"), OLD).unwrap();
    let cancel = AtomicBool::new(false);
    // The far end is given all of the file and puts it in place; the person presses Cancel while it does, and the connection fails where the answer was to be.
    let ssh = Hooked::new(&world, |over, script, body| {
        let _ = over.put(script, body);
        cancel.store(true, Ordering::SeqCst);
        Err(LOST.to_string())
    });
    let plan = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let outcome = send(&ssh, HOST, &plan, &cancel, &mut |_| {});
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), NEW, "the far end put it in place");
    assert_eq!(outcome, Ok(()), "what is there is the answer: a cancel that came too late is not a file that was not put in place: {outcome:?}");
    assert_eq!(ssh.puts.get(), 1, "and nothing was sent twice");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"]);
}

#[test]
fn a_cancel_that_comes_too_late_is_still_a_cancel_when_the_far_end_put_nothing_in_place() {
    for (name, there) in [("final-late-cancel-kept", Some(OLD)), ("final-late-cancel-new", None)] {
        let world = World::new(name);
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        let dest = world.there("inbox/a.txt");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let before = there.map(|_| mark(&dest));
        let cancel = AtomicBool::new(false);
        // The far end reads all of it and the connection fails before it puts anything in place.
        let ssh = Hooked::new(&world, |_, _, body| {
            io::copy(body, &mut io::sink()).unwrap();
            cancel.store(true, Ordering::SeqCst);
            Err(LOST.to_string())
        });
        let plan = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        let outcome = send(&ssh, HOST, &plan, &cancel, &mut |_| {});
        assert_eq!(outcome, Err(Failure::Cancelled), "{name}: nothing was put in place, and the person ended it: {outcome:?}");
        assert_eq!(there.map(|_| mark(&dest)), before, "{name}: the file that was there is that very file");
        assert_eq!(world.left().len(), 1 + usize::from(there.is_some()), "{name}: {:?}", world.left());
    }
}

#[test]
fn a_cancel_that_ends_the_file_on_its_way_is_a_cancel_without_a_look_at_the_far_end() {
    let world = World::new("final-cancel-reader");
    let new = vec![7_u8; 2 * (128 << 10)];
    std::fs::write(world.here("a.bin"), &new).unwrap();
    std::fs::write(world.there("inbox/a.bin"), OLD).unwrap();
    let ssh = Hooked::new(&world, |over, script, body| over.put(script, body));
    let plan = prepare_send(&ssh, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    let asked = ssh.runs.get();
    let size = new.len() as u64;
    let cancel = AtomicBool::new(false);
    // The cancel comes with the last bytes: the reader gives the byte that makes the far end refuse.
    let outcome = send(&ssh, HOST, &plan, &cancel, &mut |done| {
        if done >= size {
            cancel.store(true, Ordering::SeqCst);
        }
    });
    assert_eq!(outcome, Err(Failure::Cancelled), "{outcome:?}");
    assert_eq!(ssh.runs.get(), asked, "the far end could not have put it in place, so it was not asked again");
    assert_eq!(std::fs::read(world.there("inbox/a.bin")).unwrap(), OLD);
}

/// An ssh that runs what it is told in the far home of `world`, with an `mv` and an `ln` of its own first on the path there: while a file `signal` of the world says `before` or `after`, the one that puts the file in place sends
/// the shell that runs the receiving script a hangup, as the far system does to what a login left behind when it ends that login, and puts the file in place first only for `after`. The script ends by its own trap, and
/// what the person is told of it is the status that it ended with, which ssh carries back whole.
fn hung_up(world: &World) -> crate::remote::Over {
    let shadow = world.root.join("shadow");
    std::fs::create_dir_all(&shadow).unwrap();
    let signal = world.root.join("signal");
    let text = format!(
        "#!/bin/sh\nme=$(basename \"$0\")\nreal=$(PATH=/usr/bin:/bin command -v \"$me\")\n\
         case \"$(cat '{signal}' 2>/dev/null)\" in\n\
         before) kill -HUP \"$PPID\"; exit 0;;\n\
         after) \"$real\" \"$@\"; status=$?; kill -HUP \"$PPID\"; exit $status;;\n\
         esac\nexec \"$real\" \"$@\"\n",
        signal = signal.display()
    );
    for name in ["mv", "ln"] {
        crate::testkit::stage::executable(&shadow.join(name), &text);
    }
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\nPATH='{}':\"$PATH\" HOME='{}' exec sh -c \"$last\"\n",
        shadow.display(),
        world.root.join("home").display()
    );
    let program = crate::testkit::stage::executable(&world.root.join("ssh-hup"), script);
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: HOST.into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

#[test]
fn a_hangup_of_the_receiving_script_before_it_puts_the_file_in_place_leaves_the_old_file_and_no_part() {
    for (name, there) in [("final-hup-before-kept", Some(OLD)), ("final-hup-before-new", None)] {
        let world = World::new(name);
        let over = hung_up(&world);
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        let dest = world.there("inbox/a.txt");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let before = there.map(|_| mark(&dest));
        let plan = prepare_send(&over, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        std::fs::write(world.root.join("signal"), "before").unwrap();
        let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
        assert!(matches!(outcome, Err(Failure::Said(_))), "{name}: a file that was not put in place is not sent: {outcome:?}");
        assert_eq!(there.map(|_| mark(&dest)), before, "{name}: the file that was there is that very file");
        assert_eq!(world.left().len(), 1 + usize::from(there.is_some()), "{name}: no part is left: {:?}", world.left());
    }
}

#[test]
fn a_hangup_of_the_receiving_script_after_it_put_the_file_in_place_is_a_success() {
    for (name, there) in [("final-hup-after-replaced", Some(OLD)), ("final-hup-after-new", None)] {
        let world = World::new(name);
        let over = hung_up(&world);
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        let dest = world.there("inbox/a.txt");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let plan = prepare_send(&over, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        std::fs::write(world.root.join("signal"), "after").unwrap();
        let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
        assert_eq!(std::fs::read(&dest).unwrap(), NEW, "{name}: the far end had put it in place");
        assert_eq!(outcome, Ok(()), "{name}: the file is there with the sum that was sent, whatever status the script was ended with: {outcome:?}");
        assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "{name}: no part is left");
    }
}

/// An ssh that runs what it is told in the far home of `world`, and fails where the status of a read was to come after all that the read printed was carried. With `damaged` the `cat` of the far end changes the letter
/// `x` to `y` on its way, which keeps the length of the file and not its sum.
fn lost_at_the_end_of_a_read(world: &World, damaged: bool) -> crate::remote::Over {
    let shadow = world.root.join("shadow");
    std::fs::create_dir_all(&shadow).unwrap();
    if damaged {
        crate::testkit::stage::executable(&shadow.join("cat"), "#!/bin/sh\nreal=$(PATH=/usr/bin:/bin command -v cat)\n\"$real\" \"$@\" | tr x y\n");
    }
    let (home, shadow) = (world.root.join("home"), shadow.display());
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\ncase \"$last\" in\n*'exec cat --'*)\nPATH='{shadow}':\"$PATH\" HOME='{home}' sh -c \"$last\"; status=$?\n\
         if [ $status = 0 ]; then echo '{LOST}' >&2; exit 255; fi; exit $status;;\nesac\nHOME='{home}' exec sh -c \"$last\"\n",
        home = home.display()
    );
    let program = crate::testkit::stage::executable(&world.root.join("ssh-read-lost"), script);
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: HOST.into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

#[test]
fn a_download_that_came_whole_and_added_up_is_put_in_place_when_only_its_closing_status_is_lost() {
    for (name, there) in [("final-fetch-lost-replaced", Some(OLD)), ("final-fetch-lost-new", None)] {
        let world = World::new(name);
        let over = lost_at_the_end_of_a_read(&world, false);
        let body: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        std::fs::write(world.there("inbox/data.bin"), &body).unwrap();
        if let Some(old) = there {
            std::fs::write(world.here("data.bin"), old).unwrap();
        }
        let plan = prepare_fetch(&over, HOST, "~/inbox/data.bin", &world.root.join("here")).unwrap();
        let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
        assert_eq!(outcome, Ok(()), "{name}: every byte came, and it is the file that the far end summed: {outcome:?}");
        assert_eq!(std::fs::read(world.here("data.bin")).unwrap(), body, "{name}");
        assert_eq!(world.left(), ["here:data.bin", "there:inbox/data.bin"], "{name}: no part is left");
    }
}

#[test]
fn a_download_that_was_damaged_on_its_way_is_not_put_in_place_whatever_became_of_its_closing_status() {
    let world = World::new("final-fetch-lost-damaged");
    let over = lost_at_the_end_of_a_read(&world, true);
    std::fs::write(world.there("inbox/data.bin"), vec![b'x'; 300_000]).unwrap();
    std::fs::write(world.here("data.bin"), OLD).unwrap();
    let plan = prepare_fetch(&over, HOST, "~/inbox/data.bin", &world.root.join("here")).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(outcome, Err(Failure::Said(_))), "bytes that are not the file's are not put in place: {outcome:?}");
    assert_eq!(std::fs::read(world.here("data.bin")).unwrap(), OLD, "the file that was there is as it was");
    assert_eq!(world.left(), ["here:data.bin", "there:inbox/data.bin"], "no part is left");
}

/// An ssh whose far end goes on with a receive after the connection to it was lost, as the shell that a login leaves behind does: all that is sent is read and the connection fails at once, and the receiving script puts the
/// file in place `delay` seconds later (an `mv` and an `ln` of its own come first on its path, and wait that long). Each receive is written down in a file `receives` of the world.
fn surviving(world: &World, delay: &str) -> crate::remote::Over {
    let shadow = world.root.join("shadow");
    std::fs::create_dir_all(&shadow).unwrap();
    let text = format!("#!/bin/sh\nme=$(basename \"$0\")\nreal=$(PATH=/usr/bin:/bin command -v \"$me\")\nsleep {delay}\nexec \"$real\" \"$@\"\n");
    for name in ["mv", "ln"] {
        crate::testkit::stage::executable(&shadow.join(name), &text);
    }
    let root = world.root.display();
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\ncase \"$last\" in\n*'cat > \"$tmp\"'*)\necho receive >> '{root}/receives'\ncat > '{root}/body'\n\
         (PATH='{shadow}':\"$PATH\" HOME='{root}/home' sh -c \"$last\" < '{root}/body' > /dev/null 2>&1 &)\n\
         echo '{LOST}' >&2; exit 255;;\nesac\nHOME='{root}/home' exec sh -c \"$last\"\n",
        shadow = shadow.display()
    );
    let program = crate::testkit::stage::executable(&world.root.join("ssh-survivor"), script);
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: HOST.into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

/// Waits (at most `most` seconds) until no part of a file is left in the world: what a far end that went on has ended.
fn ended_there(world: &World, most: u64) -> bool {
    for _ in 0..most * 10 {
        if !world.left().iter().any(|name| name.contains("cursio-part")) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// The part of a file beside the place, as a far script that is at work leaves one, or one that was killed.
fn stray_part(world: &World, name: &str) {
    std::fs::write(world.there(&format!("inbox/.{name}.cursio-part-AbC123")), b"half").unwrap();
}

/// The sum of the file at `path`, as a send gives it to the far end.
fn sum_at(path: &Path) -> String {
    sum_of(&mut File::open(path).unwrap(), &NOT).unwrap()
}

#[test]
fn a_far_end_that_is_still_at_the_file_when_the_connection_is_lost_is_waited_for_and_not_sent_to_again() {
    for (name, there) in [("final-busy-replaced", Some(OLD)), ("final-busy-new", None)] {
        let world = World::new(name);
        let over = surviving(&world, "1");
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        let dest = world.there("inbox/a.txt");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let plan = prepare_send(&over, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        // A far end that is slow because the machine is busy is waited for as long as it takes, so that this does not depend on how fast it goes.
        let outcome = send_patiently(&over, HOST, &plan, &NOT, &mut |_| {}, Duration::from_secs(120));
        assert!(ended_there(&world, 15), "{name}: the far end went on to its end: {:?}", world.left());
        assert_eq!(std::fs::read(&dest).unwrap(), NEW, "{name}: it put the file in place a moment after the connection was lost");
        assert_eq!(outcome, Ok(()), "{name}: the far end was still at it when the place was first looked at, and what is there at last is what was sent: {outcome:?}");
        assert_eq!(std::fs::read_to_string(world.root.join("receives")).unwrap().lines().count(), 1, "{name}: and the far end was given the file once");
    }
}

#[test]
fn a_file_that_is_in_place_is_the_answer_at_once_whatever_lies_beside_it() {
    let world = World::new("final-busy-same");
    std::fs::write(world.here("a.txt"), NEW).unwrap();
    std::fs::write(world.there("inbox/a.txt"), OLD).unwrap();
    // The far end puts the file in place for real, and the answer is lost; a part of another send of the name lies beside it.
    let ssh = Hooked::new(&world, |over, script, body| {
        let _ = over.put(script, body);
        Err(LOST.to_string())
    });
    stray_part(&world, "a.txt");
    let plan = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    // No patience at all: a send that waited for the part to go would end as busy.
    let outcome = send_patiently(&ssh, HOST, &plan, &NOT, &mut |_| {}, Duration::ZERO);
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), NEW);
}

#[test]
fn a_far_end_that_is_still_at_work_when_the_patience_is_used_up_is_not_said_to_have_left_the_file_out() {
    for (name, there) in [("final-busy-out-kept", Some(OLD)), ("final-busy-out-new", None)] {
        let world = World::new(name);
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        let dest = world.there("inbox/a.txt");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let before = there.map(|_| mark(&dest));
        // The far end reads all of it and puts nothing in place, and a part is beside the place: it may be at work still.
        let ssh = Hooked::new(&world, |_, _, body| {
            io::copy(body, &mut io::sink()).unwrap();
            Err(LOST.to_string())
        });
        stray_part(&world, "a.txt");
        let plan = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        let sum = sum_at(&world.here("a.txt"));
        assert_eq!(settled(&ssh, HOST, &plan, &sum, &NOT, Duration::from_millis(1)), Landed::Busy, "{name}");
        let outcome = send_patiently(&ssh, HOST, &plan, &NOT, &mut |_| {}, Duration::from_millis(1));
        assert!(matches!(outcome, Err(Failure::Said(_))), "{name}: it is neither a success nor a cancel: {outcome:?}");
        assert_eq!(there.map(|_| mark(&dest)), before, "{name}: the file that was there is that very file");
        assert_eq!(ssh.puts.get(), 1, "{name}: the far end was given the file once");
    }
}

#[test]
fn a_cancel_while_the_far_end_is_still_at_work_is_not_told_as_nothing_left_behind() {
    let world = World::new("final-busy-cancel");
    std::fs::write(world.here("a.txt"), NEW).unwrap();
    std::fs::write(world.there("inbox/a.txt"), OLD).unwrap();
    let cancel = AtomicBool::new(false);
    // The person presses Cancel when all of the file has gone and the answer is lost, and the far end is at work still.
    let ssh = Hooked::new(&world, |_, _, body| {
        io::copy(body, &mut io::sink()).unwrap();
        cancel.store(true, Ordering::SeqCst);
        Err(LOST.to_string())
    });
    stray_part(&world, "a.txt");
    let plan = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let outcome = send_patiently(&ssh, HOST, &plan, &cancel, &mut |_| {}, Duration::from_secs(30));
    assert!(matches!(outcome, Err(Failure::Said(_))), "the far end may still put it in place, so it is not said to have been left out: {outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), OLD);
}

#[test]
fn a_second_send_after_a_conflict_is_a_new_look_and_a_new_yes_and_moves_the_file_once_more() {
    let world = World::new("final-retry");
    std::fs::write(world.here("a.txt"), NEW).unwrap();
    std::fs::write(world.there("inbox/a.txt"), OLD).unwrap();
    let ssh = Hooked::new(&world, |over, script, body| over.put(script, body));
    let first = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    // Somebody else writes the place after the person said yes to replacing what was there.
    std::fs::write(world.there("inbox/a.txt"), b"somebody else's words").unwrap();
    let outcome = send(&ssh, HOST, &first, &NOT, &mut |_| {});
    assert!(matches!(outcome, Err(Failure::Said(_))), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"somebody else's words", "what is there now is not written over by the old yes");
    // The person sends it again: the place is looked at anew, and what is there now is asked about.
    let second = prepare_send(&ssh, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    assert_eq!(second.confirm.len(), 1, "a file is there, and it is asked about again");
    assert_ne!(second.guard.place, first.guard.place, "the yes is for the file that is there now");
    assert_eq!(send(&ssh, HOST, &second, &NOT, &mut |_| {}), Ok(()));
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), NEW);
    // The first plan is not a yes for the new file: used again it is refused, and the file is as it is.
    let again = send(&ssh, HOST, &first, &NOT, &mut |_| {});
    assert!(matches!(again, Err(Failure::Said(_))), "{again:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), NEW);
    assert_eq!(ssh.puts.get(), 3, "each send gave the far end the file once, and none was sent by itself");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "no part is left");
}

/// An ssh that runs what it is told in the far home of `world` and says things that are not the script's round it, as a far login and ssh do: a banner on the output before the script's own (when a file `banner` is there),
/// two warnings on the error output, and a line of ssh's after it ended. How a receive ends is `ends_lost`: with its own status, or (true) with a connection that fails after the script ran to its end.
fn talking(world: &World, ends_lost: bool) -> crate::remote::Over {
    let root = world.root.display();
    // Only a receive is cut off at its end: what asks about a place goes through.
    let lost = if ends_lost { "case \"$last\" in *'cat > \"$tmp\"'*) if [ $status = 0 ]; then echo 'client_loop: send disconnect: Broken pipe' >&2; exit 255; fi;; esac; " } else { "" };
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\n\
         if [ -f '{root}/banner' ]; then echo 'Welcome to devbox. Last login: Sat Dec 19 20:44:57 2026 from 10.0.0.2'; fi\n\
         echo \"Warning: Permanently added 'devbox' (ED25519) to the list of known hosts.\" >&2\n\
         echo '** WARNING: connection is not using a post-quantum key exchange algorithm.' >&2\n\
         HOME='{root}/home' sh -c \"$last\"; status=$?\n\
         echo 'Shared connection to devbox closed.' >&2\n\
         {lost}exit $status\n"
    );
    let program = crate::testkit::stage::executable(&world.root.join("ssh-talk"), script);
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: HOST.into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

#[test]
fn what_ssh_and_a_far_login_say_round_a_send_does_not_change_how_it_ends() {
    for banner in [false, true] {
        let world = World::new(if banner { "final-talk-banner" } else { "final-talk-plain" });
        if banner {
            std::fs::write(world.root.join("banner"), "on").unwrap();
        }
        let over = talking(&world, false);
        std::fs::write(world.here("a.txt"), NEW).unwrap();
        std::fs::write(world.there("inbox/b.txt"), OLD).unwrap();
        // A send where nothing is, and over a file that is.
        let plan = prepare_send(&over, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
        assert_eq!(send(&over, HOST, &plan, &NOT, &mut |_| {}), Ok(()), "banner {banner}");
        std::fs::write(world.here("b.txt"), NEW).unwrap();
        let plan = prepare_send(&over, HOST, &world.here("b.txt"), "~/inbox/b.txt").unwrap();
        assert_eq!(send(&over, HOST, &plan, &NOT, &mut |_| {}), Ok(()), "banner {banner}");
        assert_eq!(std::fs::read(world.there("inbox/b.txt")).unwrap(), NEW);
        // A send to a place that changed after the plan: the words are the far script's refusal and not the talk round it.
        let plan = prepare_send(&over, HOST, &world.here("b.txt"), "~/inbox/b.txt").unwrap();
        std::fs::write(world.there("inbox/b.txt"), b"somebody else's").unwrap();
        let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
        let Err(Failure::Said(said)) = &outcome else { panic!("banner {banner}: {outcome:?}") };
        assert!(said.contains("changed while you looked") && !said.contains("Welcome") && !said.contains("WARNING") && !said.contains("Shared connection"), "{said}");
        assert_eq!(std::fs::read(world.there("inbox/b.txt")).unwrap(), b"somebody else's");
    }
}

#[test]
fn a_send_that_came_short_says_the_far_scripts_own_words_and_not_what_ssh_said_round_them() {
    let world = World::new("final-talk-short");
    let over = talking(&world, false);
    // The file is cut short while it is sent: the far end counts what came, and refuses.
    let big = vec![5_u8; 600 << 10];
    std::fs::write(world.here("a.bin"), &big).unwrap();
    let plan = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    let file = world.here("a.bin");
    let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {
        File::options().write(true).open(&file).unwrap().set_len(300 << 10).unwrap();
    });
    let Err(Failure::Said(said)) = &outcome else { panic!("{outcome:?}") };
    assert!(said.contains("came short") && said.contains("bytes came"), "{said}");
    assert!(!said.contains("post-quantum") && !said.contains("Shared connection"), "what ssh said round it is not the far script's word: {said}");
    assert!(!world.there("inbox/a.bin").exists());
}

#[test]
fn an_answer_lost_after_the_file_was_put_in_place_is_still_found_under_a_banner_and_warnings_of_ssh() {
    let world = World::new("final-talk-lost");
    std::fs::write(world.root.join("banner"), "on").unwrap();
    let over = talking(&world, true);
    std::fs::write(world.here("a.txt"), NEW).unwrap();
    std::fs::write(world.there("inbox/a.txt"), OLD).unwrap();
    let plan = prepare_send(&over, HOST, &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), NEW);
}

#[test]
fn a_fetch_is_put_in_place_under_warnings_of_ssh_and_refused_under_a_banner_on_its_output() {
    let world = World::new("final-talk-fetch");
    let body: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
    std::fs::write(world.there("inbox/data.bin"), &body).unwrap();
    let over = talking(&world, false);
    let here = world.root.join("here");
    let plan = prepare_fetch(&over, HOST, "~/inbox/data.bin", &here).unwrap();
    assert_eq!(fetch(&over, HOST, &plan, &NOT, &mut |_| {}), Ok(()));
    assert_eq!(std::fs::read(world.here("data.bin")).unwrap(), body);
    // A far login that talks on the output puts its words before the file: what came is not the file, and nothing is put in place.
    std::fs::write(world.root.join("banner"), "on").unwrap();
    std::fs::write(world.here("data.bin"), OLD).unwrap();
    let plan = prepare_fetch(&over, HOST, "~/inbox/data.bin", &here).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(outcome, Err(Failure::Said(_))), "{outcome:?}");
    assert_eq!(std::fs::read(world.here("data.bin")).unwrap(), OLD, "the file that was there is as it was");
    assert_eq!(world.left(), ["here:data.bin", "there:inbox/data.bin"], "no part is left");
}
