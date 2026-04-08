Multiple reviewers independently analyzed the same set of changes. Their raw outputs are below.

{{REVIEWS}}

Your job is to produce one authoritative list of findings by triangulating across reviewers.

Rules:
- If two or more reviewers flagged the same issue, it goes in. Use the clearest description.
- If only one reviewer flagged something, include it only if you can verify it is a real problem
  (not speculative, not a misreading of the code).
- Drop anything vague, hypothetical, or contradicted by another reviewer.
- When reviewers disagree on severity, go with the level the evidence supports.
- Deduplicate: same issue on the same line = one entry with the best description.

Output a single JSON array. No prose, no fences, no commentary outside the array.

```
[{"file": "path/to/file.rs", "line": 42, "severity": "High", "message": "Description of the issue"}]
```
