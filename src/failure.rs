//! Local artifacts for malformed agent responses.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

/// Save one malformed response outside the reviewed checkout.
pub fn persist(label: &str, kind: &str, content: &str) -> Result<PathBuf> {
    let root = dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("caboose")
        .join("failures");
    persist_in(&root, label, kind, content)
}

/// Append another repair response to an existing failure artifact.
pub fn append(path: &Path, heading: &str, content: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    write!(file, "\n\n=== {heading} ===\n{content}\n")
        .with_context(|| format!("appending {}", path.display()))
}

fn persist_in(root: &Path, label: &str, kind: &str, content: &str) -> Result<PathBuf> {
    fs::create_dir_all(root).with_context(|| format!("creating {}", root.display()))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let filename = format!(
        "{stamp}-{}-{}-{}.txt",
        std::process::id(),
        safe_name(label),
        safe_name(kind)
    );
    let path = root.join(filename);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .with_context(|| format!("creating {}", path.display()))?;
    write!(
        file,
        "Caboose captured a malformed {kind} response from {label}.\n\n{content}\n"
    )
    .with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

fn safe_name(value: &str) -> String {
    let cleaned = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    cleaned.trim_matches('-').to_string()
}

#[cfg(test)]
#[path = "../tests/unit/failure_tests.rs"]
mod tests;
