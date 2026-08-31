//! Evidence-based review, triage, and targeted validation loop.

use anyhow::{Context, Result, bail};

use crate::colors;
use crate::consolidate::{
    RejectedFinding, ReviewAudit, ReviewFinding, ReviewReport, TriageReport, ValidationReport,
    ValidationRequest, ValidationRound, finish_triage, parse_review_report, parse_triage_report,
    parse_validation_report, restrict_resolution, schema_for, user_findings,
};
use crate::context::GitContext;
use crate::external::ExternalContext;
use crate::prompt;
use crate::quorum::{self, AgentConfig};

/// The accepted findings and full evidence trail from one Caboose run.
pub struct PipelineResult {
    pub findings: Vec<crate::consolidate::Finding>,
    pub audit: ReviewAudit,
}

struct ValidationConfig<'a> {
    ctx: &'a GitContext,
    brief: &'a str,
    ledger: &'a str,
    validator_count: usize,
    max_iterations: usize,
    agent: &'a AgentConfig,
}

/// Run independent reviews, curate their reports, and check disputed findings.
pub async fn run(
    ctx: &GitContext,
    external: &ExternalContext,
    brief: &str,
    ledger: &str,
    quorum_size: usize,
    max_iterations: usize,
    agent: &AgentConfig,
) -> Result<PipelineResult> {
    ctx.ensure_unchanged()?;
    let reviewer_reports =
        reviewer_reports(ctx, external, brief, ledger, quorum_size, agent).await?;
    let mut triage = initial_triage(ctx, external, brief, ledger, &reviewer_reports, agent).await?;
    let validation = ValidationConfig {
        ctx,
        brief,
        ledger,
        validator_count: quorum_size.saturating_sub(1).max(1),
        max_iterations,
        agent,
    };
    let validation_rounds = validation_rounds(&validation, &mut triage).await?;

    triage = finish_triage(triage, validation_rounds.len());
    let findings = user_findings(&triage);
    let audit = ReviewAudit {
        reviewer_reports,
        triage,
        validation_rounds,
    };
    Ok(PipelineResult { findings, audit })
}

async fn reviewer_reports(
    ctx: &GitContext,
    external: &ExternalContext,
    brief: &str,
    ledger: &str,
    quorum_size: usize,
    agent: &AgentConfig,
) -> Result<Vec<ReviewReport>> {
    let review_prompt = prompt::build_review(ctx, external, brief, ledger);
    let raw_reviews = quorum::run(quorum_size, &review_prompt, agent).await?;
    ctx.ensure_unchanged()?;
    let mut reports = Vec::with_capacity(raw_reviews.len());
    for (index, pass) in raw_reviews.iter().enumerate() {
        let report = parse_with_repair(
            "review",
            &pass.text,
            agent,
            parse_review_report,
            &format!("reviewer {}", index + 1),
        )
        .await?;
        ctx.ensure_unchanged()?;
        reports.push(report);
    }
    Ok(reports)
}

async fn initial_triage(
    ctx: &GitContext,
    external: &ExternalContext,
    brief: &str,
    ledger: &str,
    reports: &[ReviewReport],
    agent: &AgentConfig,
) -> Result<TriageReport> {
    eprintln!();
    eprintln!(
        "  {} grouping and checking findings...",
        colors::dim("quorum")
    );
    let reports_json = serde_json::to_string_pretty(reports)?;
    let triage_prompt = prompt::build_triage(ctx, &reports_json, external, brief, ledger);
    let raw_triage = quorum::run_single(&triage_prompt, agent).await?;
    ctx.ensure_unchanged()?;
    let mut triage = parse_with_repair(
        "triage",
        &raw_triage,
        agent,
        parse_triage_report,
        "initial triage",
    )
    .await?;
    ctx.ensure_unchanged()?;
    enforce_target(ctx, &mut triage);
    Ok(triage)
}

async fn validation_rounds(
    config: &ValidationConfig<'_>,
    triage: &mut TriageReport,
) -> Result<Vec<ValidationRound>> {
    let mut rounds = Vec::new();
    for round_index in 0..config.max_iterations {
        if triage.needs_validation.is_empty() {
            break;
        }
        let (resolved, round) = validation_round(config, triage, round_index).await?;
        *triage = resolved;
        rounds.push(round);
    }
    Ok(rounds)
}

async fn validation_round(
    config: &ValidationConfig<'_>,
    triage: &TriageReport,
    round_index: usize,
) -> Result<(TriageReport, ValidationRound)> {
    print_validation_progress(triage, round_index, config.max_iterations);
    let requests = triage.needs_validation.clone();
    let reports = validator_reports(config, &requests).await?;
    let round = ValidationRound {
        requests,
        reports: reports.clone(),
    };
    let mut resolved = resolve_triage(config, triage, &reports).await?;
    preserve_decisions(triage, &mut resolved);
    enforce_target(config.ctx, &mut resolved);
    Ok((resolved, round))
}

fn print_validation_progress(triage: &TriageReport, round: usize, max_rounds: usize) {
    let count = triage.needs_validation.len();
    eprintln!(
        "  {} validating {count} disputed finding{} (round {}/{max_rounds})...",
        colors::dim("quorum"),
        if count == 1 { "" } else { "s" },
        round + 1,
    );
}

async fn validator_reports(
    config: &ValidationConfig<'_>,
    requests: &[ValidationRequest],
) -> Result<Vec<ValidationReport>> {
    let requests_json = serde_json::to_string_pretty(requests)?;
    let validation_prompt =
        prompt::build_validation(config.ctx, &requests_json, config.brief, config.ledger);
    let raw_reports = quorum::run(config.validator_count, &validation_prompt, config.agent).await?;
    config.ctx.ensure_unchanged()?;
    let request_ids = requests
        .iter()
        .map(|request| request.id.as_str())
        .collect::<Vec<_>>();
    let mut reports = Vec::with_capacity(raw_reports.len());
    for (index, pass) in raw_reports.iter().enumerate() {
        let report =
            parse_validation(&request_ids, pass.text.as_str(), index, config.agent).await?;
        config.ctx.ensure_unchanged()?;
        reports.push(report);
    }
    Ok(reports)
}

async fn parse_validation(
    request_ids: &[&str],
    raw: &str,
    index: usize,
    agent: &AgentConfig,
) -> Result<ValidationReport> {
    parse_with_repair(
        "validation",
        raw,
        agent,
        |candidate| {
            let report = parse_validation_report(candidate)?;
            validate_verdict_coverage(request_ids, &report)?;
            Ok(report)
        },
        &format!("validator {}", index + 1),
    )
    .await
}

async fn resolve_triage(
    config: &ValidationConfig<'_>,
    triage: &TriageReport,
    reports: &[ValidationReport],
) -> Result<TriageReport> {
    let triage_json = serde_json::to_string_pretty(triage)?;
    let reports_json = serde_json::to_string_pretty(reports)?;
    let resolution_prompt = prompt::build_resolution(config.ctx, &triage_json, &reports_json);
    let raw = quorum::run_single(&resolution_prompt, config.agent).await?;
    config.ctx.ensure_unchanged()?;
    let mut resolved = parse_with_repair(
        "triage",
        &raw,
        config.agent,
        parse_triage_report,
        "validation resolution",
    )
    .await?;
    config.ctx.ensure_unchanged()?;
    restrict_resolution(triage, &mut resolved);
    Ok(resolved)
}

async fn parse_with_repair<T, F>(
    kind: &str,
    raw: &str,
    agent: &AgentConfig,
    parse: F,
    label: &str,
) -> Result<T>
where
    F: Fn(&str) -> Result<T>,
{
    match parse(raw) {
        Ok(value) => Ok(value),
        Err(first_error) => {
            eprintln!(
                "  {} {label} returned malformed {kind} JSON; repairing once...",
                colors::warn("!")
            );
            let repair_prompt =
                prompt::build_repair(kind, raw, &format!("{first_error:#}"), schema_for(kind));
            let repaired = quorum::run_single(&repair_prompt, agent).await?;
            parse(&repaired).with_context(|| {
                format!(
                    "{label} returned invalid {kind} JSON and the repair attempt also failed; original error: {first_error:#}"
                )
            })
        }
    }
}

fn validate_verdict_coverage(ids: &[&str], report: &ValidationReport) -> Result<()> {
    let mut expected = ids.to_vec();
    expected.sort_unstable();
    let mut actual = report
        .verdicts
        .iter()
        .map(|verdict| verdict.id.as_str())
        .collect::<Vec<_>>();
    actual.sort_unstable();
    if actual != expected {
        bail!(
            "validator must return exactly one verdict for every request; expected {:?}, got {:?}",
            expected,
            actual
        );
    }
    Ok(())
}

fn enforce_target(ctx: &GitContext, triage: &mut TriageReport) {
    let mut accepted = Vec::new();
    for finding in std::mem::take(&mut triage.accepted) {
        if finding.severity.eq_ignore_ascii_case("Nit") {
            reject(triage, finding, "Nit findings are always discarded.");
        } else if finding.confidence.eq_ignore_ascii_case("low") {
            reject(
                triage,
                finding,
                "Low-confidence findings require stronger evidence.",
            );
        } else if !ctx.contains_path(&finding.file) {
            reject(
                triage,
                finding,
                "The finding location is outside the reviewed change.",
            );
        } else {
            accepted.push(finding);
        }
    }
    triage.accepted = accepted;

    let mut pending = Vec::new();
    for request in std::mem::take(&mut triage.needs_validation) {
        if request.finding.severity.eq_ignore_ascii_case("Nit") {
            reject(
                triage,
                request.finding,
                "Nit findings are always discarded.",
            );
        } else if request.finding.confidence.eq_ignore_ascii_case("low") {
            reject(
                triage,
                request.finding,
                "Low-confidence findings require stronger evidence.",
            );
        } else if !ctx.contains_path(&request.finding.file) {
            reject(
                triage,
                request.finding,
                "The finding location is outside the reviewed change.",
            );
        } else {
            pending.push(request);
        }
    }
    triage.needs_validation = pending;
}

fn preserve_decisions(previous: &TriageReport, resolved: &mut TriageReport) {
    for finding in &previous.accepted {
        resolved
            .needs_validation
            .retain(|request| !same_finding(&request.finding, finding));
        resolved
            .rejected
            .retain(|rejected| !same_finding(&rejected.finding, finding));
        if !resolved
            .accepted
            .iter()
            .any(|candidate| same_finding(candidate, finding))
        {
            resolved.accepted.push(finding.clone());
        }
    }
    for rejected in &previous.rejected {
        resolved
            .accepted
            .retain(|finding| !same_finding(finding, &rejected.finding));
        resolved
            .needs_validation
            .retain(|request| !same_finding(&request.finding, &rejected.finding));
        let already_present = resolved
            .rejected
            .iter()
            .any(|candidate| same_finding(&candidate.finding, &rejected.finding));
        if !already_present {
            resolved.rejected.push(rejected.clone());
        }
    }
}

fn same_finding(left: &ReviewFinding, right: &ReviewFinding) -> bool {
    left.file == right.file
        && left.line == right.line
        && left.claim.eq_ignore_ascii_case(&right.claim)
}

fn reject(triage: &mut TriageReport, finding: ReviewFinding, reason: &str) {
    triage.rejected.push(RejectedFinding {
        finding,
        reason: reason.to_string(),
    });
}

#[cfg(test)]
#[path = "../tests/unit/pipeline_tests.rs"]
mod tests;
