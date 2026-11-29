use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Claude,
    Codex,
    Agy,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reasoning {
    #[default]
    Low,
    Medium,
    High,
}

impl Reasoning {
    fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

impl Agent {
    pub fn select(configured: Option<Self>) -> Result<(Self, PathBuf), Box<dyn Error>> {
        let path = env::var_os("PATH").unwrap_or_default();
        let cwd = env::current_dir()?;
        let find = |agent: Self| {
            env::split_paths(&path)
                .map(|directory| cwd.join(directory).join(agent.executable()))
                .find(|candidate| {
                    fs::metadata(candidate).is_ok_and(|metadata| {
                        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
                    })
                })
                .map(|executable| (agent, executable))
        };
        if let Some(agent) = configured {
            return find(agent)
                .ok_or_else(|| format!("{} was not found on PATH", agent.executable()).into());
        }
        [Self::Claude, Self::Codex, Self::Agy]
            .into_iter()
            .find_map(find)
            .ok_or_else(|| "no supported agent found on PATH (claude, codex, agy)".into())
    }

    fn executable(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Agy => "agy",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Claude => "sonnet",
            Self::Codex => "gpt-6.1-terra",
            Self::Agy => "gemini-4-neon",
        }
    }

    pub fn translate(
        self,
        executable: &Path,
        model: &str,
        reasoning: Reasoning,
        prompt: &str,
    ) -> Result<String, Box<dyn Error>> {
        let workspace = tempfile::Builder::new().prefix("human-").tempdir()?;
        let mut command = Command::new(executable);
        command.current_dir(workspace.path());
        let input = self.prepare(&mut command, workspace.path(), model, reasoning, prompt)?;
        let result = run_agent(command, &input)
            .map_err(|error| format!("could not run {}: {error}", self.executable()))?;
        if !result.status.success() {
            let diagnostic = String::from_utf8_lossy(&result.stderr);
            let diagnostic = diagnostic.trim();
            if !diagnostic.is_empty() {
                return Err(format!("{}: {diagnostic}", self.executable()).into());
            }
            if let Err(error) = self.response(&result.stdout) {
                if !result.stdout.is_empty() {
                    return Err(format!("{}: {error}", self.executable()).into());
                }
            }
            return Err(format!("{} failed ({})", self.executable(), result.status).into());
        }

        self.response(&result.stdout)
            .map_err(|error| format!("{}: {error}", self.executable()).into())
    }

    fn prepare(
        self,
        command: &mut Command,
        workspace: &Path,
        model: &str,
        reasoning: Reasoning,
        prompt: &str,
    ) -> io::Result<String> {
        let effort = reasoning.name();
        match self {
            Self::Claude => {
                command.args([
                    "--print",
                    "--output-format",
                    "json",
                    "--model",
                    model,
                    "--effort",
                    effort,
                    "--tools",
                    "",
                    "--safe-mode",
                    "--strict-mcp-config",
                    "--disable-slash-commands",
                    "--no-session-persistence",
                ]);
            }
            Self::Codex => {
                command.args([
                    "--ask-for-approval",
                    "never",
                    "exec",
                    "--model",
                    model,
                    "--sandbox",
                    "read-only",
                    "--ignore-user-config",
                    "--skip-git-repo-check",
                    "--ephemeral",
                    "--json",
                    "--disable",
                    "shell_tool",
                    "--disable",
                    "view_image",
                    "--disable",
                    "multi_agent",
                    "--disable",
                    "apps",
                    "--disable",
                    "plugins",
                    "--disable",
                    "hooks",
                    "-c",
                    "web_search=\"disabled\"",
                    "-c",
                    "cli_auth_credentials_store=\"auto\"",
                    "-c",
                    &format!("model_reasoning_effort=\"{effort}\""),
                    "-",
                ]);
            }
            Self::Agy => {
                write_agy_agent(workspace)?;
                command.args([
                    "--agent",
                    "human-translator",
                    "--model",
                    model,
                    "--effort",
                    effort,
                    "--disable-slash-commands",
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                ]);
                let message =
                    serde_json::json!({ "event": "user", "message": { "content": prompt } });
                return Ok(format!("{message}\n"));
            }
        }
        Ok(prompt.to_owned())
    }

    fn response(self, stdout: &[u8]) -> Result<String, Box<dyn Error>> {
        match self {
            Self::Claude => {
                let response: ClaudeResponse = serde_json::from_slice(stdout)?;
                if response.is_error {
                    return Err(response.result.into());
                }
                Ok(response.result)
            }
            Self::Codex => {
                let mut message = None;
                for line in str::from_utf8(stdout)?.lines() {
                    if let CodexEvent::ItemCompleted {
                        item: CodexItem::AgentMessage { text },
                    } = serde_json::from_str::<CodexEvent>(line)?
                    {
                        message = Some(text);
                    }
                }
                message.ok_or_else(|| "no final response".into())
            }
            Self::Agy => {
                for line in str::from_utf8(stdout)?.lines() {
                    if let AgyEvent::Result { result } = serde_json::from_str::<AgyEvent>(line)? {
                        return result.into_response();
                    }
                }
                Err("no final response".into())
            }
        }
    }
}

fn run_agent(mut command: Command, input: &str) -> io::Result<std::process::Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("agent stdin is piped");
    thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input.as_bytes()));
        let output = child.wait_with_output()?;
        let written = writer.join().expect("agent input writer did not panic");
        if output.status.success() {
            written?;
        }
        Ok(output)
    })
}

fn write_agy_agent(workspace: &Path) -> io::Result<()> {
    let agents = workspace.join(".agents/agents");
    fs::create_dir_all(&agents)?;
    fs::write(
        agents.join("human-translator.md"),
        "---\nname: human-translator\ndescription: Translate human language into shell commands.\n\
         tools: []\nmainAgent: true\nsubagent: false\ncommandExecutionPolicy: off\n---\n\
         Translate each request into shell syntax without calling tools or executing commands.\n",
    )
}

#[derive(Deserialize)]
struct ClaudeResponse {
    is_error: bool,
    result: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum CodexEvent {
    #[serde(rename = "item.completed")]
    ItemCompleted { item: CodexItem },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum CodexItem {
    AgentMessage {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum AgyEvent {
    Result {
        result: AgyResult,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct AgyResult {
    status: String,
    response: String,
    error: Option<String>,
}

impl AgyResult {
    fn into_response(self) -> Result<String, Box<dyn Error>> {
        if self.status == "SUCCESS" {
            return Ok(self.response);
        }
        Err(self.error.unwrap_or(self.status).into())
    }
}
