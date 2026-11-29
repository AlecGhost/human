[[ -o interactive ]] || return 0

_human_translate() {
    emulate -L zsh
    setopt no_monitor no_notify

    local original=$BUFFER
    [[ $original == *[![:space:]]* ]] || return 0

    print -sr -- "$original"

    local output=""
    if ! zmodload -F zsh/system b:sysread 2>/dev/null; then
        if output=$(printf '%s' "$original" | command human zsh 2>&1); then
            BUFFER=$output
            CURSOR=${#BUFFER}
            zle -R -c
        elif [[ -n $output ]]; then
            zle -M -- "$output"
        else
            zle redisplay
        fi
        return
    fi

    local pid="" fd="" chunk="" status_code=1 rc=0 i=1
    local saved_postdisplay=$POSTDISPLAY
    local -a frames=(⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏)

    {
        coproc command human zsh < <(printf '%s' "$original") 2>&1
        pid=$!
        exec {fd}<&p
        coproc :

        POSTDISPLAY=" ${frames[i]}"
        zle -R -c
        while true; do
            sysread -i "$fd" -t 0.1 chunk
            rc=$?
            if (( rc == 0 )); then
                output+=$chunk
            elif (( rc == 4 )); then
                (( i = i % ${#frames} + 1 ))
                POSTDISPLAY=" ${frames[i]}"
                zle -R -c
            else
                break
            fi
        done

        exec {fd}<&-
        fd=""
        wait "$pid"
        status_code=$?
        pid=""
    } always {
        if [[ -n $fd ]]; then
            exec {fd}<&- 2>/dev/null
        fi
        if [[ -n $pid ]]; then
            kill "$pid" 2>/dev/null
            wait "$pid" 2>/dev/null
        fi
        POSTDISPLAY=$saved_postdisplay
    }

    while [[ $output == *$'\n' ]]; do
        output=${output%$'\n'}
    done

    if (( status_code == 0 )); then
        BUFFER=$output
        CURSOR=${#BUFFER}
        POSTDISPLAY=""
        zle -R -c
    elif [[ -n $output ]]; then
        zle -M -- "$output"
    else
        zle redisplay
    fi
}

zle -N _human_translate
bindkey -M emacs '^O' _human_translate
bindkey -M viins '^O' _human_translate
bindkey -M vicmd '^O' _human_translate
