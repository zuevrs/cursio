# Cursio shell integration for fish. fish reads this because Cursio put the folder it is in at the front of XDG_DATA_DIRS. It
# says, with the escape sequences that iTerm2, kitty and WezTerm hear too (OSC 133 and OSC 7), where each prompt begins and
# ends, where a command's output begins, where it ends and with what exit status, and which folder the shell is in. It wraps
# fish_prompt (to say where the prompt ends) and changes nothing else.
if status is-interactive; and not set -q __cursio_loaded
    set -g __cursio_loaded 1

    function __cursio_cwd
        printf '\e]7;file://%s%s\a' (hostname) (string escape --style=url -- $PWD | string replace -a '%2F' '/')
    end

    function __cursio_prompt_start --on-event fish_prompt
        printf '\e]133;A;cursio\a'
        __cursio_cwd
    end

    function __cursio_output_start --on-event fish_preexec
        printf '\e]133;C;cursio\a'
    end

    function __cursio_output_end --on-event fish_postexec
        printf '\e]133;D;%s;cursio\a' $status
    end

    if functions -q fish_prompt
        functions -c fish_prompt __cursio_user_prompt
        function fish_prompt
            __cursio_user_prompt
            printf '\e]133;B;cursio\a'
        end
    end
end
