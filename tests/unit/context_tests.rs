use std::fs::{self, OpenOptions};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{CONTENT_HASH_LIMIT, gather_from};

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(repo)
        .status()
        .expect("git should run");
    assert!(status.success(), "git {} failed", args.join(" "));
}

fn repo() -> tempfile::TempDir {
    let repo = tempfile::tempdir().expect("temp repo");
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Test"]);
    git(repo.path(), &["config", "user.email", "test@example.com"]);
    fs::write(repo.path().join("tracked.txt"), "base\n").expect("base file");
    fs::write(repo.path().join("deleted.txt"), "delete me\n").expect("deleted file");
    fs::write(repo.path().join("renamed-old.txt"), "rename me\n").expect("renamed file");
    fs::write(repo.path().join(".gitignore"), "ignored.bin\n").expect("ignore file");
    git(
        repo.path(),
        &[
            "add",
            "tracked.txt",
            "deleted.txt",
            "renamed-old.txt",
            ".gitignore",
        ],
    );
    git(repo.path(), &["commit", "-qm", "base"]);
    git(repo.path(), &["branch", "base"]);
    repo
}

#[test]
fn gathers_committed_staged_unstaged_and_untracked_files() {
    let repo = repo();
    fs::write(repo.path().join("committed.txt"), "committed\n").expect("committed file");
    git(repo.path(), &["add", "committed.txt"]);
    git(repo.path(), &["commit", "-qm", "feature"]);
    fs::write(repo.path().join("staged.txt"), "staged\n").expect("staged file");
    git(repo.path(), &["add", "staged.txt"]);
    fs::write(repo.path().join("tracked.txt"), "unstaged\n").expect("unstaged file");
    fs::write(repo.path().join("untracked.txt"), "untracked\n").expect("untracked file");
    fs::remove_file(repo.path().join("deleted.txt")).expect("delete tracked file");
    fs::rename(
        repo.path().join("renamed-old.txt"),
        repo.path().join("renamed-new.txt"),
    )
    .expect("rename tracked file");

    let context = gather_from(repo.path(), "base").expect("gather context");

    assert_eq!(context.files_changed, 7);
    assert!(context.contains_path("committed.txt"));
    assert!(context.contains_path("deleted.txt"));
    assert!(context.contains_path("renamed-new.txt"));
    assert!(context.contains_path("renamed-old.txt"));
    assert!(context.contains_path("staged.txt"));
    assert!(context.contains_path("tracked.txt"));
    assert!(context.contains_path("untracked.txt"));
    assert!(context.stat.contains("?\tuntracked.txt"));
}

#[test]
fn detects_a_file_changed_during_review() {
    let repo = repo();
    fs::write(repo.path().join("tracked.txt"), "first\n").expect("first edit");

    let context = gather_from(repo.path(), "base").expect("gather context");
    fs::write(repo.path().join("tracked.txt"), "a longer second edit\n").expect("second edit");
    let result = context.ensure_unchanged();

    assert!(result.is_err());
}

#[test]
fn accepts_mtime_only_change_when_file_has_a_content_hash() {
    let repo = repo();
    let tracked = repo.path().join("tracked.txt");
    fs::write(&tracked, "reviewed contents\n").expect("edit tracked file");
    let context = gather_from(repo.path(), "base").expect("gather context");

    let original_mtime = fs::metadata(&tracked)
        .expect("tracked file metadata")
        .modified()
        .expect("tracked file mtime");
    fs::File::options()
        .write(true)
        .open(&tracked)
        .expect("open tracked file")
        .set_times(fs::FileTimes::new().set_modified(original_mtime + Duration::from_secs(60)))
        .expect("change tracked file mtime");

    assert!(context.ensure_unchanged().is_ok());
}

#[test]
fn rejects_mtime_only_change_when_file_is_too_large_to_hash() {
    let repo = repo();
    let tracked = repo.path().join("tracked.txt");
    OpenOptions::new()
        .write(true)
        .open(&tracked)
        .expect("open tracked file")
        .set_len(CONTENT_HASH_LIMIT + 1)
        .expect("make tracked file sparse");
    let context = gather_from(repo.path(), "base").expect("gather context");

    let original_mtime = fs::metadata(&tracked)
        .expect("tracked file metadata")
        .modified()
        .expect("tracked file mtime");
    fs::File::options()
        .write(true)
        .open(&tracked)
        .expect("open tracked file")
        .set_times(fs::FileTimes::new().set_modified(original_mtime + Duration::from_secs(60)))
        .expect("change tracked file mtime");

    assert!(context.ensure_unchanged().is_err());
}

#[cfg(unix)]
#[test]
fn large_untracked_file_is_recorded_without_reading_its_contents() {
    let repo = repo();
    let large = repo.path().join("large.bin");
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&large)
        .expect("large sparse file")
        .set_len(30 * 1024 * 1024 * 1024)
        .expect("set sparse file length");

    let context = gather_from(repo.path(), "base").expect("gather context");

    assert_eq!(context.files_changed, 1);
    assert!(context.contains_path("large.bin"));
    let stamp = context
        .manifest
        .files
        .iter()
        .find(|stamp| stamp.path == "large.bin")
        .expect("large file stamp");
    assert_eq!(stamp.len, Some(30 * 1024 * 1024 * 1024));
    assert!(stamp.content_hash.is_none());
}

#[cfg(unix)]
#[test]
fn large_tracked_file_is_recorded_without_reading_its_contents() {
    let repo = repo();
    OpenOptions::new()
        .write(true)
        .open(repo.path().join("tracked.txt"))
        .expect("tracked sparse file")
        .set_len(30 * 1024 * 1024 * 1024)
        .expect("set sparse file length");

    let context = gather_from(repo.path(), "base").expect("gather context");

    assert_eq!(context.files_changed, 1);
    let stamp = context
        .manifest
        .files
        .iter()
        .find(|stamp| stamp.path == "tracked.txt")
        .expect("tracked file stamp");
    assert_eq!(stamp.len, Some(30 * 1024 * 1024 * 1024));
    assert!(stamp.content_hash.is_none());
}

#[test]
fn ignored_file_is_not_part_of_the_review_target() {
    let repo = repo();
    fs::write(repo.path().join("ignored.bin"), "ignored\n").expect("ignored file");

    let context = gather_from(repo.path(), "base").expect("gather context");

    assert!(!context.has_changes());
    assert!(!context.contains_path("ignored.bin"));
}
