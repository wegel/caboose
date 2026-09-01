use std::path::PathBuf;

use super::claude_command;
use crate::config::Backend;
use crate::quorum::AgentConfig;

#[test]
fn claude_structured_calls_disable_plan_and_edit_tools() {
    let cfg = AgentConfig {
        backend: Backend::Claude,
        model: Some("claude-opus-4-8".to_string()),
        max_turns: 100,
        effort: Some("high".to_string()),
        workdir: PathBuf::from("/tmp/example"),
    };
    let command = claude_command(&cfg, Some(r#"{"type":"object"}"#));
    let args = command
        .as_std()
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();

    assert!(has_pair(&args, "--permission-mode", "dontAsk"));
    assert!(has_pair(&args, "--tools", "Read,Grep,Glob,Bash"));
    assert!(has_pair(&args, "--json-schema", r#"{"type":"object"}"#));
    assert!(args.iter().any(|arg| arg.contains("EnterPlanMode")));
    assert!(!args.iter().any(|arg| arg == "plan"));
}

fn has_pair(args: &[String], option: &str, value: &str) -> bool {
    args.windows(2)
        .any(|pair| pair[0] == option && pair[1] == value)
}
