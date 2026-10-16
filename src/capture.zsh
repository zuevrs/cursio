#!/bin/zsh -f
# What the shell would offer for a command line, one candidate to a line.
#
#   zsh -f -c "$(cat capture.zsh)" cursio DIRECTORY CACHE LINE [ALIASES]
#
# ALIASES is a file of `alias` lines (those of the user's own zsh, which this one,
# with no startup files, does not know), or empty.
#
# The completion system of zsh does the work, in a shell of its own that runs in
# a pty (it can only run where a line is edited). The one thing changed there is
# `compadd`, the call every completion makes to say what it has: it says it to a
# file instead of the screen.
#
# Each line out has five fields with a TAB between them: the word as it stands
# after it is taken; what it is for (or nothing); `d` for a directory (or
# nothing); the group it came in (or nothing); `u` if the completion has them
# in an order of its own that is not to be sorted (or nothing).
#
# In-band APC mode (Tern-style, zero PTY spawns): when sourced inside an active
# interactive shell (`[[ -o interactive && -z ${1-} ]]`) or invoked with
# `CURSIO_APC_COMPLETE=1`, defines `__cursio_apc_complete` (ZLE widget
# `cursio-apc-complete`) which collects candidates in-process and emits them
# in-band over APC (`\e_cursio;complete;line=<LBUFFER>\n<tsv>\e\\`) or OSC 7771
# without opening `/dev/ptmx` or spawning `zpty`.

if [[ -n ${CURSIO_APC_COMPLETE-} || ( -o interactive && -z ${1-} ) ]]; then
  typeset -ga __cursio_apc_rows

  __cursio_apc_compadd() {
    setopt localoptions norcexpandparam extendedglob noshwordsplit
    local -A given
    local -a words=("$@")
    local i=1 word letters letter
    integer j
    while (( i <= $#words )); do
      word=$words[i]
      [[ $word == -- ]] && break
      [[ $word == -?* ]] || break
      letters=${word#-}
      for (( j = 1; j <= $#letters; j++ )); do
        letter=$letters[j]
        case $letter in
          (O|A|D)
            builtin compadd "$@"
            return $?
            ;;
          (F|P|S|p|s|i|I|W|d|J|V|X|x|r|R|E|M)
            if (( j < $#letters )); then
              given[$letter]=${letters[j+1,-1]}
            else
              (( i++ ))
              given[$letter]=$words[i]
            fi
            break
            ;;
          (*)
            given[$letter]=1
            ;;
        esac
      done
      (( i++ ))
    done

    typeset -a __hits __dscr
    if [[ -n ${given[d]} ]]; then
      local name=${given[d]}
      if [[ $name == \(* ]]; then
        eval "__dscr=$name"
      else
        __dscr=( "${(@P)name}" )
      fi
    fi
    builtin compadd -A __hits -D __dscr "$@"
    [[ -n $__hits ]] || return

    local dsuf dscr kind base group ordered
    group=${given[J]:-${given[V]}}
    if [[ -z $group || $group == -default- ]] && [[ ${given[d]} == [a-z_]##_d ]]; then
      group=${given[d]%_d}
    fi
    [[ -n ${given[V]} ]] && ordered=u || ordered=
    integer count=$#__hits
    (( count > 400 )) && count=400
    for i in {1..$count}; do
      [[ ${__hits[$i]} == *[[:cntrl:]]* ]] && continue
      dsuf= kind=
      if [[ -n ${given[f]} ]]; then
        base=${given[W]}
        [[ $base == '~'* ]] && base=${~base}
        [[ -n $base ]] && base=${base%/}/
        if [[ -d ${base}${IPREFIX/#\~/$HOME}${__hits[$i]} || -d ${__hits[$i]} ]]; then
          dsuf=/ kind=d
        fi
      fi
      if (( $#__dscr >= $i )); then
        dscr=${__dscr[$i]}
        dscr=${dscr##${__hits[$i]} #}
        dscr=${dscr#-- #}
        dscr=${dscr#- #}
        dscr=${dscr//[[:cntrl:]]/ }
      else
        dscr=
      fi
      __cursio_apc_rows+=( "${IPREFIX}${given[P]}${given[p]}${__hits[$i]}${dsuf}${given[s]}${given[S]}"$'\t'"${dscr}"$'\t'"${kind}"$'\t'"${group}"$'\t'"${ordered}" )
    done
  }

  __cursio_apc_emit() {
    local line_hdr=${1//[[:cntrl:]]/ }
    shift
    local body="${(F)@}"
    if [[ -n ${CURSIO_COMPLETE_OSC-} ]]; then
      builtin printf '\e]7771;line=%s\n%s\a' "$line_hdr" "$body"
    else
      builtin printf '\e_cursio;complete;line=%s\n%s\e\\' "$line_hdr" "$body"
    fi
  }

  __cursio_apc_complete() {
    __cursio_apc_rows=()
    functions[compadd]=$functions[__cursio_apc_compadd]
    {
      zle complete-word 2>/dev/null
    } always {
      unfunction compadd 2>/dev/null
    }
    __cursio_apc_emit "${LBUFFER-}" "${__cursio_apc_rows[@]}"
  }

  zle -N cursio-apc-complete __cursio_apc_complete 2>/dev/null
  return 0 2>/dev/null || exit 0
fi

zmodload zsh/zpty || exit 3

local dir=$1 cache=$2 text=$3 alias_file=$4
local work out init
work=$(mktemp -d "${TMPDIR:-/tmp}/cursio-complete.XXXXXX") || exit 4
out=$work/out
init=$work/init
: > $out

cat > $init <<'INIT'
PROMPT=
RPROMPT=
setopt no_beep
[[ -n $CURSIO_ALIASES && -r $CURSIO_ALIASES ]] && source $CURSIO_ALIASES
# Where completions are kept that a shell with no startup files would not look in.
() {
  local dir
  for dir in ${(s.:.)FPATH} /opt/homebrew/share/zsh/site-functions /usr/local/share/zsh/site-functions \
      $HOME/.zfunc $HOME/.zsh/completions $HOME/.local/share/zsh/site-functions \
      $HOME/.rustup/toolchains/*/share/zsh/site-functions(N); do
    [[ -d $dir ]] && (( ! ${fpath[(I)$dir]} )) && fpath+=( $dir )
  done
}
autoload -Uz compinit
compinit -u -d "$CURSIO_ZCOMPDUMP"
zstyle ':completion:*' list-grouped false
zstyle ':completion:*' insert-tab false
zstyle ':completion:*' menu no
zstyle ':completion:*' verbose yes
zstyle ':completion:*' use-cache no

# What would be put on the line: said to the file instead.
compadd() {
  setopt localoptions norcexpandparam extendedglob noshwordsplit
  # The options of the call, as far as they matter here. Those with a value
  # take the next word (or what is left of the word they are in).
  local -A given
  local -a words=("$@")
  local i=1 word letters letter
  integer j
  while (( i <= $#words )); do
    word=$words[i]
    [[ $word == -- ]] && break
    [[ $word == -?* ]] || break
    letters=${word#-}
    for (( j = 1; j <= $#letters; j++ )); do
      letter=$letters[j]
      case $letter in
        # Another call: these are not for the list on the line.
        (O|A|D)
          builtin compadd "$@"
          return $?
          ;;
        (F|P|S|p|s|i|I|W|d|J|V|X|x|r|R|E|M)
          if (( j < $#letters )); then
            given[$letter]=${letters[j+1,-1]}
          else
            (( i++ ))
            given[$letter]=$words[i]
          fi
          break
          ;;
        (*)
          given[$letter]=1
          ;;
      esac
    done
    (( i++ ))
  done

  typeset -a __hits __dscr
  if [[ -n ${given[d]} ]]; then
    local name=${given[d]}
    if [[ $name == \(* ]]; then
      eval "__dscr=$name"
    else
      __dscr=( "${(@P)name}" )
    fi
  fi
  # -A puts what matches in an array instead of the list, and -D takes out of
  # the descriptions those that go with what did not match.
  builtin compadd -A __hits -D __dscr "$@"
  [[ -n $__hits ]] || return

  local dsuf dscr kind base group ordered
  group=${given[J]:-${given[V]}}
  # The completions that describe what they offer (git's commands) name the
  # descriptions after the kind of thing: main_porcelain_commands_d.
  if [[ -z $group || $group == -default- ]] && [[ ${given[d]} == [a-z_]##_d ]]; then
    group=${given[d]%_d}
  fi
  [[ -n ${given[V]} ]] && ordered=u || ordered=
  integer count=$#__hits
  (( count > 400 )) && count=400
  for i in {1..$count}; do
    # A word with a line break in it would break the lines of what is said.
    [[ ${__hits[$i]} == *[[:cntrl:]]* ]] && continue
    dsuf= kind=
    if [[ -n ${given[f]} ]]; then
      base=${given[W]}
      [[ $base == '~'* ]] && base=${~base}
      [[ -n $base ]] && base=${base%/}/
      if [[ -d ${base}${IPREFIX/#\~/$HOME}${__hits[$i]} || -d ${__hits[$i]} ]]; then
        dsuf=/ kind=d
      fi
    fi
    if (( $#__dscr >= $i )); then
      dscr=${__dscr[$i]}
      dscr=${dscr##${__hits[$i]} #}
      dscr=${dscr#-- #}
      dscr=${dscr#- #}
      dscr=${dscr//[[:cntrl:]]/ }
    else
      dscr=
    fi
    print -r -- "${IPREFIX}${given[P]}${given[p]}${__hits[$i]}${dsuf}${given[s]}${given[S]}"$'\t'"${dscr}"$'\t'"${kind}"$'\t'"${group}"$'\t'"${ordered}" >> "$CURSIO_OUT"
  done
}

cursio-start() {
  print -r -- begin >> "$CURSIO_OUT"
}
cursio-done() {
  print -r -- end >> "$CURSIO_OUT"
  exit
}
compprefuncs=( cursio-start )
comppostfuncs=( cursio-done )

cursio-complete() {
  BUFFER=$CURSIO_LINE
  CURSOR=${#BUFFER}
  zle complete-word
}
zle -N cursio-complete
bindkey '^X^A' cursio-complete
bindkey '^M' undefined
bindkey '^J' undefined
print -r -- ready >> "$CURSIO_OUT"
INIT

# The shell for the completion gets its work in its environment, which is
# what a line of text typed into a pty could not carry safely.
export CURSIO_OUT=$out CURSIO_LINE=$text CURSIO_ZCOMPDUMP=$cache CURSIO_ALIASES=$alias_file
cd -- "$dir" 2>/dev/null
zpty cz zsh -f -i
zpty -w cz "source ${(q)init}"

# The shell in the pty is held up by its own output until that is read, so
# waiting is reading.
drain() {
  local junk
  while zpty -r -t cz junk 2>/dev/null; do :; done
}
# Waiting starts no program. It used to be a `grep` and a `sleep` every 10 ms, some two hundred processes a second for as
# long as the completion took, and the tests ran five or ten of these at once, next to builds: on macOS 26.5.1 the kernel
# (its EndpointSecurity driver) went down five times while many programs were being started and terminals were being
# set, so the polling is done by the shell itself.
zmodload zsh/zselect 2>/dev/null && local have_zselect=1
typeset -F SECONDS=0
nap() { # a hundredth of a second
  if (( have_zselect )); then zselect -t 1; else sleep 0.01; fi
}
has_line() { # a line of the file that is exactly this
  local -a lines
  lines=( "${(@f)$(<$out)}" )
  (( ${lines[(Ie)$1]} ))
}
# The program that asked ends this shell when its time to answer is up (`patience` in complete.rs, at most ten minutes),
# so this is only a bound for a shell that is run by hand.
wait_for() { # marker, how many seconds at most
  local limit=$(( SECONDS + $2 ))
  until has_line $1; do
    drain
    nap
    (( SECONDS > limit )) && return 1
  done
  return 0
}

if wait_for ready 600; then
  # Wait until the child zsh has returned from `source $init` to ZLE (its prompt is empty, so its cursor is at column 1 via `\r` / `\e[...`),
  # and re-send the completion key if `^X^A` arrived before ZLE entered `zleread`.
  local sent_at=-1
  local limit=$(( SECONDS + 600 ))
  until has_line end; do
    drain
    if (( SECONDS - sent_at >= 0.05 )) && ! has_line begin; then
      zpty -w -n cz $'\C-x\C-a' 2>/dev/null
      sent_at=$SECONDS
    fi
    nap
    (( SECONDS > limit )) && break
  done
fi

zpty -d cz 2>/dev/null
awk '/^begin$/ { on = 1; next } /^end$/ { on = 0; next } on' $out
rm -rf $work
