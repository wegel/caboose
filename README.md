# caboose

Agent-agnostic code review CLI with quorum consensus.

Reviews your branch's changes by running multiple independent review passes in
parallel, then cross-validating findings to filter false positives. Works with
any coding agent that has a CLI.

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

# Skip the generated review brief
caboose --no-brief

# Show backend model info
caboose --list-models

# Override model and base branch
caboose --model opus --base develop
```

## How it works

1. `git merge-base --fork-point` + `git diff` to get your branch's changes
2. Spawns N parallel agent subprocesses, each reviewing independently
3. If N > 1, runs a consolidation pass to cross-validate and deduplicate
4. Prints findings to terminal grouped by severity

Each reviewer has full repo access — they read files, follow imports, and check
types, not just the raw diff.

## Configuration

Optional config at `~/.config/caboose/config.toml`:

```toml
[agent]
backend = "claude"   # "claude" or "codex"

[review]
quorum = 3           # parallel review passes
base_branch = "origin/main"
brief = true

[context.github]
enabled = false
# command = "gh pr view --json number,title,body,state,author,url,comments,reviews"

[context.jira]
enabled = false
# issue_command = "acli jira issue view {key}"

[claude]
# model = "sonnet"
max_turns = 10

[codex]
# model = "gpt-5.4"
```

`--max-turns` is a CLI override for Claude runs. Without it, caboose uses the
configured Claude `max_turns` value and adds a small diff-size adjustment.
Codex CLI currently does not expose a supported turn-limit option, so caboose
ignores `--max-turns` when `--backend codex` is selected.

`--list-models` prints the caboose default model plus the installed backend
CLI's model help text. Claude currently exposes aliases and an example full
model name in `--help`; Codex does not expose an authoritative model list.

External context providers are opt-in. When GitHub context is enabled, caboose
runs the configured `gh` command once and injects the resulting PR metadata,
comments, and reviews into every reviewer prompt. When Jira context is enabled,
caboose detects issue keys like `ABC-123` from the branch and GitHub context,
runs `issue_command` once per key with `{key}` substituted, and injects the
output into every reviewer and consolidation prompt.

By default, caboose runs one pre-review model pass to turn the diff plus external
context into a shared review brief. Every reviewer receives that same brief so
they verify the PR goal, requirements, risk areas, related-file omissions, and
test coverage consistently. Use `--no-brief` or `brief = false` to skip that
extra pass.

## Backends

| Backend | CLI invocation | Streaming |
|---------|---------------|-----------|
| Claude  | `claude -p --input-format stream-json --output-format stream-json` | Real-time thinking + tool use |
| Codex   | `codex exec --full-auto` | stderr passthrough |
