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
4. Runs N reviewer agents in parallel with read-only instructions and limited tools.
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
Caboose runs Claude with plan mode, file-editing tools, and sub-agent tools
disabled. Claude can use `Read`, `Grep`, `Glob`, and `Bash` to inspect and test
the code. Caboose aborts if a reviewer changes any file in the review target.
Codex runs in its read-only sandbox.

Every reviewer, curator, validator, resolver, and repair agent receives a native
JSON schema. If Caboose still cannot parse a response, it scans earlier assistant
messages and any captured legacy `Write` payload, then tries two fresh repair
calls. Caboose saves the malformed output before it starts those calls. On Linux,
the files normally appear under `~/.local/state/caboose/failures/`; an error also
prints the exact path.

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
prompts. After Caboose prints the findings, Rust code appends a round built from
the typed review audit and atomically replaces the file. Each round records
reviewer evidence, accepted findings, rejected findings with reasons, and
validator verdicts. Existing bytes remain unchanged, so a coding agent can add
fixes, reasons, or `wontfix` decisions between rounds without losing them.

## Backends

| Backend | CLI invocation | Streaming |
|---------|---------------|-----------|
| Claude  | `claude -p --permission-mode dontAsk --tools Read,Grep,Glob,Bash --json-schema <schema>` | Real-time thinking + tool use |
| Codex   | `codex exec --sandbox read-only --ephemeral --output-schema <file>` | stderr passthrough |
