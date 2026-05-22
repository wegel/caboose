//! External review context from GitHub and Jira.

use std::process::Stdio;

use anyhow::{Context, Result};
use regex::Regex;
use serde_json::Value;
use tokio::process::Command;

use crate::config::Config;
use crate::context::GitContext;

const EMPTY_CONTEXT: &str = "No external GitHub or Jira context was provided.";

/// Context rendered into each reviewer and consolidation prompt.
pub struct ExternalContext {
    rendered: String,
}

impl ExternalContext {
    pub fn empty() -> Self {
        Self {
            rendered: EMPTY_CONTEXT.to_string(),
        }
    }

    pub fn as_prompt_text(&self) -> &str {
        &self.rendered
    }
}

/// Gather all enabled external context once so every reviewer sees identical evidence.
pub async fn gather(cfg: &Config, ctx: &GitContext) -> ExternalContext {
    let mut sections = Vec::new();
    let mut search_text = ctx.branch_name.clone();

    if cfg.context.github.enabled {
        match gather_github(&cfg.context.github.command).await {
            Ok(Some(github)) => {
                search_text.push('\n');
                search_text.push_str(&github);
                sections.push(("GitHub", github));
            }
            Ok(None) => {}
            Err(e) => sections.push(("GitHub", format!("Unavailable: {e:#}"))),
        }
    }

    if cfg.context.jira.enabled {
        match gather_jira(cfg, &search_text).await {
            Ok(Some(jira)) => sections.push(("Jira", jira)),
            Ok(None) => sections.push(("Jira", "No issue keys found.".to_string())),
            Err(e) => sections.push(("Jira", format!("Unavailable: {e:#}"))),
        }
    }

    if sections.is_empty() {
        return ExternalContext::empty();
    }

    let mut rendered = String::new();
    for (title, body) in sections {
        rendered.push_str(&format!("### {title}\n{}\n\n", body.trim()));
    }

    ExternalContext {
        rendered: rendered.trim().to_string(),
    }
}

async fn gather_github(command: &str) -> Result<Option<String>> {
    let output = run_shell(command)
        .await
        .with_context(|| format!("running GitHub context command `{command}`"))?;
    if output.trim().is_empty() {
        return Ok(None);
    }

    Ok(Some(render_github(&output)))
}

async fn gather_jira(cfg: &Config, search_text: &str) -> Result<Option<String>> {
    let Some(command_template) = cfg.context.jira.issue_command.as_deref() else {
        return Ok(Some(
            "Jira is enabled, but context.jira.issue_command is not configured.".to_string(),
        ));
    };

    let keys = issue_keys(search_text)?;
    if keys.is_empty() {
        return Ok(None);
    }

    let mut rendered = String::new();
    for key in keys {
        let command = command_template.replace("{key}", &key);
        let output = run_shell(&command)
            .await
            .with_context(|| format!("running Jira context command `{command}`"))?;
        if !rendered.is_empty() {
            rendered.push_str("\n\n");
        }
        rendered.push_str(&format!("#### {key}\n{}", output.trim()));
    }

    Ok(Some(rendered))
}

fn render_github(output: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(output) else {
        return output.trim().to_string();
    };

    let mut rendered = String::new();
    push_json_field(&mut rendered, &value, "number", "PR");
    push_json_field(&mut rendered, &value, "title", "Title");
    push_json_field(&mut rendered, &value, "state", "State");
    push_json_field(&mut rendered, &value, "url", "URL");
    push_json_field(&mut rendered, &value, "body", "Body");
    push_json_array(&mut rendered, &value, "reviews", "Reviews");
    push_json_array(&mut rendered, &value, "comments", "Comments");

    if rendered.trim().is_empty() {
        output.trim().to_string()
    } else {
        rendered.trim().to_string()
    }
}

fn push_json_field(rendered: &mut String, value: &Value, key: &str, label: &str) {
    let Some(field) = value.get(key) else {
        return;
    };

    let text = match field {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return,
    };

    if !text.is_empty() {
        rendered.push_str(&format!("{label}: {text}\n"));
    }
}

fn push_json_array(rendered: &mut String, value: &Value, key: &str, label: &str) {
    let Some(items) = value.get(key).and_then(Value::as_array) else {
        return;
    };
    if items.is_empty() {
        return;
    }

    rendered.push_str(&format!("\n{label}:\n"));
    for item in items {
        rendered.push_str("- ");
        rendered.push_str(&summarize_json_item(item));
        rendered.push('\n');
    }
}

fn summarize_json_item(item: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(author) = item
        .get("author")
        .and_then(|a| a.get("login").or_else(|| a.get("name")))
        .and_then(Value::as_str)
    {
        parts.push(author.to_string());
    }
    if let Some(state) = item.get("state").and_then(Value::as_str) {
        parts.push(state.to_string());
    }
    if let Some(body) = item.get("body").and_then(Value::as_str) {
        parts.push(body.trim().replace('\n', " "));
    }

    if parts.is_empty() {
        item.to_string()
    } else {
        parts.join(": ")
    }
}

fn issue_keys(text: &str) -> Result<Vec<String>> {
    let regex = Regex::new(r"\b[A-Z][A-Z0-9]+-\d+\b")?;
    let mut keys = Vec::new();
    for key in regex.find_iter(text).map(|m| m.as_str().to_string()) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    Ok(keys)
}

async fn run_shell(command: &str) -> Result<String> {
    let output = Command::new("sh")
        .args(["-c", command])
        .stdin(Stdio::null())
        .output()
        .await
        .with_context(|| format!("failed to spawn `{command}`"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("command exited with {}: {}", output.status, stderr.trim());
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
