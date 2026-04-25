# Design doc: OpenAI integration

## Goal

Add OpenAI-backed ASR and polish without making deterministic tests depend on network.

## Current backends

```text
asr::fake             text-mode/test passthrough
asr::openai_http      OpenAI multipart audio transcription
polish::rules         deterministic baseline
polish::OpenAiPolish  OpenAI chat-completions polish backend
```

## Selection model

- OpenAI ASR is selected for audio commands unless `USTAMI_FAKE_ASR_TEXT` is set for deterministic tests or dry runs.
- Polish backend selection is explicit through `--polish-backend <rules|openai>` or runtime config.
- The deterministic harness always uses the rules backend and must not make network calls.

## Prompt requirements

ASR prompt should describe:

- Russian speech;
- English IT terms;
- coding agents;
- canonical spellings such as GitHub Actions, PostgreSQL, Kubernetes, Terraform, JSON, YAML, OpenCode, Codex, Claude Code.

Polish prompt should enforce:

- do not answer the content;
- only rewrite the dictated text;
- preserve meaning;
- remove filler words and obvious self-corrections;
- keep IT terms canonical;
- no trailing newline;
- no new facts;
- no auto-send behavior.

Current implementation uses the chat completions API for the OpenAI polish backend.

## Test policy

- Unit tests use fake backends.
- Deterministic harness uses rules backend.
- Network integration tests are opt-in with an explicit environment variable.
- Network tests should prefer a short fixture and the cheapest acceptable ASR model.
- The initial ASR network test may take the fixture path from `USTAMI_OPENAI_TEST_AUDIO`.
- The OpenAI polish backend may use `USTAMI_FAKE_OPENAI_POLISH_TEXT` in deterministic tests.
- OpenAI HTTP requests should honor standard reqwest proxy environment variables such as `HTTPS_PROXY`, `HTTP_PROXY`, and `ALL_PROXY`.
- API keys must never be logged.

## Security

OpenAI requests may include sensitive dictated text. Config and logs must make this explicit. Temporary audio is normally deleted after successful processing; `toggle` can retain captured audio after retryable processing failures so the next invocation can retry. Runtime defaults may come from environment variables or `config.json`, but the resolved API key must never be printed or included in errors.
