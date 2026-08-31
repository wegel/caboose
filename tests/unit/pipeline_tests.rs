use super::{preserve_decisions, validate_verdict_coverage};
use crate::consolidate::{
    Evidence, RejectedFinding, ReviewFinding, TriageReport, ValidationReport, ValidationRequest,
    ValidationVerdict, Verdict, restrict_resolution,
};

fn finding(claim: &str) -> ReviewFinding {
    ReviewFinding {
        file: "src/main.rs".to_string(),
        line: Some(1),
        severity: "High".to_string(),
        claim: claim.to_string(),
        evidence: vec![Evidence {
            file: "src/main.rs".to_string(),
            line: Some(1),
            detail: "evidence".to_string(),
        }],
        impact: "impact".to_string(),
        suggested_fix: "fix".to_string(),
        confidence: "high".to_string(),
    }
}

fn report(ids: &[&str]) -> ValidationReport {
    ValidationReport {
        verdicts: ids
            .iter()
            .map(|id| ValidationVerdict {
                id: (*id).to_string(),
                verdict: Verdict::Confirmed,
                severity: "High".to_string(),
                evidence: vec![Evidence {
                    file: "src/main.rs".to_string(),
                    line: Some(1),
                    detail: "evidence".to_string(),
                }],
                reason: "confirmed".to_string(),
            })
            .collect(),
    }
}

#[test]
fn validator_must_cover_every_request_once() {
    assert!(validate_verdict_coverage(&["F1", "F2"], &report(&["F2", "F1"])).is_ok());
    assert!(validate_verdict_coverage(&["F1", "F2"], &report(&["F1"])).is_err());
    assert!(validate_verdict_coverage(&["F1"], &report(&["F1", "F1"])).is_err());
}

#[test]
fn later_round_cannot_reverse_a_settled_decision() {
    let accepted = finding("accepted");
    let rejected = finding("rejected");
    let previous = TriageReport {
        accepted: vec![accepted.clone()],
        needs_validation: vec![],
        rejected: vec![RejectedFinding {
            finding: rejected.clone(),
            reason: "not real".to_string(),
        }],
    };
    let mut resolved = TriageReport {
        accepted: vec![rejected.clone()],
        needs_validation: vec![ValidationRequest {
            id: "F1".to_string(),
            finding: accepted.clone(),
            reason: "changed its mind".to_string(),
            question: "check again".to_string(),
        }],
        rejected: vec![RejectedFinding {
            finding: accepted.clone(),
            reason: "changed its mind".to_string(),
        }],
    };

    preserve_decisions(&previous, &mut resolved);

    assert_eq!(resolved.accepted, vec![accepted]);
    assert!(resolved.needs_validation.is_empty());
    assert_eq!(resolved.rejected.len(), 1);
    assert_eq!(resolved.rejected[0].finding, rejected);
}

#[test]
fn resolver_cannot_invent_or_drop_a_finding() {
    let disputed = finding("disputed");
    let invented = finding("invented");
    let request = ValidationRequest {
        id: "F1".to_string(),
        finding: disputed.clone(),
        reason: "one reviewer found it".to_string(),
        question: "is it real?".to_string(),
    };
    let previous = TriageReport {
        accepted: vec![],
        needs_validation: vec![request.clone()],
        rejected: vec![],
    };
    let mut resolved = TriageReport {
        accepted: vec![invented],
        needs_validation: vec![],
        rejected: vec![],
    };

    restrict_resolution(&previous, &mut resolved);

    assert!(resolved.accepted.is_empty());
    assert!(resolved.rejected.is_empty());
    assert_eq!(resolved.needs_validation.len(), 1);
    assert_eq!(resolved.needs_validation[0].id, request.id);
    assert_eq!(resolved.needs_validation[0].finding, disputed);
}
