[[ $- == *i* ]] || return 0
if (( BASH_VERSINFO[0] < 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] < 4) )); then
    printf 'human: the Bash integration requires Bash 4.4 or later\n' >&2
    return 1
fi

_human_run_with_spinner() {
    local pid="" has_tty=0 status=0

    _human_stop_spinner() {
        trap - EXIT INT TERM
        if [[ -n $pid ]]; then
            kill "$pid" 2>/dev/null
            wait "$pid" 2>/dev/null
            pid=""
        fi
        if (( has_tty )); then
            printf '\0338  \0338' >/dev/tty 2>/dev/null
            has_tty=0
        fi
    }

    if ( : >/dev/tty ) 2>/dev/null; then
        has_tty=1
        printf '\0337' >/dev/tty 2>/dev/null
        trap 'trap - EXIT INT TERM; [[ -n $pid ]] && kill "$pid" 2>/dev/null; exit 130' INT TERM
        trap '_human_stop_spinner' EXIT
        (
            local frame
            while :; do
                for frame in ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏; do
                    printf '\0338 %s\0338' "$frame" >/dev/tty 2>/dev/null || exit 0
                    sleep 0.1
                done
            done
        ) >/dev/null 2>&1 &
        pid=$!
    fi

    command human bash
    status=$?
    _human_stop_spinner
    return "$status"
}

_human_translate() {
    local original=$READLINE_LINE output
    [[ $original == *[![:space:]]* ]] || return 0

    builtin history -s -- "$original"
    if output=$(printf '%s' "$original" | _human_run_with_spinner 2>&1); then
        READLINE_LINE=$output
        READLINE_POINT=${#READLINE_LINE}
    elif [[ -n $output ]]; then
        printf '\n%s\n' "$output" >&2
    fi
}

# Keep pasted newlines inside the editable buffer.
bind 'set enable-bracketed-paste on'
bind -m emacs-standard -x '"\C-o":_human_translate'
bind -m vi-insert -x '"\C-o":_human_translate'
bind -m vi-command -x '"\C-o":_human_translate'
