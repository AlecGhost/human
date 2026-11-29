status is-interactive; or return 0

function __human_translate
    # commandline prints one extra newline after the buffer.
    set -l printed (commandline --current-buffer | string collect --no-trim-newlines)
    set -l original (string split --right --max 1 \n -- "$printed")[1]
    string match -qr '\S' -- "$original"; or return 0

    builtin history append -- "$original"; or return 1
    set -l cursor (commandline --cursor)
    if test "$cursor" -lt (string length -- "$original")
        commandline -f end-of-buffer
        commandline -f repaint
    end

    if set -l output "$(
        printf '%s' "$original" | command sh -c '
            pid=
            has_tty=0
            cleanup() {
                trap - EXIT INT TERM
                if [ -n "$pid" ]; then
                    kill "$pid" 2>/dev/null
                    wait "$pid" 2>/dev/null
                    pid=
                fi
                if [ "$has_tty" -eq 1 ]; then
                    printf "\0338  \0338" >/dev/tty 2>/dev/null
                    has_tty=0
                fi
            }
            if ( : >/dev/tty ) 2>/dev/null; then
                has_tty=1
                printf "\0337" >/dev/tty 2>/dev/null
                trap "cleanup; exit 130" INT TERM
                trap "cleanup" EXIT
                (
                    while :; do
                        for frame in ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏; do
                            printf "\0338 %s\0338" "$frame" >/dev/tty 2>/dev/null || exit 0
                            sleep 0.1
                        done
                    done
                ) >/dev/null 2>&1 &
                pid=$!
            fi
            command human fish
            status=$?
            cleanup
            exit "$status"
        ' 2>&1
    )"
        commandline --replace -- "$output"
        commandline -f end-of-buffer
        commandline -f repaint
    else if test -n "$output"
        commandline --cursor "$cursor"
        __fish_echo printf '%s\n' "$output"
    else
        commandline --cursor "$cursor"
        commandline -f repaint
    end
end

for mode in default insert
    bind --mode $mode ctrl-o __human_translate
end
