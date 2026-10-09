# Asks fish what it would complete a line with, in a folder.
#
# Arguments: the folder, the line, and 1 when the word that is typed begins
# with a tilde (fish keeps that as it is).
#
# Says one word a line, in fields with a tab between them: the word as it is
# typed to fish (what has to be quoted is, as fish itself would quote it), what
# it is for, and `d` when it is a folder. Without startup files, so that what
# the user's own config does is not done: what fish knows of the commands comes
# with it.
cd -- $argv[1]; or exit 1
for entry in (complete -C -- $argv[2])
    set -l parts (string split -m 1 \t -- $entry)
    set -l word $parts[1]
    set -l note ""
    test (count $parts) -gt 1; and set note $parts[2]
    # A variable is offered with its `$`, which is not to be quoted.
    if not string match -q -- '$*' $word
        set word (string escape --no-quote -- $word)
        test "$argv[3]" = 1; and set word (string replace -r -- '^\\\\~' '~' $word)
    end
    set -l kind ""
    string match -q -- '*/' $word; and set kind d
    printf '%s\t%s\t%s\n' "$word" "$note" "$kind"
end
