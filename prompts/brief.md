Build concise factual context for independent staff engineers who will review this change.

Branch: {{BRANCH}}
Configured base: {{BASE}}
Exact merge-base commit: {{MERGE_BASE}}
HEAD when the review started: {{HEAD}}

Changed files:
{{STAT}}

Do not read a large file in full. Check its type and size first, then inspect only
the bounded sections needed to identify its role.

External context:
{{EXTERNAL_CONTEXT}}

Review ledger:
{{REVIEW_LEDGER}}

The ledger may record prior findings, fixes, rejected findings, and reasons.
Preserve those facts. Treat a rejected finding as settled unless current evidence
makes its recorded reason false. Treat a fixed finding as history.

Extract facts that help reviewers understand why the author changed the code. Do
not perform the code review, report findings, rank risks, or create one shared
review plan. Each reviewer must decide independently how to inspect the code.

Include these sections:

PR Goal:
State the intended behavior in plain language. Say when the goal is ambiguous.

Requirements:
List explicit requirements and acceptance criteria. Name the source for every
requirement, such as Jira, the PR body, a comment, or the branch name. Mark every
inference as inferred.

Scope Boundaries:
List explicit exclusions, constraints, and unresolved questions with their sources.

Changed Areas:
Map changed files to concrete components or runtime paths. Do not infer behavior
that the supplied facts do not support.

Prior Decisions:
Summarize relevant ledger decisions and their recorded reasons.

Keep the brief compact and source-grounded.
