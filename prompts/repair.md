Repair one malformed model response so it matches the required JSON schema.

Response kind: {{KIND}}
Parser error: {{ERROR}}

Required schema:
{{SCHEMA}}

Malformed response:
{{RAW_OUTPUT}}

Preserve the response's technical claims and evidence. Fix only its structure,
field names, severity spelling, or JSON syntax. Do not invent a finding, remove a
finding, or turn an unclear response into an empty clean review.

Return one complete JSON document and no surrounding prose.
Your final response must contain the document itself. Running a validator such
as jq, writing the document to a file, or saying that it passed does not return
the document to Caboose. Do not write or edit any file.
