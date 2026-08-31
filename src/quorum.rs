//! Parallel agent invocation for quorum-based review.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::colors;
use crate::config::Backend;
use crate::stream::{self, ProgressState};

// --- Public types ---

/// Agent subprocess configuration.
#[derive(Clone)]
pub struct AgentConfig {
    pub backend: Backend,
    pub model: Option<String>,
    pub max_turns: usize,
    pub effort: Option<String>,
    pub workdir: PathBuf,
}

/// Stats returned alongside the review text.
pub struct PassResult {
    pub text: String,
    pub turns: Option<u64>,
    pub cost: Option<f64>,
    pub elapsed_secs: u64,
}

// --- Public API ---

/// Spawn `n` independent review passes in parallel, returning results from each.
pub async fn run(n: usize, prompt: &str, cfg: &AgentConfig) -> Result<Vec<PassResult>> {
    if n == 0 {
        bail!("review quorum must be at least 1");
    }

    let mut handles = Vec::with_capacity(n);
    for i in 0..n {
        let prompt = prompt.to_string();
        let backend = cfg.backend;
        let model = cfg.model.clone();
        let max_turns = cfg.max_turns;
        let effort = cfg.effort.clone();
        let workdir = cfg.workdir.clone();
        let prefix = if n > 1 {
            Some(format!("{}", i + 1))
        } else {
            None
        };
        handles.push(tokio::spawn(async move {
            let result = invoke_with_retry(
                backend,
                &prompt,
                model.as_deref(),
                max_turns,
                effort.as_deref(),
                &workdir,
                prefix,
            )
            .await;
            (i, result)
        }));
    }

    if n == 1 {
        let (_, result) = handles
            .into_iter()
            .next()
            .unwrap()
            .await
            .map_err(|e| anyhow::anyhow!("pass panicked: {e}"))?;
        return Ok(vec![result?]);
    }

    collect_quorum_results(handles, n).await
}

/// Run one curator, verifier-resolution, repair, brief, or ledger call.
pub async fn run_single(prompt: &str, cfg: &AgentConfig) -> Result<String> {
    let result = invoke_with_retry(
        cfg.backend,
        prompt,
        cfg.model.as_deref(),
        cfg.max_turns,
        cfg.effort.as_deref(),
        &cfg.workdir,
        None,
    )
    .await?;
    Ok(result.text)
}

// --- Quorum collection ---

async fn collect_quorum_results(
    handles: Vec<tokio::task::JoinHandle<(usize, Result<PassResult>)>>,
    n: usize,
) -> Result<Vec<PassResult>> {
    let mut results: Vec<Option<PassResult>> = (0..n).map(|_| None).collect();
    let mut errors: Vec<String> = Vec::new();

    for handle in handles {
        let join_result = handle.await;
        match join_result {
            Ok((i, Ok(pass))) => {
                results[i] = Some(pass);
            }
            Ok((i, Err(e))) => {
                eprintln!(
                    "  {} pass {}: {}",
                    colors::err("✗"),
                    i + 1,
                    colors::dim(&format!("{e:#}"))
                );
                errors.push(format!("pass {}: {e:#}", i + 1));
            }
            Err(e) => {
                eprintln!("  {} pass panicked: {e}", colors::err("✗"));
                errors.push(format!("panicked: {e}"));
            }
        }
    }

    let successful: Vec<PassResult> = results.into_iter().flatten().collect();
    if successful.len() != n {
        bail!(
            "only {} of {n} required passes succeeded:\n{}",
            successful.len(),
            errors.join("\n")
        );
    }
    Ok(successful)
}

// --- Agent invocation ---

async fn invoke_with_retry(
    backend: Backend,
    prompt: &str,
    model: Option<&str>,
    max_turns: usize,
    effort: Option<&str>,
    workdir: &Path,
    prefix: Option<String>,
) -> Result<PassResult> {
    let first = invoke(
        backend,
        prompt,
        model,
        max_turns,
        effort,
        workdir,
        prefix.clone(),
    )
    .await;
    match first {
        Ok(result) => Ok(result),
        Err(first_error) => {
            eprintln!(
                "  {} agent call failed; retrying once: {}",
                colors::warn("!"),
                colors::dim(&format!("{first_error:#}"))
            );
            invoke(backend, prompt, model, max_turns, effort, workdir, prefix)
                .await
                .with_context(|| format!("retry failed after: {first_error:#}"))
        }
    }
}

async fn invoke(
    backend: Backend,
    prompt: &str,
    model: Option<&str>,
    max_turns: usize,
    effort: Option<&str>,
    workdir: &Path,
    prefix: Option<String>,
) -> Result<PassResult> {
    match backend {
        Backend::Claude => invoke_claude(prompt, model, max_turns, effort, workdir, prefix).await,
        Backend::Codex => invoke_codex(prompt, model, workdir).await,
    }
}

/// Invoke claude using stream-json for real-time event streaming.
async fn invoke_claude(
    prompt: &str,
    model: Option<&str>,
    max_turns: usize,
    effort: Option<&str>,
    workdir: &Path,
    prefix: Option<String>,
) -> Result<PassResult> {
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
        "plan",
        "--max-turns",
        &max_turns.to_string(),
        "--no-session-persistence",
    ]);
    if let Some(m) = model {
        cmd.args(["--model", m]);
    }
    if let Some(effort) = effort {
        cmd.args(["--effort", effort]);
    }
    cmd.current_dir(workdir);
    cmd.stdin(Stdio::piped());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::null());

    let quorum_mode = prefix.is_some();
    let start = Instant::now();
    let mut child = cmd.spawn().context("failed to spawn claude")?;

    send_prompt(&mut child, prompt).await;
    let (result_text, last_error, turns, cost) = read_events(&mut child, prefix, quorum_mode).await;

    let elapsed_secs = start.elapsed().as_secs();
    let status = child.wait().await?;
    if !status.success() {
        bail!(
            "{}",
            if !last_error.is_empty() {
                last_error
            } else {
                "unknown error".to_string()
            }
        );
    }

    if !quorum_mode {
        let tmp = PassResult {
            text: String::new(),
            turns,
            cost,
            elapsed_secs,
        };
        eprintln!("  {} {}", colors::ok("✓"), format_pass_stats(&tmp));
    }

    Ok(PassResult {
        text: result_text,
        turns,
        cost,
        elapsed_secs,
    })
}

async fn invoke_codex(prompt: &str, model: Option<&str>, workdir: &Path) -> Result<PassResult> {
    let mut cmd = Command::new("codex");
    cmd.args(["exec", "--sandbox", "read-only", "--ephemeral"]);
    if let Some(m) = model {
        cmd.args(["-m", m]);
    }
    cmd.current_dir(workdir);
    cmd.stdin(Stdio::piped());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::inherit());

    let start = Instant::now();
    let mut child = cmd.spawn().context("failed to spawn codex")?;

    let mut stdin = child.stdin.take().expect("stdin was piped");
    let prompt = prompt.to_string();
    tokio::spawn(async move {
        let _ = stdin.write_all(prompt.as_bytes()).await;
        let _ = stdin.shutdown().await;
    });

    let output = child.wait_with_output().await?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stdout).trim());
    }
    Ok(PassResult {
        text: String::from_utf8_lossy(&output.stdout).to_string(),
        turns: None,
        cost: None,
        elapsed_secs: start.elapsed().as_secs(),
    })
}

// --- Helpers ---

/// Send prompt as a stream-json user message envelope.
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

/// Read stream-json events, display progress, and collect results.
async fn read_events(
    child: &mut tokio::process::Child,
    prefix: Option<String>,
    quorum_mode: bool,
) -> (String, String, Option<u64>, Option<f64>) {
    let stdout = child.stdout.take().expect("stdout was piped");
    let mut lines = BufReader::new(stdout).lines();
    let mut result_text = String::new();
    let mut last_error = String::new();
    let mut turns: Option<u64> = None;
    let mut cost: Option<f64> = None;
    let mut progress = ProgressState::new(prefix, quorum_mode);

    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(event) = serde_json::from_str::<Value>(&line) {
            progress.handle_event(&event);
            stream::collect_result_meta(&event, &mut turns, &mut cost);
            stream::collect_text(&event, &mut result_text);
            if let Some(err) = stream::extract_error(&event) {
                last_error = err;
            }
        }
    }

    progress.flush();
    (result_text, last_error, turns, cost)
}

fn format_pass_stats(r: &PassResult) -> String {
    let mut parts = Vec::new();
    if let Some(t) = r.turns {
        parts.push(format!("{t} turn{}", if t == 1 { "" } else { "s" }));
    }
    if let Some(c) = r.cost {
        parts.push(format!("${c:.3}"));
    }
    parts.push(format!("{}s", r.elapsed_secs));
    colors::dim(&parts.join(" · "))
}
