use serde_json::Value;

use super::schema_for;

#[test]
fn every_contract_is_valid_json() {
    for kind in ["review", "triage", "validation"] {
        let schema = schema_for(kind);
        let parsed: Value = serde_json::from_str(&schema).unwrap();
        assert_eq!(parsed["type"], "object");
    }
}
