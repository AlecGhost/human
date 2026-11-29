# human

**human**, a portmanteau of "humane" and `man`,
allows you to skip the RTFM step
and express your thoughts right in human language
which is then translated inline into a shell command.

## Usage

1. Type your command in `<insert human language>`.
2. Press `Ctrl+O`, the shell command will appear.
3. Press `Enter` to execute or edit the command if you dislike it.

Your `human` command is replaced inline with the shell command.
It is still registered as part of your history
and can be recovered with `arrow-up`
in case you are not happy with the generated shell command.

## Bring Your Own Subscription

`human` will use your local `claude`, `codex` or `agy`.
In order to provide a fast response,
tools are disabled and low reasoning is used.

## Settings

These defaults can be changed in your `~/human.toml`.
You can set:

| Setting   | Values                  | Default                                   |
| agent     | `claude`,`codex`,`agy`  | whatever is installed, in order of values |
| model     | any available           | `sonnet`,`terra`,`neon`                   |
| reasoning | `low`, `medium`, `high` | `low`                                     |

## Implementation

The core is a Rust CLI application
that reads a human command from `stdin` and
outputs the shell command to `stdout`.
Shell-specific wrappers are provided for `bash`, `zsh` and `fish`.
These integrate the application with the shell
to allow for the seamless experience.
