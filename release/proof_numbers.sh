#!/bin/bash
#
# proof_numbers.sh: the numbers that a claim of "fast", "light" or "native" for a Mac app needs, and the way to take them again.
#
#   release/proof_numbers.sh APP.app [--runs 9] [options]
#
# It measures ONE app (any .app) and prints a report in Markdown on stdout; progress goes to stderr.
#   a. cold start: from the start command to the first window on the screen that a process of the app owns. The median and the worst of
#      N runs, each one with an empty HOME (a new process and no state; the files of the app are still in the system's cache, so this is
#      not a start from a cold disk: that needs `purge`, which needs root).
#   b. memory, IDLE seconds after that window: the physical footprint (what Activity Monitor calls Memory) and the resident size (what
#      `ps -o rss` says), summed over every process that runs from inside the app, so a helper process is counted.
#   c. the size of the folder and of the main executable.
#   d. Cursio only, through its own scripted run (CURSIO_SCRIPT): memory with 1, 6 and 12 shell panes (each one runs `sleep 600`) 60 s
#      after they are up, and for 12 panes again up to 30 minutes later (the drift).
#
# The window is found with a small program that this script compiles with cc (no osascript, no permission to record the screen: the
# owner, the layer and the size of a window are listed for anybody; the title and the picture are not read). It is in this file, under
# `pn_c_source`, and `--print-probe-source` writes it out.
#
# Every process whose executable lies inside APP is ended when a run ends, so the script refuses to start when the app is already running.
# Run it on a machine that does nothing else: it asks for a quiet one (`--max-load`, `--wait-quiet`) and says in the report when it was not.
#
# Exit codes: 0 report written; 2 not an app, bad use, the app is running, or it cannot be started; 3 the machine is not quiet (and no
# --force), there is no window session, or `open` does not pass the environment on; 4 no run produced a window.

export LC_ALL=C
PN_VERSION=1
# Seconds in a "minute" of --wait-quiet and --drift-min: 60, unless the self-test makes it shorter.
PN_MINUTE=${PN_MINUTE:-60}

pn_say() { printf 'proof_numbers: %s\n' "$*" >&2; }
pn_die() {
    local code=${PN_EXIT:-2}
    printf 'proof_numbers: %s\n' "$*" >&2
    exit "$code"
}

pn_usage() {
    cat <<'USAGE'
Usage: release/proof_numbers.sh APP.app [options]

  --runs N          runs of the cold start and the idle memory            (default 9)
  --idle SEC        seconds from the first window to the memory reading   (default 10)
  --launch MODE     open: `open -n`, as a person starts an app (default); it needs a shell that passes the environment on
                    direct: the program itself with a clean environment (for a shell that is fenced; the report says so)
  --panes MODE      auto (when the app is Cursio), yes or no               (default auto)
  --pane-cmd CMD    what each pane runs                                    (default "sleep 600")
  --pane-wait SEC   seconds from the panes being up to the reading         (default 60)
  --drift-min MIN   minutes up to the last reading with 12 panes, 0 = no   (default 30)
  --max-load X      one-minute load average that still counts as quiet     (default 2.0)
  --wait-quiet MIN  minutes to wait for a quiet machine                    (default 10)
  --force           measure when the machine is not quiet (the report says so)
  --timeout SEC     most time to wait for a window                         (default 30)
  --min-size PT     the smallest window that counts                        (default 100)
  --env NAME=VALUE  one more variable for the app (can be given again)
  --out FILE        write the report to FILE as well
  --raw FILE        write the raw numbers, one line each, to FILE
  --keep            keep the temporary folders
  --probe PATH      use this program for the system side (the self-test does)
  --print-probe-source   write the source of that program and stop
USAGE
}

# ---------------------------------------------------------------- arithmetic (numbers on stdin, one for each line)

# The median; the mean of the two in the middle when the count is even. $1 is the number of decimals (default 1).
pn_median() {
    sort -n | awk -v d="${1:-1}" '{ v[NR] = $1 } END {
        if (!NR) print "n/a"; else if (NR % 2) printf "%." d "f\n", v[(NR + 1) / 2]; else printf "%." d "f\n", (v[NR / 2] + v[NR / 2 + 1]) / 2 }'
}
pn_max() { awk -v d="${1:-1}" 'NR == 1 || $1 + 0 > m + 0 { m = $1 } END { if (!NR) print "n/a"; else printf "%." d "f\n", m }'; }
pn_min() { awk -v d="${1:-1}" 'NR == 1 || $1 + 0 < m + 0 { m = $1 } END { if (!NR) print "n/a"; else printf "%." d "f\n", m }'; }
# Bytes to MiB (1 MiB = 1,048,576 bytes), one decimal.
pn_mib() { awk -v b="$1" 'BEGIN { printf "%.1f\n", b / 1048576 }'; }
# A file of byte counts to a list of MiB.
pn_to_mib() { awk '{ printf "%.4f\n", $1 / 1048576 }'; }
# The lines `pid ppid resident footprint name...` of the helper's `procs`; $1 is the main program's name. One line: count resident
# footprint main_resident main_footprint (bytes). The main program is the one whose name starts like $1 (a name may be cut short).
pn_sum_procs() {
    awk -v main="$1" 'NF >= 4 {
        n++; rss += $3; fp += $4; name = $5
        for (i = 6; i <= NF; i++) name = name " " $i
        if (index(main, name) == 1 || index(name, main) == 1) if ($4 + 0 >= mfp + 0) { mfp = $4; mrss = $3 }
    } END { printf "%d %.0f %.0f %.0f %.0f\n", n, rss, fp, mrss, mfp }'
}
# The value of key=value in the line $1, for key $2.
pn_field() { printf '%s\n' "$1" | awk -v k="$2" '{ for (i = 1; i <= NF; i++) { split($i, a, "="); if (a[1] == k) { print a[2]; exit } } }'; }
pn_join() { paste -s -d ',' - | sed 's/,/, /g'; }
pn_ge() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a + 0 >= b + 0) }'; }
pn_gt() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a + 0 > b + 0) }'; }
pn_commas() { awk -v n="$1" 'BEGIN { s = sprintf("%d", n); o = ""; while (length(s) > 3) { o = "," substr(s, length(s) - 2) o; s = substr(s, 1, length(s) - 3) } print s o }'; }

# ---------------------------------------------------------------- the program that looks at the system

pn_c_source() {
    cat <<'PN_C_SOURCE'
/*
 * pn_probe: the part of proof_numbers.sh that looks at programs that are running. It asks the system for no permission: who owns a window
 * and how big it is (CGWindowListCopyWindowInfo; a window's name and picture are what needs the Screen Recording permission, and neither
 * is read), which programs run from a folder (libproc), and how much memory each one holds (proc_pid_rusage).
 *
 *   pn_probe session                            the state of the window server session: console=yes|no locked=yes|no
 *   pn_probe window APP MS MIN -- CMD...        start CMD, then wait up to MS milliseconds for the first window of a program inside APP that
 *                                               is on the screen, at layer 0, and at least MIN points on each side
 *   pn_probe procs APP                          one line for each program inside APP: pid ppid resident_bytes footprint_bytes name
 *   pn_probe tree PID                           what runs under PID, one line for each program name: name count; the last line is
 *                                               total COUNT RESIDENT_BYTES FOOTPRINT_BYTES
 *   pn_probe stop APP                           end every program inside APP (SIGTERM, then SIGKILL), and what they started
 *   pn_probe waitfile FILE MS [PID]             wait until FILE has something in it (exit 0), the time is out (3) or PID is gone (4)
 *
 * Started under the name pn_canary it is the canary of `open` (see mode_canary).
 *
 * A program is "inside APP" when the path of its executable begins with APP/Contents/ (the real path of APP).
 */
#include <CoreFoundation/CoreFoundation.h>
#include <CoreGraphics/CoreGraphics.h>
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <limits.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/proc_info.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifndef SZOMB
#define SZOMB 5
#endif
#define MAX_PIDS 16384

extern char **environ;

static char prefix[PATH_MAX + 16];
static size_t prefix_len;

static double now_ms(void) { return (double)clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6; }

static int set_prefix(const char *app) {
    char real[PATH_MAX];
    if (!realpath(app, real)) return -1;
    size_t n = strlen(real);
    while (n > 1 && real[n - 1] == '/') real[--n] = 0;
    snprintf(prefix, sizeof prefix, "%s/Contents/", real);
    prefix_len = strlen(prefix);
    return 0;
}

static int all_pids(pid_t *out, int max) {
    int bytes = proc_listpids(PROC_ALL_PIDS, 0, out, max * (int)sizeof(pid_t));
    return bytes <= 0 ? 0 : bytes / (int)sizeof(pid_t);
}

/* The parent of a program that is alive, or -1 (a program that is gone, or a zombie). */
static pid_t parent_of(pid_t pid) {
    struct proc_bsdinfo bsd;
    if (proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &bsd, sizeof bsd) != (int)sizeof bsd) return -1;
    if (bsd.pbi_status == SZOMB) return -1;
    return (pid_t)bsd.pbi_ppid;
}

static int bundle_pids(pid_t *out, int max) {
    static pid_t all[MAX_PIDS];
    int count = all_pids(all, MAX_PIDS), n = 0;
    char path[PROC_PIDPATHINFO_MAXSIZE];
    for (int i = 0; i < count && n < max; i++) {
        if (all[i] <= 0) continue;
        int len = proc_pidpath(all[i], path, sizeof path);
        if (len <= 0 || (size_t)len < prefix_len || strncmp(path, prefix, prefix_len) != 0) continue;
        if (parent_of(all[i]) < 0) continue;
        out[n++] = all[i];
    }
    return n;
}

static double number_of(CFDictionaryRef d, CFStringRef key, double fallback) {
    CFNumberRef n = CFDictionaryGetValue(d, key);
    double v = fallback;
    if (n && CFGetTypeID(n) == CFNumberGetTypeID()) CFNumberGetValue(n, kCFNumberDoubleType, &v);
    return v;
}

/* The first window on the screen that one of `pids` owns: layer 0 is an ordinary window (the menu bar, the Dock and menu bar extras are
 * not), and a window with no opacity or with a side under `min` is not one that a person would call the window of the program. */
static int find_window(const pid_t *pids, int npids, double min, pid_t *owner, double *w, double *h) {
    CFArrayRef list = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
    if (!list) return 0;
    int found = 0;
    for (CFIndex i = 0, count = CFArrayGetCount(list); i < count && !found; i++) {
        CFDictionaryRef d = CFArrayGetValueAtIndex(list, i);
        pid_t pid = (pid_t)number_of(d, kCGWindowOwnerPID, -1);
        int mine = 0;
        for (int k = 0; k < npids; k++) mine |= (pids[k] == pid);
        if (!mine || number_of(d, kCGWindowLayer, -1) != 0 || number_of(d, kCGWindowAlpha, 1) <= 0) continue;
        CGRect r;
        CFDictionaryRef b = CFDictionaryGetValue(d, kCGWindowBounds);
        if (!b || !CGRectMakeWithDictionaryRepresentation(b, &r)) continue;
        if (r.size.width < min || r.size.height < min) continue;
        *owner = pid;
        *w = r.size.width;
        *h = r.size.height;
        found = 1;
    }
    CFRelease(list);
    return found;
}

static int mode_session(void) {
    CFDictionaryRef d = CGSessionCopyCurrentDictionary();
    if (!d) {
        puts("console=no locked=no");
        return 1;
    }
    CFBooleanRef console = CFDictionaryGetValue(d, kCGSessionOnConsoleKey);
    CFBooleanRef locked = CFDictionaryGetValue(d, CFSTR("CGSSessionScreenIsLocked"));
    int on = console && CFBooleanGetValue(console), lock = locked && CFBooleanGetValue(locked);
    printf("console=%s locked=%s\n", on ? "yes" : "no", lock ? "yes" : "no");
    CFRelease(d);
    return on && !lock ? 0 : 1;
}

static int mode_window(int argc, char **argv) {
    if (argc < 7 || strcmp(argv[5], "--") != 0) {
        fprintf(stderr, "usage: pn_probe window APP MS MIN -- CMD...\n");
        return 2;
    }
    if (set_prefix(argv[2]) != 0) {
        puts("bad-app");
        return 2;
    }
    double timeout = atof(argv[3]), min = atof(argv[4]);
    posix_spawn_file_actions_t actions;
    posix_spawn_file_actions_init(&actions);
    posix_spawn_file_actions_addopen(&actions, 0, "/dev/null", O_RDONLY, 0);
    posix_spawn_file_actions_addopen(&actions, 1, "/dev/null", O_WRONLY, 0);
    posix_spawn_file_actions_addopen(&actions, 2, "/dev/null", O_WRONLY, 0);
    pid_t child;
    double t0 = now_ms();
    int rc = posix_spawnp(&child, argv[6], &actions, NULL, &argv[6], environ);
    if (rc != 0) {
        printf("launch-failed errno=%d\n", rc);
        return 4;
    }
    int exited = 0, status = 0;
    double first_proc = -1;
    for (;;) {
        if (now_ms() - t0 > timeout) {
            puts("timeout");
            return 3;
        }
        if (!exited) {
            int st;
            if (waitpid(child, &st, WNOHANG) == child) {
                exited = 1;
                status = WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
            }
        }
        pid_t pids[256];
        int n = bundle_pids(pids, 256);
        if (n > 0 && first_proc < 0) first_proc = now_ms() - t0;
        pid_t owner;
        double w, h;
        if (n > 0 && find_window(pids, n, min, &owner, &w, &h)) {
            double ms = now_ms() - t0;
            printf("ms=%.1f proc_ms=%.1f pid=%d w=%.0f h=%.0f\n", ms, first_proc, (int)owner, w, h);
            return 0;
        }
        if (exited && status != 0 && n == 0) {
            printf("launch-failed exit=%d\n", status);
            return 4;
        }
        usleep(3000);
    }
}

static int mode_procs(int argc, char **argv) {
    if (argc < 3 || set_prefix(argv[2]) != 0) {
        puts("bad-app");
        return 2;
    }
    pid_t pids[256];
    int n = bundle_pids(pids, 256);
    for (int i = 0; i < n; i++) {
        struct proc_bsdinfo bsd;
        struct rusage_info_v0 ri;
        char name[64] = "?";
        if (proc_pidinfo(pids[i], PROC_PIDTBSDINFO, 0, &bsd, sizeof bsd) != (int)sizeof bsd) continue;
        if (proc_pid_rusage(pids[i], RUSAGE_INFO_V0, (rusage_info_t *)&ri) != 0) continue;
        proc_name(pids[i], name, sizeof name);
        printf("%d %d %llu %llu %s\n", (int)pids[i], (int)bsd.pbi_ppid, (unsigned long long)ri.ri_resident_size,
               (unsigned long long)ri.ri_phys_footprint, name);
    }
    return 0;
}

/* Marks in `in[]` every program that runs under one of the `roots` (the roots themselves are not marked). */
static int descendants(const pid_t *roots, int nroots, pid_t *all, int count, char *in) {
    static pid_t parent[MAX_PIDS];
    for (int i = 0; i < count; i++) {
        parent[i] = all[i] > 0 ? parent_of(all[i]) : -1;
        in[i] = 0;
    }
    int marked = 0, changed = 1;
    for (int round = 0; changed && round < 64; round++) {
        changed = 0;
        for (int i = 0; i < count; i++) {
            if (in[i] || parent[i] <= 0) continue;
            int under = 0;
            for (int k = 0; k < nroots; k++) under |= (parent[i] == roots[k]);
            for (int j = 0; !under && j < count; j++) under = in[j] && all[j] == parent[i];
            if (under) {
                in[i] = 1;
                marked++;
                changed = 1;
            }
        }
    }
    return marked;
}

static int by_name(const void *a, const void *b) { return strcmp((const char *)a, (const char *)b); }

static int mode_tree(int argc, char **argv) {
    if (argc < 3) return 2;
    static pid_t all[MAX_PIDS];
    static char in[MAX_PIDS];
    pid_t root = (pid_t)atoi(argv[2]);
    int count = all_pids(all, MAX_PIDS);
    descendants(&root, 1, all, count, in);
    static char names[MAX_PIDS][40];
    int n = 0;
    unsigned long long resident = 0, footprint = 0;
    for (int i = 0; i < count && n < MAX_PIDS; i++) {
        if (!in[i]) continue;
        char name[40] = "?";
        struct rusage_info_v0 ri;
        proc_name(all[i], name, sizeof name);
        for (char *p = name; *p; p++)
            if (*p == ' ') *p = '_';
        snprintf(names[n++], sizeof names[0], "%s", name);
        if (proc_pid_rusage(all[i], RUSAGE_INFO_V0, (rusage_info_t *)&ri) == 0) {
            resident += ri.ri_resident_size;
            footprint += ri.ri_phys_footprint;
        }
    }
    qsort(names, n, sizeof names[0], by_name);
    for (int i = 0; i < n;) {
        int j = i;
        while (j < n && strcmp(names[j], names[i]) == 0) j++;
        printf("%s %d\n", names[i], j - i);
        i = j;
    }
    /* The last line is the sum of what runs under PID: how many programs, resident bytes, footprint bytes. */
    printf("total %d %llu %llu\n", n, resident, footprint);
    return 0;
}

static int mode_stop(int argc, char **argv) {
    if (argc < 3 || set_prefix(argv[2]) != 0) {
        puts("bad-app");
        return 2;
    }
    pid_t roots[256];
    int nroots = bundle_pids(roots, 256);
    /* What the programs started (the shells of the panes and what they run) is noted first: once the parent is gone they are nobody's child. */
    static pid_t all[MAX_PIDS], kids[MAX_PIDS];
    static char in[MAX_PIDS], kid_name[MAX_PIDS][40];
    int count = all_pids(all, MAX_PIDS), nkids = 0;
    descendants(roots, nroots, all, count, in);
    for (int i = 0; i < count; i++) {
        if (!in[i]) continue;
        kids[nkids] = all[i];
        proc_name(all[i], kid_name[nkids], sizeof kid_name[0]);
        nkids++;
    }
    int sent = 0, killed = 0;
    for (int i = 0; i < nroots; i++)
        if (kill(roots[i], SIGTERM) == 0) sent++;
    pid_t left[256];
    for (double t0 = now_ms(); now_ms() - t0 < 4000 && bundle_pids(left, 256) > 0;) usleep(50000);
    int nleft = bundle_pids(left, 256);
    for (int i = 0; i < nleft; i++)
        if (kill(left[i], SIGKILL) == 0) killed++;
    for (double t0 = now_ms(); now_ms() - t0 < 3000 && bundle_pids(left, 256) > 0;) usleep(50000);
    for (int i = 0; i < nkids; i++) {
        char name[40] = "";
        if (proc_name(kids[i], name, sizeof name) > 0 && strcmp(name, kid_name[i]) == 0) kill(kids[i], SIGKILL);
    }
    nleft = bundle_pids(left, 256);
    printf("stopped=%d killed=%d left=%d\n", sent, killed, nleft);
    return nleft == 0 ? 0 : 1;
}

static int mode_waitfile(int argc, char **argv) {
    if (argc < 4) return 2;
    double timeout = atof(argv[3]), t0 = now_ms();
    pid_t pid = argc > 4 ? (pid_t)atoi(argv[4]) : 0;
    for (;;) {
        struct stat st;
        if (stat(argv[2], &st) == 0 && st.st_size > 0) return 0;
        if (pid > 0 && kill(pid, 0) != 0 && errno == ESRCH) return 4;
        if (now_ms() - t0 > timeout) return 3;
        usleep(50000);
    }
}

/* The canary of `open`: a copy of this program that is named pn_canary and sits in a bundle, started with `open -n --env`. It writes what
 * PN_CANARY says to the file PN_OUT. When the environment did not come (a shell that is fenced does not pass it on), it says only that it
 * ran, in a file beside itself, so that "did not start" and "started without the environment" can be told apart. */
static int mode_canary(const char *self) {
    const char *out = getenv("PN_OUT"), *value = getenv("PN_CANARY");
    char beside[PATH_MAX + 32];
    if (!out) {
        snprintf(beside, sizeof beside, "%s.ran_without_env", self);
        out = beside;
        value = "";
    }
    FILE *f = fopen(out, "w");
    if (!f) return 2;
    fputs(value ? value : "", f);
    fclose(f);
    return 0;
}

int main(int argc, char **argv) {
    const char *base = argc > 0 ? strrchr(argv[0], '/') : NULL;
    base = base ? base + 1 : (argc > 0 ? argv[0] : "");
    if (strcmp(base, "pn_canary") == 0) return mode_canary(argv[0]);
    if (argc < 2) {
        fprintf(stderr, "usage: pn_probe session|window|procs|tree|stop|waitfile ...\n");
        return 2;
    }
    if (strcmp(argv[1], "session") == 0) return mode_session();
    if (strcmp(argv[1], "window") == 0) return mode_window(argc, argv);
    if (strcmp(argv[1], "procs") == 0) return mode_procs(argc, argv);
    if (strcmp(argv[1], "tree") == 0) return mode_tree(argc, argv);
    if (strcmp(argv[1], "stop") == 0) return mode_stop(argc, argv);
    if (strcmp(argv[1], "waitfile") == 0) return mode_waitfile(argc, argv);
    fprintf(stderr, "pn_probe: unknown mode %s\n", argv[1]);
    return 2;
}
PN_C_SOURCE
}

pn_build_probe() {
    if [ -n "$PROBE" ]; then
        [ -x "$PROBE" ] || pn_die "--probe $PROBE is not an executable"
        PROBE_HOW="given: $PROBE"
        return 0
    fi
    command -v cc >/dev/null 2>&1 || pn_die "cc is needed (the Xcode command line tools: xcode-select --install)"
    pn_c_source >"$WORK/pn_probe.c"
    cc -O1 -o "$WORK/pn_probe" "$WORK/pn_probe.c" -framework CoreFoundation -framework CoreGraphics 2>"$WORK/cc.log" ||
        pn_die "the helper did not compile: $(head -3 "$WORK/cc.log" | tr '\n' ' ')"
    PROBE=$WORK/pn_probe
    PROBE_HOW="compiled from the source in this script with $(cc --version 2>/dev/null | head -1)"
}

# ---------------------------------------------------------------- arguments and the app

pn_parse() {
    RUNS=9 IDLE=10 LAUNCH=open PANES=auto PANE_CMD="sleep 600" PANE_WAIT=60 DRIFT_MIN=30 MAX_LOAD=2.0 WAIT_QUIET=10
    FORCE=0 TIMEOUT=30 MIN_SIZE=100 OUT="" RAW="" KEEP=0 PROBE="" APP_ARG="" EXTRA_ENV=()
    local want_num='^[0-9]+$' want_dec='^[0-9]+(\.[0-9]+)?$'
    while [ $# -gt 0 ]; do
        case "$1" in
        -h | --help) pn_usage; exit 0 ;;
        --print-probe-source) pn_c_source; exit 0 ;;
        --force) FORCE=1 ;;
        --keep) KEEP=1 ;;
        --runs | --idle | --launch | --panes | --pane-cmd | --pane-wait | --drift-min | --max-load | --wait-quiet | --timeout | --min-size | \
            --env | --out | --raw | --probe)
            [ $# -ge 2 ] || { pn_usage >&2; pn_die "$1 needs a value"; }
            case "$1" in
            --runs) [[ $2 =~ $want_num ]] && [ "$2" -ge 1 ] || pn_die "--runs wants a whole number of 1 or more, not '$2'"; RUNS=$2 ;;
            --idle) [[ $2 =~ $want_num ]] || pn_die "--idle wants whole seconds, not '$2'"; IDLE=$2 ;;
            --launch) case "$2" in open | direct) LAUNCH=$2 ;; *) pn_die "--launch is open or direct, not '$2'" ;; esac ;;
            --panes) case "$2" in auto | yes | no) PANES=$2 ;; *) pn_die "--panes is auto, yes or no, not '$2'" ;; esac ;;
            --pane-cmd) PANE_CMD=$2 ;;
            --pane-wait) [[ $2 =~ $want_num ]] || pn_die "--pane-wait wants whole seconds, not '$2'"; PANE_WAIT=$2 ;;
            --drift-min) [[ $2 =~ $want_num ]] || pn_die "--drift-min wants whole minutes, not '$2'"; DRIFT_MIN=$2 ;;
            --max-load) [[ $2 =~ $want_dec ]] || pn_die "--max-load wants a number, not '$2'"; MAX_LOAD=$2 ;;
            --wait-quiet) [[ $2 =~ $want_num ]] || pn_die "--wait-quiet wants whole minutes, not '$2'"; WAIT_QUIET=$2 ;;
            --timeout) [[ $2 =~ $want_num ]] && [ "$2" -ge 1 ] || pn_die "--timeout wants whole seconds, not '$2'"; TIMEOUT=$2 ;;
            --min-size) [[ $2 =~ $want_num ]] || pn_die "--min-size wants points, not '$2'"; MIN_SIZE=$2 ;;
            --env) case "$2" in [A-Za-z_]*=*) EXTRA_ENV+=("$2") ;; *) pn_die "--env wants NAME=VALUE, not '$2'" ;; esac ;;
            --out) OUT=$2 ;;
            --raw) RAW=$2 ;;
            --probe) PROBE=$2 ;;
            esac
            shift
            ;;
        -*) pn_usage >&2; pn_die "unknown option $1" ;;
        *) [ -z "$APP_ARG" ] || pn_die "one app at a time (got '$APP_ARG' and '$1')"; APP_ARG=$1 ;;
        esac
        shift
    done
    [ -n "$APP_ARG" ] || { pn_usage >&2; pn_die "no app given"; }
}

pn_not_app() { pn_die "not an app: $*"; }

# Sets APP (the real path), EXE_NAME, EXE_PATH, BUNDLE_ID, VERSION, IS_CURSIO.
pn_check_app() {
    local arg=${APP_ARG%/} plist
    case "$arg" in *.app) ;; *) pn_not_app "$APP_ARG (the name does not end in .app)" ;; esac
    [ -d "$arg" ] || pn_not_app "$APP_ARG (it is not a folder: an app is a folder)"
    APP=$(cd "$arg" && pwd -P) || pn_not_app "$APP_ARG (cannot be opened)"
    plist=$APP/Contents/Info.plist
    [ -f "$plist" ] || pn_not_app "$APP_ARG (there is no Contents/Info.plist in it)"
    EXE_NAME=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist" 2>/dev/null)
    [ -n "$EXE_NAME" ] || pn_not_app "$APP_ARG (Info.plist names no CFBundleExecutable)"
    EXE_PATH=$APP/Contents/MacOS/$EXE_NAME
    { [ -f "$EXE_PATH" ] && [ -x "$EXE_PATH" ]; } || pn_not_app "$APP_ARG (Contents/MacOS/$EXE_NAME is not an executable file)"
    BUNDLE_ID=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist" 2>/dev/null)
    VERSION=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist" 2>/dev/null)
    IS_CURSIO=0
    case "$(printf '%s %s' "$EXE_NAME" "$BUNDLE_ID" | tr 'A-Z' 'a-z')" in *cursio*) IS_CURSIO=1 ;; esac
    DO_PANES=0
    case "$PANES" in yes) DO_PANES=1 ;; auto) DO_PANES=$IS_CURSIO ;; esac
    if [ "$DO_PANES" = 1 ] && [ "$IS_CURSIO" = 0 ]; then pn_die "--panes yes: the panes run is Cursio's own scripted run, and this is not Cursio"; fi
}

# ---------------------------------------------------------------- the machine

pn_machine() {
    MODEL=$(sysctl -n hw.model 2>/dev/null)
    CPU=$(sysctl -n machdep.cpu.brand_string 2>/dev/null)
    NCPU=$(sysctl -n hw.ncpu 2>/dev/null)
    MEM_GIB=$(($(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1073741824))
    OSV="$(sw_vers -productVersion 2>/dev/null) ($(sw_vers -buildVersion 2>/dev/null))"
    ARCH=$(uname -m)
    WHEN=$(date '+%Y-%m-%d %H:%M %Z')
}
pn_load() { sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | awk '{ print $1 }'; }
pn_compilers() {
    local total=0 count name
    for name in rustc cc1 clang ld cargo swift-frontend c++; do
        count=$(pgrep -x "$name" 2>/dev/null | wc -l | tr -d ' ')
        total=$((total + count))
    done
    echo "$total"
}
pn_swap_mib() {
    sysctl -n vm.swapusage 2>/dev/null | awk '{
        for (i = 1; i <= NF; i++) if ($i == "used") { v = $(i + 2); u = substr(v, length(v)); sub(/[A-Z]$/, "", v)
            if (u == "G") v *= 1024; else if (u == "K") v /= 1024; printf "%.0f\n", v } }'
}
# Quiet: the load average is at most MAX_LOAD and no compiler runs. Sets QUIET_WHY, and the highest load seen so far.
pn_is_quiet() {
    local load compilers
    load=$(pn_load)
    compilers=$(pn_compilers)
    QUIET_WHY="load $load, compilers $compilers, swap $(pn_swap_mib) MiB"
    pn_note_load "$load"
    pn_gt "$load" "$MAX_LOAD" && return 1
    [ "$compilers" -eq 0 ]
}
pn_note_load() {
    if [ -z "$LOAD_START" ]; then LOAD_START=$1; fi
    if [ -z "$LOAD_MAX" ] || pn_gt "$1" "$LOAD_MAX"; then LOAD_MAX=$1; fi
}

pn_check_session() {
    SESSION=$("$PROBE" session 2>/dev/null | head -1)
    case "$SESSION" in
    *console=yes*) ;;
    *) PN_EXIT=3 pn_die "no window session for this user (${SESSION:-nothing}): a window cannot be seen; log in at the machine's screen first" ;;
    esac
}
pn_check_running() {
    local n
    n=$("$PROBE" procs "$APP" | wc -l | tr -d ' ')
    [ "$n" -eq 0 ] || pn_die "$APP is running ($n processes inside it): quit it first; this script ends every process inside the app when a run ends"
}
pn_wait_quiet() {
    local deadline
    deadline=$(($(date +%s) + WAIT_QUIET * PN_MINUTE))
    while :; do
        if pn_is_quiet; then QUIET_AT_START=yes; return 0; fi
        [ "$(date +%s)" -ge "$deadline" ] && break
        pn_say "waiting for a quiet machine ($QUIET_WHY; wants load at most $MAX_LOAD and no compiler)"
        sleep 15
    done
    if [ "$FORCE" = 1 ]; then
        QUIET_AT_START=no
        pn_say "the machine is NOT quiet ($QUIET_WHY): measuring anyway, the report says so"
        return 0
    fi
    PN_EXIT=3 pn_die "the machine is not quiet ($QUIET_WHY; wants load at most $MAX_LOAD and no compiler): wait, or give --force and the report will say so"
}

# ---------------------------------------------------------------- how the app is started

# PN_ENV: the variables of one run, one NAME=VALUE for each element. DIR is the run's own folder, which is made here.
pn_env() {
    local d=$1 x
    mkdir -p "$d/home" "$d/tmp" "$d/cfg" "$d/data" "$d/state" "$d/cache"
    # HOME alone is not the home of a Mac app: the system's own calls (NSHomeDirectory, the Application Support folder of an Electron app, a
    # launchd job it registers) answer with the ACCOUNT's home unless CFFIXED_USER_HOME names another, so an app of somebody else's would
    # start on the person's real profile and write into it. Both name the run's empty folder.
    PN_ENV=("HOME=$d/home" "CFFIXED_USER_HOME=$d/home" "TMPDIR=$d/tmp/" "XDG_CONFIG_HOME=$d/cfg" "XDG_DATA_HOME=$d/data" "XDG_STATE_HOME=$d/state" "XDG_CACHE_HOME=$d/cache")
    if [ "$IS_CURSIO" = 1 ]; then
        # Cursio keeps its data and the socket of its server in CURSIO_HOME: without it a run could meet a person's own windows. An empty
        # .zshrc keeps zsh's first-run questions away from the panes.
        mkdir -p "$d/cursio"
        : >"$d/config.toml"
        printf 'PS1="%% "\n' >"$d/home/.zshrc"
        PN_ENV+=("CURSIO_HOME=$d/cursio" "CURSIO_CONFIG=$d/config.toml" "ZDOTDIR=$d/home")
    fi
    for x in ${EXTRA_ENV[@]+"${EXTRA_ENV[@]}"}; do PN_ENV+=("$x"); done
}
# PN_CMD: the words of the start command. $@ are more variables (NAME=VALUE) for this start only.
pn_cmd() {
    local x user
    PN_CMD=()
    if [ "$LAUNCH" = open ]; then
        PN_CMD=(open -n)
        for x in ${PN_ENV[@]+"${PN_ENV[@]}"} "$@"; do PN_CMD+=(--env "$x"); done
        PN_CMD+=("$APP")
    else
        user=$(id -un)
        PN_CMD=(/usr/bin/env -i "PATH=/usr/bin:/bin:/usr/sbin:/sbin" "USER=$user" "LOGNAME=$user" "SHELL=/bin/zsh" "LANG=en_US.UTF-8")
        for x in ${PN_ENV[@]+"${PN_ENV[@]}"} "$@"; do PN_CMD+=("$x"); done
        PN_CMD+=("$EXE_PATH")
    fi
}

# `open -n --env` must pass the environment on, or the app starts on a person's real HOME. A shell that is fenced starts the app and drops
# the variables. A small app is started with a variable, and what it got is read back.
pn_canary() {
    local c=$WORK/Canary.app out=$WORK/canary.out note i
    note=$c/Contents/MacOS/pn_canary.ran_without_env
    mkdir -p "$c/Contents/MacOS"
    cp "$PROBE" "$c/Contents/MacOS/pn_canary"
    cat >"$c/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>pn_canary</string>
<key>CFBundleIdentifier</key><string>dev.proofnumbers.canary</string>
<key>CFBundleName</key><string>Canary</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSBackgroundOnly</key><true/>
</dict></plist>
PLIST
    open -n --env PN_CANARY=delivered --env PN_OUT="$out" "$c" >/dev/null 2>&1
    for i in $(seq 1 24); do
        [ -s "$out" ] || [ -e "$note" ] && break
        sleep 0.25
    done
    if [ "$(cat "$out" 2>/dev/null)" = delivered ]; then return 0; fi
    if [ -e "$note" ]; then
        PN_EXIT=3 pn_die "open started the app but did not pass the environment on (this shell is fenced), so a start would use a real HOME. Use --launch direct here, or run this outside the fence"
    fi
    PN_EXIT=3 pn_die "open could not start the test app in $c: try --launch direct"
}

pn_stop_app() {
    local out
    out=$("$PROBE" stop "$APP" 2>&1)
    if [ $? -ne 0 ]; then
        LEFT_OVER=1
        pn_say "not every process inside the app ended ($out): end them by hand"
    fi
}
pn_drop() {
    [ "$KEEP" = 1 ] && return 0
    case "$1" in /tmp/pn.*/*) rm -rf "$1" ;; esac
}

# ---------------------------------------------------------------- the runs

# One cold start and the memory IDLE seconds after the window. Appends to the lists; returns 1 when there was no window.
pn_start_run() {
    local n=$1 d=$WORK/run$n out rc ms procms pid w h line count rss fp mrss mfp
    pn_env "$d"
    pn_cmd
    STARTED_ANY=1
    out=$("$PROBE" window "$APP" $((TIMEOUT * 1000)) "$MIN_SIZE" -- "${PN_CMD[@]}")
    rc=$?
    if [ $rc -ne 0 ]; then
        pn_say "run $n: no window ($out)"
        printf 'start run=%s failed=%s\n' "$n" "$out" >>"$RAWF"
        FAILED=$((FAILED + 1))
        pn_stop_app
        pn_drop "$d"
        return 1
    fi
    ms=$(pn_field "$out" ms)
    procms=$(pn_field "$out" proc_ms)
    pid=$(pn_field "$out" pid)
    w=$(pn_field "$out" w)
    h=$(pn_field "$out" h)
    sleep "$IDLE"
    pn_note_load "$(pn_load)"
    line=$("$PROBE" procs "$APP" | pn_sum_procs "$EXE_NAME")
    set -- $line
    count=$1 rss=$2 fp=$3 mrss=$4 mfp=$5
    printf '%s\n' "$ms" >>"$WORK/start.ms"
    printf '%s\n' "$fp" >>"$WORK/mem.fp"
    printf '%s\n' "$rss" >>"$WORK/mem.rss"
    printf '%s\n' "$mfp" >>"$WORK/mem.mainfp"
    printf '%s\n' "$count" >>"$WORK/mem.count"
    printf 'start run=%s ms=%s first_process_ms=%s pid=%s window=%sx%s processes=%s resident_bytes=%s footprint_bytes=%s main_resident_bytes=%s main_footprint_bytes=%s\n' \
        "$n" "$ms" "$procms" "$pid" "$w" "$h" "$count" "$rss" "$fp" "$mrss" "$mfp" >>"$RAWF"
    pn_say "run $n of $RUNS: window after $ms ms, $(pn_mib "$fp") MiB footprint, $count processes"
    pn_stop_app
    pn_drop "$d"
    sleep 2
    return 0
}

# The harness script for COLS x ROWS panes, each running PANE_CMD. A pane is made with a split of the focused one: the new pane is the
# focused one. The columns are made first, then each column from the right is cut into rows, and `alt-cmd-left` goes to the next column.
pn_panes_script() {
    local cols=$1 rows=$2 dir=$3 c r
    {
        printf '%s\n' "active no" "wait 2500" "type $PANE_CMD\\n"
        c=1
        while [ "$c" -lt "$cols" ]; do
            printf '%s\n' "key cmd-d" "wait 600" "type $PANE_CMD\\n"
            c=$((c + 1))
        done
        c=$cols
        while [ "$c" -ge 1 ]; do
            r=1
            while [ "$r" -lt "$rows" ]; do
                printf '%s\n' "key cmd-shift-d" "wait 600" "type $PANE_CMD\\n"
                r=$((r + 1))
            done
            if [ "$c" -gt 1 ]; then printf '%s\n' "key alt-cmd-left" "wait 300"; fi
            c=$((c - 1))
        done
        printf '%s\n' "wait 3000" "describe $dir/describe.txt" "stamp $dir/ready" "wait 7200000" "quit"
    } >"$dir/panes.script"
}

# One reading of a panes run: label, seconds since the panes were up, then appended to $WORK/panes.tsv
#   LABEL N ELAPSED panes_seen programs_of_the_pane_cmd shells count rss fp shells_fp load
pn_panes_sample() {
    local label=$1 n=$2 pid=$3 d=$4 t0=$5 seen cmdname progs shells line count rss fp totals tcount trss tfp load
    seen=$(grep -cE '^ +[*]? *pane [0-9]+:' "$d/describe.txt" 2>/dev/null)
    cmdname=${PANE_CMD%% *}
    totals=$("$PROBE" tree "$pid")
    progs=$(printf '%s\n' "$totals" | awk -v c="$cmdname" '$1 == c { print $2; found = 1 } END { if (!found) print 0 }')
    shells=$(printf '%s\n' "$totals" | awk '$1 ~ /^-?(zsh|bash|sh|fish)$/ { n += $2 } END { print n + 0 }')
    set -- $(printf '%s\n' "$totals" | awk '$1 == "total" { print $2, $3, $4 }')
    tcount=${1:-0} trss=${2:-0} tfp=${3:-0}
    line=$("$PROBE" procs "$APP" | pn_sum_procs "$EXE_NAME")
    set -- $line
    count=$1 rss=$2 fp=$3
    load=$(pn_load)
    pn_note_load "$load"
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$label" "$n" "$(($(date +%s) - t0))" "${seen:-0}" "$progs" "$shells" "$count" "$rss" "$fp" "$tfp" "$load" >>"$WORK/panes.tsv"
    printf 'panes n=%s at=%s elapsed_s=%s panes_seen=%s programs=%s shells=%s processes=%s resident_bytes=%s footprint_bytes=%s shells_and_programs_footprint_bytes=%s load=%s\n' \
        "$n" "$label" "$(($(date +%s) - t0))" "${seen:-0}" "$progs" "$shells" "$count" "$rss" "$fp" "$tfp" "$load" >>"$RAWF"
    pn_say "$n panes, $label: $(pn_mib "$fp") MiB footprint, $(pn_mib "$rss") MiB resident, panes seen $seen, shells $shells, programs $progs"
}

# One run of a COLS x ROWS grid. DRIFT=1: more readings, up to DRIFT_MIN minutes after the panes were up (every 5 minutes).
pn_panes_run() {
    local cols=$1 rows=$2 drift=$3 n=$(($1 * $2)) d out rc pid t0 next minutes
    d=$WORK/panes$n
    pn_env "$d"
    pn_panes_script "$cols" "$rows" "$d"
    pn_cmd "CURSIO_SCRIPT=$d/panes.script" "CURSIO_SIZE=1600,900"
    STARTED_ANY=1
    out=$("$PROBE" window "$APP" $((TIMEOUT * 1000)) "$MIN_SIZE" -- "${PN_CMD[@]}")
    rc=$?
    if [ $rc -ne 0 ]; then
        pn_say "$n panes: no window ($out)"
        printf 'panes n=%s failed=%s\n' "$n" "$out" >>"$RAWF"
        PANES_FAILED=$((PANES_FAILED + 1))
        pn_stop_app
        pn_drop "$d"
        return 1
    fi
    pid=$(pn_field "$out" pid)
    "$PROBE" waitfile "$d/ready" 120000 "$pid"
    rc=$?
    if [ $rc -ne 0 ]; then
        pn_say "$n panes: the script did not get to its end (waitfile exit $rc)"
        printf 'panes n=%s failed=script_not_finished exit=%s\n' "$n" "$rc" >>"$RAWF"
        PANES_FAILED=$((PANES_FAILED + 1))
        pn_stop_app
        pn_drop "$d"
        return 1
    fi
    t0=$(date +%s)
    sleep "$PANE_WAIT"
    pn_panes_sample "${PANE_WAIT}s" "$n" "$pid" "$d" "$t0"
    if [ "$drift" = 1 ]; then
        minutes=0
        while [ "$minutes" -lt "$DRIFT_MIN" ]; do
            minutes=$((minutes + 5))
            [ "$minutes" -gt "$DRIFT_MIN" ] && minutes=$DRIFT_MIN
            next=$((t0 + minutes * PN_MINUTE))
            while [ "$(date +%s)" -lt "$next" ]; do sleep 5; done
            pn_panes_sample "${minutes}min" "$n" "$pid" "$d" "$t0"
        done
    fi
    pn_stop_app
    pn_drop "$d"
    sleep 2
    return 0
}

# ---------------------------------------------------------------- the report

pn_r() { printf '%s\n' "$*" >>"$REPORT"; }

pn_size_section() {
    local du_kib apparent exe archs
    du_kib=$(du -sk "$APP" | awk '{ print $1 }')
    apparent=$(find "$APP" -type f -exec stat -f %z {} + 2>/dev/null | awk '{ s += $1 } END { printf "%.0f", s }')
    exe=$(stat -f %z "$EXE_PATH")
    archs=$(lipo -archs "$EXE_PATH" 2>/dev/null || true)
    SIZE_DU=$(pn_mib $((du_kib * 1024)))
    SIZE_APPARENT=$(pn_mib "$apparent")
    SIZE_EXE=$(pn_mib "$exe")
    SIZE_EXE_BYTES=$exe
    SIZE_ARCHS=${archs:-n/a}
    printf 'size du_kib=%s apparent_bytes=%s executable_bytes=%s archs=%s\n' "$du_kib" "$apparent" "$exe" "$SIZE_ARCHS" >>"$RAWF"
}

pn_report_head() {
    local title
    title=$(basename "$APP")
    [ -n "$VERSION" ] && title="$title $VERSION"
    [ -n "$BUILD_ID" ] && title="$title (build $BUILD_ID)"
    pn_r "## Proof numbers: $title"
    pn_r ""
    pn_r "| | |"
    pn_r "|---|---|"
    pn_r "| App | \`$APP\` |"
    pn_r "| Version | ${VERSION:-n/a}, bundle id ${BUNDLE_ID:-n/a}${BUILD_ID:+, build $BUILD_ID} |"
    pn_r "| Machine | $MODEL, $CPU, $NCPU cores, $MEM_GIB GiB, $ARCH |"
    pn_r "| macOS | $OSV |"
    pn_r "| Taken | $WHEN, script version $PN_VERSION |"
    pn_r "| Window session | $SESSION |"
    pn_r "| Quiet machine | $QUIET_AT_START at the start ($QUIET_FIRST); highest one-minute load during the run $LOAD_MAX (quiet is at most $MAX_LOAD, no compiler) |"
    pn_r "| How the app was started | $LAUNCH_WORDS |"
    pn_r ""
}

pn_report_start() {
    local ok=$(wc -l <"$WORK/start.ms" 2>/dev/null | tr -d ' ')
    pn_r "### Cold start: the start command to the first window on the screen"
    pn_r ""
    if [ "${ok:-0}" -eq 0 ]; then
        pn_r "No run produced a window ($FAILED of $RUNS failed)."
        pn_r ""
        return
    fi
    pn_r "| Runs | Median | Worst | Best |"
    pn_r "|---|---|---|---|"
    pn_r "| $ok of $RUNS | $(pn_median 0 <"$WORK/start.ms") ms | $(pn_max 0 <"$WORK/start.ms") ms | $(pn_min 0 <"$WORK/start.ms") ms |"
    pn_r ""
    pn_r "Every run, in order (ms): $(awk '{ printf "%.0f\n", $1 }' "$WORK/start.ms" | pn_join)"
    pn_r ""
    pn_r "### Memory $IDLE s after that window (every process inside the app)"
    pn_r ""
    pn_r "| | Median | Worst |"
    pn_r "|---|---|---|"
    pn_r "| Memory, physical footprint (what Activity Monitor shows) | $(pn_to_mib <"$WORK/mem.fp" | pn_median) MiB | $(pn_to_mib <"$WORK/mem.fp" | pn_max) MiB |"
    pn_r "| Resident size (\`ps -o rss\`; counts shared pages in each process) | $(pn_to_mib <"$WORK/mem.rss" | pn_median) MiB | $(pn_to_mib <"$WORK/mem.rss" | pn_max) MiB |"
    pn_r "| Largest process alone, footprint | $(pn_to_mib <"$WORK/mem.mainfp" | pn_median) MiB | $(pn_to_mib <"$WORK/mem.mainfp" | pn_max) MiB |"
    pn_r "| Processes inside the app | $(pn_median 0 <"$WORK/mem.count") | $(pn_max 0 <"$WORK/mem.count") |"
    pn_r ""
    pn_r "Footprint of every run (MiB): $(pn_to_mib <"$WORK/mem.fp" | awk '{ printf "%.1f\n", $1 }' | pn_join)"
    pn_r ""
}

pn_report_size() {
    pn_r "### Size"
    pn_r ""
    pn_r "| | |"
    pn_r "|---|---|"
    pn_r "| Folder, disk blocks (\`du -sk\`) | $SIZE_DU MiB |"
    pn_r "| Folder, sum of the file sizes | $SIZE_APPARENT MiB |"
    pn_r "| Main executable \`$EXE_NAME\` | $SIZE_EXE MiB ($(pn_commas "$SIZE_EXE_BYTES") bytes), architectures: $SIZE_ARCHS |"
    pn_r ""
}

pn_report_panes() {
    [ -s "$WORK/panes.tsv" ] || {
        pn_r "### Cursio with shell panes"
        pn_r ""
        pn_r "No panes run produced a reading ($PANES_FAILED failed)."
        pn_r ""
        return
    }
    pn_r "### Cursio with shell panes, each running \`$PANE_CMD\`, ${PANE_WAIT}s after they are up"
    pn_r ""
    pn_r "| Panes asked for | Panes seen | Shells | Programs | Cursio, footprint | Cursio, resident | Shells and programs under it, footprint |"
    pn_r "|---|---|---|---|---|---|---|"
    awk -F'\t' -v w="${PANE_WAIT}s" '$1 == w { printf "| %s | %s | %s | %s | %.1f MiB | %.1f MiB | %.1f MiB |\n", $2, $4, $6, $5, $9 / 1048576, $8 / 1048576, $10 / 1048576 }' "$WORK/panes.tsv" |
        while IFS= read -r l; do pn_r "$l"; done
    pn_r ""
    if awk -F'\t' '$2 == 12 && $1 != "'"${PANE_WAIT}s"'" { f = 1 } END { exit !f }' "$WORK/panes.tsv"; then
        pn_r "### Drift with 12 panes (the same run, readings by the clock since the panes were up)"
        pn_r ""
        pn_r "| After | Panes seen | Shells | Programs | Cursio, footprint | Cursio, resident | Shells and programs under it, footprint | Load |"
        pn_r "|---|---|---|---|---|---|---|---|"
        awk -F'\t' '$2 == 12 { printf "| %s | %s | %s | %s | %.1f MiB | %.1f MiB | %.1f MiB | %s |\n", $1, $4, $6, $5, $9 / 1048576, $8 / 1048576, $10 / 1048576, $11 }' "$WORK/panes.tsv" |
            while IFS= read -r l; do pn_r "$l"; done
        pn_r ""
        awk -F'\t' '$2 == 12 { if (!n++) { first = $9; fl = $1 } last = $9; ll = $1 } END {
            if (n > 1) printf "Change in Cursio'"'"'s footprint from %s to %s: %+.1f MiB (%+.1f%%).\n", fl, ll, (last - first) / 1048576, (last - first) * 100 / first }' "$WORK/panes.tsv" |
            while IFS= read -r l; do pn_r "$l"; pn_r ""; done
    fi
}

pn_report_caveats() {
    pn_r "### What this does not say"
    pn_r ""
    pn_r "- One machine ($MODEL, $ARCH), one macOS ($OSV). No other product was measured, so nothing here compares Cursio with anything."
    if [ "$QUIET_AT_START" != yes ] || pn_gt "$LOAD_MAX" "$MAX_LOAD"; then
        pn_r "- **The machine was not quiet** ($QUIET_FIRST at the start, highest load $LOAD_MAX): times are probably too long and memory may be off. Run it again on a machine that does nothing else."
    fi
    case "$SESSION" in *locked=yes*) pn_r "- The console session was locked ($SESSION). Windows are still on the screen list while it is locked (checked with a test window), but the times were not taken on an unlocked desktop." ;; esac
    [ "$LAUNCH" = direct ] && pn_r "- The app was started by running its program with a clean environment (\`--launch direct\`), not by \`open -n\`: LaunchServices is not in these times. The start takes the program's own cost, not the Finder's."
    pn_r "- \"Cold\" means a new process with an empty HOME and no saved state. The app's files were in the system's cache from the earlier runs (the first run is the closest to a cold disk, and it is the first number in the list)."
    pn_r "- The start time ends at the first window that is on the screen, at layer 0, and at least $MIN_SIZE points on each side, owned by a process inside the app; the clock is read every few milliseconds, so a time is good to about 5 ms. It does not say that the window is drawn or ready for input."
    pn_r "- Memory is read from the system's own counters for every process whose executable is inside the app, \`ri_phys_footprint\` and \`ri_resident_size\`; a program that the app started outside its folder (a shell, a helper) is not in the first tables."
    if [ "$IS_CURSIO" = 1 ]; then
        pn_r "- The first tables are a plain launch of Cursio on an empty HOME (its first-run window), which starts its standalone session server when it has one: every process inside the app is in the sums."
    fi
    if [ "$DO_PANES" = 1 ]; then
        pn_r "- The panes tables are Cursio's scripted run (\`CURSIO_SCRIPT\`), which keeps its panes in the window's own server, in one process; a person's run adds the standalone server of the first tables. The last column adds the shells and programs under the app's process."
        pn_r "- The programs in the panes end after \`$PANE_CMD\` runs out; the drift table shows how many are left at each reading, and the shells stay."
    fi
    [ "$FAILED" -gt 0 ] && pn_r "- $FAILED of $RUNS cold starts produced no window within $TIMEOUT s and are not in the numbers."
    [ "$LEFT_OVER" = 1 ] && pn_r "- **Some processes of the app did not end** when a run was stopped: look for them by hand."
    pn_r ""
}

pn_report_commands() {
    pn_r "### How to take it again"
    pn_r ""
    pn_r '```'
    pn_r "$PN_COMMAND"
    pn_r '```'
    pn_r ""
    pn_r "- The helper that finds the window and reads the memory: ${PROBE_HOW}."
    pn_r "- A run starts the app as: \`${LAUNCH_SHAPE}\`."
    [ "$DO_PANES" = 1 ] && pn_r "- The panes runs start Cursio with \`CURSIO_SCRIPT\` set to a script that splits the window into 1x1, 3x2 and 4x3 panes (\`key cmd-d\`, \`key cmd-shift-d\`, \`key alt-cmd-left\`), types \`$PANE_CMD\` into each, writes \`describe\` and a stamp, and waits; the script counts the panes it sees."
    pn_r ""
}

# ---------------------------------------------------------------- the whole

pn_cleanup() {
    local rc=$?
    trap - EXIT
    if [ "$STARTED_ANY" = 1 ] && [ -n "$PROBE" ] && [ -n "$APP" ]; then "$PROBE" stop "$APP" >/dev/null 2>&1; fi
    if [ "$KEEP" != 1 ]; then case "$WORK" in /tmp/pn.*) rm -rf "$WORK" ;; esac; fi
    exit "$rc"
}

pn_main() {
    local n i
    PN_COMMAND="release/proof_numbers.sh $*"
    pn_parse "$@"
    pn_check_app
    STARTED_ANY=0 FAILED=0 PANES_FAILED=0 LEFT_OVER=0 LOAD_START="" LOAD_MAX="" QUIET_AT_START=yes WORK="" PROBE_HOW="" BUILD_ID=""
    WORK=$(mktemp -d /tmp/pn.XXXXXX) || pn_die "no temporary folder"
    trap pn_cleanup EXIT
    trap 'exit 130' INT TERM HUP
    REPORT=$WORK/report.md
    RAWF=$WORK/raw.txt
    : >"$REPORT"
    : >"$RAWF"
    pn_build_probe
    pn_machine
    pn_check_session
    pn_check_running
    pn_wait_quiet
    QUIET_FIRST=$QUIET_WHY
    if [ "$LAUNCH" = open ]; then pn_canary; fi
    if [ "$IS_CURSIO" = 1 ]; then
        BUILD_ID=$(env -i "HOME=$WORK" "$EXE_PATH" --build 2>/dev/null | head -1)
    fi
    pn_env "$WORK/shape"
    pn_cmd
    LAUNCH_SHAPE=${PN_CMD[*]}
    LAUNCH_SHAPE=${LAUNCH_SHAPE//$WORK\/shape/RUN}
    LAUNCH_SHAPE=${LAUNCH_SHAPE//$APP/APP}
    case "$LAUNCH" in
    open) LAUNCH_WORDS="\`open -n --env ...\` (LaunchServices), each run with its own empty HOME" ;;
    *) LAUNCH_WORDS="the program itself with a clean environment (\`--launch direct\`), each run with its own empty HOME" ;;
    esac
    rm -rf "$WORK/shape"

    : >"$WORK/start.ms"
    : >"$WORK/mem.fp"
    : >"$WORK/mem.rss"
    : >"$WORK/mem.mainfp"
    : >"$WORK/mem.count"
    : >"$WORK/panes.tsv"
    i=1
    while [ "$i" -le "$RUNS" ]; do
        pn_start_run "$i"
        i=$((i + 1))
    done
    pn_size_section
    if [ "$DO_PANES" = 1 ]; then
        pn_panes_run 1 1 0
        pn_panes_run 3 2 0
        pn_panes_run 4 3 1
    fi
    [ "$(wc -l <"$WORK/start.ms" | tr -d ' ')" -gt 0 ] || { pn_report_head; pn_report_start; cat "$REPORT"; PN_EXIT=4 pn_die "no run produced a window"; }
    pn_report_head
    pn_report_start
    pn_report_size
    [ "$DO_PANES" = 1 ] && pn_report_panes
    pn_report_caveats
    pn_report_commands
    cat "$REPORT"
    [ -n "$OUT" ] && cp "$REPORT" "$OUT"
    [ -n "$RAW" ] && cp "$RAWF" "$RAW"
    return 0
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then pn_main "$@"; fi
