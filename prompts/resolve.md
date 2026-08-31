Resolve disputed review findings from the curator and independent validators.

Exact merge-base commit: {{MERGE_BASE}}
HEAD when caboose started: {{HEAD}}

Current triage:
{{TRIAGE}}

Validator reports:
{{VALIDATIONS}}

Apply these rules:
- Preserve all previously accepted and rejected findings.
- Accept a disputed finding when at least one validator confirms it with concrete
  repository evidence and no stronger evidence disproves it.
- Reject it when every validator rejects it.
- Keep it in needs_validation only when reports conflict or remain uncertain.
- When keeping it for another round, sharpen the question around the unresolved
  code fact.
- Use validator evidence to correct severity when needed.
- Never restore a Nit or a speculative claim.
- Do not add a new finding. Copy each finding and id from Current triage.
- Return every disputed finding exactly once in accepted, needs_validation, or
  rejected. Do not silently drop one.

Return one JSON object with this exact shape and no surrounding prose:

{"accepted":[<complete review finding>],"needs_validation":[{"id":"F1","finding":<complete review finding>,"reason":"remaining uncertainty","question":"sharpened validator question"}],"rejected":[{"finding":<complete review finding>,"reason":"specific rejection reason"}]}
