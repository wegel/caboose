use super::{
    ReviewFinding, TriageReport, ValidationRequest, finish_triage, parse_review_report,
    parse_validation_report,
};

const FINDING: &str = r#"{
  "file":"src/main.rs",
  "line":10,
  "severity":"high",
  "claim":"The call can panic.",
  "evidence":[{"file":"src/main.rs","line":10,"detail":"unwrap is called on user input"}],
  "impact":"A malformed request stops the process.",
  "suggested_fix":"Return the parse error.",
  "confidence":"high"
}"#;

#[test]
fn parses_and_normalizes_rich_review() {
    let input = format!(r#"{{"findings":[{FINDING}],"assessment":"One issue."}}"#);
    let report = parse_review_report(&input).expect("valid review");
    assert_eq!(report.findings[0].severity, "High");
}

#[test]
fn accepts_one_outer_json_fence() {
    let input = format!(
        "\x60\x60\x60json\n{{\"findings\":[{FINDING}],\"assessment\":\"One issue.\"}}\n\x60\x60\x60"
    );
    assert!(parse_review_report(&input).is_ok());
}

#[test]
fn prose_is_not_a_clean_review() {
    let result = parse_review_report("Everything looks great, no issues found.");
    assert!(result.is_err());
}

#[test]
fn empty_review_requires_explicit_json() {
    let report = parse_review_report(r#"{"findings":[],"assessment":"No issues."}"#)
        .expect("explicit empty review");
    assert!(report.findings.is_empty());
}

#[test]
fn unresolved_requests_become_rejections() {
    let finding: ReviewFinding = serde_json::from_str(FINDING).expect("finding");
    let triage = TriageReport {
        accepted: Vec::new(),
        needs_validation: vec![ValidationRequest {
            id: "F1".to_string(),
            finding,
            reason: "Only one reviewer found it.".to_string(),
            question: "Can this panic?".to_string(),
        }],
        rejected: Vec::new(),
    };
    let final_triage = finish_triage(triage, 3);
    assert!(final_triage.needs_validation.is_empty());
    assert_eq!(final_triage.rejected.len(), 1);
}

#[test]
fn confirmed_verdict_requires_evidence() {
    let input = r#"{
      "verdicts":[{
        "id":"F1",
        "verdict":"confirmed",
        "severity":"High",
        "evidence":[],
        "reason":"It is real."
      }]
    }"#;
    assert!(parse_validation_report(input).is_err());
}

#[test]
fn accepts_enum_case_changes_from_structured_output() {
    let input = r#"{
      "verdicts":[{
        "id":"F1",
        "verdict":"Confirmed",
        "severity":"high",
        "evidence":[{"file":"src/main.rs","line":10,"detail":"the call unwraps input"}],
        "reason":"The code can panic."
      }]
    }"#;
    let report = parse_validation_report(input).expect("case-insensitive verdict");
    assert_eq!(report.verdicts[0].severity, "High");
}
