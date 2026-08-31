# caboose

Agent-agnostic code review CLI with quorum consensus.

Reviews committed and uncommitted changes by running independent staff-engineer
passes in parallel. A curator groups their evidence and sends disputed findings
to fresh validators before Caboose prints anything.

## Install

```bash
cargo install --path .
```

## Usage

```bash
# Review current branch vs origin/main (3 passes, Sonnet)
caboose

# Single pass, faster
caboose --quorum 1

# Use Codex instead of Claude
caboose --backend codex

# Override Claude's turn budget for one run
caboose --max-turns 20

# Override Claude's reasoning effort
caboose --effort max

# Limit targeted validation rounds
caboose --max-iterations 2

# Read and update a Markdown review ledger
caboose --ledger .caboose/review-ledger.md

# Skip the generated review brief
caboose --no-brief

# Show backend model info
caboose --list-models

# Override model and base branch
caboose --model opus --base develop
```

## How it works

1. Finds the exact merge-base commit.
2. Includes committed, staged, unstaged, deleted, renamed, and untracked files.
3. Captures a lightweight file manifest without copying or hashing large files.
4. Runs N read-only reviewer agents in parallel.
5. Gives their complete evidence to a curator.
6. Runs fresh validators for singleton High or Critical findings and conflicting reports.
7. Repeats targeted checks for up to `max_iterations` rounds.
8. Verifies that the live review target did not change while agents ran.
9. Prints only confirmed findings.

Each reviewer reads files, follows imports, and checks direct callers and types.
For tracked files, reviewers list paths against the exact merge base, check file
sizes, and diff ordinary files one at a time. They also inspect files returned by
`git ls-files --others --exclude-standard`; every line in an untracked file
belongs to the review.

Caboose reviews the live checkout. It does not copy the checkout or create a
worktree for each reviewer. For a large changed file, Caboose records the path,
size, and timestamps but does not hash, copy, or load the contents. Reviewer
prompts tell agents to inspect only bounded sections when that file matters.

## Configuration

Optional config at `~/.config/caboose/config.toml`:

```toml
[agent]
backend = "claude"   # "claude" or "codex"

[review]
quorum = 3           # parallel review passes
base_branch = "origin/main"
brief = true
max_iterations = 3
# ledger = ".caboose/review-ledger.md"

[context.github]
enabled = false
# command = "gh pr view --json number,title,body,state,author,url,comments,reviews"

[context.jira]
enabled = false
# issue_command = "acli jira issue view {key}"

[claude]
# model = "sonnet"
max_turns = 40
effort = "max"

[codex]
# model = "gpt-5.4"
```

`--max-turns` is a CLI override for Claude runs. Without it, caboose uses the
configured Claude `max_turns` value and adds a small diff-size adjustment.
Codex CLI currently does not expose a supported turn-limit option, so caboose
ignores `--max-turns` when `--backend codex` is selected.

`--effort` overrides Claude's reasoning effort. Caboose defaults to `max`.
Caboose runs Claude in plan mode and Codex in a read-only sandbox so reviewers
cannot edit the live checkout.

`--list-models` prints the caboose default model plus the installed backend
CLI's model help text. Claude currently exposes aliases and an example full
model name in `--help`; Codex does not expose an authoritative model list.

External context providers are opt-in. When GitHub context is enabled, caboose
runs the configured `gh` command once and injects the resulting PR metadata,
comments, and reviews into every reviewer prompt. When Jira context is enabled,
caboose detects issue keys like `ABC-123` from the branch and GitHub context,
runs `issue_command` once per key with `{key}` substituted, and injects the
output into reviewer and curator prompts.

By default, caboose runs one pre-review pass that extracts sourced facts from
external context and the ledger. Every reviewer receives those facts but builds
its own review plan. Use `--no-brief` or `brief = false` to skip that extra pass.

When `--ledger <path>` or `review.ledger` is set, caboose reads that Markdown
ledger before each review and injects it into reviewer, curator, and validator
prompts. After Caboose prints the findings, it asks the configured agent to write
the complete updated ledger from `prompts/ledger.md`. Each round records reviewer
evidence, accepted findings, rejected findings with reasons, and validator
verdicts. A coding agent can edit the file between rounds to record fixes or
rejections.

## Backends

| Backend | CLI invocation | Streaming |
|---------|---------------|-----------|
| Claude  | `claude -p --permission-mode plan --effort <level>` | Real-time thinking + tool use |
| Codex   | `codex exec --sandbox read-only --ephemeral` | stderr passthrough |
