use serde::Deserialize;

use super::parse;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Document {
    value: String,
}

#[test]
fn parses_an_exact_document() {
    let parsed: Document = parse(r#"{"value":"exact"}"#).expect("exact JSON");
    assert_eq!(parsed.value, "exact");
}

#[test]
fn extracts_a_fenced_document() {
    let parsed: Document = parse("```json\n{\"value\":\"fenced\"}\n```").expect("fenced JSON");
    assert_eq!(parsed.value, "fenced");
}

#[test]
fn extracts_an_object_from_surrounding_prose() {
    let raw = "I checked it. Final answer: {\"value\":\"wrapped\"} Done.";
    let parsed: Document = parse(raw).expect("wrapped JSON");
    assert_eq!(parsed.value, "wrapped");
}

#[test]
fn ignores_braces_inside_json_strings() {
    let raw = "Result: {\"value\":\"a { brace } in text\"}.";
    let parsed: Document = parse(raw).expect("string braces");
    assert_eq!(parsed.value, "a { brace } in text");
}

#[test]
fn rejects_text_without_a_document() {
    let result = parse::<Document>("The review is in a plan file.");
    assert!(result.is_err());
}
