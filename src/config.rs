//! Configuration loading from `~/.config/caboose/config.toml`.

use std::fmt;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::Deserialize;

// --- Public types ---

/// Which agent CLI to invoke for reviews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Claude,
    Codex,
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Claude => write!(f, "claude"),
            Self::Codex => write!(f, "codex"),
        }
    }
}

/// Claude's reasoning effort for each reviewer and curator call.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ClaudeEffort {
    Low,
    Medium,
    High,
    Xhigh,
    #[default]
    Max,
}

impl fmt::Display for ClaudeEffort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Low => write!(f, "low"),
            Self::Medium => write!(f, "medium"),
            Self::High => write!(f, "high"),
            Self::Xhigh => write!(f, "xhigh"),
            Self::Max => write!(f, "max"),
        }
    }
}

/// Top-level configuration.
#[derive(Deserialize)]
pub struct Config {
    #[serde(default)]
    pub agent: AgentSection,
    #[serde(default)]
    pub review: ReviewSection,
    #[serde(default)]
    pub context: ContextSection,
    pub claude: Option<ClaudeSection>,
    pub codex: Option<CodexSection>,

    /// Pre-resolved Claude defaults (avoids repeated Option unwrapping).
    #[serde(skip)]
    pub claude_max_turns: usize,
    #[serde(skip)]
    pub claude_model: Option<String>,
    #[serde(skip)]
    pub claude_effort: ClaudeEffort,
}

/// Agent backend selection.
#[derive(Deserialize)]
pub struct AgentSection {
    #[serde(default = "default_backend")]
    pub backend: Backend,
}

/// Review parameters.
#[derive(Deserialize)]
pub struct ReviewSection {
    #[serde(default = "default_quorum")]
    pub quorum: usize,
    #[serde(default = "default_base_branch")]
    pub base_branch: String,
    #[serde(default = "default_review_brief")]
    pub brief: bool,
    #[serde(default = "default_max_iterations")]
    pub max_iterations: usize,
    pub ledger: Option<PathBuf>,
}

/// External context providers.
#[derive(Default, Deserialize)]
pub struct ContextSection {
    #[serde(default)]
    pub github: GithubContextSection,
    #[serde(default)]
    pub jira: JiraContextSection,
}

/// GitHub context collected through the GitHub CLI.
#[derive(Deserialize)]
pub struct GithubContextSection {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_github_command")]
    pub command: String,
}

/// Jira context collected through a user-configured command.
#[derive(Default, Deserialize)]
pub struct JiraContextSection {
    #[serde(default)]
    pub enabled: bool,
    pub issue_command: Option<String>,
}

/// Claude-specific overrides.
#[derive(Deserialize)]
pub struct ClaudeSection {
    #[serde(default = "default_claude_model")]
    pub model: Option<String>,
    #[serde(default = "default_max_turns")]
    pub max_turns: usize,
    #[serde(default = "default_effort")]
    pub effort: ClaudeEffort,
}

/// Codex-specific overrides.
#[derive(Deserialize)]
pub struct CodexSection {
    pub model: Option<String>,
}

// --- Public API ---

impl Config {
    /// Load config from `~/.config/caboose/config.toml`, falling back to defaults.
    pub fn load() -> Result<Self> {
        let path = config_path();
        let mut cfg: Self = if path.exists() {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            toml::from_str(&content).with_context(|| format!("parsing {}", path.display()))?
        } else {
            toml::from_str("").expect("empty config should parse")
        };
        cfg.claude_max_turns = cfg
            .claude
            .as_ref()
            .map(|c| c.max_turns)
            .unwrap_or(default_max_turns());
        cfg.claude_model = cfg
            .claude
            .as_ref()
            .and_then(|c| c.model.clone())
            .or_else(default_claude_model);
        cfg.claude_effort = cfg
            .claude
            .as_ref()
            .map(|c| c.effort)
            .unwrap_or_else(default_effort);
        Ok(cfg)
    }
}

// --- Defaults ---

fn default_backend() -> Backend {
    Backend::Claude
}
fn default_quorum() -> usize {
    3
}
fn default_base_branch() -> String {
    "origin/main".to_string()
}
fn default_review_brief() -> bool {
    true
}
fn default_max_iterations() -> usize {
    3
}
fn default_github_command() -> String {
    "gh pr view --json number,title,body,state,author,url,comments,reviews".to_string()
}
fn default_claude_model() -> Option<String> {
    Some("sonnet".to_string())
}
fn default_max_turns() -> usize {
    40
}
fn default_effort() -> ClaudeEffort {
    ClaudeEffort::Max
}

impl Default for AgentSection {
    fn default() -> Self {
        Self {
            backend: default_backend(),
        }
    }
}

impl Default for ReviewSection {
    fn default() -> Self {
        Self {
            quorum: default_quorum(),
            base_branch: default_base_branch(),
            brief: default_review_brief(),
            max_iterations: default_max_iterations(),
            ledger: None,
        }
    }
}

impl Default for GithubContextSection {
    fn default() -> Self {
        Self {
            enabled: false,
            command: default_github_command(),
        }
    }
}

// --- Private helpers ---

fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("caboose")
        .join("config.toml")
}
