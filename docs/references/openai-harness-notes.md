# OpenAI harness engineering notes

Repository decisions in this scaffold are based on these public OpenAI engineering patterns:

- Keep `AGENTS.md` short and use it as a map, not as a monolithic manual.
- Treat structured `docs/` content as the repository-local system of record.
- Encode taste and architecture as mechanical checks, not only prose.
- Use evaluation harnesses and local validation loops so agents can verify behavior.
- Treat ExecPlans as self-contained living documents for complex work.
- Promote real failures into tests or eval cases.

References:

- https://openai.com/index/harness-engineering/
- https://developers.openai.com/cookbook/articles/codex_exec_plans
- https://developers.openai.com/blog/eval-skills
- https://developers.openai.com/api/docs/guides/evaluation-best-practices
