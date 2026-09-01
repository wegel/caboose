use std::fs;

use super::{append, persist_in};

#[test]
fn saves_and_appends_a_private_failure_artifact() {
    let root = tempfile::tempdir().unwrap();
    let path = persist_in(root.path(), "reviewer [2]", "review", "bad output").unwrap();
    append(&path, "repair attempt 1", "still bad").unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("reviewer [2]"));
    assert!(content.contains("bad output"));
    assert!(content.contains("still bad"));
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .contains("reviewer--2")
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
