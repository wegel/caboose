//! Agent-agnostic code review CLI with quorum consensus.

mod colors;
mod config;
mod consolidate;
mod context;
mod external;
mod models;
mod output;
mod prompt;
mod quorum;
mod stream;

use anyhow::Result;
use clap::Parser;

use crate::config::Backend;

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

    /// Show model information for the selected backend and exit.
    #[arg(long)]
    list_models: bool,

    /// Skip the pre-review brief generation pass.
    #[arg(long)]
    no_brief: bool,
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
    let base_branch = cli.base.unwrap_or_else(|| cfg.review.base_branch.clone());
    let model = cli.model.or(match backend {
        Backend::Claude => cfg.claude_model.clone(),
        Backend::Codex => cfg.codex.as_ref().and_then(|c| c.model.clone()),
    });
    // --- Gather git context ---

    eprintln!();
    eprintln!(
        "  {} {}",
        colors::dim("base"),
        colors::info(&format!("{base_branch}..HEAD"))
    );
    let ctx = context::gather(&base_branch)?;
    if ctx.diff.is_empty() {
        eprintln!("  {}", colors::dim("No changes found."));
        return Ok(());
    }
    eprintln!(
        "  {} {} file{} on {}",
        colors::dim("diff"),
        ctx.files_changed,
        if ctx.files_changed == 1 { "" } else { "s" },
        colors::bold(&ctx.branch_name),
    );

    let external_context = external::gather(&cfg, &ctx).await;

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
    };

    // --- Build review brief ---

    let review_brief = if cfg.review.brief && !cli.no_brief {
        eprintln!("  {} generating review brief...", colors::dim("brief"));
        let brief_prompt = prompt::build_brief(&ctx, &external_context);
        quorum::run_single(&brief_prompt, &agent).await?
    } else {
        "No generated review brief was provided.".to_string()
    };

    // --- Run quorum review ---

    let review_prompt = prompt::build_review(&ctx, &external_context, &review_brief);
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
    let raw_reviews = quorum::run(quorum_size, &review_prompt, &agent).await?;

    // --- Consolidate ---

    let raw_texts: Vec<String> = raw_reviews.iter().map(|r| r.text.clone()).collect();

    if quorum_size > 1 {
        eprintln!();
        eprintln!("  {} cross-validating...", colors::dim("quorum"));
    }
    let findings = if quorum_size == 1 {
        consolidate::parse_findings(&raw_texts[0])?
    } else {
        let prompt =
            prompt::build_consolidation(&ctx, &raw_texts, &external_context, &review_brief);
        let consolidated = quorum::run_single(&prompt, &agent).await?;
        consolidate::parse_findings(&consolidated)?
    };

    // --- Output ---

    output::print_review(&findings, &ctx);
    Ok(())
}
