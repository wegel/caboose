//! Prompt rendering for the evidence-based review loop.

use crate::context::GitContext;
use crate::external::ExternalContext;

const REVIEW_TEMPLATE: &str = include_str!("../prompts/review.md");
const BRIEF_TEMPLATE: &str = include_str!("../prompts/brief.md");
const TRIAGE_TEMPLATE: &str = include_str!("../prompts/consolidate.md");
const VALIDATE_TEMPLATE: &str = include_str!("../prompts/validate.md");
const RESOLVE_TEMPLATE: &str = include_str!("../prompts/resolve.md");
const REPAIR_TEMPLATE: &str = include_str!("../prompts/repair.md");
const LEDGER_TEMPLATE: &str = include_str!("../prompts/ledger.md");

pub fn build_brief(ctx: &GitContext, external: &ExternalContext, ledger: &str) -> String {
    render_target(BRIEF_TEMPLATE, ctx)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEW_LEDGER}}", ledger)
}

pub fn build_review(
    ctx: &GitContext,
    external: &ExternalContext,
    brief: &str,
    ledger: &str,
) -> String {
    render_target(REVIEW_TEMPLATE, ctx)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEW_BRIEF}}", brief)
        .replace("{{REVIEW_LEDGER}}", ledger)
}

pub fn build_triage(
    ctx: &GitContext,
    reports_json: &str,
    external: &ExternalContext,
    brief: &str,
    ledger: &str,
) -> String {
    render_target(TRIAGE_TEMPLATE, ctx)
        .replace("{{EXTERNAL_CONTEXT}}", external.as_prompt_text())
        .replace("{{REVIEW_BRIEF}}", brief)
        .replace("{{REVIEW_LEDGER}}", ledger)
        .replace("{{REVIEWS}}", reports_json)
}

pub fn build_validation(
    ctx: &GitContext,
    requests_json: &str,
    brief: &str,
    ledger: &str,
) -> String {
    render_target(VALIDATE_TEMPLATE, ctx)
        .replace("{{REVIEW_BRIEF}}", brief)
        .replace("{{REVIEW_LEDGER}}", ledger)
        .replace("{{REQUESTS}}", requests_json)
}

pub fn build_resolution(ctx: &GitContext, triage_json: &str, validations_json: &str) -> String {
    render_target(RESOLVE_TEMPLATE, ctx)
        .replace("{{TRIAGE}}", triage_json)
        .replace("{{VALIDATIONS}}", validations_json)
}

pub fn build_repair(kind: &str, raw: &str, error: &str, schema: &str) -> String {
    REPAIR_TEMPLATE
        .replace("{{KIND}}", kind)
        .replace("{{ERROR}}", error)
        .replace("{{SCHEMA}}", schema)
        .replace("{{RAW_OUTPUT}}", raw)
}

pub fn build_ledger(
    ctx: &GitContext,
    existing_ledger: &str,
    audit_json: &str,
    command: &str,
    brief: &str,
) -> String {
    render_target(LEDGER_TEMPLATE, ctx)
        .replace("{{EXISTING_LEDGER}}", existing_ledger)
        .replace("{{REVIEW_AUDIT_JSON}}", audit_json)
        .replace("{{COMMAND}}", command)
        .replace("{{REVIEW_BRIEF}}", brief)
}

fn render_target(template: &str, ctx: &GitContext) -> String {
    template
        .replace("{{BRANCH}}", &ctx.branch_name)
        .replace("{{BASE}}", &ctx.base_branch)
        .replace("{{MERGE_BASE}}", &ctx.merge_base)
        .replace("{{HEAD}}", &ctx.head_commit)
        .replace("{{STAT}}", &ctx.stat)
}
