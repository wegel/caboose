//! Structured reviewer, curator, and verifier output.

use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use crate::json_extract;

// --- Public types ---

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq)]
/// One repository fact that supports a finding or verdict.
pub struct Evidence {
    pub file: String,
    pub line: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq)]
/// One defect reported by an independent reviewer.
pub struct ReviewFinding {
    pub file: String,
    pub line: Option<u32>,
    pub severity: String,
    pub claim: String,
    pub evidence: Vec<Evidence>,
    pub impact: String,
    pub suggested_fix: String,
    pub confidence: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// The complete structured result from one reviewer.
pub struct ReviewReport {
    pub findings: Vec<ReviewFinding>,
    pub assessment: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// A disputed finding and the exact question that validators must answer.
pub struct ValidationRequest {
    pub id: String,
    pub finding: ReviewFinding,
    pub reason: String,
    pub question: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// A finding that the curator discarded, with its reason.
pub struct RejectedFinding {
    pub finding: ReviewFinding,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// The curator's accepted, disputed, and rejected findings.
pub struct TriageReport {
    pub accepted: Vec<ReviewFinding>,
    pub needs_validation: Vec<ValidationRequest>,
    pub rejected: Vec<RejectedFinding>,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
/// A validator's answer about one disputed finding.
pub enum Verdict {
    Confirmed,
    Rejected,
    Uncertain,
}

impl<'de> Deserialize<'de> for Verdict {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        match value.to_ascii_lowercase().as_str() {
            "confirmed" => Ok(Self::Confirmed),
            "rejected" => Ok(Self::Rejected),
            "uncertain" => Ok(Self::Uncertain),
            _ => Err(serde::de::Error::custom(format!(
                "unknown validation verdict {value:?}"
            ))),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// One validator's evidence-backed answer for a request.
pub struct ValidationVerdict {
    pub id: String,
    pub verdict: Verdict,
    pub severity: String,
    pub evidence: Vec<Evidence>,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// Every answer returned by one validator.
pub struct ValidationReport {
    pub verdicts: Vec<ValidationVerdict>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// The requests and independent reports from one targeted check round.
pub struct ValidationRound {
    pub requests: Vec<ValidationRequest>,
    pub reports: Vec<ValidationReport>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
/// The evidence and decisions retained for a later Caboose run.
pub struct ReviewAudit {
    pub reviewer_reports: Vec<ReviewReport>,
    pub triage: TriageReport,
    pub validation_rounds: Vec<ValidationRound>,
}

/// A finding presented to the user after review and targeted checks.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: Option<u32>,
    pub severity: String,
    pub message: String,
}

// --- Public API ---

/// Parse and validate one reviewer's complete JSON report.
pub fn parse_review_report(raw: &str) -> Result<ReviewReport> {
    let mut report: ReviewReport = parse_json(raw).context("invalid reviewer report")?;
    for finding in &mut report.findings {
        validate_finding(finding)?;
    }
    require_text("assessment", &report.assessment)?;
    Ok(report)
}

/// Parse and validate a curator or resolver JSON report.
pub fn parse_triage_report(raw: &str) -> Result<TriageReport> {
    let mut report: TriageReport = parse_json(raw).context("invalid triage report")?;
    for finding in &mut report.accepted {
        validate_finding(finding)?;
    }
    for request in &mut report.needs_validation {
        require_text("validation id", &request.id)?;
        require_text("validation reason", &request.reason)?;
        require_text("validation question", &request.question)?;
        validate_finding(&mut request.finding)?;
    }
    for rejected in &mut report.rejected {
        require_text("rejection reason", &rejected.reason)?;
        validate_finding(&mut rejected.finding)?;
    }

    let mut ids = report
        .needs_validation
        .iter()
        .map(|request| request.id.as_str())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) {
        bail!("triage report contains duplicate validation ids");
    }

    Ok(report)
}

/// Parse and validate one targeted validator JSON report.
pub fn parse_validation_report(raw: &str) -> Result<ValidationReport> {
    let mut report: ValidationReport = parse_json(raw).context("invalid validation report")?;
    for verdict in &mut report.verdicts {
        require_text("validation id", &verdict.id)?;
        verdict.severity = normalize_severity(&verdict.severity)?;
        require_text("validation reason", &verdict.reason)?;
        for evidence in &verdict.evidence {
            validate_evidence(evidence)?;
        }
        if verdict.verdict != Verdict::Uncertain && verdict.evidence.is_empty() {
            bail!(
                "a {:?} verdict for {:?} must include code evidence",
                verdict.verdict,
                verdict.id
            );
        }
    }
    Ok(report)
}

/// Reject requests that remain disputed after all allowed rounds.
pub fn finish_triage(mut triage: TriageReport, rounds: usize) -> TriageReport {
    for request in triage.needs_validation.drain(..) {
        triage.rejected.push(RejectedFinding {
            finding: request.finding,
            reason: format!("unresolved after {rounds} targeted validation round(s)"),
        });
    }
    triage
}

/// Convert accepted findings into the concise records printed to the user.
pub fn user_findings(triage: &TriageReport) -> Vec<Finding> {
    triage
        .accepted
        .iter()
        .map(|finding| {
            let mut message = finding.claim.trim().to_string();
            if !finding.impact.trim().is_empty() {
                message.push_str(" Impact: ");
                message.push_str(finding.impact.trim());
            }
            if !finding.suggested_fix.trim().is_empty() {
                message.push_str(" Fix: ");
                message.push_str(finding.suggested_fix.trim());
            }
            Finding {
                file: finding.file.clone(),
                line: finding.line,
                severity: finding.severity.clone(),
                message,
            }
        })
        .collect()
}

/// Return the required JSON shape for a repair prompt.
pub fn schema_for(kind: &str) -> &'static str {
    match kind {
        "review" => REVIEW_SCHEMA,
        "triage" => TRIAGE_SCHEMA,
        "validation" => VALIDATION_SCHEMA,
        _ => "{}",
    }
}

/// Remove invented resolver output and restore any disputed finding it dropped.
pub(crate) fn restrict_resolution(previous: &TriageReport, resolved: &mut TriageReport) {
    let pending = &previous.needs_validation;
    resolved.accepted.retain(|finding| {
        pending
            .iter()
            .any(|item| same_finding(&item.finding, finding))
    });
    resolved.rejected.retain(|rejected| {
        pending
            .iter()
            .any(|item| same_finding(&item.finding, &rejected.finding))
    });
    resolved.needs_validation.retain(|candidate| {
        pending
            .iter()
            .any(|item| same_finding(&item.finding, &candidate.finding))
    });

    for request in pending {
        if resolution_count(resolved, &request.finding) != 1 {
            remove_finding(resolved, &request.finding);
            resolved.needs_validation.push(request.clone());
        }
    }
}

// --- Private helpers ---

fn resolution_count(triage: &TriageReport, finding: &ReviewFinding) -> usize {
    triage
        .accepted
        .iter()
        .filter(|item| same_finding(item, finding))
        .count()
        + triage
            .rejected
            .iter()
            .filter(|item| same_finding(&item.finding, finding))
            .count()
        + triage
            .needs_validation
            .iter()
            .filter(|item| same_finding(&item.finding, finding))
            .count()
}

fn remove_finding(triage: &mut TriageReport, finding: &ReviewFinding) {
    triage.accepted.retain(|item| !same_finding(item, finding));
    triage
        .rejected
        .retain(|item| !same_finding(&item.finding, finding));
    triage
        .needs_validation
        .retain(|item| !same_finding(&item.finding, finding));
}

fn same_finding(left: &ReviewFinding, right: &ReviewFinding) -> bool {
    left.file == right.file
        && left.line == right.line
        && left.claim.eq_ignore_ascii_case(&right.claim)
}

fn parse_json<T: DeserializeOwned>(raw: &str) -> Result<T> {
    json_extract::parse(raw).context("could not recover a JSON document from agent output")
}

fn validate_finding(finding: &mut ReviewFinding) -> Result<()> {
    require_text("finding file", &finding.file)?;
    finding.severity = normalize_severity(&finding.severity)?;
    require_text("finding claim", &finding.claim)?;
    require_text("finding impact", &finding.impact)?;
    require_text("finding confidence", &finding.confidence)?;
    match finding.confidence.to_ascii_lowercase().as_str() {
        "high" | "medium" | "low" => {}
        _ => bail!(
            "finding confidence must be high, medium, or low, got {:?}",
            finding.confidence
        ),
    }
    if finding.evidence.is_empty() {
        bail!("finding {:?} has no supporting evidence", finding.claim);
    }
    for evidence in &finding.evidence {
        validate_evidence(evidence)?;
    }
    Ok(())
}

fn validate_evidence(evidence: &Evidence) -> Result<()> {
    require_text("evidence file", &evidence.file)?;
    require_text("evidence detail", &evidence.detail)
}

fn normalize_severity(value: &str) -> Result<String> {
    match value.to_ascii_lowercase().as_str() {
        "critical" => Ok("Critical".to_string()),
        "high" => Ok("High".to_string()),
        "med" | "medium" => Ok("Med".to_string()),
        "low" => Ok("Low".to_string()),
        "nit" => Ok("Nit".to_string()),
        _ => bail!("unknown severity {value:?}"),
    }
}

fn require_text(field: &str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        bail!("{field} cannot be empty");
    }
    Ok(())
}

const REVIEW_SCHEMA: &str = r#"{
  "findings": [{
    "file": "path/to/file",
    "line": 42,
    "severity": "Critical|High|Med|Low|Nit",
    "claim": "specific defect",
    "evidence": [{"file": "path/to/file", "line": 42, "detail": "code evidence"}],
    "impact": "concrete runtime or user effect",
    "suggested_fix": "specific fix, or an empty string when no safe fix is known",
    "confidence": "high|medium|low"
  }],
  "assessment": "short overall assessment"
}"#;

const TRIAGE_SCHEMA: &str = r#"{
  "accepted": [<review finding>],
  "needs_validation": [{
    "id": "stable unique id",
    "finding": <review finding>,
    "reason": "why another engineer must check it",
    "question": "specific question for the validators"
  }],
  "rejected": [{"finding": <review finding>, "reason": "specific rejection reason"}]
}"#;

const VALIDATION_SCHEMA: &str = r#"{
  "verdicts": [{
    "id": "validation request id",
    "verdict": "confirmed|rejected|uncertain",
    "severity": "Critical|High|Med|Low|Nit",
    "evidence": [{"file": "path/to/file", "line": 42, "detail": "code evidence"}],
    "reason": "why the evidence supports this verdict"
  }]
}"#;

#[cfg(test)]
#[path = "../tests/unit/consolidate_tests.rs"]
mod tests;
