use serde::Deserialize;

use super::parse_candidates;
use crate::quorum::PassResult;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Answer {
    answer: u32,
}

#[test]
fn scans_earlier_outputs_after_a_bad_final_message() {
    let pass = PassResult::new(
        vec!["done".to_string(), r#"{"answer":42}"#.to_string()],
        None,
        None,
        0,
    );

    let parse = |raw: &str| -> anyhow::Result<Answer> { Ok(serde_json::from_str(raw)?) };
    let answer = parse_candidates(&pass, &parse).unwrap();
    assert_eq!(answer, Answer { answer: 42 });
}

#[test]
fn reports_the_primary_output_error_when_all_outputs_are_bad() {
    let pass = PassResult::new(
        vec!["first".to_string(), "second".to_string()],
        None,
        None,
        0,
    );

    let parse = |raw: &str| -> anyhow::Result<Answer> { Ok(serde_json::from_str(raw)?) };
    let error = parse_candidates(&pass, &parse).unwrap_err();
    let expected = serde_json::from_str::<Answer>("first").unwrap_err();
    assert_eq!(error.to_string(), expected.to_string());
}
