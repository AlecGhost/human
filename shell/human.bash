[[ $- == *i* ]] || return 0
if (( BASH_VERSINFO[0] < 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] < 4) )); then
    printf 'human: the Bash integration requires Bash 4.4 or later\n' >&2
    return 1
fi

_human_translate() {
    local original=$READLINE_LINE output
    [[ $original == *[![:space:]]* ]] || return 0

    builtin history -s -- "$original"
    if output=$(printf '%s' "$original" | command human bash 2>&1); then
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
