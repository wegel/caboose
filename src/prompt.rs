//! Prompt template rendering for review and consolidation passes.

use crate::context::GitContext;
use crate::external::ExternalContext;

// --- Compiled-in templates ---

const REVIEW_TEMPLATE: &str = include_str!("../prompts/review.md");
const BRIEF_TEMPLATE: &str = include_str!("../prompts/brief.md");
const CONSOLIDATION_TEMPLATE: &str = include_str!("../prompts/consolidate.md");

// --- Public API ---

/// Render the prompt used to generate a shared review brief.
pub fn build_brief(ctx: &GitContext, external: &ExternalContext) -> String {
    BRIEF_TEMPLATE
        .replace("{{BRANCH}}", &ctx.branch_name)
        .replace("{{BASE}}", &ctx.base_branch)
        .replace("{{STAT}}", &ctx.stat)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{DIFF}}", &ctx.diff)
}

/// Render the review prompt with the branch diff injected.
pub fn build_review(ctx: &GitContext, external: &ExternalContext, brief: &str) -> String {
    REVIEW_TEMPLATE
        .replace("{{BRANCH}}", &ctx.branch_name)
        .replace("{{BASE}}", &ctx.base_branch)
        .replace("{{STAT}}", &ctx.stat)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEW_BRIEF}}", brief)
        .replace("{{DIFF}}", &ctx.diff)
}

/// Render the consolidation prompt with all raw reviewer outputs.
pub fn build_consolidation(
    ctx: &GitContext,
    raw_reviews: &[String],
    external: &ExternalContext,
    brief: &str,
) -> String {
    let mut block = String::new();
    for (i, review) in raw_reviews.iter().enumerate() {
        block.push_str(&format!("--- REVIEWER {} ---\n{}\n\n", i + 1, review));
    }
    CONSOLIDATION_TEMPLATE
        .replace("{{STAT}}", &ctx.stat)
        .replace("{{DIFF}}", &ctx.diff)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEW_BRIEF}}", brief)
        .replace("{{REVIEWS}}", &block)
}
