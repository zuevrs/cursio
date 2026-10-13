# Cursio shell integration for zsh. It says, with the escape sequences that iTerm2, kitty and WezTerm hear too (OSC 133 and
# OSC 7), where each prompt begins and ends, where a command's output begins, where it ends and with what exit status, and
# which folder the shell is in. It prints nothing else and changes nothing but PS1, where the two prompt marks go.
[[ -o interactive ]] || return 0
(( ${+__cursio_loaded} )) && return 0
typeset -g __cursio_loaded=1 __cursio_ran=0 __cursio_left_alone=0

# The folder, as a file: URL (OSC 7) with what is not plain written as %XX.
__cursio_cwd() {
  emulate -L zsh
  local LC_ALL=C str=$PWD out= c i
  for (( i = 1; i <= ${#str}; ++i )); do
    c=${str[i]}
    case $c in
      [A-Za-z0-9/._~-]) out+=$c ;;
      *) out+=$(builtin printf '%%%02X' "'$c") ;;
    esac
  done
  builtin printf '\e]7;file://%s%s\a' "${HOST-}" "$out"
}

# First of the precmd hooks: the status of the command that has just ended, before anything else can change it.
__cursio_first() {
  local status_now=$?
  if (( __cursio_ran && ! __cursio_left_alone )); then
    __cursio_ran=0
    builtin printf '\e]133;D;%d;cursio\a' "$status_now"
  fi
  return $status_now
}

# Last of them, so that a prompt that a theme builds in its own hook is marked after it is built.
__cursio_last() {
  local status_now=$?
  # A prompt that already carries marks (another integration is loaded) is left as it is, and so is what runs.
  if [[ $PS1 == *'133;A'* && $PS1 != *'133;A;cursio'* ]]; then
    __cursio_left_alone=1
  elif (( ! __cursio_left_alone )); then
    __cursio_cwd
    [[ $PS1 == *'133;A;cursio'* ]] || PS1=$'%{\e]133;A;cursio\a%}'$PS1$'%{\e]133;B;cursio\a%}'
  fi
  return $status_now
}

__cursio_preexec() {
  (( __cursio_left_alone )) && return 0
  __cursio_ran=1
  builtin printf '\e]133;C;cursio\a'
}

# The rc files are all read by the time the first prompt is drawn, which is when the hooks go in, first and last.
__cursio_start() {
  precmd_functions=(${precmd_functions:#__cursio_*})
  precmd_functions=(__cursio_first $precmd_functions __cursio_last)
  preexec_functions=(${preexec_functions:#__cursio_preexec} __cursio_preexec)
  __cursio_last
}
precmd_functions+=(__cursio_start)
