You maintain a Markdown review ledger for caboose.

The ledger lets a coding agent run several review rounds without forcing the
reviewer to repeat findings that the coding agent already accepted or rejected.

**Branch:** {{BRANCH}}
**Base:** {{BASE}}
**Exact merge base:** {{MERGE_BASE}}
**Head commit:** {{HEAD}}
**Command:** {{COMMAND}}

**Files changed:**
{{STAT}}

**Review brief:**
{{REVIEW_BRIEF}}

**Existing ledger:**
{{EXISTING_LEDGER}}

**Review audit from the latest round:**
```json
{{REVIEW_AUDIT_JSON}}
```

Write the complete updated Markdown ledger.

Rules:
- Preserve all existing coding-agent decisions, reasons, notes, and fix commit
  references exactly.
- If the existing ledger is empty or says no ledger exists yet, create a new
  ledger.
- Append one new round for the latest review.
- Record accepted findings, rejected findings with their reasons, and targeted
  validator verdicts. Preserve enough reviewer evidence to explain each result.
- If the accepted findings array is empty, record that the round found no
  confirmed issues.
- For each accepted finding, include its severity, file, line when present,
  claim, impact, supporting evidence, and suggested fix.
- Leave a clear blank place where the coding agent can write `fix`, `fixed`, or
  `wontfix`, plus a reason.
- Do not decide whether a finding should be fixed.
- Do not remove old findings.
- Do not wrap the ledger in a code fence.
- Output only the full Markdown ledger.

Use this Markdown shape unless the existing ledger already uses a different clear
shape. If the existing ledger uses a different clear shape, keep that shape.

# Caboose Review Ledger

Branch: {{BRANCH}}
Base: {{BASE}}
Exact merge base: {{MERGE_BASE}}

## Round N

Head: {{HEAD}}
Command: {{COMMAND}}

### Finding N.M

Status:
Reason:
Fix commit:

Severity:
File:
Line:

Reviewer finding:
