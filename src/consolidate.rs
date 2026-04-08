//! Structured finding extraction from raw agent output.

use anyhow::Result;
use serde::Deserialize;

// --- Public types ---

/// A single review finding with location and severity.
#[derive(Debug, Deserialize, Clone)]
pub struct Finding {
    pub file: String,
    pub line: Option<u32>,
    pub severity: String,
    pub message: String,
}

// --- Public API ---

/// Extract findings from agent output.
///
/// Searches for the first JSON array of `Finding` objects, tolerating
/// markdown fences and surrounding prose.
pub fn parse_findings(raw: &str) -> Result<Vec<Finding>> {
    // Fast path: output is already a clean JSON array.
    if let Ok(findings) = serde_json::from_str::<Vec<Finding>>(raw.trim()) {
        return Ok(findings);
    }

    // Slow path: scan for a bracket-delimited JSON array in mixed output.
    if let Some(findings) = extract_first_json_array(raw) {
        return Ok(findings);
    }

    eprintln!("Warning: could not parse structured findings from agent output");
    Ok(vec![])
}

// --- Private helpers ---

fn extract_first_json_array(raw: &str) -> Option<Vec<Finding>> {
    let mut depth = 0i32;
    let mut start = None;

    for (i, ch) in raw.char_indices() {
        match ch {
            '[' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start {
                        let candidate = &raw[s..=i];
                        if let Ok(findings) = serde_json::from_str::<Vec<Finding>>(candidate) {
                            if !findings.is_empty() {
                                return Some(findings);
                            }
                        }
                    }
                    start = None;
                }
            }
            _ => {}
        }
    }

    None
}

// --- Tests (module under 100 lines) ---

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_json_array() {
        let input = r#"[{"file":"src/main.rs","line":10,"severity":"High","message":"bug"}]"#;
        let findings = parse_findings(input).expect("should parse");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].file, "src/main.rs");
    }

    #[test]
    fn json_wrapped_in_markdown_fence() {
        let input = "Here are my findings:\n```json\n[{\"file\":\"a.rs\",\"line\":1,\"severity\":\"Nit\",\"message\":\"style\"}]\n```\n";
        let findings = parse_findings(input).expect("should parse");
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn no_findings_returns_empty() {
        let input = "Everything looks great, no issues found.";
        let findings = parse_findings(input).expect("should parse");
        assert!(findings.is_empty());
    }
}
