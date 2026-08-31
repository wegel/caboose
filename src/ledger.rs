//! Markdown review ledger file handling.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

// --- Public API ---

/// Read a ledger file when one was configured.
pub fn read_optional(path: Option<&Path>) -> Result<String> {
    let Some(path) = path else {
        return Ok("No review ledger was provided.".to_string());
    };

    if !path.exists() {
        return Ok("No review ledger exists yet.".to_string());
    }

    fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// Write a full ledger document, creating the parent directory when needed.
pub fn write(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }

    fs::write(path, strip_outer_fence(content))
        .with_context(|| format!("writing {}", path.display()))
}

// --- Private helpers ---

fn strip_outer_fence(content: &str) -> &str {
    let trimmed = content.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return content;
    };
    let Some(body_start) = rest.find('\n') else {
        return content;
    };
    let body = &rest[body_start + 1..];
    let Some(body) = body.strip_suffix("```") else {
        return content;
    };
    body.trim()
}
