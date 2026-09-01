//! Agent-agnostic code review CLI with quorum consensus.

mod agent;
mod agent_trace;
mod colors;
mod config;
mod consolidate;
mod context;
mod contracts;
mod external;
mod failure;
mod json_extract;
mod ledger;
mod models;
mod output;
mod pipeline;
mod prompt;
mod quorum;
mod recovery;
mod stream;

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Parser;

use crate::config::{Backend, ClaudeEffort};

// --- CLI definition ---

#[derive(Parser)]
#[command(
    name = "caboose",
    about = "Agent-agnostic code review with quorum consensus"
)]
struct Cli {
    /// Base branch to diff against.
    #[arg(long)]
    base: Option<String>,

    /// Number of parallel review passes.
    #[arg(long)]
    quorum: Option<usize>,

    /// Agent backend: "claude" or "codex".
    #[arg(long, value_enum)]
    backend: Option<Backend>,

    /// Model override for the agent.
    #[arg(long)]
    model: Option<String>,

    /// Maximum agent turns for this run.
    #[arg(long)]
    max_turns: Option<usize>,

    /// Claude reasoning effort for every review stage.
    #[arg(long, value_enum)]
    effort: Option<ClaudeEffort>,

    /// Maximum targeted validation rounds.
    #[arg(long)]
    max_iterations: Option<usize>,

    /// Show model information for the selected backend and exit.
    #[arg(long)]
    list_models: bool,

    /// Skip the pre-review brief generation pass.
    #[arg(long)]
    no_brief: bool,

    /// Markdown ledger to read before review and update after review.
    #[arg(long)]
    ledger: Option<PathBuf>,

    /// Ignore the configured review ledger for this run.
    #[arg(long)]
    no_ledger: bool,
}

// --- Entry point ---

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = config::Config::load()?;

    if cli.list_models {
        models::print_available(cli.backend, &cfg).await?;
        return Ok(());
    }

    let backend = cli.backend.unwrap_or(cfg.agent.backend);
    let quorum_size = cli.quorum.unwrap_or(cfg.review.quorum);
    if !(1..=5).contains(&quorum_size) {
        bail!("review quorum must be between 1 and 5");
    }
    let max_iterations = cli.max_iterations.unwrap_or(cfg.review.max_iterations);
    if !(1..=5).contains(&max_iterations) {
        bail!("max validation iterations must be between 1 and 5");
    }
    let base_branch = cli.base.unwrap_or_else(|| cfg.review.base_branch.clone());
    let ledger_path = if cli.no_ledger {
        None
    } else {
        cli.ledger.or(cfg.review.ledger.clone())
    };
    let model = cli.model.or(match backend {
        Backend::Claude => cfg.claude_model.clone(),
        Backend::Codex => cfg.codex.as_ref().and_then(|c| c.model.clone()),
    });
    // --- Gather git context ---

    eprintln!();
    eprintln!("  {} {}", colors::dim("base"), colors::info(&base_branch));
    let ctx = context::gather(&base_branch)?;
    if !ctx.has_changes() {
        eprintln!("  {}", colors::dim("No changes found."));
        return Ok(());
    }
    eprintln!(
        "  {} {}",
        colors::dim("target"),
        colors::info(&format!("{}..working-tree", ctx.merge_base))
    );
    eprintln!(
        "  {} {} file{} on {}",
        colors::dim("diff"),
        ctx.files_changed,
        if ctx.files_changed == 1 { "" } else { "s" },
        colors::bold(&ctx.branch_name),
    );

    let external_context = external::gather(&cfg, &ctx).await;
    let review_ledger = ledger::read_optional(ledger_path.as_deref())?;
    if let Some(path) = ledger_path.as_deref() {
        eprintln!("  {} {}", colors::dim("ledger"), path.display());
    }

    // Scale max_turns to diff size: base + ~1 turn per file (for Read calls).
    let max_turns = if let Some(max_turns) = cli.max_turns {
        if backend == Backend::Codex {
            eprintln!(
                "  {} codex CLI does not support max-turns; ignoring {}",
                colors::warn("!"),
                colors::dim(&format!("--max-turns {max_turns}")),
            );
            10
        } else {
            max_turns
        }
    } else {
        let base_turns = match backend {
            Backend::Claude => cfg.claude_max_turns,
            Backend::Codex => 10,
        };
        base_turns + ctx.files_changed
    };

    let agent = quorum::AgentConfig {
        backend,
        model,
        max_turns,
        effort: match backend {
            Backend::Claude => Some(cli.effort.unwrap_or(cfg.claude_effort).to_string()),
            Backend::Codex => {
                if cli.effort.is_some() {
                    eprintln!(
                        "  {} --effort applies only to the Claude backend",
                        colors::warn("!")
                    );
                }
                None
            }
        },
        workdir: ctx.repo_root.clone(),
    };

    // --- Build review brief ---

    let review_brief = if cfg.review.brief && !cli.no_brief {
        eprintln!("  {} generating review brief...", colors::dim("brief"));
        let brief_prompt = prompt::build_brief(&ctx, &external_context, &review_ledger);
        quorum::run_single(&brief_prompt, &agent).await?
    } else {
        "No generated review brief was provided.".to_string()
    };
    ctx.ensure_unchanged()?;

    // --- Run quorum review ---

    let review_prompt =
        prompt::build_review(&ctx, &external_context, &review_brief, &review_ledger);
    eprintln!();
    eprintln!("--- caboose review prompt ---");
    eprintln!("{review_prompt}");
    eprintln!("--- end caboose review prompt ---");

    let model_label = agent.model.as_deref().unwrap_or("default");
    eprintln!(
        "  {} {} pass{} · {} · {}",
        colors::dim("agent"),
        quorum_size,
        if quorum_size == 1 { "" } else { "es" },
        colors::info(&backend.to_string()),
        colors::dim(model_label),
    );
    eprintln!();
    let result = pipeline::run(
        &ctx,
        &external_context,
        &review_brief,
        &review_ledger,
        quorum_size,
        max_iterations,
        &agent,
    )
    .await?;
    ctx.ensure_unchanged()?;

    // --- Output ---

    output::print_review(&result.findings, &ctx);
    if let Some(path) = ledger_path.as_deref() {
        eprintln!("  {} updating review ledger...", colors::dim("ledger"));
        let command = std::env::args().collect::<Vec<_>>().join(" ");
        let metadata = ledger::RoundMetadata {
            branch: &ctx.branch_name,
            base: &ctx.base_branch,
            merge_base: &ctx.merge_base,
            head: &ctx.head_commit,
            command: &command,
        };
        let current_ledger = ledger::read_optional(Some(path))?;
        ledger::append_round(path, &current_ledger, &result.audit, &metadata)?;
        eprintln!("  {} wrote {}", colors::ok("✓"), path.display());
    }
    Ok(())
}
