# Reliability

## Expected failure modes

- microphone unavailable;
- recorder command missing;
- ASR timeout;
- OpenAI API error;
- malformed or unreadable config file;
- polish backend error;
- clipboard command missing;
- paste command blocked by OS permissions;
- desktop notification backend missing or unavailable;
- log directory not writable;
- malformed historical JSONL line.

## Recovery principles

- Prefer copy-only fallback over paste.
- Missing optional config file should not fail the command.
- An explicit `USTAMI_CONFIG_PATH` override should fail clearly if the file is missing or unreadable.
- Invalid config should fail clearly before recording or network calls.
- Print final text to stdout if clipboard fails.
- Log raw and final text when available.
- Do not discard raw transcript because polish failed.
- Do not retry unsafe paste operations.
- Desktop notifications are best-effort UX only and must never determine command success or failure.

## Observability

For a personal CLI, observability starts with local logs:

- session ID;
- profile;
- raw transcript;
- final text;
- backend names;
- copy/paste status;
- errors.

Future real backends should include timing fields for recording duration, ASR latency, polish latency, and total latency.
