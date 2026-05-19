//! Backend model discovery helpers.

use std::process::Stdio;

use anyhow::{Context, Result};
use tokio::process::Command;

use crate::config::{Backend, Config};

pub async fn print_available(selected: Option<Backend>, cfg: &Config) -> Result<()> {
    let backends = match selected {
        Some(backend) => vec![backend],
        None => vec![Backend::Claude, Backend::Codex],
    };

    for (i, backend) in backends.iter().enumerate() {
        if i > 0 {
            println!();
        }

        match backend {
            Backend::Claude => print_claude(cfg).await?,
            Backend::Codex => print_codex(cfg).await?,
        }
    }

    Ok(())
}

async fn print_claude(cfg: &Config) -> Result<()> {
    println!("claude");
    println!(
        "  caboose default: {}",
        cfg.claude_model.as_deref().unwrap_or("backend default")
    );

    let help = command_help("claude", &["--help"]).await?;
    if let Some(block) = model_help_block(&help) {
        println!("  cli help: {}", block);
        let examples = quoted_fragments(&block);
        if !examples.is_empty() {
            println!("  examples:");
            for example in examples {
                println!("    {}", example);
            }
        }
    } else {
        println!("  cli help: no model-specific help found");
    }

    Ok(())
}

async fn print_codex(cfg: &Config) -> Result<()> {
    println!("codex");
    println!(
        "  caboose default: {}",
        cfg.codex
            .as_ref()
            .and_then(|c| c.model.as_deref())
            .unwrap_or("backend default")
    );

    let help = command_help("codex", &["exec", "--help"]).await?;
    if let Some(block) = model_help_block(&help) {
        println!("  cli help: {}", block);
    } else {
        println!("  cli help: no model-specific help found");
    }
    println!("  note: codex CLI does not expose an authoritative model list in --help");

    Ok(())
}

async fn command_help(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .await
        .with_context(|| format!("failed to run {program} {}", args.join(" ")))?;

    if !output.status.success() {
        anyhow::bail!("{program} {} exited with {}", args.join(" "), output.status);
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn model_help_block(help: &str) -> Option<String> {
    let lines: Vec<&str> = help.lines().collect();
    let start = lines.iter().position(|line| line.contains("--model"))?;

    let mut parts = vec![lines[start].trim().to_string()];
    for line in lines.iter().skip(start + 1) {
        if line.trim().is_empty() {
            break;
        }
        if line.starts_with("  -") || line.starts_with("      --") {
            break;
        }
        parts.push(line.trim().to_string());
    }

    Some(parts.join(" "))
}

fn quoted_fragments(line: &str) -> Vec<&str> {
    line.split('\'')
        .enumerate()
        .filter_map(|(i, part)| {
            if i % 2 == 1 && is_model_example(part) {
                Some(part)
            } else {
                None
            }
        })
        .collect()
}

fn is_model_example(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':'))
}
