//! Structured response parsing, artifacts, and repair calls.

use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::colors;
use crate::consolidate;
use crate::context::GitContext;
use crate::contracts;
use crate::failure;
use crate::prompt;
use crate::quorum::{self, AgentConfig, PassResult};

const MAX_REPAIR_ATTEMPTS: usize = 2;

/// Parse every captured output, then ask fresh agents to repair malformed JSON.
pub async fn parse_with_repair<T, F>(
    kind: &str,
    pass: &PassResult,
    ctx: &GitContext,
    agent: &AgentConfig,
    parse: F,
    label: &str,
) -> Result<T>
where
    F: Fn(&str) -> Result<T>,
{
    let first_error = match parse_candidates(pass, &parse) {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };
    let mut raw = pass.diagnostic_text();
    let (artifact, mut artifact_error) = save_initial(label, kind, &raw);
    let mut last_error = format!("{first_error:#}");

    for attempt in 1..=MAX_REPAIR_ATTEMPTS {
        print_repair(label, kind, attempt, artifact.as_deref());
        let repair_prompt =
            prompt::build_repair(kind, &raw, &last_error, consolidate::schema_for(kind));
        let native_schema = contracts::schema_for(kind);
        let repaired = quorum::run_single_structured(&repair_prompt, agent, &native_schema).await;
        ctx.ensure_unchanged()?;
        match repaired {
            Ok(repaired) => {
                raw = repaired.diagnostic_text();
                record_attempt(artifact.as_deref(), attempt, &raw, &mut artifact_error);
                match parse_candidates(&repaired, &parse) {
                    Ok(value) => return Ok(value),
                    Err(error) => last_error = format!("{error:#}"),
                }
            }
            Err(error) => {
                last_error = format!("repair agent failed: {error:#}");
                record_attempt(
                    artifact.as_deref(),
                    attempt,
                    &last_error,
                    &mut artifact_error,
                );
            }
        }
    }

    let artifact_note = artifact
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| format!("not saved: {}", artifact_error.unwrap_or_default()));
    bail!(
        "{label} returned invalid {kind} JSON and {MAX_REPAIR_ATTEMPTS} repair attempts failed; original error: {first_error:#}; last repair error: {last_error}; malformed responses: {artifact_note}"
    )
}

fn parse_candidates<T, F>(pass: &PassResult, parse: &F) -> Result<T>
where
    F: Fn(&str) -> Result<T>,
{
    let mut first_error = None;
    for candidate in pass.candidates() {
        match parse(candidate) {
            Ok(value) => return Ok(value),
            Err(error) if first_error.is_none() => first_error = Some(error),
            Err(_) => {}
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => parse(""),
    }
}

fn save_initial(label: &str, kind: &str, raw: &str) -> (Option<PathBuf>, Option<String>) {
    match failure::persist(label, kind, raw) {
        Ok(path) => (Some(path), None),
        Err(error) => (None, Some(format!("{error:#}"))),
    }
}

fn print_repair(label: &str, kind: &str, attempt: usize, artifact: Option<&std::path::Path>) {
    let saved = artifact
        .map(|path| format!("; saved response to {}", path.display()))
        .unwrap_or_default();
    eprintln!(
        "  {} {label} returned malformed {kind} JSON{saved}; repair attempt {attempt}/{MAX_REPAIR_ATTEMPTS}...",
        colors::warn("!")
    );
}

fn record_attempt(
    artifact: Option<&std::path::Path>,
    attempt: usize,
    content: &str,
    artifact_error: &mut Option<String>,
) {
    let Some(path) = artifact else {
        return;
    };
    if let Err(error) = failure::append(path, &format!("repair attempt {attempt}"), content) {
        *artifact_error = Some(format!("{error:#}"));
    }
}

#[cfg(test)]
#[path = "../tests/unit/recovery_tests.rs"]
mod tests;
