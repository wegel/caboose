//! Git review target discovery and live-worktree change detection.

use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

// --- Public types ---

/// The committed and uncommitted files reviewed relative to one exact base commit.
pub struct GitContext {
    pub repo_root: PathBuf,
    pub branch_name: String,
    pub base_branch: String,
    pub merge_base: String,
    pub head_commit: String,
    pub files_changed: usize,
    pub stat: String,
    changed_paths: Vec<String>,
    manifest: ReviewManifest,
}

#[derive(Debug, PartialEq, Eq)]
struct ReviewManifest {
    head_commit: String,
    files: Vec<FileStamp>,
}

#[derive(Debug, PartialEq, Eq)]
struct FileStamp {
    path: String,
    len: Option<u64>,
    modified_nanos: Option<u128>,
    kind: &'static str,
    link_target: Option<PathBuf>,
    content_hash: Option<u64>,
}

const CONTENT_HASH_LIMIT: u64 = 4 * 1024 * 1024;

// --- Public API ---

/// Gather committed, staged, unstaged, deleted, renamed, and untracked changes.
pub fn gather(base_branch: &str) -> Result<GitContext> {
    gather_from(Path::new("."), base_branch)
}

fn gather_from(start_dir: &Path, base_branch: &str) -> Result<GitContext> {
    let repo_root = PathBuf::from(run_git(start_dir, &["rev-parse", "--show-toplevel"])?);
    let branch_name = run_git(&repo_root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let head_commit = run_git(&repo_root, &["rev-parse", "HEAD"])?;
    let merge_base = branch_point(&repo_root, base_branch)?;
    let (changed_paths, untracked_files) = changed_paths(&repo_root, &merge_base)?;
    let stat = changed_file_summary(&repo_root, &merge_base, &untracked_files)?;
    let manifest = capture_manifest(&repo_root, &merge_base)?;

    Ok(GitContext {
        repo_root,
        branch_name,
        base_branch: base_branch.to_string(),
        merge_base,
        head_commit,
        files_changed: changed_paths.len(),
        stat,
        changed_paths,
        manifest,
    })
}

impl GitContext {
    /// Return true when the review target contains at least one changed file.
    pub fn has_changes(&self) -> bool {
        !self.changed_paths.is_empty()
    }

    /// Return true when a repository-relative path belongs to the review target.
    pub fn contains_path(&self, path: &str) -> bool {
        self.changed_paths.iter().any(|changed| changed == path)
    }

    /// Fail when HEAD or a reviewed file changed while reviewer agents were running.
    pub fn ensure_unchanged(&self) -> Result<()> {
        let current = capture_manifest(&self.repo_root, &self.merge_base)?;
        if current.matches(&self.manifest) {
            return Ok(());
        }

        bail!(
            "review target changed while caboose was running; discard this result and run caboose again"
        )
    }
}

impl ReviewManifest {
    fn matches(&self, other: &Self) -> bool {
        self.head_commit == other.head_commit
            && self.files.len() == other.files.len()
            && self
                .files
                .iter()
                .zip(&other.files)
                .all(|(current, original)| current.matches(original))
    }
}

impl FileStamp {
    fn matches(&self, other: &Self) -> bool {
        if self.path != other.path
            || self.len != other.len
            || self.kind != other.kind
            || self.link_target != other.link_target
        {
            return false;
        }

        match (self.content_hash, other.content_hash) {
            (Some(current), Some(original)) => current == original,
            (None, None) => self.modified_nanos == other.modified_nanos,
            _ => false,
        }
    }
}

// --- Private helpers ---

fn branch_point(repo_root: &Path, base_branch: &str) -> Result<String> {
    run_git(
        repo_root,
        &["merge-base", "--fork-point", base_branch, "HEAD"],
    )
    .or_else(|_| {
        run_git(repo_root, &["merge-base", "HEAD", base_branch])
            .with_context(|| format!("no merge-base between HEAD and {base_branch}"))
    })
}

fn changed_paths(repo_root: &Path, merge_base: &str) -> Result<(Vec<String>, Vec<String>)> {
    let mut tracked = Vec::new();
    let tracked_commands: &[&[&str]] = &[
        &[
            "diff",
            "--no-ext-diff",
            "--no-renames",
            "--name-only",
            "-z",
            merge_base,
            "HEAD",
            "--",
        ],
        &[
            "diff",
            "--cached",
            "--no-ext-diff",
            "--no-renames",
            "--name-only",
            "-z",
            "HEAD",
            "--",
        ],
        &[
            "diff-files",
            "--no-ext-diff",
            "--no-renames",
            "--name-only",
            "-z",
            "--",
        ],
    ];
    for args in tracked_commands {
        tracked.extend(split_nul_paths(&run_git_bytes(repo_root, args)?));
    }
    let untracked = run_git_bytes(
        repo_root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;

    let mut untracked = split_nul_paths(&untracked);
    tracked.extend(untracked.iter().cloned());
    tracked.sort();
    tracked.dedup();
    untracked.sort();

    Ok((tracked, untracked))
}

fn changed_file_summary(
    repo_root: &Path,
    merge_base: &str,
    untracked: &[String],
) -> Result<String> {
    let tracked = tracked_file_summary(repo_root, merge_base)?;
    let mut summary = if tracked.is_empty() {
        "No tracked files changed.".to_string()
    } else {
        tracked
    };

    if !untracked.is_empty() {
        summary.push_str("\nUntracked files:\n");
        for path in untracked.iter().take(200) {
            summary.push_str("?\t");
            summary.push_str(path);
            summary.push('\n');
        }
        if untracked.len() > 200 {
            summary.push_str(&format!(
                "... and {} more untracked files; use git ls-files --others --exclude-standard to list them",
                untracked.len() - 200
            ));
        }
    }

    Ok(summary.trim().to_string())
}

fn tracked_file_summary(repo_root: &Path, merge_base: &str) -> Result<String> {
    let commands: &[(&str, &[&str])] = &[
        (
            "Committed changes",
            &[
                "diff",
                "--no-ext-diff",
                "--no-renames",
                "--name-status",
                merge_base,
                "HEAD",
                "--",
            ],
        ),
        (
            "Staged changes",
            &[
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-renames",
                "--name-status",
                "HEAD",
                "--",
            ],
        ),
        (
            "Unstaged changes",
            &[
                "diff-files",
                "--no-ext-diff",
                "--no-renames",
                "--name-status",
                "--",
            ],
        ),
    ];
    let mut sections = Vec::new();
    for (label, args) in commands {
        let output = run_git(repo_root, args)?;
        if !output.is_empty() {
            sections.push(format!("{label}:\n{output}"));
        }
    }
    Ok(sections.join("\n"))
}

fn capture_manifest(repo_root: &Path, merge_base: &str) -> Result<ReviewManifest> {
    let head_commit = run_git(repo_root, &["rev-parse", "HEAD"])?;
    let (paths, _) = changed_paths(repo_root, merge_base)?;
    let files = paths
        .iter()
        .map(|path| file_stamp(repo_root, path))
        .collect::<Result<Vec<_>>>()?;

    Ok(ReviewManifest { head_commit, files })
}

fn file_stamp(repo_root: &Path, relative: &str) -> Result<FileStamp> {
    let path = repo_root.join(relative);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };

    let len = metadata.as_ref().map(fs::Metadata::len);
    let modified_nanos = metadata
        .as_ref()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(system_time_nanos);
    let kind = metadata
        .as_ref()
        .map(|metadata| {
            let file_type = metadata.file_type();
            if file_type.is_symlink() {
                "symlink"
            } else if file_type.is_dir() {
                "directory"
            } else {
                "file"
            }
        })
        .unwrap_or("missing");
    let link_target = if kind == "symlink" {
        Some(fs::read_link(&path).with_context(|| format!("reading symlink {}", path.display()))?)
    } else {
        None
    };
    let content_hash = match (kind, len) {
        ("file", Some(len)) if len <= CONTENT_HASH_LIMIT => Some(hash_file(&path)?),
        _ => None,
    };

    Ok(FileStamp {
        path: relative.to_string(),
        len,
        modified_nanos,
        kind,
        link_target,
        content_hash,
    })
}

fn hash_file(path: &Path) -> Result<u64> {
    let mut file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = DefaultHasher::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("reading {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.write(&buffer[..read]);
    }
    Ok(hasher.finish())
}

fn system_time_nanos(time: SystemTime) -> Option<u128> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|value| value.as_nanos())
}

fn split_nul_paths(output: &[u8]) -> Vec<String> {
    output
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect()
}

fn run_git(repo_root: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&run_git_bytes(repo_root, args)?)
        .trim()
        .to_string())
}

fn run_git_bytes(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo_root)
        .output()
        .with_context(|| format!("failed to run git {}", args.join(" ")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git {} failed: {}", args.join(" "), stderr.trim());
    }

    Ok(output.stdout)
}

#[cfg(test)]
#[path = "../tests/unit/context_tests.rs"]
mod tests;
