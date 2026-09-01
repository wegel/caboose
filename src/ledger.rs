//! Markdown review ledger reading and atomic round appends.

use std::fmt::Write as FmtWrite;
use std::fs;
use std::io::Write as IoWrite;
use std::path::Path;

use anyhow::{Context, Result};

use crate::consolidate::{Evidence, ReviewAudit, ReviewFinding};

/// Repository facts saved with one review round.
pub struct RoundMetadata<'a> {
    pub branch: &'a str,
    pub base: &'a str,
    pub merge_base: &'a str,
    pub head: &'a str,
    pub command: &'a str,
}

/// Read a ledger when the user configured one.
pub fn read_optional(path: Option<&Path>) -> Result<String> {
    let Some(path) = path else {
        return Ok("No review ledger was provided.".to_string());
    };
    if !path.exists() {
        return Ok("No review ledger exists yet.".to_string());
    }
    fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// Preserve the existing ledger and append one round built from typed audit data.
pub fn append_round(
    path: &Path,
    existing: &str,
    audit: &ReviewAudit,
    metadata: &RoundMetadata<'_>,
) -> Result<()> {
    let updated = render_ledger(existing, audit, metadata)?;
    atomic_write(path, updated.as_bytes())
}

fn render_ledger(
    existing: &str,
    audit: &ReviewAudit,
    metadata: &RoundMetadata<'_>,
) -> Result<String> {
    let mut output = if has_existing_content(existing) {
        existing.to_string()
    } else {
        render_header(metadata)
    };
    if !output.ends_with('\n') {
        output.push('\n');
    }
    let round = next_round_number(&output);
    writeln!(output, "\n## Round {round}")?;
    writeln!(output, "\nHead: {}", metadata.head)?;
    writeln!(output, "Command: `{}`", one_line(metadata.command))?;
    render_accepted(&mut output, audit, round)?;
    render_rejected(&mut output, audit, round)?;
    render_validations(&mut output, audit)?;
    render_full_audit(&mut output, audit)?;
    Ok(output)
}

fn render_header(metadata: &RoundMetadata<'_>) -> String {
    format!(
        "# Caboose Review Ledger\n\nBranch: {}\nBase: {}\nExact merge base: {}\n",
        metadata.branch, metadata.base, metadata.merge_base
    )
}

fn render_accepted(output: &mut String, audit: &ReviewAudit, round: usize) -> Result<()> {
    writeln!(output, "\n### Confirmed findings")?;
    if audit.triage.accepted.is_empty() {
        writeln!(output, "\nNo confirmed issues.")?;
        return Ok(());
    }
    for (index, finding) in audit.triage.accepted.iter().enumerate() {
        writeln!(output, "\n#### Finding {round}.{}", index + 1)?;
        writeln!(output, "\nStatus:")?;
        writeln!(output, "Reason:")?;
        writeln!(output, "Fix commit:")?;
        render_finding(output, finding)?;
    }
    Ok(())
}

fn render_rejected(output: &mut String, audit: &ReviewAudit, round: usize) -> Result<()> {
    writeln!(output, "\n### Rejected findings")?;
    if audit.triage.rejected.is_empty() {
        writeln!(output, "\nNone.")?;
        return Ok(());
    }
    for (index, rejected) in audit.triage.rejected.iter().enumerate() {
        writeln!(output, "\n#### Rejected {round}.{}", index + 1)?;
        writeln!(output, "\nRejection reason: {}", one_line(&rejected.reason))?;
        render_finding(output, &rejected.finding)?;
    }
    Ok(())
}

fn render_finding(output: &mut String, finding: &ReviewFinding) -> Result<()> {
    writeln!(output, "\nSeverity: {}", finding.severity)?;
    writeln!(output, "File: {}", finding.file)?;
    writeln!(
        output,
        "Line: {}",
        finding
            .line
            .map(|line| line.to_string())
            .unwrap_or_default()
    )?;
    writeln!(output, "Claim: {}", one_line(&finding.claim))?;
    writeln!(output, "Impact: {}", one_line(&finding.impact))?;
    writeln!(
        output,
        "Suggested fix: {}",
        one_line(&finding.suggested_fix)
    )?;
    writeln!(output, "Confidence: {}", finding.confidence)?;
    writeln!(output, "Evidence:")?;
    render_evidence(output, &finding.evidence)
}

fn render_evidence(output: &mut String, evidence: &[Evidence]) -> Result<()> {
    for item in evidence {
        let location = match item.line {
            Some(line) => format!("{}:{line}", item.file),
            None => item.file.clone(),
        };
        writeln!(output, "- `{location}`: {}", one_line(&item.detail))?;
    }
    Ok(())
}

fn render_validations(output: &mut String, audit: &ReviewAudit) -> Result<()> {
    writeln!(output, "\n### Targeted validator verdicts")?;
    if audit.validation_rounds.is_empty() {
        writeln!(output, "\nNo targeted validators ran.")?;
        return Ok(());
    }
    for (round_index, round) in audit.validation_rounds.iter().enumerate() {
        writeln!(output, "\n#### Validation round {}", round_index + 1)?;
        for (report_index, report) in round.reports.iter().enumerate() {
            for verdict in &report.verdicts {
                writeln!(
                    output,
                    "- Validator {} on `{}`: {:?} ({}). {}",
                    report_index + 1,
                    verdict.id,
                    verdict.verdict,
                    verdict.severity,
                    one_line(&verdict.reason)
                )?;
            }
        }
    }
    Ok(())
}

fn render_full_audit(output: &mut String, audit: &ReviewAudit) -> Result<()> {
    let json = serde_json::to_string_pretty(audit)?;
    writeln!(output, "\n### Full structured audit")?;
    writeln!(output, "\n<details>")?;
    writeln!(output, "<summary>JSON</summary>\n")?;
    for line in json.lines() {
        writeln!(output, "    {line}")?;
    }
    writeln!(output, "\n</details>")?;
    Ok(())
}

fn atomic_write(path: &Path, content: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    let prior_permissions = fs::metadata(path)
        .ok()
        .map(|metadata| metadata.permissions());
    let mut temporary = tempfile::Builder::new()
        .prefix(".caboose-ledger-")
        .tempfile_in(parent)
        .with_context(|| format!("creating a temporary ledger in {}", parent.display()))?;
    temporary
        .write_all(content)
        .with_context(|| format!("writing temporary ledger for {}", path.display()))?;
    if let Some(permissions) = prior_permissions {
        fs::set_permissions(temporary.path(), permissions)?;
    }
    temporary.as_file_mut().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("replacing {}", path.display()))?;
    sync_parent(parent)?;
    Ok(())
}

#[cfg(unix)]
fn sync_parent(parent: &Path) -> Result<()> {
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn sync_parent(_parent: &Path) -> Result<()> {
    Ok(())
}

fn has_existing_content(existing: &str) -> bool {
    let trimmed = existing.trim();
    !trimmed.is_empty()
        && trimmed != "No review ledger exists yet."
        && trimmed != "No review ledger was provided."
}

fn next_round_number(existing: &str) -> usize {
    existing
        .lines()
        .filter_map(|line| line.strip_prefix("## Round "))
        .filter_map(|number| number.trim().parse::<usize>().ok())
        .max()
        .unwrap_or(0)
        + 1
}

fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "../tests/unit/ledger_tests.rs"]
mod tests;
