use std::fs;

use super::{RoundMetadata, append_round};
use crate::consolidate::{
    Evidence, RejectedFinding, ReviewAudit, ReviewFinding, ReviewReport, TriageReport,
    ValidationReport, ValidationRound, ValidationVerdict, Verdict,
};

fn finding(claim: &str) -> ReviewFinding {
    ReviewFinding {
        file: "src/main.rs".to_string(),
        line: Some(12),
        severity: "High".to_string(),
        claim: claim.to_string(),
        evidence: vec![Evidence {
            file: "src/main.rs".to_string(),
            line: Some(12),
            detail: "the code truncates the file".to_string(),
        }],
        impact: "saved decisions are lost".to_string(),
        suggested_fix: "append a typed round".to_string(),
        confidence: "high".to_string(),
    }
}

fn audit() -> ReviewAudit {
    let accepted = finding("ledger data can be lost");
    let rejected = finding("validators should be optional");
    ReviewAudit {
        reviewer_reports: vec![ReviewReport {
            findings: vec![accepted.clone(), rejected.clone()],
            assessment: "one confirmed issue".to_string(),
        }],
        triage: TriageReport {
            accepted: vec![accepted],
            needs_validation: vec![],
            rejected: vec![RejectedFinding {
                finding: rejected,
                reason: "required validators keep the review fail-closed".to_string(),
            }],
        },
        validation_rounds: vec![ValidationRound {
            requests: vec![],
            reports: vec![ValidationReport {
                verdicts: vec![ValidationVerdict {
                    id: "F1".to_string(),
                    verdict: Verdict::Confirmed,
                    severity: "High".to_string(),
                    evidence: vec![],
                    reason: "confirmed by the caller".to_string(),
                }],
            }],
        }],
    }
}

fn metadata<'a>() -> RoundMetadata<'a> {
    RoundMetadata {
        branch: "feature",
        base: "origin/main",
        merge_base: "abc123",
        head: "def456",
        command: "caboose --quorum 2",
    }
}

#[test]
fn preserves_human_decisions_and_appends_a_typed_round() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ledger.md");
    let existing = "# Existing ledger\n\nStatus: wontfix\nReason: fail-closed is required\n";
    fs::write(&path, existing).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }

    append_round(&path, existing, &audit(), &metadata()).unwrap();

    let updated = fs::read_to_string(&path).unwrap();
    assert!(updated.starts_with(existing));
    assert!(updated.contains("## Round 1"));
    assert!(updated.contains("Claim: ledger data can be lost"));
    assert!(updated.contains("required validators keep the review fail-closed"));
    assert!(updated.contains("### Full structured audit"));
    let files = fs::read_dir(directory.path()).unwrap().count();
    assert_eq!(files, 1, "temporary file should be atomically renamed");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

#[test]
fn creates_a_header_and_increments_round_numbers() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ledger.md");
    let first = "No review ledger exists yet.";
    append_round(&path, first, &audit(), &metadata()).unwrap();

    let existing = fs::read_to_string(&path).unwrap();
    append_round(&path, &existing, &audit(), &metadata()).unwrap();

    let updated = fs::read_to_string(path).unwrap();
    assert!(updated.starts_with("# Caboose Review Ledger"));
    assert_eq!(updated.matches("## Round 1").count(), 1);
    assert_eq!(updated.matches("## Round 2").count(), 1);
}
