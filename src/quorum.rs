//! Parallel agent calls for quorum-based review.

use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::agent;
use crate::colors;
use crate::config::Backend;

/// Settings for one agent subprocess.
#[derive(Clone)]
pub struct AgentConfig {
    pub backend: Backend,
    pub model: Option<String>,
    pub max_turns: usize,
    pub effort: Option<String>,
    pub workdir: PathBuf,
}

/// Agent output and subprocess statistics from one pass.
#[derive(Clone, Debug)]
pub struct PassResult {
    pub text: String,
    pub turns: Option<u64>,
    pub cost: Option<f64>,
    pub elapsed_secs: u64,
    pub pass_number: usize,
    assistant_outputs: Vec<String>,
}

impl PassResult {
    pub(crate) fn new(
        assistant_outputs: Vec<String>,
        turns: Option<u64>,
        cost: Option<f64>,
        elapsed_secs: u64,
    ) -> Self {
        let text = assistant_outputs.first().cloned().unwrap_or_default();
        Self {
            text,
            turns,
            cost,
            elapsed_secs,
            pass_number: 1,
            assistant_outputs,
        }
    }

    /// Return every captured assistant output in parse order.
    pub fn candidates(&self) -> impl Iterator<Item = &str> {
        self.assistant_outputs.iter().map(String::as_str)
    }

    /// Format every captured output for a failure artifact or repair call.
    pub fn diagnostic_text(&self) -> String {
        if self.assistant_outputs.is_empty() {
            return "<no assistant output was captured>".to_string();
        }
        self.assistant_outputs
            .iter()
            .enumerate()
            .map(|(index, output)| format!("--- assistant output {} ---\n{output}", index + 1))
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// Spawn `n` passes and require each agent to satisfy a JSON schema.
pub async fn run_structured(
    n: usize,
    prompt: &str,
    cfg: &AgentConfig,
    schema: &str,
) -> Result<Vec<PassResult>> {
    run_inner(n, prompt, cfg, Some(schema)).await
}

async fn run_inner(
    n: usize,
    prompt: &str,
    cfg: &AgentConfig,
    schema: Option<&str>,
) -> Result<Vec<PassResult>> {
    if n == 0 {
        bail!("review quorum must be at least 1");
    }

    let mut handles = Vec::with_capacity(n);
    for index in 0..n {
        let prompt = prompt.to_string();
        let cfg = cfg.clone();
        let schema = schema.map(str::to_string);
        let prefix = (n > 1).then(|| (index + 1).to_string());
        handles.push(tokio::spawn(async move {
            let mut result =
                agent::invoke_with_retry(&prompt, &cfg, prefix, schema.as_deref()).await;
            if let Ok(pass) = &mut result {
                pass.pass_number = index + 1;
            }
            (index, result)
        }));
    }

    collect_results(handles, n).await
}

/// Run one unstructured brief or ledger call and return its final text.
pub async fn run_single(prompt: &str, cfg: &AgentConfig) -> Result<String> {
    let result = agent::invoke_with_retry(prompt, cfg, None, None).await?;
    Ok(result.text)
}

/// Run one structured curator, validator, resolver, or repair call.
pub async fn run_single_structured(
    prompt: &str,
    cfg: &AgentConfig,
    schema: &str,
) -> Result<PassResult> {
    agent::invoke_with_retry(prompt, cfg, None, Some(schema)).await
}

async fn collect_results(
    handles: Vec<tokio::task::JoinHandle<(usize, Result<PassResult>)>>,
    n: usize,
) -> Result<Vec<PassResult>> {
    let mut results: Vec<Option<PassResult>> = (0..n).map(|_| None).collect();
    let mut errors = Vec::new();
    for handle in handles {
        match handle.await {
            Ok((index, Ok(pass))) => results[index] = Some(pass),
            Ok((index, Err(error))) => {
                eprintln!(
                    "  {} pass [{}]: {}",
                    colors::err("✗"),
                    index + 1,
                    colors::dim(&format!("{error:#}"))
                );
                errors.push(format!("pass [{}]: {error:#}", index + 1));
            }
            Err(error) => {
                eprintln!("  {} pass panicked: {error}", colors::err("✗"));
                errors.push(format!("panicked: {error}"));
            }
        }
    }

    let successful = results.into_iter().flatten().collect::<Vec<_>>();
    if successful.len() != n {
        bail!(
            "only {} of {n} required passes succeeded:\n{}",
            successful.len(),
            errors.join("\n")
        );
    }
    Ok(successful)
}

#[cfg(test)]
#[path = "../tests/unit/quorum_tests.rs"]
mod tests;
