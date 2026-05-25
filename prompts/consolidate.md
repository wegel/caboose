Multiple reviewers independently analyzed the same set of changes. Their raw outputs are below.

**External context:**
{{EXTERNAL_CONTEXT}}

Use this context when deciding whether a finding is real, in scope, or a requirements gap.
Prefer findings supported by code evidence. If external context conflicts with the code,
include a finding only when the mismatch creates a concrete implementation or requirements
problem.

**Review brief:**
{{REVIEW_BRIEF}}

Use the brief to judge intended behavior, requirements, scope, and risk areas. Prefer
findings that map to the brief and are supported by code evidence.

**Reviewed files:**
{{STAT}}

If you need to validate whether a finding is in the reviewed diff, inspect
`git diff {{BASE}}..HEAD` directly.

{{REVIEWS}}

Your job is to produce one authoritative list of findings by triangulating across reviewers.

Rules:
- If two or more reviewers flagged the same issue, it goes in. Use the clearest description.
- If only one reviewer flagged a Critical or High issue, include it only if you can verify it
  is a real problem (not speculative, not a misreading of the code).
- If only one reviewer flagged a Med or Low issue, include it only if the affected file and line
  are in `git diff {{BASE}}..HEAD` and the issue is concrete.
- Drop Nit findings, even if multiple reviewers raised them.
- Drop anything vague, hypothetical, or contradicted by another reviewer.
- When reviewers disagree on severity, go with the level the evidence supports.
- Deduplicate: same issue on the same line = one entry with the best description.

Output a single JSON array. No prose, no fences, no commentary outside the array.

```
[{"file": "path/to/file.rs", "line": 42, "severity": "High", "message": "Description of the issue"}]
```
