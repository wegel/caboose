//! Prompt template rendering for review and consolidation passes.

use crate::context::GitContext;
use crate::external::ExternalContext;

// --- Compiled-in templates ---

const REVIEW_TEMPLATE: &str = include_str!("../prompts/review.md");
const CONSOLIDATION_TEMPLATE: &str = include_str!("../prompts/consolidate.md");

// --- Public API ---

/// Render the review prompt with the branch diff injected.
pub fn build_review(ctx: &GitContext, external: &ExternalContext) -> String {
    REVIEW_TEMPLATE
        .replace("{{BRANCH}}", &ctx.branch_name)
        .replace("{{BASE}}", &ctx.base_branch)
        .replace("{{STAT}}", &ctx.stat)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{DIFF}}", &ctx.diff)
}

/// Render the consolidation prompt with all raw reviewer outputs.
pub fn build_consolidation(raw_reviews: &[String], external: &ExternalContext) -> String {
    let mut block = String::new();
    for (i, review) in raw_reviews.iter().enumerate() {
        block.push_str(&format!("--- REVIEWER {} ---\n{}\n\n", i + 1, review));
    }
    CONSOLIDATION_TEMPLATE
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEWS}}", &block)
}
