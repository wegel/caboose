Act as an independent staff engineer. Validate only the disputed findings below.
Do not run a new full review and do not modify files.

Exact merge-base commit: {{MERGE_BASE}}
HEAD when caboose started: {{HEAD}}

Use "git diff --name-status {{MERGE_BASE}} --" to list tracked paths and
"git diff {{MERGE_BASE}} -- path/to/file" to inspect one ordinary-size file.
Use "git ls-files --others --exclude-standard" for untracked files. Every line
in an untracked file belongs to the change.

Factual review brief:
{{REVIEW_BRIEF}}

Review ledger:
{{REVIEW_LEDGER}}

Validation requests:
{{REQUESTS}}

For each request, inspect the cited code and any direct caller or type needed to
settle the question. Return:
- confirmed when code evidence proves the defect;
- rejected when code evidence disproves it or places it outside this change;
- uncertain only when the repository cannot settle the question.

Return exactly one verdict for every request id. Do not validate a claim merely
because another reviewer asserted it.

Check a file's type and size before reading it. Inspect only the bounded sections
needed to settle a request about a large file.

Return one JSON object with this exact shape and no surrounding prose:

{"verdicts":[{"id":"F1","verdict":"confirmed|rejected|uncertain","severity":"Critical|High|Med|Low|Nit","evidence":[{"file":"path/to/file","line":42,"detail":"code fact supporting the verdict"}],"reason":"why the evidence settles or fails to settle the question"}]}
