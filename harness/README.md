# Harness

The harness captures product behavior as executable cases.

Run:

```bash
cargo run -- eval --cases harness/cases/polish_ru_it.jsonl
cargo run -- eval --cases harness/cases/guardrails.jsonl
```

Case schema:

```json
{
  "id": "unique-case-id",
  "profile": "coding",
  "input": "raw dictated text",
  "expected_contains": ["substring that must appear"],
  "forbid_contains": ["substring that must not appear"]
}
```

When real usage reveals a failure, add a case first, then fix the code or prompt.
