# Cursio shell integration for bash. Cursio starts bash with `--rcfile` pointing here, as a shell that is not a login shell
# (a login shell reads no --rcfile), so this file stands where the person's own would: it reads what a login shell would
# have read (the person's files are read and not edited), and then it says, with the escape sequences that iTerm2, kitty and
# WezTerm hear too (OSC 133 and OSC 7), where each prompt begins and ends, where a command's output begins, where it ends
# and with what exit status, and which folder the shell is in.
__cursio_login=${CURSIO_BASH_LOGIN-}
unset CURSIO_BASH_LOGIN

if [ -n "$__cursio_login" ]; then
  if [ -r /etc/profile ]; then builtin source /etc/profile; fi
  for __cursio_file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
    if [ -r "$__cursio_file" ]; then builtin source "$__cursio_file"; break; fi
  done
else
  for __cursio_file in /etc/bash.bashrc /etc/bash/bashrc; do
    if [ -r "$__cursio_file" ]; then builtin source "$__cursio_file"; break; fi
  done
  if [ -r "$HOME/.bashrc" ]; then builtin source "$HOME/.bashrc"; fi
fi
unset __cursio_file __cursio_login

if [[ $- == *i* && -z ${__cursio_loaded-} ]]; then
  __cursio_loaded=1
  __cursio_ran=
  __cursio_armed=
  __cursio_left_alone=

  # The folder, as a file: URL (OSC 7) with what is not plain written as %XX.
  __cursio_cwd() {
    local LC_ALL=C str=$PWD out= c i
    for (( i = 0; i < ${#str}; i++ )); do
      c=${str:i:1}
      case $c in
        [A-Za-z0-9/._~-]) out+=$c ;;
        *) builtin printf -v c '%%%02X' "'$c"; out+=$c ;;
      esac
    done
    builtin printf '\033]7;file://%s%s\a' "${HOSTNAME-}" "$out"
  }

  # First in PROMPT_COMMAND: the status of the command that has just ended, before anything else can change it.
  __cursio_first() {
    local status_now=$?
    if [[ -n $__cursio_ran && -z $__cursio_left_alone ]]; then
      __cursio_ran=
      builtin printf '\033]133;D;%d;cursio\a' "$status_now"
    fi
    return $status_now
  }

  # Last in it, so that a prompt that PROMPT_COMMAND builds is marked after it is built.
  __cursio_last() {
    local status_now=$?
    if [[ $PS1 == *'133;A'* && $PS1 != *'133;A;cursio'* ]]; then
      __cursio_left_alone=1
    elif [[ -z $__cursio_left_alone ]]; then
      __cursio_cwd
      if [[ $PS1 != *'133;A;cursio'* ]]; then
        PS1='\[\033]133;A;cursio\a\]'$PS1'\[\033]133;B;cursio\a\]'
      fi
    fi
    # The next command that runs is the one that was typed.
    __cursio_armed=1
    return $status_now
  }

  # Before each simple command, of which only the first after a prompt is the one that was typed.
  __cursio_debug() {
    [[ -n $__cursio_armed ]] || return 0
    __cursio_armed=
    [[ -z $__cursio_left_alone ]] || return 0
    __cursio_ran=1
    builtin printf '\033]133;C;cursio\a'
  }

  if [[ "$(builtin declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
    PROMPT_COMMAND=(__cursio_first "${PROMPT_COMMAND[@]}" __cursio_last)
  else
    PROMPT_COMMAND="__cursio_first${PROMPT_COMMAND:+;$PROMPT_COMMAND};__cursio_last"
  fi
  # Another program's own trap is not taken from it: without ours there is no C and no D, and the prompts are marked still.
  if [[ -z "$(builtin trap -p DEBUG)" ]]; then
    builtin trap '__cursio_debug' DEBUG
  fi
fi
