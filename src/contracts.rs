//! Native structured-output contracts for agent calls.

use serde_json::{Value, json};

/// Build the native JSON schema for one structured agent response.
pub fn schema_for(kind: &str) -> String {
    let schema = match kind {
        "review" => review_schema(),
        "triage" => triage_schema(),
        "validation" => validation_schema(),
        _ => object_schema(serde_json::Map::new(), Vec::new()),
    };
    serde_json::to_string(&schema).expect("JSON schema values serialize")
}

fn review_schema() -> Value {
    object_schema(
        serde_json::Map::from_iter([
            (
                "findings".to_string(),
                json!({"type": "array", "items": finding_schema()}),
            ),
            ("assessment".to_string(), json!({"type": "string"})),
        ]),
        vec!["findings", "assessment"],
    )
}

fn triage_schema() -> Value {
    let request = object_schema(
        serde_json::Map::from_iter([
            ("id".to_string(), json!({"type": "string"})),
            ("finding".to_string(), finding_schema()),
            ("reason".to_string(), json!({"type": "string"})),
            ("question".to_string(), json!({"type": "string"})),
        ]),
        vec!["id", "finding", "reason", "question"],
    );
    let rejected = object_schema(
        serde_json::Map::from_iter([
            ("finding".to_string(), finding_schema()),
            ("reason".to_string(), json!({"type": "string"})),
        ]),
        vec!["finding", "reason"],
    );
    object_schema(
        serde_json::Map::from_iter([
            (
                "accepted".to_string(),
                json!({"type": "array", "items": finding_schema()}),
            ),
            (
                "needs_validation".to_string(),
                json!({"type": "array", "items": request}),
            ),
            (
                "rejected".to_string(),
                json!({"type": "array", "items": rejected}),
            ),
        ]),
        vec!["accepted", "needs_validation", "rejected"],
    )
}

fn validation_schema() -> Value {
    let verdict = object_schema(
        serde_json::Map::from_iter([
            ("id".to_string(), json!({"type": "string"})),
            (
                "verdict".to_string(),
                json!({"type": "string", "enum": ["confirmed", "rejected", "uncertain"]}),
            ),
            (
                "severity".to_string(),
                json!({"type": "string", "enum": ["Critical", "High", "Med", "Low", "Nit"]}),
            ),
            (
                "evidence".to_string(),
                json!({"type": "array", "items": evidence_schema()}),
            ),
            ("reason".to_string(), json!({"type": "string"})),
        ]),
        vec!["id", "verdict", "severity", "evidence", "reason"],
    );
    object_schema(
        serde_json::Map::from_iter([(
            "verdicts".to_string(),
            json!({"type": "array", "items": verdict}),
        )]),
        vec!["verdicts"],
    )
}

fn finding_schema() -> Value {
    object_schema(
        serde_json::Map::from_iter([
            ("file".to_string(), json!({"type": "string"})),
            ("line".to_string(), json!({"type": ["integer", "null"]})),
            (
                "severity".to_string(),
                json!({"type": "string", "enum": ["Critical", "High", "Med", "Low", "Nit"]}),
            ),
            ("claim".to_string(), json!({"type": "string"})),
            (
                "evidence".to_string(),
                json!({"type": "array", "items": evidence_schema()}),
            ),
            ("impact".to_string(), json!({"type": "string"})),
            ("suggested_fix".to_string(), json!({"type": "string"})),
            (
                "confidence".to_string(),
                json!({"type": "string", "enum": ["high", "medium", "low"]}),
            ),
        ]),
        vec![
            "file",
            "line",
            "severity",
            "claim",
            "evidence",
            "impact",
            "suggested_fix",
            "confidence",
        ],
    )
}

fn evidence_schema() -> Value {
    object_schema(
        serde_json::Map::from_iter([
            ("file".to_string(), json!({"type": "string"})),
            ("line".to_string(), json!({"type": ["integer", "null"]})),
            ("detail".to_string(), json!({"type": "string"})),
        ]),
        vec!["file", "line", "detail"],
    )
}

fn object_schema(properties: serde_json::Map<String, Value>, required: Vec<&str>) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
        "required": required,
    })
}

#[cfg(test)]
#[path = "../tests/unit/contracts_tests.rs"]
mod tests;
