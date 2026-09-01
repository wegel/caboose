//! JSON extraction from model messages that may contain prose or fences.

use anyhow::{Result, bail};
use serde::de::DeserializeOwned;

/// Parse a complete JSON value, then try fenced or prose-wrapped objects.
pub fn parse<T: DeserializeOwned>(raw: &str) -> Result<T> {
    let trimmed = raw.trim();
    let direct_error = match serde_json::from_str(trimmed) {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };

    if let Some(fenced) = strip_outer_fence(trimmed)
        && let Ok(value) = serde_json::from_str(fenced)
    {
        return Ok(value);
    }

    for candidate in object_candidates(trimmed) {
        if let Ok(value) = serde_json::from_str(candidate) {
            return Ok(value);
        }
    }

    bail!("output did not contain a complete JSON object; direct parse failed: {direct_error}")
}

fn strip_outer_fence(raw: &str) -> Option<&str> {
    let rest = raw.strip_prefix("```")?;
    let body_start = rest.find('\n')?;
    let body = &rest[body_start + 1..];
    Some(body.strip_suffix("```")?.trim())
}

fn object_candidates(raw: &str) -> Vec<&str> {
    let mut candidates = Vec::new();
    let mut start = None;
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;

    for (index, character) in raw.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
            continue;
        }

        match character {
            '"' if depth > 0 => in_string = true,
            '{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    let begin = start.take().expect("object start exists");
                    candidates.push(&raw[begin..index + character.len_utf8()]);
                }
            }
            _ => {}
        }
    }
    candidates
}

#[cfg(test)]
#[path = "../tests/unit/json_extract_tests.rs"]
mod tests;
