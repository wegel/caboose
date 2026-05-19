//! Git context gathering: merge-base detection and diff extraction.

use anyhow::{Context, Result, bail};
use std::process::Command;

// --- Public types ---

/// The git diff context for the current branch relative to a base.
pub struct GitContext {
    pub branch_name: String,
    pub base_branch: String,
    pub diff: String,
    pub files_changed: usize,
    pub stat: String,
}

// --- Public API ---

/// Gather the diff between HEAD and the fork point with `base_branch`.
pub fn gather(base_branch: &str) -> Result<GitContext> {
    let branch_name = run_git(&["rev-parse", "--abbrev-ref", "HEAD"])?;

    let merge_base = branch_point(base_branch)?;

    let diff = run_git(&["diff", &format!("{merge_base}..HEAD")])?;
    let stat = run_git(&["diff", "--stat", &format!("{merge_base}..HEAD")])?;

    let name_only = run_git(&["diff", "--name-only", &format!("{merge_base}..HEAD")])?;
    let files_changed = name_only.lines().filter(|l| !l.is_empty()).count();

    Ok(GitContext {
        branch_name,
        base_branch: base_branch.to_string(),
        diff,
        files_changed,
        stat,
    })
}

// --- Private helpers ---

fn branch_point(base_branch: &str) -> Result<String> {
    run_git(&["merge-base", "--fork-point", base_branch, "HEAD"]).or_else(|_| {
        run_git(&["merge-base", "HEAD", base_branch])
            .with_context(|| format!("no merge-base between HEAD and {base_branch}"))
    })
}

fn run_git(args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .with_context(|| format!("failed to run git {}", args.join(" ")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git {} failed: {}", args.join(" "), stderr.trim());
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
