# Shared by the scripts of tools/attended. Sourced, never run.
#
# Anything that opens a window or touches the screen asks `attended_isolated` first. It passes only on a Mac that its owner has marked as an isolated
# test Mac: the file ~/.attended-isolated (or the one ATTENDED_MARK names) has to exist, and its first line has to be this Mac's own local name, so that
# a copy of the file on another Mac says nothing. There is no switch in the environment that stands for the mark.

attended_die() {
    echo "attended: $*" >&2
    exit 2
}

attended_isolated() {
    mark="${ATTENDED_MARK:-$HOME/.attended-isolated}"
    [ -f "$mark" ] || attended_die "this Mac is not marked as an isolated test Mac ($mark is missing): nothing was started"
    me=$(scutil --get LocalHostName 2>/dev/null || hostname -s)
    first=$(head -n 1 "$mark")
    [ "$first" = "$me" ] || attended_die "the mark is of another Mac: nothing was started"
}

# Where what a run leaves is kept: one folder, made for this user alone.
attended_state() {
    state="${ATTENDED_STATE:-${TMPDIR:-/tmp}/attended-fixture}"
    mkdir -p "$state"
    chmod 700 "$state"
    printf '%s\n' "$state"
}

# The one program every script limits itself to: the screen command is told this name with --only, and refuses any other app.
ATTENDED_APP=AttendedFixture
