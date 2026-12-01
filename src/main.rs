mod agent;

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Deserialize;

use crate::agent::{Agent, Reasoning};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    agent: Option<Agent>,
    model: Option<String>,
    reasoning: Reasoning,
}

impl Settings {
    fn load(config: Option<PathBuf>) -> Result<Self, Box<dyn Error>> {
        let use_default = config.is_none();
        let Some(path) = config.or_else(|| env::home_dir().map(|home| home.join(".human.toml")))
        else {
            return Ok(Self::default());
        };
        match fs::read_to_string(&path) {
            Ok(content) => toml::from_str(&content)
                .map_err(|error| format!("{}: {error}", path.display()).into()),
            Err(error) if use_default && error.kind() == io::ErrorKind::NotFound => {
                Ok(Self::default())
            }
            Err(error) => Err(format!("{}: {error}", path.display()).into()),
        }
    }
}

#[derive(Clone, Copy)]
enum Shell {
    Bash,
    Zsh,
    Fish,
    Posix,
}

impl Shell {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "bash" => Some(Self::Bash),
            "zsh" => Some(Self::Zsh),
            "fish" => Some(Self::Fish),
            "sh" => Some(Self::Posix),
            _ => None,
        }
    }

    fn from_environment() -> Self {
        env::var_os("SHELL")
            .as_deref()
            .and_then(|shell| Path::new(shell).file_name())
            .and_then(|shell| shell.to_str())
            .and_then(Self::parse)
            .unwrap_or(Self::Posix)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bash => "Bash",
            Self::Zsh => "Zsh",
            Self::Fish => "Fish",
            Self::Posix => "POSIX sh",
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("human: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "Usage: human [--config PATH] [bash|zsh|fish|sh] < request";
    let mut args = env::args_os().skip(1);
    let mut config = None;
    let mut shell = None;
    while let Some(argument) = args.next() {
        match argument.to_str() {
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--config") if config.is_none() => {
                config = Some(PathBuf::from(
                    args.next().ok_or("--config requires a path")?,
                ));
            }
            Some(name) if shell.is_none() => shell = Some(Shell::parse(name).ok_or(USAGE)?),
            _ => return Err(USAGE.into()),
        }
    }
    let shell = shell.unwrap_or_else(Shell::from_environment);

    let mut request = String::new();
    io::stdin().read_to_string(&mut request)?;
    if request.trim().is_empty() {
        return Ok(());
    }

    let settings = Settings::load(config)?;
    let (agent, executable) = Agent::select(settings.agent)?;
    let model = settings.model.as_deref().unwrap_or(agent.default_model());
    let prompt = format!(
        "Translate the request below into a shell command for {} on {}. \
         Return only the command as plain text. Preserve any newlines the command needs. \
         Do not call tools or execute anything. If you cannot translate it, return an empty response.\n\n{request}",
        shell.name(),
        env::consts::OS,
    );
    let response = agent.translate(&executable, model, settings.reasoning, &prompt)?;
    let command = parse_command(&response)?;
    writeln!(io::stdout().lock(), "{command}")?;
    Ok(())
}

fn parse_command(response: &str) -> Result<&str, Box<dyn Error>> {
    let trimmed = response.trim_end_matches(['\r', '\n']);
    let command = match trimmed.trim_start().strip_prefix("```") {
        Some(fenced) => fenced
            .split_once('\n')
            .and_then(|(_, body)| body.strip_suffix("\n```"))
            .ok_or("the model returned an incomplete code block")?,
        None => trimmed,
    };
    if command.trim().is_empty() {
        return Err("the model returned an empty command".into());
    }
    if command
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\t'))
    {
        return Err("the model returned a command with control characters".into());
    }
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::parse_command;

    #[test]
    fn keeps_multiline_shell_syntax() {
        let command = "cat <<'EOF'\n  hello\nEOF";
        assert_eq!(parse_command(&format!("{command}\n")).unwrap(), command);
        assert_eq!(
            parse_command(&format!("```bash\n{command}\n```\n")).unwrap(),
            command
        );
    }

    #[test]
    fn rejects_unusable_model_output() {
        for response in [" \n", "```sh\nls", "ls\x1b[0m"] {
            assert!(parse_command(response).is_err());
        }
    }
}
