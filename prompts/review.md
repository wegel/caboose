Review the changes on this branch. You have full access to the repository.

**Branch:** {{BRANCH}} (based on {{BASE}})
**Files changed:**
{{STAT}}

**External context:**
{{EXTERNAL_CONTEXT}}

Use this context to understand the intent, requirements, prior review discussion,
and known constraints. Verify all findings against the actual code. Flag gaps
where the implementation does not satisfy stated Jira requirements or contradicts
GitHub PR discussion, but do not report issues based only on stale or ambiguous
external context.

**Diff:**
```
{{DIFF}}
```

**How to work:**
Start from the diff, then read the files that were changed to understand the full context
around each hunk. Follow imports, check types, and look at direct callers when needed to
verify correctness. If something looks suspicious, dig deeper — read tests, trace the call
chain, check error handling paths. If a change looks straightforward, move on.

Use your judgment: a one-line typo fix doesn't need the same scrutiny as a new error
handling path or a concurrency change. Scale your investigation to the risk.

**What to flag:**
Bugs, security holes, logic errors, race conditions, resource leaks, missing error handling,
requirements gaps from Jira/GitHub context, and design problems that will cause pain later.
Do not flag pure style preferences or suggest refactors unless the current code is actually
broken.

Severities:
- **Critical** — security vulnerability, data loss, or crash
- **High** — breaks functionality or introduces a significant defect
- **Med** — performance problem, missing edge case, requirements gap, or deviation from established patterns
- **Low** — minor issue unlikely to cause problems but worth noting

Prefer fewer, well-evidenced findings over many speculative ones. A review with zero
findings is valid when the code is sound.

Be precise: exact file paths and line numbers from the new version of the code.

Output a single JSON array. No prose, no fences, no commentary outside the array.

```
[{"file": "path/to/file.rs", "line": 42, "severity": "High", "message": "Description of the issue"}]
```
