use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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
            Self::Codex => "terra",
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
        let effort = reasoning.name();
        match self {
            Self::Claude => translate_with_claude(executable, model, effort, prompt),
            Self::Codex => translate_with_codex(executable, model, effort, prompt),
            Self::Agy => translate_with_agy(executable, model, effort, prompt),
        }
    }
}

#[derive(Deserialize)]
struct ClaudeResponse {
    is_error: bool,
    result: String,
}

fn translate_with_claude(
    executable: &Path,
    model: &str,
    effort: &str,
    prompt: &str,
) -> Result<String, Box<dyn Error>> {
    let args = [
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
    ];
    let output = run_agent(executable, &args, prompt)
        .map_err(|error| format!("could not run claude: {error}"))?;
    if !output.status.success() {
        if let Some(stderr) = trimmed_stderr(&output) {
            return Err(format!("claude: {stderr}").into());
        }
        if let Ok(response) = serde_json::from_slice::<ClaudeResponse>(&output.stdout) {
            if response.is_error {
                return Err(format!("claude: {}", response.result).into());
            }
        }
        return Err(format!("claude failed ({})", output.status).into());
    }

    let response: ClaudeResponse =
        serde_json::from_slice(&output.stdout).map_err(|error| format!("claude: {error}"))?;
    if response.is_error {
        return Err(format!("claude: {}", response.result).into());
    }
    Ok(response.result)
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

fn translate_with_codex(
    executable: &Path,
    model: &str,
    effort: &str,
    prompt: &str,
) -> Result<String, Box<dyn Error>> {
    let reasoning_config = format!("model_reasoning_effort=\"{effort}\"");
    let args = [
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
        &reasoning_config,
        "-",
    ];
    let output = run_agent(executable, &args, prompt)
        .map_err(|error| format!("could not run codex: {error}"))?;
    if !output.status.success() {
        return Err(failure_message("codex", &output));
    }

    let stdout = str::from_utf8(&output.stdout).map_err(|error| format!("codex: {error}"))?;
    let mut message = None;
    for line in stdout.lines() {
        let event: CodexEvent =
            serde_json::from_str(line).map_err(|error| format!("codex: {error}"))?;
        if let CodexEvent::ItemCompleted {
            item: CodexItem::AgentMessage { text },
        } = event
        {
            message = Some(text);
        }
    }
    message.ok_or_else(|| "codex: no final response".into())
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

fn translate_with_agy(
    executable: &Path,
    model: &str,
    effort: &str,
    prompt: &str,
) -> Result<String, Box<dyn Error>> {
    let args = [
        "--settings",
        r#"{"permissions":{"deny":[
            "read_file(*)", "write_file(*)", "command(*)", "unsandboxed(*)",
            "read_url(*)", "execute_url(*)", "download_url(*)", "mcp(*)"
        ]}}"#,
        "--model",
        model,
        "--effort",
        effort,
        "--disable-slash-commands",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ];
    let message = serde_json::json!({ "event": "user", "message": { "content": prompt } });
    let input = format!("{message}\n");
    let output = run_agent(executable, &args, &input)
        .map_err(|error| format!("could not run agy: {error}"))?;
    if !output.status.success() {
        if let Some(stderr) = trimmed_stderr(&output) {
            return Err(format!("agy: {stderr}").into());
        }
        if let Ok(result) = parse_agy_result(&output.stdout) {
            if let Err(error) = result.into_response() {
                return Err(format!("agy: {error}").into());
            }
        }
        return Err(format!("agy failed ({})", output.status).into());
    }

    parse_agy_result(&output.stdout)
        .and_then(AgyResult::into_response)
        .map_err(|error| format!("agy: {error}").into())
}

fn parse_agy_result(stdout: &[u8]) -> Result<AgyResult, Box<dyn Error>> {
    for line in str::from_utf8(stdout)?.lines() {
        if let AgyEvent::Result { result } = serde_json::from_str::<AgyEvent>(line)? {
            return Ok(result);
        }
    }
    Err("no final response".into())
}

fn run_agent(executable: &Path, args: &[&str], input: &str) -> io::Result<Output> {
    let mut command = Command::new(executable);
    // Avoid loading the caller's project settings.
    command.current_dir("/");
    command.args(args);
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

fn trimmed_stderr(output: &Output) -> Option<String> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    (!stderr.is_empty()).then(|| stderr.to_owned())
}

fn failure_message(name: &str, output: &Output) -> Box<dyn Error> {
    match trimmed_stderr(output) {
        Some(stderr) => format!("{name}: {stderr}").into(),
        None => format!("{name} failed ({})", output.status).into(),
    }
}
