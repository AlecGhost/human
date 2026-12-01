# human ¯\\_(ツ)_/¯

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

## Installation

From the repository, install the binary with Cargo and make sure it is on your `PATH`.

```sh
cargo install --locked --path .
```

Add the following line to your startup file.

| Shell | Startup file | Line to add |
| --- | --- | --- |
| Bash 4.4+ | `~/.bashrc` | `source "/path/to/human/shell/human.bash"` |
| Zsh | `~/.zshrc` | `source "/path/to/human/shell/human.zsh"` |
| Fish 4+ | `~/.config/fish/config.fish` | `source "/path/to/human/shell/human.fish"` |

## Bring Your Own Subscription

`human` will use your local `claude`, `codex` or `agy`.
All three use low reasoning by default. Tools are disabled for Claude and Codex.
For Agy, `human` denies file, command, URL and MCP actions per request
and instructs the model to use none of its available tools.

## Settings

Configure defaults in `~/.human.toml`.
To use a different file for one invocation, pass `--config PATH`:

```sh
echo 'list files' | human --config ./project.toml
```

You can set:

| Setting   | Values                  | Default                                   |
|-----------|-------------------------|-------------------------------------------|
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
