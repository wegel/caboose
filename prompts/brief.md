Build a concise review brief for a staff engineer who will review this change.

**Branch:** {{BRANCH}} (based on {{BASE}})
**Files changed:**
{{STAT}}

**External context:**
{{EXTERNAL_CONTEXT}}

**Diff:**
```
{{DIFF}}
```

Your job is to transform the raw diff and external context into a concrete review plan.
Do not perform the review and do not report findings. Instead, identify what reviewers
must verify.

Include these sections:

**PR Goal:**
State the intended behavior change in plain language. If the goal is ambiguous, say so.

**Requirements:**
List explicit requirements from Jira, GitHub PR text, comments, branch names, or commit
context. If none are available, infer only from the diff and mark them as inferred.

**Scope Boundaries:**
Call out anything that appears explicitly out of scope or uncertain.

**Changed Areas:**
Summarize the changed files and the subsystem each one affects.

**Risk Areas:**
List code paths, dependencies, runtime modes, configuration chains, migrations, tests, or
deployment/init behavior that reviewers should inspect.

**Verification Checklist:**
Provide a numbered checklist of concrete things the reviewers should verify. Include
consistency checks across related files and omissions that might not be visible in the
diff.

Keep the brief specific and compact. Prefer actionable checks over generic review advice.
