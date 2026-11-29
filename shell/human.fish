status is-interactive; or return 0

function __human_translate
    # commandline prints one extra newline after the buffer.
    set -l printed (commandline --current-buffer | string collect --no-trim-newlines)
    set -l original (string split --right --max 1 \n -- "$printed")[1]
    string match -qr '\S' -- "$original"; or return 0

    builtin history append -- "$original"; or return 1
    if set -l output "$(printf '%s' "$original" | command human fish 2>&1)"
        commandline --replace -- "$output"
        commandline -f end-of-buffer
        commandline -f repaint
    else if test -n "$output"
        __fish_echo printf '%s\n' "$output"
    else
        commandline -f repaint
    end
end

for mode in default insert
    bind --mode $mode ctrl-o __human_translate
end
