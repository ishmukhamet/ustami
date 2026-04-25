# Security and privacy

## Product safety

- Do not implement auto-send.
- Do not press Enter.
- Do not execute commands from dictated text.
- Do not paste when safety is uncertain.
- Strip trailing newlines before copy/paste.

## Data handling

Sensitive data may appear in:

- audio recordings;
- raw transcripts;
- polished final text;
- error logs.

Text logs are persisted. Audio is written to the state dir during `once`/`toggle` and deleted after successful processing. If `toggle` captures audio but processing fails before copy/paste side effects, the captured audio may remain temporarily so the next invocation can retry processing. Any future long-term persistent audio storage must be opt-in or have short retention.

On Unix platforms, newly created state directories should be private (`0700`) and newly created state files should be private (`0600`) where supported. Existing files are not automatically widened.

## Secrets

- `OPENAI_API_KEY` may be read from environment or `config.json` under the config contract.
- If the tool creates the config directory or file, use restrictive permissions: directory `0700`, file `0600`.
- Never log API keys.
- Never include API keys in error messages.
- `doctor --json` may report key presence but not value.

## Clipboard/paste

Clipboard and paste backends use external OS commands. They must:

- receive final text only;
- not mutate content;
- fail closed when backend is unavailable;
- never simulate Enter.

## OpenAI requests

OpenAI ASR and polish run behind the `asr`/`polish` seams with fake implementations used by unit tests and deterministic harness cases. Network integration tests are opt-in via `USTAMI_ENABLE_NETWORK_TESTS=1`.
