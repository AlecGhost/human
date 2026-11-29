[[ -o interactive ]] || return 0

_human_translate() {
    local original=$BUFFER cursor=$CURSOR output
    [[ $original == *[![:space:]]* ]] || return 0

    print -sr -- "$original"
    # Refresh ZLE's history position after adding the original buffer.
    zle .end-of-history
    BUFFER=$original
    CURSOR=$cursor
    if output=$(printf '%s' "$original" | command human zsh 2>&1); then
        BUFFER=$output
        CURSOR=${#BUFFER}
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
