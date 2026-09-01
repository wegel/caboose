//! Claude and Codex subprocess calls.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::agent_trace::AssistantTrace;
use crate::colors;
use crate::config::Backend;
use crate::quorum::{AgentConfig, PassResult};
use crate::stream::{self, ProgressState};

pub(crate) async fn invoke_with_retry(
    prompt: &str,
    cfg: &AgentConfig,
    prefix: Option<String>,
    schema: Option<&str>,
) -> Result<PassResult> {
    let first = invoke(prompt, cfg, prefix.clone(), schema).await;
    match first {
        Ok(result) => Ok(result),
        Err(first_error) => {
            eprintln!(
                "  {} agent call failed; retrying once: {}",
                colors::warn("!"),
                colors::dim(&format!("{first_error:#}"))
            );
            invoke(prompt, cfg, prefix, schema)
                .await
                .with_context(|| format!("retry failed after: {first_error:#}"))
        }
    }
}

async fn invoke(
    prompt: &str,
    cfg: &AgentConfig,
    prefix: Option<String>,
    schema: Option<&str>,
) -> Result<PassResult> {
    match cfg.backend {
        Backend::Claude => invoke_claude(prompt, cfg, prefix, schema).await,
        Backend::Codex => invoke_codex(prompt, cfg.model.as_deref(), &cfg.workdir, schema).await,
    }
}

async fn invoke_claude(
    prompt: &str,
    cfg: &AgentConfig,
    prefix: Option<String>,
    schema: Option<&str>,
) -> Result<PassResult> {
    let mut cmd = claude_command(cfg, schema);
    let quorum_mode = prefix.is_some();
    let start = Instant::now();
    let mut child = cmd.spawn().context("failed to spawn claude")?;

    send_prompt(&mut child, prompt).await;
    let (outputs, last_error, turns, cost) = read_events(&mut child, prefix, quorum_mode).await;
    let elapsed_secs = start.elapsed().as_secs();
    let status = child.wait().await?;
    if !status.success() {
        bail!(
            "{}",
            if last_error.is_empty() {
                "unknown Claude error"
            } else {
                &last_error
            }
        );
    }

    let result = PassResult::new(outputs, turns, cost, elapsed_secs);
    if !quorum_mode {
        eprintln!("  {} {}", colors::ok("✓"), format_pass_stats(&result));
    }
    Ok(result)
}

fn claude_command(cfg: &AgentConfig, schema: Option<&str>) -> Command {
    let mut cmd = Command::new("claude");
    cmd.args([
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-mode",
        "dontAsk",
        "--tools",
        "Read,Grep,Glob,Bash",
        "--allowedTools",
        "Read,Grep,Glob,Bash",
        "--disallowedTools",
        "Write,Edit,NotebookEdit,Agent,Task,EnterPlanMode,ExitPlanMode",
        "--max-turns",
        &cfg.max_turns.to_string(),
        "--no-session-persistence",
    ]);
    if let Some(model) = &cfg.model {
        cmd.args(["--model", model]);
    }
    if let Some(effort) = &cfg.effort {
        cmd.args(["--effort", effort]);
    }
    if let Some(schema) = schema {
        cmd.args(["--json-schema", schema]);
    }
    cmd.current_dir(&cfg.workdir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    cmd
}

async fn invoke_codex(
    prompt: &str,
    model: Option<&str>,
    workdir: &Path,
    schema: Option<&str>,
) -> Result<PassResult> {
    let schema_file = schema.map(write_schema_file).transpose()?;
    let mut cmd = Command::new("codex");
    cmd.args(["exec", "--sandbox", "read-only", "--ephemeral"]);
    if let Some(model) = model {
        cmd.args(["-m", model]);
    }
    if let Some(file) = &schema_file {
        cmd.arg("--output-schema").arg(file.path());
    }
    cmd.current_dir(workdir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());

    let start = Instant::now();
    let mut child = cmd.spawn().context("failed to spawn codex")?;
    send_plain_prompt(&mut child, prompt).await;
    let output = child.wait_with_output().await?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stdout).trim());
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    Ok(PassResult::new(
        (!text.trim().is_empty())
            .then_some(text)
            .into_iter()
            .collect(),
        None,
        None,
        start.elapsed().as_secs(),
    ))
}

fn write_schema_file(schema: &str) -> Result<tempfile::NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix("caboose-schema-")
        .suffix(".json")
        .tempfile()
        .context("creating temporary output schema")?;
    file.write_all(schema.as_bytes())
        .context("writing temporary output schema")?;
    Ok(file)
}

async fn send_prompt(child: &mut tokio::process::Child, prompt: &str) {
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let envelope = serde_json::json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": [{"type": "text", "text": prompt}]
        }
    })
    .to_string();
    tokio::spawn(async move {
        let _ = stdin.write_all(envelope.as_bytes()).await;
        let _ = stdin.write_all(b"\n").await;
        let _ = stdin.shutdown().await;
    });
}

async fn send_plain_prompt(child: &mut tokio::process::Child, prompt: &str) {
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let prompt = prompt.to_string();
    tokio::spawn(async move {
        let _ = stdin.write_all(prompt.as_bytes()).await;
        let _ = stdin.shutdown().await;
    });
}

async fn read_events(
    child: &mut tokio::process::Child,
    prefix: Option<String>,
    quorum_mode: bool,
) -> (Vec<String>, String, Option<u64>, Option<f64>) {
    let stdout = child.stdout.take().expect("stdout was piped");
    let mut lines = BufReader::new(stdout).lines();
    let mut trace = AssistantTrace::default();
    let mut last_error = String::new();
    let mut turns = None;
    let mut cost = None;
    let mut progress = ProgressState::new(prefix, quorum_mode);

    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(event) = serde_json::from_str::<Value>(&line) {
            progress.handle_event(&event);
            trace.handle_event(&event);
            stream::collect_result_meta(&event, &mut turns, &mut cost);
            if let Some(error) = stream::extract_error(&event) {
                last_error = error;
            }
        }
    }
    progress.flush();
    trace.flush();
    (trace.candidates(), last_error, turns, cost)
}

fn format_pass_stats(result: &PassResult) -> String {
    let mut parts = Vec::new();
    if let Some(turns) = result.turns {
        parts.push(format!("{turns} turn{}", if turns == 1 { "" } else { "s" }));
    }
    if let Some(cost) = result.cost {
        parts.push(format!("${cost:.3}"));
    }
    parts.push(format!("{}s", result.elapsed_secs));
    colors::dim(&parts.join(" · "))
}

#[cfg(test)]
#[path = "../tests/unit/agent_tests.rs"]
mod tests;
