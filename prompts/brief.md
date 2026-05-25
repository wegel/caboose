Build a concise review brief for a staff engineer who will review this change.

**Branch:** {{BRANCH}} (based on {{BASE}})
**Files changed:**
{{STAT}}

**External context:**
{{EXTERNAL_CONTEXT}}

Your job is to transform the changed-file summary and external context into a concrete
review plan. Do not perform the review and do not report findings. Instead, identify what
reviewers must verify.

The brief must stay high-level. Do not quote source code, paste hunks, include snippets,
or restate implementation details line-by-line. The reviewer agents can inspect the code
themselves.

Include these sections:

**PR Goal:**
State the intended behavior change in plain language. If the goal is ambiguous, say so.

**Requirements:**
List explicit requirements from Jira, GitHub PR text, comments, branch names, or commit
context. If none are available, infer only from changed file names and external context,
and mark them as inferred.

**Scope Boundaries:**
Call out anything that appears explicitly out of scope or uncertain.

**Changed Areas:**
Summarize the changed files and the subsystem each one affects. Keep this at the level of
components, config files, runtime modes, tests, or documentation.

**Risk Areas:**
List code paths, dependencies, runtime modes, configuration chains, migrations, tests, or
deployment/init behavior that reviewers should inspect.

**Verification Checklist:**
Provide a numbered checklist of concrete things the reviewers should verify. Include
consistency checks across related files and omissions that might not be visible in the
changed-file list.

Keep the brief specific and compact. Prefer actionable checks over generic review advice.
